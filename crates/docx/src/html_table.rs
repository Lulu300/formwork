//! HTML tables in Markdown ⇄ Word tables with merged cells (TBL-09).
//!
//! An HTML `<table>` read from Markdown, or a Word table with merged cells, becomes an
//! [`HtmlTable`]. The model keeps it as a `Block::Html` holding its canonical HTML, so that
//! equal tables give equal models: one `<tr>` per line, `<th>` cells for the header rows,
//! `rowspan`, `colspan` and `align` as the only attributes, every row filled to the table
//! width, and cell content in the form the DOCX reader gives back.

use std::collections::HashMap;
use std::num::IntErrorKind;
use std::sync::LazyLock;

use formwork_core::message::{self, Text};
use regex::{Captures, Regex};

use crate::emit::comment;
use crate::markdown::{TagStack, attribute};
use crate::model::{Alignment, Inline, Table, push_inline};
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

/// Inline tags read as formatting, code or links inside a cell.
const CELL_TAGS: [&str; 13] = [
    "strong", "b", "em", "i", "del", "s", "strike", "u", "sub", "sup", "code", "kbd", "a",
];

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

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

/// An HTML table read from the start of an HTML fragment, by [`parse`].
pub(crate) struct Parsed<'h> {
    /// The table.
    pub table: HtmlTable,
    /// Text and comments found outside the cells, such as a caption (HTM-01).
    pub stray: Vec<Inline>,
    /// The HTML after `</table>`.
    pub rest: &'h str,
    /// What was dropped on the way: unsupported tags and attributes (HTM-01).
    pub warnings: Vec<Text>,
}

/// Parses the HTML table `html` starts with. `None` when `html` does not start with
/// `<table>`, or when the table has no cell, as `<table/>`.
///
/// Header rows are the leading rows in `<thead>` or made of `<th>` cells. A nested table
/// keeps its text in its cell; other tags and attributes a Word table cannot hold are
/// dropped, their text kept. Each drop gives a warning (HTM-01). The table
/// takes from the `room` of the document.
pub(crate) fn parse<'h>(html: &'h str, room: &mut Room) -> Option<Parsed<'h>> {
    let (
        Token::Start {
            name,
            attributes,
            empty: false,
            ..
        },
        mut at,
    ) = token(html)
    else {
        return None;
    };
    if name != "table" {
        return None;
    }
    let mut parser = Parser::default();
    parser.unsupported(&name, &attributes);
    while at < html.len() {
        let (token, length) = token(&html[at..]);
        at += length;
        if parser.token(token) {
            break;
        }
    }
    let (table, stray, warnings) = parser.finish(room)?;
    Some(Parsed {
        table,
        stray,
        rest: &html[at..],
        warnings,
    })
}

