//! The version table: found by its header row anywhere in any table, its rows plain or in
//! a Word repeating section (TPL-37), filled from the front matter `history` (TPL-07,
//! TPL-08), and read back into `history` once edited in Word (WRD-11).

use std::ops::Range;

use formwork_core::front_matter::{FrontMatter, HistoryEntry, format_date, read_date};
use formwork_core::message::{self, Text};
use formwork_core::metadata::{HistoryRow, HistoryTable};
use formwork_core::profile::{HistoryColumn, HistoryOrder, VersionTable};
use formwork_core::version::{is_higher, numbers};
use formwork_core::{Error, Profile, Warning};
use similar::{Algorithm, DiffTag, capture_diff_slices};

use super::inspect::columns_of;
use super::xml::{
    ControlKind, Edit, Element, Ids, cell_with_text, collapse, is_checkbox, is_container,
    loosen_row_height, parse, row_cells, show_in_control, shown_text, shows_placeholder, splice,
    splice_in,
};

/// A header row and the rows below it, up to the end of its table.
pub(crate) struct Located<'a> {
    /// The header row.
    pub header: &'a Element,
    /// The rows below the header: sample rows in a template (TPL-08). With a repeating
    /// section that can be used, the rows of its items (TPL-37).
    pub samples: Vec<&'a Element>,
    /// The repeating section that holds the rows, one item per row (TPL-37).
    pub section: Option<Section<'a>>,
    /// Whether a repeating section below the header cannot be used, so it stays as it
    /// is and its rows are no history rows (TPL-37).
    pub unusable_section: bool,
}

/// A repeating section (`w15:repeatingSection`) below the header row, each of its items
/// (`w15:repeatingSectionItem`) holding one row (TPL-37).
pub(crate) struct Section<'a> {
    /// The section's content control.
    pub control: &'a Element,
    /// Its items, in order; at least one.
    pub items: Vec<&'a Element>,
}

impl Located<'_> {
    /// What the sample rows take in the part: the repeating section around them, else
    /// the rows; `None` without sample rows.
    pub(crate) fn samples_range(&self) -> Option<Range<usize>> {
        if let Some(section) = &self.section {
            return Some(section.control.span.clone());
        }
        let (first, last) = (self.samples.first()?, self.samples.last()?);
        Some(first.span.start..last.span.end)
    }
}

/// The first row, in any table, that `is_header` accepts given the row and its cell texts.
pub(crate) fn locate<'a>(
    root: &'a Element,
    xml: &str,
    is_header: impl Fn(&Element, &[String]) -> bool,
) -> Option<Located<'a>> {
    root.descendants()
        .into_iter()
        .filter(|e| e.name == "w:tbl")
        .find_map(|table| located_in(table, xml, &is_header))
}

/// The header row of `table` that `is_header` accepts, with the rows below it: its plain
/// rows, or the rows of the one repeating section below it when it holds them all, one
/// per item (TPL-37).
fn located_in<'a>(
    table: &'a Element,
    xml: &str,
    is_header: impl Fn(&Element, &[String]) -> bool,
) -> Option<Located<'a>> {
    let rows: Vec<&Element> = table.children_named("w:tr").collect();
    let at = rows
        .iter()
        .position(|row| is_header(row, &cell_texts(row, xml)))?;
    let header = rows[at];
    let plain = rows[at + 1..].to_vec();
    let sections: Vec<&Element> = table
        .children
        .iter()
        .filter(|c| c.span.start > header.span.start && has_property(c, "w15:repeatingSection"))
        .collect();
    let usable = match sections.as_slice() {
        [section] if plain.is_empty() => section_rows(section),
        _ => None,
    };
    Some(match usable {
        Some((section, samples)) => Located {
            header,
            samples,
            section: Some(section),
            unusable_section: false,
        },
        None => Located {
            header,
            samples: plain,
            section: None,
            unusable_section: !sections.is_empty(),
        },
    })
}

/// The items of a repeating section and the row of each, when the section has items and
/// each holds exactly one row, as Word writes a section put around table rows.
fn section_rows(control: &Element) -> Option<(Section<'_>, Vec<&Element>)> {
    let mut items = Vec::new();
    let mut rows = Vec::new();
    for child in &control.child("w:sdtContent")?.children {
        match child.name.as_str() {
            "w:sdt" if has_property(child, "w15:repeatingSectionItem") => {
                let content = child.child("w:sdtContent")?;
                let held: Vec<&Element> = content
                    .children
                    .iter()
                    .filter(|c| matches!(c.name.as_str(), "w:tr" | "w:sdt"))
                    .collect();
                let [row] = held.as_slice() else {
                    return None;
                };
                if row.name != "w:tr" {
                    return None;
                }
                items.push(child);
                rows.push(*row);
            }
            "w:sdt" | "w:tr" => return None,
            _ => {}
        }
    }
    if items.is_empty() {
        return None;
    }
    Some((Section { control, items }, rows))
}

