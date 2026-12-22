//! HTML tables in Markdown ⇄ Word tables with merged cells (TBL-09).
//!
//! An HTML `<table>` read from Markdown, or a Word table with merged cells, becomes an
//! [`HtmlTable`]. The model keeps it as a `Block::Html` holding its canonical HTML, so that
//! equal tables give equal models: one `<tr>` per line, `<th>` cells for the header rows,
//! `rowspan`, `colspan` and `align` as the only attributes, every row filled to the table
//! width, and cell content in the form the DOCX reader gives back.

mod parse;
#[cfg(test)]
mod tests;

pub(crate) use self::parse::{Parsed, parse};

use std::num::IntErrorKind;

use formwork_core::message;
use formwork_core::message::Text;

use crate::emit::comment;
use crate::model::{Alignment, Inline, Table};
use crate::read::canonical_inlines;

/// Largest `colspan` HTML allows. A larger one is no count: see [`HtmlTable::fit`].
pub(crate) const MAX_COLSPAN: usize = 1000;

/// The most columns Word gives a table.
pub(crate) const MAX_COLUMNS: u8 = 63;

/// What the tables read from a file may still add to what it holds: see
/// [`HtmlTable::fit`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct Room {
    /// Cells a Word table needs besides those of the file: empty, or below a merged one.
    pub cells: usize,
    /// Slots of the grids.
    pub slots: usize,
}

impl Room {
    /// What the tables of one document share.
    pub(crate) const DOCUMENT: Self = Self {
        cells: 100_000,
        slots: 1_000_000,
    };
    /// For tables bounded before.
    pub(crate) const UNBOUNDED: Self = Self {
        cells: usize::MAX,
        slots: usize::MAX,
    };

    /// The room of a table for which the file holds `rows` rows and `cells` cells: that of
    /// the document, and more for this content.
    pub(crate) fn of_table(self, rows: usize, cells: usize) -> Self {
        let slots = usize::from(MAX_COLUMNS) * (rows + cells);
        Self {
            cells: self.cells.saturating_add(8 * cells),
            slots: self.slots.saturating_add(slots),
        }
    }

    /// Takes what a table used of the room of the document: all but the `left` part.
    pub(crate) fn keep(&mut self, left: Self) {
        self.cells = self.cells.min(left.cells);
        self.slots = self.slots.min(left.slots);
    }
}

/// `rowspan="0"`: the cell spans the rows to the end of the table.
const TO_LAST_ROW: usize = usize::MAX;

/// A table whose cells may span rows and columns.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HtmlTable {
    /// Rows, top to bottom; each holds the cells that start in it, left to right.
    pub rows: Vec<Vec<HtmlCell>>,
    /// Number of leading header rows, repeated on each page in Word (TBL-07).
    pub header_rows: usize,
}

/// One cell of an [`HtmlTable`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HtmlCell {
    /// Cell content; line breaks separate its paragraphs (TBL-02).
    pub content: Vec<Inline>,
    /// Paragraph alignment (`align`, TBL-05).
    pub align: Alignment,
    /// Rows the cell spans, at least 1 (`rowspan` ↔ `w:vMerge`).
    pub rows: usize,
    /// Columns the cell spans, at least 1 (`colspan` ↔ `w:gridSpan`).
    pub columns: usize,
}

impl HtmlCell {
    /// A cell holding `content`, without alignment or span.
    pub(crate) fn new(content: Vec<Inline>) -> Self {
        Self {
            content,
            align: Alignment::None,
            rows: 1,
            columns: 1,
        }
    }
}

/// For each row and column of a laid-out table, the row and index of the cell covering it.
pub(crate) type Grid = Vec<Vec<(usize, usize)>>;

/// A slot no cell covers yet.
const FREE: (usize, usize) = (usize::MAX, usize::MAX);

/// The cells of a table placed on its grid.
struct Placed {
    grid: Grid,
    /// The cells below those that span rows, which a Word table holds too.
    below: usize,
    /// Whether a span was shortened to its room.
    shortened: bool,
}