/// A piece of HTML.
enum Token<'h> {
    /// A start tag, with its lowercase name, its attributes and its source text. An
    /// `empty` one ends in `/>`, as `<td/>`: it holds nothing.
    Start {
        name: String,
        attributes: Vec<(String, String)>,
        source: &'h str,
        empty: bool,
    },
    /// An end tag, with its lowercase name and its source text.
    End { name: String, source: &'h str },
    /// A comment, without `<!--` and `-->`.
    Comment(&'h str),
    /// Text, entities not decoded.
    Text(&'h str),
}

/// The first token of `html`, which is not empty, and its length.
fn token(html: &str) -> (Token<'_>, usize) {
    if let Some(inner) = html.strip_prefix("<!--") {
        return match inner.find("-->") {
            Some(end) => (Token::Comment(&inner[..end]), end + 7),
            None => (Token::Comment(inner), html.len()),
        };
    }
    if let Some(tag) = tag(html) {
        return tag;
    }
    // A `<` that starts no tag is text.
    let skip = usize::from(html.starts_with('<'));
    let end = html[skip..].find('<').map_or(html.len(), |at| at + skip);
    (Token::Text(&html[..end]), end)
}

/// The start or end tag `html` starts with, and its length.
fn tag(html: &str) -> Option<(Token<'_>, usize)> {
    let bytes = html.as_bytes();
    let closing = bytes.get(1) == Some(&b'/');
    let start = if closing { 2 } else { 1 };
    if bytes.first() != Some(&b'<') || !bytes.get(start).is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    // The number of bytes from `from` before the first one `stop` accepts.
    let until = |from: usize, stop: &dyn Fn(u8) -> bool| {
        bytes[from..].iter().take_while(|&&b| !stop(b)).count()
    };
    let name_end = start + until(start, &|b| !b.is_ascii_alphanumeric());
    let name = html[start..name_end].to_ascii_lowercase();
    let mut at = name_end;
    let mut attributes = Vec::new();
    // The last thing before `>` is a `/`.
    let mut empty = false;
    loop {
        at += until(at, &|b| !b.is_ascii_whitespace());
        match bytes.get(at)? {
            b'>' => break,
            slash_or_equals @ (b'/' | b'=') => {
                empty = *slash_or_equals == b'/';
                at += 1;
                continue;
            }
            _ => empty = false,
        }
        let attribute_end = at
            + until(at, &|b| {
                b.is_ascii_whitespace() || matches!(b, b'=' | b'>' | b'/')
            });
        let attribute = html[at..attribute_end].to_ascii_lowercase();
        at = attribute_end + until(attribute_end, &|b| !b.is_ascii_whitespace());
        let mut value = "";
        if bytes.get(at) == Some(&b'=') {
            at += 1;
            at += until(at, &|b| !b.is_ascii_whitespace());
            match bytes.get(at)? {
                quote @ (b'"' | b'\'') => {
                    let quote = *quote;
                    let end = at + 1 + until(at + 1, &|b| b == quote);
                    bytes.get(end)?;
                    value = &html[at + 1..end];
                    at = end + 1;
                }
                _ => {
                    let end = at + until(at, &|b| b.is_ascii_whitespace() || b == b'>');
                    value = &html[at..end];
                    at = end;
                }
            }
        } else {
            // A name without a value.
            at = attribute_end;
        }
        attributes.push((attribute, decode_entities(value)));
    }
    let source = &html[..=at];
    let token = if closing {
        Token::End { name, source }
    } else {
        Token::Start {
            name,
            attributes,
            source,
            empty,
        }
    };
    Some((token, at + 1))
}

/// Text with its character references decoded, as HTML reads them.
fn decode_entities(text: &str) -> String {
    static ENTITY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"&(?:#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z][A-Za-z0-9]{1,31});")
            .expect("valid regex")
    });
    ENTITY
        .replace_all(text, |entity: &Captures| decode_entity(&entity[0]))
        .into_owned()
}

/// One character reference, `&…;`, decoded as comrak decodes it: a numeric one that names
/// no character (zero, a surrogate, past U+10FFFF) gives U+FFFD, and an unknown name stays
/// as written.
fn decode_entity(entity: &str) -> String {
    static NAMED: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
        entities::ENTITIES
            .iter()
            .filter(|e| e.entity.ends_with(';'))
            .map(|e| (e.entity, e.characters))
            .collect()
    });
    let Some(number) = entity.strip_prefix("&#") else {
        return NAMED.get(entity).map_or(entity, |text| text).to_owned();
    };
    let number = number.trim_end_matches(';');
    let code = match number.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => number.parse(),
    }
    .unwrap_or(0);
    // comrak's range, which counts U+E000 in.
    let invalid = code == 0 || (0xD800..=0xE000).contains(&code);
    char::from_u32(code)
        .filter(|_| !invalid)
        .unwrap_or('\u{FFFD}')
        .to_string()
}

/// The alignment an `align` value or a `text-align` property names.
fn parse_alignment(value: &str) -> Option<Alignment> {
    match value.trim().to_ascii_lowercase().as_str() {
        "left" => Some(Alignment::Left),
        "center" => Some(Alignment::Center),
        "right" => Some(Alignment::Right),
        _ => None,
    }
}

/// The alignment of a `style` that only sets `text-align`.
fn style_alignment(style: &str) -> Option<Alignment> {
    let mut declarations = style.split(';').map(str::trim).filter(|d| !d.is_empty());
    let (property, value) = declarations.next()?.split_once(':')?;
    let only = declarations.next().is_none();
    (only && property.trim().eq_ignore_ascii_case("text-align"))
        .then(|| parse_alignment(value))
        .flatten()
}