/// Whether the `w:sdtPr` of a content control has a child with this name.
fn has_property(sdt: &Element, name: &str) -> bool {
    sdt.name == "w:sdt"
        && sdt
            .child("w:sdtPr")
            .is_some_and(|pr| pr.child(name).is_some())
}

/// The text each cell of a row shows, whitespace collapsed; a content control showing its
/// placeholder shows none.
pub(crate) fn cell_texts(row: &Element, xml: &str) -> Vec<String> {
    row_cells(row)
        .map(|cell| collapse(&shown_text(cell, xml)))
        .collect()
}

/// Replaces the sample rows of the version table in `xml` with one row per history entry.
///
/// Rows copy the first sample row's formatting (TPL-08). In a repeating section, each row
/// goes in a copy of its first item, and the section stays so that Word can add rows; an
/// empty history leaves one item there with its cells empty, which reads back as no
/// entry (TPL-37). A cell with a content
/// control, such as a date picker, keeps it with the value in it ([`cell_with_value`]);
/// `placeholder_style` is the id of the style of placeholder text. `None` when the header
/// row is missing, with a TPL-07 warning.
pub(crate) fn fill(
    xml: &str,
    profile: &Profile,
    table: &VersionTable,
    fm: &FrontMatter,
    date_lang: Option<&str>,
    placeholder_style: Option<&str>,
    warnings: &mut Vec<Warning>,
) -> Result<Option<String>, Error> {
    let root = parse(xml)?;
    let Some(found) = locate(&root, xml, |_, cells| same_header(cells, &table.header)) else {
        warnings.push(Warning::new(message::tpl_07_no_header(format!(
            "{:?}",
            table.header
        ))));
        return Ok(None);
    };
    if found.unusable_section {
        warnings.push(Warning::new(message::tpl_37_unusable_section()));
    }
    let model = match found.samples.first() {
        Some(row) => *row,
        None => {
            warnings.push(Warning::new(message::tpl_08_no_sample_row()));
            found.header
        }
    };
    let format = date_format(table, fm, profile);
    let mut writer = RowWriter {
        ids: Ids::new([(&root, xml)]),
        placeholder_style,
        date_column: table.columns.iter().position(|c| *c == HistoryColumn::Date),
    };
    let mut rows = String::new();
    for index in table_order(fm, table.order, format, date_lang) {
        let entry = &fm.history[index];
        let values = row_values(entry, table, format, date_lang, warnings);
        let full = day_of(entry, format, date_lang).map(|day| format!("{day}T00:00:00Z"));
        let row = writer.row(model, xml, &values, full.as_deref());
        rows.push_str(&match &found.section {
            Some(section) => writer.item(section.items[0], xml, &row),
            None => row,
        });
    }
    // An empty history keeps one empty row in a section, so that Word's + still works.
    if let Some(section) = found.section.as_ref().filter(|_| fm.history.is_empty()) {
        let row = writer.row(model, xml, &[], None);
        rows.push_str(&writer.item(section.items[0], xml, &row));
    }
    let range = match &found.section {
        Some(section) => {
            let first = section.items[0].span.start;
            first..section.items.last().map_or(first, |item| item.span.end)
        }
        None => found
            .samples_range()
            .unwrap_or(found.header.span.end..found.header.span.end),
    };
    Ok(Some(splice(xml, vec![(range, rows)])))
}

/// Whether two header rows have the same cell texts, ignoring case and spacing.
pub(super) fn same_header(cells: &[String], header: &[String]) -> bool {
    cells.len() == header.len()
        && cells
            .iter()
            .zip(header)
            .all(|(c, h)| c.to_lowercase() == h.trim().to_lowercase())
}

/// The format of the date column: the table format, then the `date_format` option, as
/// for a `source: date` field. `None` for none, and for a table format left empty, which
/// means free text: dates are shown and read back as written (FMT-07).
fn date_format<'a>(
    table: &'a VersionTable,
    fm: &'a FrontMatter,
    profile: &'a Profile,
) -> Option<&'a str> {
    table
        .date_format
        .as_deref()
        .or(fm.formwork.date_format.as_deref())
        .or(profile.options.date_format.as_deref())
        .filter(|format| !format.trim().is_empty())
}

