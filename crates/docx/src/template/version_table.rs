//! The version table: found by its header row anywhere in any table, filled from
//! the front matter `history` (TPL-07, TPL-08), and read back into `history` once edited
//! in Word (WRD-11).

use std::ops::Range;

use formwork_core::front_matter::{FrontMatter, HistoryEntry, format_date, read_date};
use formwork_core::message::{self, Text};
use formwork_core::metadata::{HistoryRow, HistoryTable};
use formwork_core::profile::{HistoryColumn, HistoryOrder, VersionTable};
use formwork_core::version::{is_higher, numbers};
use formwork_core::{Error, Profile, Warning};
use similar::{Algorithm, DiffTag, capture_diff_slices};

use super::inspect::columns_of;
use super::xml::{Element, cell_with_text, collapse, loosen_row_height, parse, splice};

/// A header row and the rows below it, up to the end of its table.
pub(crate) struct Located<'a> {
    /// The header row.
    pub header: &'a Element,
    /// The rows below the header: sample rows in a template (TPL-08).
    pub samples: Vec<&'a Element>,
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
        .find_map(|table| {
            let rows: Vec<&Element> = table.children_named("w:tr").collect();
            let at = rows
                .iter()
                .position(|row| is_header(row, &cell_texts(row, xml)))?;
            Some(Located {
                header: rows[at],
                samples: rows[at + 1..].to_vec(),
            })
        })
}

/// The text of each cell of a row, whitespace collapsed.
pub(crate) fn cell_texts(row: &Element, xml: &str) -> Vec<String> {
    row.children_named("w:tc")
        .map(|cell| collapse(&cell.plain_text(xml)))
        .collect()
}