/// A row being read.
struct Row {
    cells: Vec<HtmlCell>,
    /// Inside `<thead>`.
    in_head: bool,
    /// All its cells are `<th>`.
    th_only: bool,
}

/// Reads the tokens of a table.
#[derive(Default)]
struct Parser {
    rows: Vec<Row>,
    /// The current row is open: a cell goes into it.
    row_open: bool,
    in_head: bool,
    cell: Option<CellParser>,
    /// Depth of the tables nested in the current cell.
    nested: usize,
    stray: Vec<Inline>,
    warnings: Vec<Text>,
}

impl Parser {
    /// Handles one token. True at the end of the table.
    fn token(&mut self, token: Token) -> bool {
        if self.nested > 0 {
            self.nested_token(token);
            return false;
        }
        match token {
            // An empty element ends where it starts: `<table/>` nests no table.
            Token::Start {
                name,
                attributes,
                source,
                empty,
            } => match name.as_str() {
                "table" => {
                    self.warnings.push(message::htm_01_tag(source));
                    if !empty {
                        self.nested = 1;
                    }
                }
                "thead" | "tbody" | "tfoot" => {
                    self.close_row();
                    self.in_head = name == "thead" && !empty;
                    self.unsupported(&name, &attributes);
                }
                "tr" => {
                    self.close_row();
                    self.open_row();
                    self.unsupported(&name, &attributes);
                    if empty {
                        self.close_row();
                    }
                }
                "td" | "th" => {
                    self.close_cell();
                    if !self.row_open {
                        self.open_row();
                    }
                    self.cell = Some(CellParser::new(&name, &attributes, &mut self.warnings));
                    if empty {
                        self.close_cell();
                    }
                }
                _ => match &mut self.cell {
                    Some(cell) => {
                        cell.start(&name, &attributes, source, empty, &mut self.warnings);
                    }
                    None => self.warnings.push(message::htm_01_tag(source)),
                },
            },
            Token::End { name, source } => match name.as_str() {
                "table" => {
                    self.close_row();
                    return true;
                }
                "thead" | "tbody" | "tfoot" => {
                    self.close_row();
                    self.in_head = false;
                }
                "tr" => self.close_row(),
                "td" | "th" => self.close_cell(),
                _ => match &mut self.cell {
                    Some(cell) => cell.end(&name, source, &mut self.warnings),
                    None => self.warnings.push(message::htm_01_tag(source)),
                },
            },
            Token::Text(text) => self.text(&decode_entities(text)),
            Token::Comment(text) => {
                push_inline(self.sink(), Inline::Comment(text.trim().to_owned()));
            }
        }
        false
    }

    /// A token inside a nested table: its text goes into the cell (HTM-01).
    fn nested_token(&mut self, token: Token) {
        match token {
            Token::Start {
                name, empty: false, ..
            } if name == "table" => self.nested += 1,
            Token::End { name, .. } if name == "table" => self.nested -= 1,
            // Cells and rows keep their texts apart.
            Token::Start { name, .. }
                if matches!(name.as_str(), "tr" | "td" | "th" | "br" | "p" | "li") =>
            {
                self.text(" ");
            }
            Token::Text(text) => self.text(&decode_entities(text)),
            _ => {}
        }
    }

    /// Adds text to the current cell, or to the stray text when it is not blank.
    fn text(&mut self, text: &str) {
        if self.cell.is_some() || !text.trim().is_empty() {
            push_inline(self.sink(), Inline::Text(text.to_owned()));
        }
    }

    /// Where inline content goes: the current cell, else the stray content.
    fn sink(&mut self) -> &mut Vec<Inline> {
        match &mut self.cell {
            Some(cell) => cell.tags.sink(),
            None => &mut self.stray,
        }
    }

    fn open_row(&mut self) {
        self.rows.push(Row {
            cells: Vec::new(),
            in_head: self.in_head,
            th_only: true,
        });
        self.row_open = true;
    }

    fn close_row(&mut self) {
        self.close_cell();
        self.row_open = false;
    }

    fn close_cell(&mut self) {
        let Some(cell) = self.cell.take() else {
            return;
        };
        let th = cell.th;
        let cell = cell.finish(&mut self.warnings);
        if let Some(row) = self.rows.last_mut() {
            row.th_only &= th;
            row.cells.push(cell);
        }
    }