/// The indices of the `history` entries in table order: by the day each date means, read
/// like any `history` date (FMT-07), so `15/01/2026` comes before `03/12/2026`, and by
/// version within a day; newest first when the table says so. An entry whose date cannot
/// be read goes before the first entry with a higher version ([`is_higher`]), never where
/// its text would sort.
fn table_order(
    fm: &FrontMatter,
    order: HistoryOrder,
    format: Option<&str>,
    lang: Option<&str>,
) -> Vec<usize> {
    let version = |i: usize| fm.history[i].version.as_str();
    let mut dated = Vec::new();
    let mut undated = Vec::new();
    for (i, entry) in fm.history.iter().enumerate() {
        match day_of(entry, format, lang) {
            Some(day) => dated.push((day, numbers(version(i)), i)),
            None => undated.push(i),
        }
    }
    dated.sort();
    let mut indices: Vec<usize> = dated.into_iter().map(|(_, _, i)| i).collect();
    undated.sort_by_key(|&i| numbers(version(i)));
    for i in undated {
        let at = indices
            .iter()
            .position(|&j| is_higher(version(j), version(i)))
            .unwrap_or(indices.len());
        indices.insert(at, i);
    }
    if order == HistoryOrder::NewestFirst {
        indices.reverse();
    }
    indices
}

/// The day the date of `entry` means, ISO, read like any `history` date (FMT-07).
fn day_of(entry: &HistoryEntry, format: Option<&str>, lang: Option<&str>) -> Option<String> {
    read_date(&entry.date, format.unwrap_or("yyyy-MM-dd"), lang)
}

/// The text of each column for one entry, the date in the table format.
fn row_values(
    entry: &HistoryEntry,
    table: &VersionTable,
    format: Option<&str>,
    lang: Option<&str>,
    warnings: &mut Vec<Warning>,
) -> Vec<String> {
    table
        .columns
        .iter()
        .map(|column| match column {
            HistoryColumn::Version => entry.version.clone(),
            HistoryColumn::Date => match format.filter(|_| !entry.date.is_empty()) {
                Some(format) => {
                    let date = format_date(&entry.date, format, lang);
                    warnings.extend(date.warnings);
                    date.value
                }
                None => entry.date.clone(),
            },
            HistoryColumn::Author => entry.author.clone().unwrap_or_default(),
            HistoryColumn::Changes => entry.changes.clone().unwrap_or_default(),
        })
        .collect()
}

/// The record of the version table of a generated document (WRD-11): where the table is
/// among the tables of `xml`, the main document, outside the generated `body`, and what
/// each row shows, read as DOCX → MD reads it. `None` when the table was not filled.
pub(crate) fn record(
    xml: &str,
    body: &Range<usize>,
    profile: &Profile,
    table: &VersionTable,
    fm: &FrontMatter,
    date_lang: Option<&str>,
) -> Result<Option<HistoryTable>, Error> {
    let root = parse(xml)?;
    let found = find_table(&outside(&root, body), xml, |cells| {
        same_header(cells, &table.header)
    });
    let Some((index, found)) = found else {
        return Ok(None);
    };
    let format = date_format(table, fm, profile);
    let order = table_order(fm, table.order, format, date_lang);
    // Rows without text, such as the empty row an empty history leaves, show no entry.
    let shown: Vec<&Element> = found
        .samples
        .into_iter()
        .filter(|row| !cell_texts(row, xml).iter().all(String::is_empty))
        .collect();
    if shown.len() != order.len() {
        return Ok(None);
    }
    let rows = order.into_iter().zip(shown).map(|(entry, row)| HistoryRow {
        entry,
        cells: cell_texts(row, xml),
    });
    Ok(Some(HistoryTable {
        rows: rows.collect(),
        ..new_record(
            index,
            cell_texts(found.header, xml),
            table,
            format,
            date_lang,
        )
    }))
}