impl From<&Table> for HtmlTable {
    /// A pipe table: its header row, then its body rows, each cell aligned as its column.
    /// Every row gets as many cells as the widest row or the alignments (TBL-08).
    fn from(table: &Table) -> Self {
        let columns = table
            .rows
            .iter()
            .map(Vec::len)
            .chain([table.header.len(), table.alignments.len(), 1])
            .max()
            .unwrap_or(1);
        let rows = std::iter::once(&table.header)
            .chain(&table.rows)
            .map(|row| {
                (0..columns)
                    .map(|column| HtmlCell {
                        align: table
                            .alignments
                            .get(column)
                            .copied()
                            .unwrap_or(Alignment::None),
                        ..HtmlCell::new(row.get(column).cloned().unwrap_or_default())
                    })
                    .collect()
            })
            .collect();
        Self {
            rows,
            header_rows: 1,
        }
    }
}

impl HtmlTable {
    /// Places the cells on a grid as HTML does: each cell takes the first free slot of its
    /// row. A span that would cover another cell or pass the last row is shortened, and
    /// each row is filled to the table width with empty cells. Returns the cell covering
    /// each slot.
    ///
    /// The spans of a table read from a file go through [`HtmlTable::fit`] first.
    pub(crate) fn layout(&mut self) -> Grid {
        let mut placed = self
            .place(usize::MAX, usize::MAX)
            .expect("no bound to pass");
        self.fill(&mut placed.grid, usize::MAX);
        placed.grid
    }

    /// Lays out a table read from a file, whose spans may ask for far more than it holds:
    /// what they add is bounded by `room`, which it takes from ([`Room::of_table`]). Gives
    /// the warnings about what is lost (TBL-09).
    ///
    /// A span over [`MAX_COLSPAN`] columns ends at the last column of the other rows. A
    /// table still far larger than its content loses its spans, then its cells past column
    /// [`MAX_COLUMNS`].
    pub(crate) fn fit(&mut self, room: &mut Room) -> Vec<Text> {
        let mut shortened = self.shorten_spans();
        let mut warnings = Vec::new();
        let mut placed = self
            .place(room.slots, room.cells)
            .or_else(|| {
                if self.unmerge() {
                    warnings.push(message::tbl_09_unmerged());
                }
                self.place(room.slots, room.cells)
            })
            .or_else(|| {
                if self.cut_columns() {
                    warnings.push(message::tbl_09_columns(MAX_COLUMNS));
                }
                self.place(usize::MAX, usize::MAX)
            })
            .expect("no bound to pass");
        shortened |= placed.shortened;
        if shortened {
            warnings.insert(0, message::tbl_09_span());
        }
        room.cells -= placed.below;
        room.cells -= self.fill(&mut placed.grid, room.cells);
        let slots = placed.grid.iter().map(Vec::len).sum();
        room.slots = room.slots.saturating_sub(slots);
        warnings
    }

    /// Shortens each span over [`MAX_COLSPAN`] columns to the width of the other cells.
    /// Whether there was one.
    fn shorten_spans(&mut self) -> bool {
        let too_wide = |cell: &HtmlCell| cell.columns > MAX_COLSPAN;
        let width = |row: &Vec<HtmlCell>| {
            let columns = row
                .iter()
                .map(|cell| if too_wide(cell) { 1 } else { cell.columns });
            columns.sum::<usize>()
        };
        let widest = self.rows.iter().map(width).max().unwrap_or(0);
        let mut shortened = false;
        for row in &mut self.rows {
            let mut room = widest.min(MAX_COLSPAN).saturating_sub(width(row));
            for cell in row.iter_mut().filter(|cell| too_wide(cell)) {
                cell.columns = 1 + std::mem::take(&mut room);
                shortened = true;
            }
        }
        shortened
    }