    /// Warns about each attribute of a table, row or row group: none is supported.
    fn unsupported(&mut self, tag: &str, attributes: &[(String, String)]) {
        for (name, _) in attributes {
            self.warnings.push(message::htm_01_attribute(tag, name));
        }
    }

    /// The table, the stray content and the warnings. `None` without any cell.
    fn finish(mut self, room: &mut Room) -> Option<(HtmlTable, Vec<Inline>, Vec<Text>)> {
        self.close_row();
        if self.rows.iter().all(|row| row.cells.is_empty()) {
            return None;
        }
        let header_rows = self
            .rows
            .iter()
            .take_while(|row| !row.cells.is_empty() && (row.in_head || row.th_only))
            .count();
        let mut table = HtmlTable {
            rows: self.rows.into_iter().map(|row| row.cells).collect(),
            header_rows,
        };
        let cells = table.rows.iter().map(Vec::len).sum();
        let mut left = room.of_table(table.rows.len(), cells);
        self.warnings.extend(table.fit(&mut left));
        room.keep(left);
        let mut stray = self.stray;
        collapse_spaces(&mut stray, &mut false);
        Some((table, canonical_inlines(&stray), self.warnings))
    }
}

/// Reads the content of one cell.
struct CellParser {
    th: bool,
    /// The cell, its content still in `tags`.
    cell: HtmlCell,
    tags: TagStack<()>,
}

impl CellParser {
    /// A cell from its tag name and attributes: `rowspan`, `colspan`, and the alignment
    /// from `align` or a `style` that only sets `text-align`.
    fn new(tag: &str, attributes: &[(String, String)], warnings: &mut Vec<Text>) -> Self {
        let mut cell = HtmlCell::new(Vec::new());
        for (name, value) in attributes {
            let count = count(value);
            match name.as_str() {
                "colspan" => cell.columns = count.unwrap_or(1).max(1),
                "rowspan" => {
                    cell.rows = match count {
                        Some(0) => TO_LAST_ROW,
                        Some(rows) => rows.min(TO_LAST_ROW - 1),
                        None => 1,
                    };
                }
                "align" | "style" => {
                    let align = if name == "align" {
                        parse_alignment(value)
                    } else {
                        style_alignment(value)
                    };
                    match align {
                        Some(align) => cell.align = align,
                        None => warnings.push(message::htm_01_attribute(tag, name)),
                    }
                }
                _ => warnings.push(message::htm_01_attribute(tag, name)),
            }
        }
        Self {
            th: tag == "th",
            cell,
            tags: TagStack::new(&CELL_TAGS),
        }
    }

    /// Handles a start tag inside the cell. An `empty` paired tag, as `<u/>`, holds
    /// nothing.
    fn start(
        &mut self,
        name: &str,
        attributes: &[(String, String)],
        source: &str,
        empty: bool,
        warnings: &mut Vec<Text>,
    ) {
        if empty && self.tags.pairs(name) {
            return;
        }
        let allowed: &[&str] = match name {
            "a" => &["href", "title"],
            "img" => &["src", "alt", "title"],
            _ => &[],
        };
        // The items of a list are lines of the cell, its markup dropped (HTM-01).
        if name == "li" && !self.tags.sink().is_empty() {
            self.tags.push(Inline::LineBreak);
        }
        let known = matches!(name, "br" | "p" | "img") || self.tags.pairs(name);
        if !known {
            warnings.push(message::htm_01_tag(source));
            return;
        }
        for (attribute, _) in attributes {
            if !allowed.contains(&attribute.as_str()) {
                warnings.push(message::htm_01_attribute(name, attribute));
            }
        }
        match name {
            "br" => self.tags.push(Inline::LineBreak),
            // Paragraphs of a cell are lines (TBL-02).
            "p" => {
                if !self.tags.sink().is_empty() {
                    self.tags.push(Inline::LineBreak);
                }
            }
            "img" => self.tags.push(Inline::Image {
                src: attribute(attributes, "src").unwrap_or_default().to_owned(),
                alt: attribute(attributes, "alt").unwrap_or_default().to_owned(),
                title: attribute(attributes, "title").map(str::to_owned),
            }),
            _ => self.tags.open(name, attributes.to_vec(), ()),
        }
    }