/// The record that a document written before 4.0.4 lacks, so that its version table is
/// read back too: the rows [`fill`] gives the embedded `fm`, at the first table outside
/// `body` whose header row is the profile's, as `inspect` reads it. `None` when no table
/// has it.
pub(crate) fn assumed_record(
    xml: &str,
    body: &Range<usize>,
    profile: &Profile,
    table: &VersionTable,
    fm: &FrontMatter,
    date_lang: Option<&str>,
) -> Result<Option<HistoryTable>, Error> {
    let root = parse(xml)?;
    let found = find_table(&outside(&root, body), xml, |cells| {
        same_header(cells, &table.header)
            || columns_of(cells).as_deref() == Some(table.columns.as_slice())
    });
    let Some((index, found)) = found else {
        return Ok(None);
    };
    let format = date_format(table, fm, profile);
    let rows = table_order(fm, table.order, format, date_lang)
        .into_iter()
        .map(|entry| {
            let values = row_values(
                &fm.history[entry],
                table,
                format,
                date_lang,
                &mut Vec::new(),
            );
            HistoryRow {
                entry,
                cells: values.iter().map(|value| collapse(value)).collect(),
            }
        });
    Ok(Some(HistoryTable {
        rows: rows.collect(),
        ..new_record(
            index,
            cell_texts(found.header, xml),
            table,
            format,
            date_lang,
        )
    }))
}

/// A record of the table at `index` with `header`, filled with the profile's `table`,
/// without rows yet.
fn new_record(
    index: usize,
    header: Vec<String>,
    table: &VersionTable,
    format: Option<&str>,
    date_lang: Option<&str>,
) -> HistoryTable {
    HistoryTable {
        table: index,
        header,
        columns: table.columns.clone(),
        date_format: format.map(str::to_owned),
        date_lang: date_lang.map(str::to_owned),
        order: table.order,
        rows: Vec::new(),
    }
}

/// Reads the version table of a document edited in Word back into `fm.history` (WRD-11).
///
/// The table is the one at the recorded position with the recorded header, else the first
/// whose header row has the recorded text or the recorded columns as `inspect` reads it.
/// When its rows differ from the recorded ones, they win, with one warning: see
/// [`edited_entries`] for how rows and entries are paired. The entries stay in the order
/// of the front matter. A table not found, or with a row that cannot be read, leaves
/// `history` as it is, with a warning. `body` is the body read from the main document.
pub(crate) fn read_back(
    xml: &str,
    body: &Range<usize>,
    record: &HistoryTable,
    fm: &mut FrontMatter,
) -> Result<Vec<Warning>, Error> {
    let root = parse(xml)?;
    let tables = outside(&root, body);
    let recorded_header = |cells: &[String]| same_header(cells, &record.header);
    let inspected = |cells: &[String]| {
        recorded_header(cells) || columns_of(cells).as_deref() == Some(record.columns.as_slice())
    };
    let found = tables
        .get(record.table)
        .and_then(|t| located_in(t, xml, |_, cells| recorded_header(cells)))
        .or_else(|| find_table(&tables, xml, inspected).map(|(_, found)| found));
    let Some(found) = found else {
        return Ok(vec![Warning::new(message::wrd_11_history_not_found())]);
    };
    let width = record
        .rows
        .first()
        .map_or(record.header.len(), |row| row.cells.len());
    let date_column = record
        .columns
        .iter()
        .position(|c| *c == HistoryColumn::Date);
    let mut read: Vec<Shown> = Vec::new();
    for (index, row) in found.samples.into_iter().enumerate() {
        let cells = cell_texts(row, xml);
        if cells.iter().all(String::is_empty) {
            continue;
        }
        if cells.len() != width || has_merged_cells(row, xml) {
            return Ok(vec![Warning::new(message::wrd_11_history_row(index + 1))]);
        }
        let picked = date_column
            .and_then(|i| row_cells(row).nth(i))
            .and_then(|cell| picked_day(cell, xml));
        read.push(Shown {
            number: index + 1,
            cells,
            picked,
        });
    }
    let recorded: Vec<&Vec<String>> = record.rows.iter().map(|row| &row.cells).collect();
    let shown: Vec<&Vec<String>> = read.iter().map(|row| &row.cells).collect();
    if recorded == shown {
        return Ok(Vec::new());
    }
    let edited = match edited_entries(record, &fm.history, &recorded, &read) {
        Ok(edited) => edited,
        Err(reason) => return Ok(vec![Warning::new(reason)]),
    };
    let history = in_user_order(edited.rows, record.order);
    if history == fm.history {
        return Ok(Vec::new());
    }
    let changes = [
        (
            &edited.added,
            message::wrd_11_history_added as fn(String) -> Text,
        ),
        (&edited.edited, message::wrd_11_history_edited),
        (&edited.removed, message::wrd_11_history_removed),
    ];
    let mut warnings: Vec<Warning> = changes
        .into_iter()
        .filter(|(versions, _)| !versions.is_empty())
        .map(|(versions, text)| Warning::new(text(listed(versions))))
        .collect();
    warnings.extend(edited.notes.into_iter().map(Warning::new));
    fm.history = history;
    Ok(warnings)
}

