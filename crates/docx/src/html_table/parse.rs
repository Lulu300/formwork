//! Reads the HTML of a table, as Markdown holds it, into an [`HtmlTable`].

use std::collections::HashMap;
use std::sync::LazyLock;

use formwork_core::message;
use formwork_core::message::Text;
use regex::{Captures, Regex};

use super::{HtmlCell, HtmlTable, Room, TO_LAST_ROW, collapse_spaces, count};
use crate::markdown::{TagStack, attribute};
use crate::model::{Alignment, Inline, push_inline};
use crate::read::canonical_inlines;

/// Inline tags read as formatting, code or links inside a cell.
const CELL_TAGS: [&str; 13] = [
    "strong", "b", "em", "i", "del", "s", "strike", "u", "sub", "sup", "code", "kbd", "a",
];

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
pub(super) enum Token<'h> {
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
pub(super) fn tag(html: &str) -> Option<(Token<'_>, usize)> {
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