    /// Handles an end tag inside the cell.
    fn end(&mut self, name: &str, source: &str, warnings: &mut Vec<Text>) {
        if name == "p" {
            return;
        }
        if !self.tags.close(name) {
            warnings.push(message::htm_01_tag(source));
        }
        warnings.extend(self.tags.take_warnings().into_iter().map(|(text, ())| text));
    }

    /// The cell, its open tags closed.
    fn finish(self, warnings: &mut Vec<Text>) -> HtmlCell {
        let (content, last) = self.tags.finish();
        warnings.extend(last.into_iter().map(|(text, ())| text));
        HtmlCell {
            content,
            ..self.cell
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Inline {
        Inline::Text(s.to_owned())
    }

    fn parse(html: &str) -> Option<Parsed<'_>> {
        super::parse(html, &mut { Room::DOCUMENT })
    }

    /// The canonical HTML of the table `html` starts with, and the warning keys.
    fn canonical(html: &str) -> (String, Vec<&'static str>) {
        let parsed = parse(html).expect("a table");
        let keys = parsed.warnings.iter().map(Text::key).collect();
        (parsed.table.into_html(), keys)
    }

    #[test]
    fn tbl_09_spans_header_and_alignment_are_kept() {
        let (html, warnings) = canonical(concat!(
            "<table>\n<thead><tr><th colspan=2>Name</th><th>Score</th></tr></thead>\n",
            "<tbody><tr><TD ROWSPAN='2' style=\"text-align: center\">A</TD><td>x</td><td align=right>1</td></tr>\n",
            "<tr><td>y</td><td>2</td></tr></tbody>\n</table>"
        ));
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            html,
            concat!(
                "<table>\n",
                "<tr><th colspan=\"2\">Name</th><th>Score</th></tr>\n",
                "<tr><td rowspan=\"2\" align=\"center\">A</td><td>x</td><td align=\"right\">1</td></tr>\n",
                "<tr><td>y</td><td>2</td></tr>\n",
                "</table>"
            )
        );
    }