/// A row of the version table read back, with text.
struct Shown {
    /// Its number under the header.
    number: usize,
    /// The text of each cell.
    cells: Vec<String>,
    /// The day the date picker of its date cell holds, when one was picked (TPL-37).
    picked: Option<String>,
}

/// The entries a changed table gives, in table order, each with the index of the
/// `history` entry it keeps or edits; the versions it adds, edits and removes; and the
/// other warnings: one for each removed entry that had values the table does not show,
/// and one for each date whose text and date picker differ (TPL-37).
struct Edited {
    rows: Vec<(Option<usize>, HistoryEntry)>,
    added: Vec<String>,
    edited: Vec<String>,
    removed: Vec<String>,
    notes: Vec<Text>,
}

/// The entries of the `read` rows, numbered under the header, paired with the `recorded`
/// rows of `history`. A row equal to a recorded one in the same order keeps its entry. A
/// row with the version of a recorded row left, anywhere in the table, is that entry
/// moved or edited; in a changed run with as many rows left on each side, rows pair by
/// position. A paired entry keeps every key the table does not show. Rows left are added
/// entries, and recorded rows left are removed ones. The error is a date that does not
/// parse.
fn edited_entries(
    record: &HistoryTable,
    history: &[HistoryEntry],
    recorded: &[&Vec<String>],
    read: &[Shown],
) -> Result<Edited, Text> {
    let entry_of = |row: usize| {
        record
            .rows
            .get(row)
            .and_then(|r| history.get(r.entry))
            .cloned()
            .unwrap_or_default()
    };
    let version_column = record
        .columns
        .iter()
        .position(|c| *c == HistoryColumn::Version);
    let version_of = |cells: &[String]| {
        version_column
            .and_then(|c| cells.get(c))
            .cloned()
            .unwrap_or_default()
    };
    let shown: Vec<&Vec<String>> = read.iter().map(|row| &row.cells).collect();
    let ops = capture_diff_slices(Algorithm::Myers, recorded, &shown);
    // The recorded row each read row pairs with.
    let mut pair: Vec<Option<usize>> = vec![None; read.len()];
    let mut used = vec![false; recorded.len()];
    for op in ops.iter().filter(|op| op.tag() == DiffTag::Equal) {
        for (o, n) in op.old_range().zip(op.new_range()) {
            pair[n] = Some(o);
            used[o] = true;
        }
    }
    let unchanged = pair.clone();
    if version_column.is_some() {
        for n in 0..read.len() {
            if pair[n].is_none() {
                let version = version_of(&read[n].cells);
                pair[n] =
                    (0..recorded.len()).find(|&o| !used[o] && version_of(recorded[o]) == version);
                if let Some(o) = pair[n] {
                    used[o] = true;
                }
            }
        }
    }
    for op in ops.iter().filter(|op| op.tag() == DiffTag::Replace) {
        let old: Vec<usize> = op.old_range().filter(|&o| !used[o]).collect();
        let new: Vec<usize> = op.new_range().filter(|&n| pair[n].is_none()).collect();
        if old.len() == new.len() {
            for (o, n) in old.into_iter().zip(new) {
                pair[n] = Some(o);
                used[o] = true;
            }
        }
    }

    let mut edited = Edited {
        rows: Vec::new(),
        added: Vec::new(),
        edited: Vec::new(),
        removed: Vec::new(),
        notes: Vec::new(),
    };
    for (n, row) in read.iter().enumerate() {
        let notes = &mut edited.notes;
        let row = match pair[n] {
            Some(o) => {
                if unchanged[n].is_none() {
                    edited.edited.push(version_of(&row.cells));
                }
                let entry = entry_from(record, row, entry_of(o), Some(recorded[o]), notes)?;
                (Some(record.rows[o].entry), entry)
            }
            None => {
                edited.added.push(version_of(&row.cells));
                let entry = entry_from(record, row, HistoryEntry::default(), None, notes)?;
                (None, entry)
            }
        };
        edited.rows.push(row);
    }
    for o in (0..recorded.len()).filter(|&o| !used[o]) {
        let entry = entry_of(o);
        let hidden = hidden_keys(&entry, &record.columns);
        if !hidden.is_empty() {
            edited.notes.push(message::wrd_11_history_dropped(
                format!("{:?}", entry.version),
                hidden.join(", "),
            ));
        }
        edited.removed.push(entry.version);
    }
    Ok(edited)
}

