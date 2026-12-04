//! The version table: found by its header row anywhere in any table, filled from
//! the front matter `history` (TPL-07, TPL-08).

use formwork_core::front_matter::{FrontMatter, HistoryEntry, format_date, read_date};
use formwork_core::profile::{HistoryColumn, HistoryOrder, VersionTable};
use formwork_core::{Error, Profile, Warning, message};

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

    // Same fallback as a `source: date` field: the table format, then the date_format option.
    let date_format = table
        .date_format
        .as_deref()
        .or(fm.formwork.date_format.as_deref())
        .or(profile.options.date_format.as_deref());
    let entries = ordered(&fm.history, table.order, date_format, date_lang);
    let mut rows = String::new();
    for entry in entries {
        let mut values = Vec::new();
        for column in &table.columns {
            values.push(match column {
                HistoryColumn::Version => entry.version.clone(),
                HistoryColumn::Date => match date_format.filter(|_| !entry.date.is_empty()) {
                    Some(format) => {
                        let date = format_date(&entry.date, format, date_lang);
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

/// The history entries in the order of the table: by the day each date means, read like
/// any `history` date (FMT-07), so `15/01/2026` comes before `03/12/2026`. A date that
/// cannot be read sorts as written.
fn ordered<'a>(
    history: &'a [HistoryEntry],
    order: HistoryOrder,
    format: Option<&str>,
    lang: Option<&str>,
) -> Vec<&'a HistoryEntry> {
    let mut entries: Vec<&HistoryEntry> = history.iter().collect();
    entries.sort_by_cached_key(|entry| {
        read_date(&entry.date, format.unwrap_or("yyyy-MM-dd"), lang)
            .unwrap_or_else(|| entry.date.clone())
    });
    if order == HistoryOrder::NewestFirst {
        entries.reverse();
    }
    entries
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

    fn entry(version: &str, date: &str) -> HistoryEntry {
        HistoryEntry {
            version: version.into(),
            date: date.into(),
            ..HistoryEntry::default()
        }
    }

    fn versions(entries: Vec<&HistoryEntry>) -> Vec<&str> {
        entries.iter().map(|e| e.version.as_str()).collect()
    }

    #[test]
    fn fmt_07_history_is_ordered_by_the_day_its_dates_mean() {
        let history = [entry("1.01", "03/12/2026"), entry("1.00", "15/01/2026")];
        let oldest = ordered(&history, HistoryOrder::OldestFirst, None, Some("fr"));
        assert_eq!(versions(oldest), ["1.00", "1.01"]);
        let newest = ordered(
            &history,
            HistoryOrder::NewestFirst,
            Some("MM/yyyy"),
            Some("fr"),
        );
        assert_eq!(versions(newest), ["1.01", "1.00"]);
        let mixed = [
            entry("1.01", "3 décembre 2026"),
            entry("1.00", "2026-01-15"),
        ];
        let mixed = ordered(&mixed, HistoryOrder::OldestFirst, None, Some("fr"));
        assert_eq!(versions(mixed), ["1.00", "1.01"]);
    }
}