    /// The slots the cells cover, [`FREE`] where a row ends early, each span shortened to
    /// its room. `None` when the table would take more than `slots` slots, or its row spans
    /// more than `continued` cells of a Word table.
    fn place(&mut self, slots: usize, continued: usize) -> Option<Placed> {
        let height = self.rows.len();
        let mut grid: Grid = vec![Vec::new(); height];
        let (mut taken, mut below, mut shortened) = (0, 0, false);
        for row in 0..height {
            let mut column = 0;
            for (index, cell) in self.rows[row].iter_mut().enumerate() {
                let free = |grid: &Grid, column: usize| {
                    grid[row].get(column).is_none_or(|slot| *slot == FREE)
                };
                while !free(&grid, column) {
                    column += 1;
                }
                let columns = (column..column + cell.columns.max(1))
                    .take_while(|&c| free(&grid, c))
                    .count();
                let rows = cell.rows.clamp(1, height - row);
                // A row span to the last row is no shortening.
                shortened |=
                    columns < cell.columns || (rows < cell.rows && cell.rows != TO_LAST_ROW);
                (cell.columns, cell.rows) = (columns, rows);
                below += rows - 1;
                if below > continued {
                    return None;
                }
                let end = column + columns;
                for covered in &mut grid[row..row + rows] {
                    if covered.len() < end {
                        taken += end - covered.len();
                        if taken > slots {
                            return None;
                        }
                        covered.resize(end, FREE);
                    }
                    covered[column..end].fill((row, index));
                }
                column = end;
            }
        }
        let width = grid.iter().map(Vec::len).max().unwrap_or(0);
        (width.saturating_mul(height) <= slots).then_some(Placed {
            grid,
            below,
            shortened,
        })
    }

    /// Takes the spans off. Whether there was one.
    fn unmerge(&mut self) -> bool {
        let mut merged = false;
        for cell in self.rows.iter_mut().flatten() {
            merged |= cell.rows > 1 || cell.columns > 1;
            (cell.rows, cell.columns) = (1, 1);
        }
        merged
    }

    /// Drops the cells past column [`MAX_COLUMNS`] of a table without spans. Whether one of
    /// them held something.
    fn cut_columns(&mut self) -> bool {
        let mut cut = false;
        for row in &mut self.rows {
            let kept = row.len().min(MAX_COLUMNS.into());
            cut |= row.drain(kept..).any(|cell| !cell.content.is_empty());
        }
        cut
    }

    /// Fills the free slots of each row, up to the table width, with an empty cell each, or
    /// with one for all those side by side when that takes more than `added` cells. Gives
    /// how many of the `added` cells it took.
    fn fill(&mut self, grid: &mut Grid, added: usize) -> usize {
        let width = grid.iter().map(Vec::len).max().unwrap_or(0);
        let free = |slots: &Vec<_>| slots.iter().filter(|slot| **slot == FREE).count();
        let missing: usize = (grid.iter())
            .map(|slots| width - slots.len() + free(slots))
            .sum();
        let widest = if missing > added { MAX_COLSPAN } else { 1 };
        for (row, slots) in grid.iter_mut().enumerate() {
            slots.resize(width, FREE);
            let mut column = 0;
            while column < width {
                let columns = (slots[column..].iter())
                    .take(widest)
                    .take_while(|slot| **slot == FREE)
                    .count();
                if columns > 0 {
                    slots[column..column + columns].fill((row, self.rows[row].len()));
                    self.rows[row].push(HtmlCell {
                        columns,
                        ..HtmlCell::new(Vec::new())
                    });
                }
                column += columns.max(1);
            }
        }
        if widest == 1 { missing } else { 0 }
    }

    /// Whether a cell holds a footnote, which HTML cannot (TBL-01).
    pub(crate) fn has_footnote(&self) -> bool {
        self.rows
            .iter()
            .flatten()
            .any(|cell| has_footnote(&cell.content))
    }