/// The keys of `entry` with a value that no column of the table shows.
fn hidden_keys(entry: &HistoryEntry, columns: &[HistoryColumn]) -> Vec<&'static str> {
    [
        (HistoryColumn::Version, "version", !entry.version.is_empty()),
        (HistoryColumn::Date, "date", !entry.date.is_empty()),
        (HistoryColumn::Author, "author", entry.author.is_some()),
        (HistoryColumn::Changes, "changes", entry.changes.is_some()),
    ]
    .into_iter()
    .filter(|(column, _, has)| *has && !columns.contains(column))
    .map(|(_, key, _)| key)
    .collect()
}

/// The entries of `rows`, in table order, put in the order of the front matter: reversed
/// when the entries they keep run the other way there. When that cannot be told, e.g.
/// with fewer than two entries kept, the front matter is taken as oldest first, as
/// `version bump` writes it.
fn in_user_order(
    mut rows: Vec<(Option<usize>, HistoryEntry)>,
    order: HistoryOrder,
) -> Vec<HistoryEntry> {
    let kept: Vec<usize> = rows.iter().filter_map(|(entry, _)| *entry).collect();
    let rising = kept.windows(2).filter(|w| w[0] < w[1]).count();
    let falling = kept.windows(2).filter(|w| w[0] > w[1]).count();
    let same = match rising.cmp(&falling) {
        std::cmp::Ordering::Equal => order == HistoryOrder::OldestFirst,
        other => other == std::cmp::Ordering::Greater,
    };
    if !same {
        rows.reverse();
    }
    rows.into_iter().map(|(_, entry)| entry).collect()
}

/// `base` with the cells of a row read back; a cell that shows what `before` showed keeps
/// the value of `base`. A date is read by [`date_from`].
fn entry_from(
    record: &HistoryTable,
    row: &Shown,
    mut base: HistoryEntry,
    before: Option<&Vec<String>>,
    notes: &mut Vec<Text>,
) -> Result<HistoryEntry, Text> {
    for (i, column) in record.columns.iter().enumerate() {
        let text = row.cells.get(i).cloned().unwrap_or_default();
        if before.is_some_and(|before| before.get(i) == Some(&text)) {
            continue;
        }
        let optional = Some(text.clone()).filter(|t| !t.is_empty());
        match column {
            HistoryColumn::Version => base.version = text,
            HistoryColumn::Author => base.author = optional,
            HistoryColumn::Changes => base.changes = optional,
            HistoryColumn::Date => base.date = date_from(record, row, text, notes)?,
        }
    }
    Ok(base)
}

/// The `history` date of the date cell of `row`, which shows `text`. It is read like any
/// `history` date (FMT-07): in the table format or a form usual in its language
/// (`3 décembre 2026`). It comes back ISO when the format has a day, else as the table
/// shows it (`12/2026`), which the next conversion shows the same. Without a format (free
/// text), it comes back as written. With a date picked in Word (TPL-37), the text still
/// wins, with a note when the picker holds a day the table would show otherwise; a text
/// that reads as no date takes the picker's day, with a note. The error is a text that
/// reads as no date, without a picked one.
fn date_from(
    record: &HistoryTable,
    row: &Shown,
    text: String,
    notes: &mut Vec<Text>,
) -> Result<String, Text> {
    let Some(format) = record.date_format.as_deref().filter(|_| !text.is_empty()) else {
        return Ok(text);
    };
    let lang = record.date_lang.as_deref();
    let shown = |iso: &str| format_date(iso, format, lang).value;
    let (iso, text) = match (read_date(&text, format, lang), row.picked.as_deref()) {
        (Some(iso), Some(day)) => {
            if shown(&iso) != shown(day) {
                notes.push(message::tpl_37_date_differs(
                    row.number,
                    format!("{text:?}"),
                    format!("{day:?}"),
                ));
            }
            (iso, text)
        }
        (Some(iso), None) => (iso, text),
        (None, Some(day)) => {
            notes.push(message::tpl_37_date_from_picker(
                row.number,
                format!("{text:?}"),
                format!("{day:?}"),
            ));
            (day.to_owned(), shown(day))
        }
        (None, None) => {
            return Err(message::wrd_11_history_date(
                row.number,
                format!("{text:?}"),
                format,
            ));
        }
    };
    Ok(if format.contains('d') { iso } else { text })
}

