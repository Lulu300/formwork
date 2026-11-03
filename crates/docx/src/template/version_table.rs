//! The version table: found by its header row anywhere in any table, filled from
//! the front matter `history` (TPL-07, TPL-08).

use formwork_core::front_matter::{FrontMatter, HistoryEntry, format_date};
use formwork_core::profile::{HistoryColumn, HistoryOrder, VersionTable};
use formwork_core::{Error, Profile, Warning};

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
    warnings: &mut Vec<Warning>,
) -> Result<Option<String>, Error> {
    let root = parse(xml)?;
    let wanted: Vec<String> = table
        .header
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let header_matches = |_: &Element, cells: &[String]| {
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
    // Same fallback as a `source: date` field: the table format, then the date_format option.
    let date_format = table
        .date_format
        .as_deref()
        .or(fm.formwork.date_format.as_deref())
        .or(profile.options.date_format.as_deref());
    let mut rows = String::new();
    for entry in entries {
        let mut values = Vec::new();
        for column in &table.columns {
            values.push(match column {
                HistoryColumn::Version => entry.version.clone(),
                HistoryColumn::Date => match date_format.filter(|_| !entry.date.is_empty()) {
                    Some(format) => {
                        let date = format_date(&entry.date, format, fm.lang.as_deref());
                        warnings.extend(date.warnings);
                        date.value
                    }
                    None => entry.date.clone(),
                },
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