    /// The canonical HTML of the table, laid out, with canonical cell content.
    /// Footnotes are left out (see [`HtmlTable::has_footnote`]).
    pub(crate) fn into_html(mut self) -> String {
        self.layout();
        let mut html = String::from("<table>\n");
        for (index, row) in self.rows.iter().enumerate() {
            let tag = if index < self.header_rows { "th" } else { "td" };
            html.push_str("<tr>");
            for cell in row {
                html.push('<');
                html.push_str(tag);
                if cell.rows > 1 {
                    html.push_str(&format!(r#" rowspan="{}""#, cell.rows));
                }
                if cell.columns > 1 {
                    html.push_str(&format!(r#" colspan="{}""#, cell.columns));
                }
                if let Some(align) = alignment_name(cell.align) {
                    html.push_str(&format!(r#" align="{align}""#));
                }
                html.push('>');
                push_html(&mut html, &canonical_content(&cell.content));
                html.push_str(&format!("</{tag}>"));
            }
            html.push_str("</tr>\n");
        }
        html.push_str("</table>");
        html
    }
}

/// The count a file gives, `None` when `text` is none. One too large for a `usize` is the
/// largest one, so that it is seen as too large.
pub(crate) fn count(text: &str) -> Option<usize> {
    match text.trim().parse::<usize>() {
        Err(error) if *error.kind() == IntErrorKind::PosOverflow => Some(usize::MAX),
        count => count.ok(),
    }
}

/// The HTML `align` value of an alignment.
pub(crate) fn alignment_name(align: Alignment) -> Option<&'static str> {
    match align {
        Alignment::None => None,
        Alignment::Left => Some("left"),
        Alignment::Center => Some("center"),
        Alignment::Right => Some("right"),
    }
}

/// Whether inlines hold a footnote, at any depth.
fn has_footnote(inlines: &[Inline]) -> bool {
    inlines
        .iter()
        .any(|inline| matches!(inline, Inline::Footnote(_)) || has_footnote(inline.children()))
}

/// Cell content as HTML shows it, in the reader's form: whitespace collapsed, then
/// [`canonical_inlines`].
fn canonical_content(content: &[Inline]) -> Vec<Inline> {
    let mut content = content.to_vec();
    collapse_spaces(&mut content, &mut false);
    canonical_inlines(&content)
}

/// Turns each run of HTML whitespace into one space, across tags, as HTML displays text.
/// `after_space` tells whether the text before ends with a space.
fn collapse_spaces(inlines: &mut [Inline], after_space: &mut bool) {
    for inline in inlines {
        match inline {
            Inline::Text(text) | Inline::Code(text) => {
                let mut collapsed = String::new();
                for c in text.chars() {
                    let space = matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0C');
                    if !space {
                        collapsed.push(c);
                    } else if !*after_space {
                        collapsed.push(' ');
                    }
                    *after_space = space;
                }
                *text = collapsed;
            }
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => collapse_spaces(content, after_space),
            // A blank line in a comment would end the HTML block.
            Inline::Comment(text) => {
                *text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                *after_space = false;
            }
            _ => *after_space = false,
        }
    }
}

/// Writes inlines as HTML. Footnotes are left out.
fn push_html(html: &mut String, inlines: &[Inline]) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => html.push_str(&escape(text, false)),
            Inline::Emphasis(content) => push_tag(html, "em", content),
            Inline::Strong(content) => push_tag(html, "strong", content),
            Inline::Strikethrough(content) => push_tag(html, "del", content),
            Inline::Underline(content) => push_tag(html, "u", content),
            Inline::Subscript(content) => push_tag(html, "sub", content),
            Inline::Superscript(content) => push_tag(html, "sup", content),
            Inline::Code(code) => html.push_str(&format!("<code>{}</code>", escape(code, false))),
            Inline::Link {
                url,
                title,
                content,
            } => {
                html.push_str(&format!(
                    r#"<a href="{}"{}>"#,
                    escape(url, true),
                    title_attribute(title.as_deref())
                ));
                push_html(html, content);
                html.push_str("</a>");
            }
            Inline::Image { src, alt, title } => html.push_str(&format!(
                r#"<img src="{}" alt="{}"{}>"#,
                escape(src, true),
                escape(alt, true),
                title_attribute(title.as_deref())
            )),
            Inline::LineBreak => html.push_str("<br>"),
            Inline::Comment(text) => html.push_str(&comment(text)),
            Inline::Math(latex) => html.push_str(&escape(&format!("${latex}$"), false)),
            Inline::Footnote(_) => {}
        }
    }
}

fn push_tag(html: &mut String, tag: &str, content: &[Inline]) {
    html.push_str(&format!("<{tag}>"));
    push_html(html, content);
    html.push_str(&format!("</{tag}>"));
}

/// ` title="…"`, or nothing.
fn title_attribute(title: Option<&str>) -> String {
    title.map_or(String::new(), |title| {
        format!(r#" title="{}""#, escape(title, true))
    })
}

/// Escapes `&`, `<` and `>`, and `"` in an attribute value.
fn escape(text: &str, attribute: bool) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}