/// Versions for a warning, quoted and joined.
fn listed(versions: &[String]) -> String {
    versions
        .iter()
        .map(|v| format!("{v:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The tables of the main document outside the generated `body`, in document order.
fn outside<'a>(root: &'a Element, body: &Range<usize>) -> Vec<&'a Element> {
    root.descendants()
        .into_iter()
        .filter(|e| e.name == "w:tbl" && !body.contains(&e.span.start))
        .collect()
}

/// The first of `tables` with a header row that `is_header` accepts: its index, with the
/// header row and the rows below it.
fn find_table<'a>(
    tables: &[&'a Element],
    xml: &str,
    is_header: impl Fn(&[String]) -> bool,
) -> Option<(usize, Located<'a>)> {
    tables.iter().enumerate().find_map(|(index, table)| {
        let found = located_in(table, xml, |_, cells| is_header(cells))?;
        Some((index, found))
    })
}

/// Whether a row has cells merged across columns or rows, which a history row cannot hold.
fn has_merged_cells(row: &Element, xml: &str) -> bool {
    row_cells(row).any(|cell| {
        cell.find("w:tcPr").is_some_and(|pr| {
            pr.child("w:vMerge").is_some()
                || pr.child("w:hMerge").is_some()
                || pr
                    .child_val(xml, "w:gridSpan")
                    .is_some_and(|span| span.trim() != "1")
        })
    })
}

/// The content control of a cell that a value goes into: the outermost one, the cell-level
/// one included, that holds text rather than other controls (TPL-24) or a checkbox.
fn cell_control<'a>(cell: &'a Element, xml: &str) -> Option<&'a Element> {
    std::iter::once(cell)
        .chain(cell.descendants())
        .find(|e| e.name == "w:sdt" && !is_checkbox(e) && !is_container(e, xml))
}

/// The Word format (`w:dateFormat`) of the date picker in cell `column` of `row`, when
/// that cell has one (TPL-37).
pub(crate) fn picker_format(row: &Element, column: usize, xml: &str) -> Option<String> {
    match ControlKind::of(cell_control(row_cells(row).nth(column)?, xml)?, xml) {
        ControlKind::Date { format, .. } => format,
        _ => None,
    }
}

/// The day the date picker of a cell holds (`w:fullDate`, ISO), when it holds one and does
/// not show its placeholder: the date picked in Word (TPL-37).
fn picked_day(cell: &Element, xml: &str) -> Option<String> {
    let control = cell_control(cell, xml).filter(|sdt| !shows_placeholder(sdt))?;
    let full = control
        .child("w:sdtPr")?
        .child("w:date")?
        .attr(xml, "w:fullDate")?;
    let day = full.get(..10)?;
    read_date(day, "yyyy-MM-dd", None).filter(|iso| iso == day)
}

/// Writes the rows of the version table from its first sample row, each content control
/// with a fresh id.
struct RowWriter<'a> {
    ids: Ids,
    /// The id of the style of placeholder text, which a control's value loses.
    placeholder_style: Option<&'a str>,
    /// The date column, whose date picker gets the date (`w:fullDate`).
    date_column: Option<usize>,
}

