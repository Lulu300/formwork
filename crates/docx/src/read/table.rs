//! Word tables → GFM tables, or HTML tables when GFM cannot express them (TBL-01…06, TBL-09).

use std::collections::HashMap;

use formwork_core::message;

use super::Reader;
use super::xml::Node;
use crate::html_table::{HtmlCell, HtmlTable, MAX_COLSPAN, Room, count};
use crate::model::{Alignment, Block, Cell, Inline, Table};

/// Alignments in the order `column_alignment` counts them.
const ALIGNMENTS: [Alignment; 4] = [
    Alignment::None,
    Alignment::Left,
    Alignment::Center,
    Alignment::Right,
];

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
        self.table_widths(table, &rows);
        if rows.iter().any(|row| grid_before(row) > MAX_COLSPAN) {
            self.warn(message::tbl_09_skipped());
        }
        let cells: Vec<Vec<&Node>> = rows
            .iter()
            .map(|row| row.elements().filter(|c| c.name == "w:tc").collect())
            .collect();
        let holds_blocks = cells.iter().flatten().any(|c| self.holds_blocks(c));
        let merged = cells.iter().flatten().any(|c| is_merged(c));
        let even = cells.iter().all(|row| row.len() == cells[0].len());
        if holds_blocks || merged || !even {
            if holds_blocks {
                self.warn(message::tbl_01_html());
            }
            let html = self.html_table(&rows);
            return Some(Block::Html(self.defer_table(html)));
        }
        if !is_header(first) {
            self.warn(message::tbl_04_no_header());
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

    /// True for a cell holding a table or a list, which a cell of the model cannot (TBL-01).
    fn holds_blocks(&self, cell: &Node) -> bool {
        cell.child("w:tbl").is_some()
            || cell.elements().filter(|n| n.name == "w:p").any(|p| {
                let ppr = p.child("w:pPr");
                let role = self.styles.role(ppr.and_then(|n| n.child_val("w:pStyle")));
                self.list_of(role, ppr).is_some()
            })
    }

    /// A table as an HTML table (TBL-09): `w:gridSpan` gives `colspan`, the cells a
    /// `w:vMerge` joins give `rowspan`, and the leading `w:tblHeader` rows are `<th>` rows.
    /// Nested tables and lists keep their text, a line per paragraph (TBL-01). It is
    /// written as HTML once its equations are settled (MTH-02).
    fn html_table(&mut self, rows: &[&Node]) -> HtmlTable {
        let header_rows = rows.iter().take_while(|row| is_header(row)).count();
        let mut table = HtmlTable {
            rows: Vec::new(),
            header_rows,
        };
        // Grid column → the cell whose vertical merge reaches the row being read.
        let mut merges: HashMap<usize, (usize, usize)> = HashMap::new();
        let cells = rows.iter().flat_map(|row| row.elements());
        let cells = cells.filter(|cell| cell.name == "w:tc").count();
        let mut room = self.table_room.of_table(rows.len(), cells);
        for row in rows {
            // Grid columns skipped before the first cell become empty cells. More than any
            // table has is no count.
            let skipped = Some(grid_before(row)).filter(|n| *n <= MAX_COLSPAN);
            let skipped = skipped.unwrap_or(0);
            let mut cells = skipped_cells(skipped, &mut room);
            let mut column = skipped;
            let mut continued = HashMap::new();
            for tc in row.elements().filter(|c| c.name == "w:tc") {
                let span = grid_span(tc);
                let merge = tc
                    .child("w:tcPr")
                    .and_then(|p| p.child("w:vMerge"))
                    .map(|m| m.attr("w:val").unwrap_or("continue"));
                let content = self.cell_inlines(tc);
                match (merge, merges.get(&column)) {
                    (Some("continue"), Some(&(start_row, index))) => {
                        let cell = &mut table.rows[start_row][index];
                        cell.rows += 1;
                        // Text left in a continued cell joins the merged cell.
                        if !content.is_empty() {
                            if !cell.content.is_empty() {
                                cell.content.push(Inline::LineBreak);
                            }
                            cell.content.extend(content);
                        }
                        continued.insert(column, (start_row, index));
                    }
                    _ => {
                        if merge == Some("restart") {
                            continued.insert(column, (table.rows.len(), cells.len()));
                        }
                        cells.push(HtmlCell {
                            align: cell_alignment(tc),
                            columns: span,
                            ..HtmlCell::new(content)
                        });
                    }
                }
                column += span;
            }
            merges = continued;
            table.rows.push(cells);
        }
        if table.has_footnote() {
            self.warn(message::tbl_01_footnote());
        }
        for text in table.fit(&mut room) {
            self.warn(text);
        }
        self.table_room.keep(room);
        table
    }

    /// The paragraphs of a cell joined by line breaks (TBL-02), those of nested tables
    /// and content controls included.
    fn cell_inlines(&mut self, cell: &Node) -> Cell {
        let mut content: Vec<Inline> = Vec::new();
        for paragraph in cell.descendants("w:p", &["w:p"]) {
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

/// Whether a row repeats as a header row (TBL-07).
fn is_header(row: &Node) -> bool {
    row.child("w:trPr")
        .is_some_and(|p| p.child("w:tblHeader").is_some())
}

/// Whether a cell spans several grid columns or takes part in a vertical merge.
fn is_merged(cell: &Node) -> bool {
    grid_span(cell) > 1
        || cell
            .child("w:tcPr")
            .is_some_and(|p| p.child("w:vMerge").is_some())
}

/// The grid columns a row skips before its first cell.
fn grid_before(row: &Node) -> usize {
    row.child("w:trPr")
        .and_then(|p| p.child_val("w:gridBefore"))
        .and_then(count)
        .unwrap_or(0)
}

/// The empty cells of a row that skips `columns` columns: one for each, or a single one as
/// wide when they are more than the `room` of the table, which they take from.
fn skipped_cells(columns: usize, room: &mut Room) -> Vec<HtmlCell> {
    let empty = |columns| HtmlCell {
        columns,
        ..HtmlCell::new(Vec::new())
    };
    let Some(left) = room.cells.checked_sub(columns) else {
        return vec![empty(columns)];
    };
    room.cells = left;
    vec![empty(1); columns]
}

/// The grid columns a cell spans, at least 1. All those over [`MAX_COLSPAN`], which no
/// table has, give the same number, so that sums of them do not overflow.
pub(super) fn grid_span(cell: &Node) -> usize {
    cell.child("w:tcPr")
        .and_then(|p| p.child_val("w:gridSpan"))
        .and_then(count)
        .unwrap_or(1)
        .clamp(1, MAX_COLSPAN + 1)
}

/// The alignment of the first paragraph of a cell (TBL-05).
fn cell_alignment(cell: &Node) -> Alignment {
    let justification = cell
        .child("w:p")
        .and_then(|p| p.child("w:pPr"))
        .and_then(|p| p.child_val("w:jc"));
    match justification {
        Some("left" | "start") => Alignment::Left,
        Some("center") => Alignment::Center,
        Some("right" | "end") => Alignment::Right,
        _ => Alignment::None,
    }
}

/// The alignment most body cells of a column use (TBL-05).
fn column_alignment(rows: &[Vec<&Node>], column: usize) -> Alignment {
    let body = if rows.len() > 1 { &rows[1..] } else { rows };
    let mut counts = [0; 4];
    for row in body {
        let alignment = cell_alignment(row[column]);
        if let Some(slot) = ALIGNMENTS.iter().position(|a| *a == alignment) {
            counts[slot] += 1;
        }
    }
    let best = (0..4).fold(0, |best, slot| {
        if counts[slot] > counts[best] {
            slot
        } else {
            best
        }
    });
    ALIGNMENTS[best]
}