    #[test]
    fn canonical_html_parses_back_to_itself() {
        let (html, _) = canonical(concat!(
            "<table><tr><th>A <b>bold</b>  and <i><b>both</b></i></th><th>&eacute; &amp; &lt;x&gt;</th></tr>",
            "<tr><td><a href=\"https://x.fr/?a=1&amp;b=2\" title=\"t\">link</a><br> <code>a  b</code></td>",
            "<td><s>old</s> <u>u</u><sub>2</sub><sup>3</sup> <!-- note --> <img src=\"i.png\" alt='a \"b\"'></td></tr></table>"
        ));
        assert!(
            html.contains("<th>A <strong>bold</strong> and <em><strong>both</strong></em></th>")
        );
        assert!(html.contains("<th>é &amp; &lt;x&gt;</th>"));
        assert!(html.contains(
            r#"<a href="https://x.fr/?a=1&amp;b=2" title="t">link</a><br> <code>a b</code>"#
        ));
        assert!(html.contains(r#"<!-- note --> <img src="i.png" alt="a &quot;b&quot;">"#));
        assert_eq!(canonical(&html), (html.clone(), Vec::new()));
    }

    #[test]
    fn tbl_09_rows_are_filled_and_spans_shortened() {
        let mut table = parse(concat!(
            "<table><tr><td rowspan=5>a</td><td>b</td><td rowspan=2>c</td></tr>",
            "<tr><td colspan=3>d</td></tr><tr></tr></table>"
        ))
        .expect("a table")
        .table;
        let grid = table.layout();
        // `a` stops at the last row, `d` at the cell `c` spans into.
        assert_eq!(table.rows[0][0].rows, 3);
        assert_eq!(table.rows[1][0].columns, 1);
        assert_eq!(grid[1], vec![(0, 0), (1, 0), (0, 2)]);
        // The empty last row gets empty cells next to the spanning one.
        assert_eq!(grid[2], vec![(0, 0), (2, 0), (2, 1)]);
        assert_eq!(table.layout(), grid, "a laid-out table keeps its layout");
    }

    #[test]
    fn tbl_09_a_table_stays_about_as_large_as_its_content() {
        let rows = 1_000;
        let table = |first: String, next: &str| format!("<table>{first}{}", next.repeat(rows));
        let cells = |cell: &str, count: usize| format!("<tr>{}", cell.repeat(count));
        let (span, unmerged) = ("TBL-09.span", "TBL-09.unmerged");
        for (html, texts, expected) in [
            // One wide title, over short rows; wider than any table.
            (
                table(cells("<td colspan=1000>a", 1), "<tr><td>a"),
                rows + 1,
                vec![],
            ),
            (
                table(cells("<td colspan=4294967295>a", 1), "<tr><td>a"),
                rows + 1,
                vec![span],
            ),
            (
                table(cells("<td colspan=1000>a", 1_000), "<tr>"),
                1_000,
                vec![unmerged],
            ),
            // Cells to the last row: all of the first row, one more per row.
            (
                table(cells("<td rowspan=0>a", 60), "<tr>"),
                60,
                vec![unmerged],
            ),
            (
                table(String::new(), "<tr><td rowspan=65534>a"),
                rows,
                vec![unmerged],
            ),
            // More real columns than Word has, over too many rows.
            (
                table(cells("<td>a", 5_000), "<tr>"),
                63,
                vec!["TBL-09.columns"],
            ),
        ] {
            let mut room = Room {
                cells: 5_000,
                ..Room::DOCUMENT
            };
            let parsed = super::parse(&html, &mut room).expect("a table");
            let keys: Vec<_> = parsed.warnings.iter().map(Text::key).collect();
            assert_eq!(keys, expected, "{html:.40}");
            let mut table = parsed.table;
            let count = table.rows.iter().map(Vec::len).sum::<usize>();
            let source = html.matches("<td").count();
            assert!(count <= 5_000 + 9 * source, "{html:.40}: {count} cells");
            let slots = table.layout().iter().map(Vec::len).sum::<usize>();
            assert!(slots <= 1_500_000, "{html:.40}: {slots} slots");
            let canonical = table.clone().into_html();
            assert_eq!(canonical.matches(">a<").count(), texts, "{html:.40}");
            let again = parse(&canonical).expect("a table");
            assert!(again.warnings.is_empty(), "{html:.40}");
            assert_eq!(again.table, table, "{html:.40}: a table laid out stays so");
        }
        // Longer than any number Rust holds.
        let huge = format!("<table><tr><td colspan={0} rowspan={0}>a", "9".repeat(30));
        let keys: Vec<_> = parse(&huge).unwrap().warnings;
        assert_eq!(keys.iter().map(Text::key).collect::<Vec<_>>(), [span]);

        // The tables of a document share what they may add.
        let html = table(cells("<td rowspan=0>a", 63), "<tr>");
        let mut room = Room::DOCUMENT;
        let mut warned = 0;
        for _ in 0..20 {
            let parsed = super::parse(&html, &mut room).expect("a table");
            warned += parsed.warnings.len();
        }
        assert_eq!(warned, 19);
    }

    #[test]
    fn tbl_09_wide_and_merged_tables_are_kept() {
        let row = |cells: String| format!("<tr>{cells}</tr>\n");
        let wide =
            |span: usize, count: usize| row(format!("<td colspan=\"{span}\">a</td>").repeat(count));
        // More columns than Word allows, and than any row has cells.
        let quarters = wide(30, 4) + &wide(10, 12);
        let halves = wide(52, 2) + &wide(2, 52);
        // Merged columns next to the lines they hold, over many rows.
        let groups = |merged: usize, lines: usize, groups: usize| {
            let first = format!("<td rowspan=\"{lines}\">a</td>").repeat(merged);
            let rest = row("<td>b</td>".to_owned()).repeat(lines - 1);
            (row(first + "<td>b</td>") + &rest).repeat(groups)
        };
        for rows in [
            quarters,
            halves,
            groups(12, 20, 125),
            groups(15, 20, 125),
            groups(10, 50, 50),
            groups(30, 3_000, 1),
        ] {
            let html = format!("<table>\n{rows}</table>");
            let parsed = parse(&html).expect("a table");
            assert!(parsed.warnings.is_empty(), "{html:.60}");
            assert_eq!(parsed.table.into_html(), html);
        }
    }

    #[test]
    fn htm_01_unsupported_markup_is_dropped_with_a_warning() {
        let parsed = parse(concat!(
            "<table border=1><caption>Cap</caption><tr class=x><td width=3>a <span>b</span>",
            "<table><tr><td>in</td><td>ner</td></tr></table></td><td align=justify>c</td></tr></table>",
            "<p>after</p>"
        ))
        .expect("a table");
        let keys: Vec<_> = parsed.warnings.iter().map(Text::key).collect();
        assert_eq!(
            keys,
            [
                "HTM-01.attribute",
                "HTM-01.tag",
                "HTM-01.tag",
                "HTM-01.attribute",
                "HTM-01.attribute",
                "HTM-01.tag",
                "HTM-01.tag",
                "HTM-01.tag",
                "HTM-01.attribute",
            ]
        );
        assert_eq!(parsed.stray, vec![text("Cap")]);
        assert_eq!(parsed.rest, "<p>after</p>");
        assert_eq!(
            parsed.table.into_html(),
            "<table>\n<tr><td>a b in ner</td><td>c</td></tr>\n</table>"
        );
    }

    #[test]
    fn htm_01_list_items_in_a_cell_are_lines() {
        let (html, warnings) =
            canonical("<table><tr><td><ul><li>one</li><li>two</li></ul></td></tr></table>");
        assert_eq!(html, "<table>\n<tr><td>one<br>two</td></tr>\n</table>");
        assert_eq!(warnings, ["HTM-01.tag"; 6]);
    }

    #[test]
    fn tbl_09_shortened_spans_warn_once_per_table() {
        let (_, warnings) = canonical(
            "<table><tr><td rowspan=9>a</td><td rowspan=2>b</td></tr><tr><td colspan=3>c</td></tr></table>",
        );
        assert_eq!(warnings, ["TBL-09.span"]);
        // `rowspan="0"` spans to the last row on purpose.
        let (html, warnings) =
            canonical("<table><tr><td rowspan=0>a</td><td>b</td></tr><tr><td>c</td></tr></table>");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(html.contains(r#"<td rowspan="2">a</td>"#));
    }

    #[test]
    fn inl_09_code_in_a_cell_keeps_its_text_and_warns() {
        let (html, warnings) = canonical(concat!(
            "<table><tr><td><code><a href=\"https://x.org\">link</a> <b>bold</b></code> ",
            "<kbd>Ctrl</kbd></td></tr></table>"
        ));
        assert_eq!(warnings, ["INL-09.code"]);
        assert!(html.contains("<td><code>link bold</code> <code>Ctrl</code></td>"));
    }

    #[test]
    fn leading_th_rows_are_headers_and_other_th_cells_are_not() {
        let table = parse("<table><tr><th>a</th></tr><tr><th>b</th></tr><tr><td>c</td></tr><tr><th>d</th></tr></table>")
            .expect("a table")
            .table;
        assert_eq!(table.header_rows, 2);
        assert!(parse("<div><table></table></div>").is_none());
        assert!(parse("<table><tr></tr></table>").is_none());
    }

    #[test]
    fn pipe_tables_become_one_header_row_and_aligned_cells() {
        let table = Table {
            alignments: vec![Alignment::Right],
            header: vec![vec![text("H")]],
            rows: vec![vec![vec![text("a")], vec![text("b")]]],
        };
        let html = HtmlTable::from(&table).into_html();
        assert_eq!(
            html,
            "<table>\n<tr><th align=\"right\">H</th><th></th></tr>\n<tr><td align=\"right\">a</td><td>b</td></tr>\n</table>"
        );
    }

    #[test]
    fn footnotes_are_found_at_any_depth() {
        let mut table = HtmlTable::from(&Table {
            alignments: Vec::new(),
            header: vec![vec![Inline::Strong(vec![Inline::Footnote(Vec::new())])]],
            rows: Vec::new(),
        });
        assert!(table.has_footnote());
        table.rows[0][0].content.clear();
        assert!(!table.has_footnote());
    }
}