impl RowWriter<'_> {
    /// A copy of `row` whose cells hold `values`, in order; extra cells are left empty.
    /// `full` is the date for the date picker of the date column. An `exact` row height
    /// becomes `atLeast` (TPL-17).
    fn row(&mut self, row: &Element, xml: &str, values: &[String], full: Option<&str>) -> String {
        let loosened = loosen_row_height(row, xml);
        let properties: String = ["w:tblPrEx", "w:trPr"]
            .iter()
            .filter_map(|name| row.child(name))
            .map(|e| {
                let edits = loosened
                    .iter()
                    .filter(|(range, _)| e.span.contains(&range.start))
                    .cloned()
                    .collect();
                splice_in(e, xml, edits)
            })
            .collect();
        let cells: String = row_cells(row)
            .enumerate()
            .map(|(i, cell)| {
                let value = values.get(i).map_or("", String::as_str);
                let full = full.filter(|_| self.date_column == Some(i));
                self.cell_with_value(cell, xml, value, full)
            })
            .collect();
        format!("<w:tr>{properties}{cells}</w:tr>")
    }

    /// A copy of `cell` holding `value`. A cell with a content control keeps it, and the
    /// value goes into it as Word would show it ([`show_in_control`]): a date picker keeps
    /// its look and gets `full` as its date (TPL-37). Its controls are detached
    /// ([`RowWriter::detach`]). Another cell holds only `value`, with its cell properties.
    fn cell_with_value(
        &mut self,
        cell: &Element,
        xml: &str,
        value: &str,
        full: Option<&str>,
    ) -> String {
        let tc = if cell.name == "w:tc" {
            Some(cell)
        } else {
            cell.find("w:tc")
        };
        match (cell_control(cell, xml), tc) {
            (Some(control), _) => {
                let mut edits = show_in_control(control, xml, value, full, self.placeholder_style);
                let replaced = control.child("w:sdtContent").map(|c| c.inner.clone());
                let detached = std::iter::once(cell)
                    .chain(cell.descendants())
                    .flat_map(|sdt| self.detach(sdt))
                    .filter(|(range, _)| {
                        !replaced.as_ref().is_some_and(|r| r.contains(&range.start))
                    });
                edits.extend(detached.collect::<Vec<_>>());
                splice_in(cell, xml, edits)
            }
            (None, Some(tc)) => cell_with_text(tc, xml, value),
            (None, None) => String::new(),
        }
    }

    /// A copy of the repeating section item `item` holding `row`, detached.
    fn item(&mut self, item: &Element, xml: &str, row: &str) -> String {
        let properties = item.child("w:sdtPr").map_or(String::new(), |pr| {
            let edits = self.detach(item);
            splice_in(pr, xml, edits)
        });
        let end = item.child("w:sdtEndPr").map_or("", |e| e.raw(xml));
        format!("<w:sdt>{properties}{end}<w:sdtContent>{row}</w:sdtContent></w:sdt>")
    }

    /// Edits that make a copied content control its own: a fresh id, and no title, tag or
    /// data binding, so that no field fills or reads the history rows and the rows never
    /// share a bound value (TPL-37). None for an element that is no content control.
    fn detach(&mut self, sdt: &Element) -> Vec<Edit> {
        let Some(pr) = sdt.child("w:sdtPr").filter(|_| sdt.name == "w:sdt") else {
            return Vec::new();
        };
        let mut edits: Vec<Edit> = pr
            .children
            .iter()
            .filter(|c| matches!(c.name.as_str(), "w:alias" | "w:tag" | "w:dataBinding"))
            .map(|c| (c.span.clone(), String::new()))
            .collect();
        edits.extend(self.ids.renew_one(sdt));
        edits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(
        history: &[(&str, &str)],
        order: HistoryOrder,
        format: Option<&str>,
        lang: &str,
    ) -> Vec<String> {
        let fm = FrontMatter {
            history: history
                .iter()
                .map(|(version, date)| HistoryEntry {
                    version: (*version).into(),
                    date: (*date).into(),
                    ..HistoryEntry::default()
                })
                .collect(),
            ..FrontMatter::default()
        };
        table_order(&fm, order, format, Some(lang))
            .into_iter()
            .map(|i| fm.history[i].version.clone())
            .collect()
    }

    #[test]
    fn fmt_07_history_is_ordered_by_the_day_its_dates_mean() {
        let history = [("1.01", "03/12/2026"), ("1.00", "15/01/2026")];
        let oldest = versions(&history, HistoryOrder::OldestFirst, None, "fr");
        assert_eq!(oldest, ["1.00", "1.01"]);
        let newest = versions(&history, HistoryOrder::NewestFirst, Some("MM/yyyy"), "fr");
        assert_eq!(newest, ["1.01", "1.00"]);
        let mixed = [("1.01", "3 décembre 2026"), ("1.00", "2026-01-15")];
        let mixed = versions(&mixed, HistoryOrder::OldestFirst, None, "fr");
        assert_eq!(mixed, ["1.00", "1.01"]);
    }

    #[test]
    fn fmt_07_a_day_with_several_versions_is_ordered_by_version() {
        let history = [("1.10", "2026-12-03"), ("1.9", "2026-12-03")];
        let oldest = versions(&history, HistoryOrder::OldestFirst, None, "fr");
        assert_eq!(oldest, ["1.9", "1.10"]);
        let newest = versions(&history, HistoryOrder::NewestFirst, None, "fr");
        assert_eq!(newest, ["1.10", "1.9"]);
    }

    /// `03/12/2026` cannot be read in English: its entry goes by its version, not by its
    /// text, which would sort before `2026-…`.
    #[test]
    fn fmt_07_an_entry_with_an_unreadable_date_is_placed_by_its_version() {
        let history = [
            ("1.02", "03/12/2026"),
            ("1.00", "2026-01-15"),
            ("1.01", "2026-06-01"),
        ];
        let format = Some("yyyy-MM-dd");
        let oldest = versions(&history, HistoryOrder::OldestFirst, format, "en");
        assert_eq!(oldest, ["1.00", "1.01", "1.02"]);
        let middle = [
            ("1.01", "soon"),
            ("1.02", "2026-06-01"),
            ("1.00", "2026-01-15"),
        ];
        let newest = versions(&middle, HistoryOrder::NewestFirst, format, "en");
        assert_eq!(newest, ["1.02", "1.01", "1.00"]);
    }
}
