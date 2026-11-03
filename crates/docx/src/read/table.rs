//! Word tables → GFM tables, or HTML when GFM cannot express them (TBL-01…06).

use super::xml::Node;
use super::{Reader, plain_text};
use crate::model::{Alignment, Block, Cell, Inline, Table};

impl Reader<'_> {
    /// Reads a table. `None` for a table without rows.
    pub(super) fn table(&mut self, table: &Node) -> Option<Block> {
        let rows: Vec<&Node> = table
            .elements()
            .filter(|row| row.name == "w:tr")
            .filter(|row| {
                row.child("w:trPr")
                    .is_none_or(|p| p.child("w:del").is_none())
            })
            .collect();
        let first = rows.first()?;
        let cells: Vec<Vec<&Node>> = rows
            .iter()
            .map(|row| row.elements().filter(|c| c.name == "w:tc").collect())
            .collect();
        let has_header = first
            .child("w:trPr")
            .is_some_and(|p| p.child("w:tblHeader").is_some());
        let simple = cells
            .iter()
            .all(|row| row.len() == cells[0].len() && row.iter().all(|c| !self.is_complex(c)));
        if !simple {
            self.warn(
                "TBL-01",
                "a table with merged or nested cells, or lists in cells, was kept as HTML",
            );
            return Some(Block::Html(html_table(&cells, has_header)));
        }
        if !has_header {
            self.warn(
                "TBL-04",
                "a table without a header row uses its first row as header",
            );
        }
        let mut grid: Vec<Vec<Cell>> = cells
            .iter()
            .map(|row| row.iter().map(|c| self.cell_inlines(c)).collect())
            .collect();
        let alignments = (0..cells[0].len())
            .map(|column| column_alignment(&cells, column))
            .collect();
        let header = grid.remove(0);
        Some(Block::Table(Table {
            alignments,
            header,
            rows: grid,
        }))
    }

    /// True for a cell GFM cannot hold: merged, holding a table, or holding a list.
    fn is_complex(&self, cell: &Node) -> bool {
        let merged = cell.child("w:tcPr").is_some_and(|p| {
            p.child("w:vMerge").is_some()
                || p.child_val("w:gridSpan")
                    .and_then(|v| v.parse::<u32>().ok())
                    .is_some_and(|n| n > 1)
        });
        merged
            || cell.child("w:tbl").is_some()
            || cell.elements().filter(|n| n.name == "w:p").any(|p| {
                let ppr = p.child("w:pPr");
                let role = self.styles.role(ppr.and_then(|n| n.child_val("w:pStyle")));
                self.list_of(role, ppr).is_some()
            })
    }

    /// The paragraphs of a cell joined by line breaks (TBL-02).
    fn cell_inlines(&mut self, cell: &Node) -> Cell {
        let mut content: Vec<Inline> = Vec::new();
        for paragraph in cell.elements().filter(|n| n.name == "w:p") {
            let inlines = self.paragraph_inlines(paragraph);
            if inlines.is_empty() {
                continue;
            }
            if !content.is_empty() {
                content.push(Inline::LineBreak);
            }
            content.extend(inlines);
        }
        content
    }
}

/// The alignment most body cells of a column use (TBL-05).
fn column_alignment(rows: &[Vec<&Node>], column: usize) -> Alignment {
    let body = if rows.len() > 1 { &rows[1..] } else { rows };
    let mut counts = [0; 4];
    for row in body {
        let justification = row[column]
            .child("w:p")
            .and_then(|p| p.child("w:pPr"))
            .and_then(|p| p.child_val("w:jc"));
        let slot = match justification {
            Some("left" | "start") => 1,
            Some("center") => 2,
            Some("right" | "end") => 3,
            _ => 0,
        };
        counts[slot] += 1;
    }
    let best = (0..4).fold(0, |best, slot| {
        if counts[slot] > counts[best] {
            slot
        } else {
            best
        }
    });
    [
        Alignment::None,
        Alignment::Left,
        Alignment::Center,
        Alignment::Right,
    ][best]
}

fn html_table(rows: &[Vec<&Node>], has_header: bool) -> String {
    let mut html = String::from("<table>\n");
    for (index, row) in rows.iter().enumerate() {
        html.push_str("<tr>");
        let tag = if index == 0 && has_header { "th" } else { "td" };
        for cell in row {
            let span = cell
                .child("w:tcPr")
                .and_then(|p| p.child_val("w:gridSpan"))
                .filter(|n| *n != "1")
                .map_or(String::new(), |n| format!(" colspan=\"{n}\""));
            let text = cell
                .descendants("w:p", &[])
                .into_iter()
                .map(plain_text)
                .filter(|t| !t.trim().is_empty())
                .map(|t| {
                    t.trim()
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;")
                })
                .collect::<Vec<_>>()
                .join("<br>");
            html.push_str(&format!("<{tag}{span}>{text}</{tag}>"));
        }
        html.push_str("</tr>\n");
    }
    html.push_str("</table>");
    html
}
