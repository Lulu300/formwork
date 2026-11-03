//! The version table: found by its header row anywhere in any table, filled from
//! the front matter `history` (TPL-07, TPL-08).

use formwork_core::front_matter::{self, FrontMatter, HistoryEntry};
use formwork_core::profile::{Field, HistoryColumn, HistoryOrder, Target, VersionTable};
use formwork_core::{Error, Output, Profile, Warning};

use super::xml::{Element, cell_with_text, parse, splice};

/// A header row and the rows below it, up to the end of its table.
pub(crate) struct Located<'a> {
    /// The header row.
    pub header: &'a Element,
    /// The rows below the header: sample rows in a template (TPL-08).
    pub samples: Vec<&'a Element>,
}

/// The first row, in any table, whose cell texts `is_header` accepts.
pub(crate) fn locate<'a>(
    root: &'a Element,
    xml: &str,
    is_header: impl Fn(&[String]) -> bool,
) -> Option<Located<'a>> {
    root.descendants()
        .into_iter()
        .filter(|e| e.name == "w:tbl")
        .find_map(|table| {
            let rows: Vec<&Element> = table.children_named("w:tr").collect();
            let at = rows
                .iter()
                .position(|row| is_header(&cell_texts(row, xml)))?;
            Some(Located {
                header: rows[at],
                samples: rows[at + 1..].to_vec(),
            })
        })
}

/// The text of each cell of a row, whitespace collapsed.
pub(crate) fn cell_texts(row: &Element, xml: &str) -> Vec<String> {
    row.children_named("w:tc")
        .map(|cell| {
            let text = cell.plain_text(xml);
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        })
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
    warnings: &mut Vec<Warning>,
) -> Result<Option<String>, Error> {
    let root = parse(xml)?;
    let wanted: Vec<String> = table
        .header
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let header_matches = |cells: &[String]| {
        cells.len() == wanted.len()
            && cells
                .iter()
                .zip(&wanted)
                .all(|(c, w)| c.to_lowercase() == *w)
    };
    let Some(found) = locate(&root, xml, header_matches) else {
        warnings.push(Warning::new(
            "TPL-07",
            format!(
                "version table header {:?} not found; history not written",
                table.header
            ),
        ));
        return Ok(None);
    };
    let model = match found.samples.first() {
        Some(row) => *row,
        None => {
            warnings.push(Warning::new(
                "TPL-08",
                "the version table has no sample row; history rows copy the header row",
            ));
            found.header
        }
    };

    let mut entries: Vec<&HistoryEntry> = fm.history.iter().collect();
    entries.sort_by(|a, b| a.date.cmp(&b.date));
    if table.order == HistoryOrder::NewestFirst {
        entries.reverse();
    }
    let mut rows = String::new();
    for entry in entries {
        let mut values = Vec::new();
        for column in &table.columns {
            values.push(match column {
                HistoryColumn::Version => entry.version.clone(),
                HistoryColumn::Date => {
                    let date = format_date(profile, fm, &entry.date, table.date_format.as_deref())?;
                    warnings.extend(date.warnings);
                    date.value
                }
                HistoryColumn::Author => entry.author.clone().unwrap_or_default(),
                HistoryColumn::Changes => entry.changes.clone().unwrap_or_default(),
            });
        }
        rows.push_str(&row_with_values(model, xml, &values));
    }
    let range = match (found.samples.first(), found.samples.last()) {
        (Some(first), Some(last)) => first.span.start..last.span.end,
        _ => found.header.span.end..found.header.span.end,
    };
    Ok(Some(splice(xml, vec![(range, rows)])))
}

/// A copy of `row` whose cells hold `values`, in order; extra cells are left empty.
fn row_with_values(row: &Element, xml: &str, values: &[String]) -> String {
    let properties: String = ["w:tblPrEx", "w:trPr"]
        .iter()
        .filter_map(|name| row.child(name))
        .map(|e| e.raw(xml))
        .collect();
    let cells: String = row
        .children_named("w:tc")
        .enumerate()
        .map(|(i, cell)| cell_with_text(cell, xml, values.get(i).map_or("", String::as_str)))
        .collect();
    format!("<w:tr>{properties}{cells}</w:tr>")
}

/// Formats an ISO date as a `source: date` field would, so every date follows one rule (FMT-07).
fn format_date(
    profile: &Profile,
    fm: &FrontMatter,
    iso: &str,
    format: Option<&str>,
) -> Result<Output<String>, Error> {
    let mut one = profile.clone();
    one.fields.clear();
    one.fields.insert(
        "date".into(),
        Field {
            target: Some(Target::Property("date".into())),
            format: format.map(str::to_owned),
            ..Field::default()
        },
    );
    let fm = FrontMatter {
        date: Some(iso.to_owned()),
        ..fm.clone()
    };
    let resolved = front_matter::resolve_fields(&one, &fm, &[], true)?;
    Ok(Output {
        value: resolved
            .value
            .into_iter()
            .next()
            .map(|f| f.text)
            .unwrap_or_default(),
        warnings: resolved.warnings,
    })
}