/// Replaces the sample rows of the version table in `xml` with one row per history entry.
///
/// Rows copy the first sample row's formatting (TPL-08). `None` when the header row is
/// missing, with a TPL-07 warning.
pub(crate) fn fill(
    xml: &str,
    profile: &Profile,
    table: &VersionTable,
    fm: &FrontMatter,
    date_lang: Option<&str>,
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
    let model = match found.samples.first() {
        Some(row) => *row,
        None => {
            warnings.push(Warning::new(message::tpl_08_no_sample_row()));
            found.header
        }
    };
    let format = date_format(table, fm, profile);
    let mut rows = String::new();
    for index in table_order(fm, table.order, format, date_lang) {
        let values = row_values(&fm.history[index], table, format, date_lang, warnings);
        rows.push_str(&row_with_values(model, xml, &values));
    }
    let range = match (found.samples.first(), found.samples.last()) {
        (Some(first), Some(last)) => first.span.start..last.span.end,
        _ => found.header.span.end..found.header.span.end,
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
        match read_date(&entry.date, format.unwrap_or("yyyy-MM-dd"), lang) {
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
    let Some((index, header, rows)) = found else {
        return Ok(None);
    };
    let format = date_format(table, fm, profile);
    let order = table_order(fm, table.order, format, date_lang);
    if rows.len() != order.len() {
        return Ok(None);
    }
    let rows = order.into_iter().zip(rows).map(|(entry, row)| HistoryRow {
        entry,
        cells: cell_texts(row, xml),
    });
    Ok(Some(HistoryTable {
        rows: rows.collect(),
        ..new_record(index, cell_texts(header, xml), table, format, date_lang)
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
    let Some((index, header, _)) = found else {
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
        ..new_record(index, cell_texts(header, xml), table, format, date_lang)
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
    let rows = tables
        .get(record.table)
        .and_then(|t| history_rows(t, xml, recorded_header))
        .or_else(|| find_table(&tables, xml, inspected).map(|(_, header, rows)| (header, rows)));
    let Some((_, rows)) = rows else {
        return Ok(vec![Warning::new(message::wrd_11_history_not_found())]);
    };
    let width = record
        .rows
        .first()
        .map_or(record.header.len(), |row| row.cells.len());
    // Each row with text, with its number under the header.
    let mut read: Vec<(usize, Vec<String>)> = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        let cells = cell_texts(row, xml);
        if cells.iter().all(String::is_empty) {
            continue;
        }
        if cells.len() != width || has_merged_cells(row, xml) {
            return Ok(vec![Warning::new(message::wrd_11_history_row(index + 1))]);
        }
        read.push((index + 1, cells));
    }
    let recorded: Vec<&Vec<String>> = record.rows.iter().map(|row| &row.cells).collect();
    let shown: Vec<&Vec<String>> = read.iter().map(|(_, cells)| cells).collect();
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
    warnings.extend(edited.dropped.into_iter().map(Warning::new));
    fm.history = history;
    Ok(warnings)
}

/// The entries a changed table gives, in table order, each with the index of the
/// `history` entry it keeps or edits; the versions it adds, edits and removes; and a
/// warning for each removed entry that had values the table does not show.
struct Edited {
    rows: Vec<(Option<usize>, HistoryEntry)>,
    added: Vec<String>,
    edited: Vec<String>,
    removed: Vec<String>,
    dropped: Vec<Text>,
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
    read: &[(usize, Vec<String>)],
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
    let shown: Vec<&Vec<String>> = read.iter().map(|(_, cells)| cells).collect();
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
                let version = version_of(&read[n].1);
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
        dropped: Vec::new(),
    };
    for (n, (number, cells)) in read.iter().enumerate() {
        let row = match pair[n] {
            Some(o) => {
                if unchanged[n].is_none() {
                    edited.edited.push(version_of(cells));
                }
                let entry = entry_from(record, cells, entry_of(o), Some(recorded[o]), *number)?;
                (Some(record.rows[o].entry), entry)
            }
            None => {
                edited.added.push(version_of(cells));
                let entry = entry_from(record, cells, HistoryEntry::default(), None, *number)?;
                (None, entry)
            }
        };
        edited.rows.push(row);
    }
    for o in (0..recorded.len()).filter(|&o| !used[o]) {
        let entry = entry_of(o);
        let hidden = hidden_keys(&entry, &record.columns);
        if !hidden.is_empty() {
            edited.dropped.push(message::wrd_11_history_dropped(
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

/// `base` with the cells of a row read back, row `number` under the header; a cell that
/// shows what `before` showed keeps the value of `base`. A date is read like any
/// `history` date (FMT-07): in the table format or a form usual in its language
/// (`3 décembre 2026`). It comes back ISO when the format has a day, else as the table
/// shows it (`12/2026`), which the next conversion shows the same. Without a format (free
/// text), it comes back as written.
fn entry_from(
    record: &HistoryTable,
    cells: &[String],
    mut base: HistoryEntry,
    before: Option<&Vec<String>>,
    number: usize,
) -> Result<HistoryEntry, Text> {
    for (i, column) in record.columns.iter().enumerate() {
        let text = cells.get(i).cloned().unwrap_or_default();
        if before.is_some_and(|before| before.get(i) == Some(&text)) {
            continue;
        }
        let optional = Some(text.clone()).filter(|t| !t.is_empty());
        match column {
            HistoryColumn::Version => base.version = text,
            HistoryColumn::Author => base.author = optional,
            HistoryColumn::Changes => base.changes = optional,
            HistoryColumn::Date => {
                base.date = match record.date_format.as_deref() {
                    Some(format) if !text.is_empty() => {
                        let lang = record.date_lang.as_deref();
                        match read_date(&text, format, lang) {
                            Some(iso) if format.contains('d') => iso,
                            Some(_) => text,
                            None => {
                                return Err(message::wrd_11_history_date(
                                    number,
                                    format!("{text:?}"),
                                    format,
                                ));
                            }
                        }
                    }
                    _ => text,
                };
            }
        }
    }
    Ok(base)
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

/// The header row of `table` that `is_header` accepts, with the rows below it.
fn history_rows<'a>(
    table: &'a Element,
    xml: &str,
    is_header: impl Fn(&[String]) -> bool,
) -> Option<(&'a Element, Vec<&'a Element>)> {
    let rows: Vec<&Element> = table.children_named("w:tr").collect();
    let at = rows
        .iter()
        .position(|row| is_header(&cell_texts(row, xml)))?;
    Some((rows[at], rows[at + 1..].to_vec()))
}

/// The first of `tables` with a header row that `is_header` accepts: its index, its header
/// row and the rows below it.
fn find_table<'a>(
    tables: &[&'a Element],
    xml: &str,
    is_header: impl Fn(&[String]) -> bool,
) -> Option<(usize, &'a Element, Vec<&'a Element>)> {
    tables.iter().enumerate().find_map(|(index, table)| {
        let (header, rows) = history_rows(table, xml, &is_header)?;
        Some((index, header, rows))
    })
}

/// Whether a row has cells merged across columns or rows, which a history row cannot hold.
fn has_merged_cells(row: &Element, xml: &str) -> bool {
    row.children_named("w:tc").any(|cell| {
        cell.child("w:tcPr").is_some_and(|pr| {
            pr.child("w:vMerge").is_some()
                || pr.child("w:hMerge").is_some()
                || pr
                    .child_val(xml, "w:gridSpan")
                    .is_some_and(|span| span.trim() != "1")
        })
    })
}

/// A copy of `row` whose cells hold `values`, in order; extra cells are left empty.
/// An `exact` row height becomes `atLeast` (TPL-17).
fn row_with_values(row: &Element, xml: &str, values: &[String]) -> String {
    let loosened = loosen_row_height(row, xml);
    let properties: String = ["w:tblPrEx", "w:trPr"]
        .iter()
        .filter_map(|name| row.child(name))
        .map(|e| {
            let edits = loosened
                .iter()
                .filter(|(range, _)| e.span.contains(&range.start))
                .map(|(range, text)| {
                    let start = range.start - e.span.start;
                    (start..start + range.len(), text.clone())
                })
                .collect();
            splice(e.raw(xml), edits)
        })
        .collect();
    let cells: String = row
        .children_named("w:tc")
        .enumerate()
        .map(|(i, cell)| cell_with_text(cell, xml, values.get(i).map_or("", String::as_str)))
        .collect();
    format!("<w:tr>{properties}{cells}</w:tr>")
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
