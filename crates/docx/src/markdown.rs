//! Markdown → document model, with comrak (WP-03).
//!
//! Also holds the Markdown lint behind `formwork check`.

use std::collections::{HashMap, HashSet};

use comrak::nodes::{AstNode, NodeValue, TableAlignment};
use comrak::{Arena, Options, parse_document};
use formwork_core::warning::Location;
use formwork_core::{Error, Output, Warning, front_matter};

use crate::model::{
    AlertKind, Alignment, Block, Cell, Inline, List, ListItem, ListKind, Table, push_inline,
};

/// Parses a Markdown body, without front matter, into the document model.
///
/// Warning lines are relative to `body`.
pub fn parse(body: &str) -> Output<Vec<Block>> {
    let arena = Arena::new();
    let root = parse_document(&arena, body, &options());
    let mut converter = Converter {
        arena: &arena,
        lines: body.lines().collect(),
        warnings: Vec::new(),
        footnotes: root
            .descendants()
            .filter_map(|node| match &node.data.borrow().value {
                NodeValue::FootnoteDefinition(def) => Some((def.name.clone(), node)),
                _ => None,
            })
            .collect(),
        open_footnotes: Vec::new(),
        referenced_footnotes: HashSet::new(),
    };
    let value = converter.blocks(root);
    converter.warn_unreferenced_footnotes();
    Output {
        value,
        warnings: converter.warnings,
    }
}

/// Lints Markdown, front matter included, against the pitfalls (`formwork check`).
///
/// Reports the front matter warnings, the parse warnings and the lint warnings,
/// with lines relative to the whole file.
pub fn check(markdown: &str) -> Result<Vec<Warning>, Error> {
    let Output {
        value: (_, body),
        mut warnings,
    } = front_matter::parse(markdown)?;
    let mut body_warnings = parse(body).warnings;
    body_warnings.extend(lint(body));
    to_file_lines(&mut body_warnings, markdown, body);
    warnings.extend(body_warnings);
    Ok(warnings)
}

/// Makes the lines of body warnings relative to the whole file, front matter included.
///
/// `body` is the tail of `markdown`, as `front_matter::parse` returns it.
pub(crate) fn to_file_lines(warnings: &mut [Warning], markdown: &str, body: &str) {
    // The body is the tail of the document, so the head length gives its first line.
    let first_line = markdown[..markdown.len() - body.len()]
        .matches('\n')
        .count();
    for warning in warnings {
        if let Some(Location::Line(line)) = &mut warning.location {
            *line += first_line;
        }
    }
}

/// Lints a Markdown body for problems that parsing alone does not report.
///
/// Warning lines are relative to `body`.
pub(crate) fn lint(body: &str) -> Vec<Warning> {
    let arena = Arena::new();
    let root = parse_document(&arena, body, &options());
    let mut warnings = Vec::new();
    lint_leading_toc(root, &mut warnings);
    for node in root.descendants() {
        let line = line_of(node);
        match &node.data.borrow().value {
            NodeValue::Heading(_) if has_manual_number(&plain_text(node)) => warnings.push(
                Warning::new(
                    "HDG-04",
                    "Heading starts with a manual number; the template numbers headings itself",
                )
                .at(line),
            ),
            NodeValue::Link(link) if is_relative_md_link(&link.url) => warnings.push(
                Warning::new(
                    "LNK-08",
                    format!("Link to another Markdown file stays relative: {}", link.url),
                )
                .at(line),
            ),
            NodeValue::Image(image) if is_remote(&image.url) => warnings.push(
                Warning::new(
                    "IMG-08",
                    format!("Remote image is not fetched: {}", image.url),
                )
                .at(line),
            ),
            _ => {}
        }
    }
    warnings
}

/// The comrak options for Formwork: GFM extensions, no math, no smart typography.
///
/// The `underline`, `subscript` and `superscript` extensions stay off: they would
/// change the meaning of `__x__`, `~x~` (INL-12) and `^x^`.
fn options() -> Options<'static> {
    let mut options = Options::default();
    let extension = &mut options.extension;
    extension.table = true;
    extension.strikethrough = true;
    extension.tasklist = true;
    extension.autolink = true;
    extension.footnotes = true;
    // Obsidian callouts also cover GitHub alerts, and keep the type of unknown ones.
    extension.ofm_callouts = true;
    // Keep unreferenced footnote definitions in the tree, to warn about them (FTN-02).
    options.parse.leave_footnote_definitions = true;
    options
}

/// 1-based line where a node starts.
fn line_of(node: &AstNode) -> Location {
    Location::Line(node.data.borrow().sourcepos.start.line)
}

/// Text content of a node, formatting and markup left out.
fn plain_text<'a>(node: &'a AstNode<'a>) -> String {
    node.descendants()
        .filter_map(|n| match &n.data.borrow().value {
            NodeValue::Text(text) => Some(text.to_string()),
            NodeValue::Code(code) => Some(code.literal.clone()),
            NodeValue::SoftBreak | NodeValue::LineBreak => Some(" ".to_string()),
            _ => None,
        })
        .collect()
}

/// Whether a heading starts with a number such as `1.`, `1.2` or `1.2.3`.
pub(crate) fn has_manual_number(heading: &str) -> bool {
    let number: String = heading
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let rest = &heading[number.len()..];
    number.starts_with(|c: char| c.is_ascii_digit())
        && number.contains('.')
        && rest.starts_with(char::is_whitespace)
        && !rest.trim().is_empty()
}

/// Whether a URL has no scheme and no leading `/` or `#`.
fn is_relative(url: &str) -> bool {
    let head = url.split(['/', '?', '#']).next().unwrap_or_default();
    !head.contains(':') && !url.starts_with(['/', '#'])
}

/// Whether a link points to another Markdown file (`.md`, `.markdown`) by a relative path (LNK-08).
pub(crate) fn is_relative_md_link(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    is_relative(url) && (path.ends_with(".md") || path.ends_with(".markdown"))
}

/// Whether a URL points to the network: any `scheme://`, or `//` (IMG-08).
pub(crate) fn is_remote(url: &str) -> bool {
    url.starts_with("//")
        || url.split_once("://").is_some_and(|(scheme, _)| {
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
}

/// Warns about a leading list of links titled "Table of contents" or "Sommaire" (FLD-02).
///
/// Looks at the blocks before the first one that is neither a heading nor such a title.
fn lint_leading_toc<'a>(root: &'a AstNode<'a>, warnings: &mut Vec<Warning>) {
    for node in root.children() {
        let is_title = matches!(
            plain_text(node).trim().to_lowercase().as_str(),
            "table of contents" | "sommaire"
        );
        let is_heading = matches!(node.data.borrow().value, NodeValue::Heading(_));
        if is_title && node.next_sibling().is_some_and(is_link_list) {
            warnings.push(
                Warning::new(
                    "FLD-02",
                    "Document starts with its own table of contents; the template may add one",
                )
                .at(line_of(node)),
            );
            return;
        }
        if !is_heading {
            return;
        }
    }
}

/// Whether a node is a list whose items are all links.
fn is_link_list<'a>(node: &'a AstNode<'a>) -> bool {
    matches!(node.data.borrow().value, NodeValue::List(_))
        && node.children().all(|item| {
            item.descendants()
                .any(|n| matches!(n.data.borrow().value, NodeValue::Link(_)))
        })
}

/// Inline HTML tags read as formatting. `strong`, `em` and `del` are the
/// emitter's fallback when delimiters would not parse (INL-04).
const PAIRED_TAGS: [&str; 7] = ["strong", "em", "del", "u", "sub", "sup", "kbd"];

/// An inline container being filled between a start tag and its end tag.
struct OpenTag {
    name: String,
    line: Location,
    content: Vec<Inline>,
}

/// Walks the comrak tree and builds the model, collecting warnings.
struct Converter<'a> {
    /// The arena of the parsed document, to parse the cells comrak drops (TBL-08).
    arena: &'a Arena<'a>,
    /// Source lines of the document.
    lines: Vec<&'a str>,
    warnings: Vec<Warning>,
    /// Footnote definitions by label, inlined where they are referenced.
    footnotes: HashMap<String, &'a AstNode<'a>>,
    /// Footnotes being converted, to stop self-referencing definitions.
    open_footnotes: Vec<String>,
    /// Labels of the footnotes referenced so far.
    referenced_footnotes: HashSet<String>,
}

impl<'a> Converter<'a> {
    /// Converts the children of a block container.
    fn blocks(&mut self, parent: &'a AstNode<'a>) -> Vec<Block> {
        let mut out = Vec::new();
        for node in parent.children() {
            self.block(node, &mut out);
        }
        out
    }

    fn block(&mut self, node: &'a AstNode<'a>, out: &mut Vec<Block>) {
        let value = node.data.borrow().value.clone();
        match value {
            NodeValue::Paragraph => {
                let content = self.inlines(node);
                out.push(if is_newpage(&content) {
                    Block::PageBreak
                } else {
                    Block::Paragraph(content)
                });
            }
            NodeValue::Heading(heading) => out.push(Block::Heading {
                level: heading.level,
                content: self.inlines(node),
            }),
            NodeValue::CodeBlock(code) => out.push(Block::CodeBlock {
                language: code.info.split_whitespace().next().map(str::to_string),
                code: code
                    .literal
                    .strip_suffix('\n')
                    .unwrap_or(&code.literal)
                    .to_string(),
            }),
            NodeValue::List(list) => out.push(Block::List(List {
                kind: match list.list_type {
                    comrak::nodes::ListType::Bullet => ListKind::Bullet,
                    comrak::nodes::ListType::Ordered => ListKind::Ordered {
                        start: u32::try_from(list.start).unwrap_or(1),
                    },
                },
                items: node
                    .children()
                    .map(|item| ListItem {
                        task: match &item.data.borrow().value {
                            NodeValue::TaskItem(task) => Some(task.symbol.is_some()),
                            _ => None,
                        },
                        content: self.blocks(item),
                    })
                    .collect(),
            })),
            NodeValue::BlockQuote => out.push(Block::Quote(self.blocks(node))),
            NodeValue::Callout(callout) => {
                let kind = self.alert_kind(&callout.callout_type, line_of(node));
                out.push(Block::Alert {
                    kind,
                    content: self.blocks(node),
                });
            }
            // A custom title becomes a bold first paragraph.
            NodeValue::CalloutTitle => {
                self.warnings.push(
                    Warning::new(
                        "QUO-04",
                        "Custom alert titles are not GitHub syntax; the title becomes bold text",
                    )
                    .at(line_of(node)),
                );
                let title = self.blocks(node).into_iter().flat_map(|block| match block {
                    Block::Paragraph(content) => content,
                    _ => Vec::new(),
                });
                out.push(Block::Paragraph(vec![Inline::Strong(title.collect())]));
            }
            NodeValue::Table(table) => out.push(self.table(node, &table.alignments)),
            NodeValue::ThematicBreak => out.push(Block::ThematicBreak),
            NodeValue::HtmlBlock(html) => self.html_block(&html.literal, line_of(node), out),
            // Definitions are inlined at their references.
            _ => {}
        }
    }

    /// Converts a table. A row longer than the header keeps its extra cells, and every
    /// row, header included, is padded to the longest one (TBL-08).
    fn table(&mut self, node: &'a AstNode<'a>, alignments: &[TableAlignment]) -> Block {
        let mut header = Vec::new();
        let mut rows = Vec::new();
        let mut first_long_row = None;
        for row in node.children() {
            let mut cells: Vec<Cell> = row.children().map(|cell| self.inlines(cell)).collect();
            if matches!(row.data.borrow().value, NodeValue::TableRow(true)) {
                header = cells;
                continue;
            }
            let extra = self.extra_cells(row, alignments.len());
            if !extra.is_empty() {
                first_long_row.get_or_insert(line_of(row));
            }
            cells.extend(extra);
            rows.push(cells);
        }
        let columns = rows.iter().map(Vec::len).fold(header.len(), usize::max);
        if let Some(line) = first_long_row {
            self.warnings.push(
                Warning::new(
                    "TBL-08",
                    format!(
                        "A row has more cells than the header; the table gets {columns} columns"
                    ),
                )
                .at(line),
            );
        }
        for row in std::iter::once(&mut header).chain(&mut rows) {
            row.resize(columns, Vec::new());
        }
        let mut alignments: Vec<Alignment> = alignments
            .iter()
            .map(|alignment| match alignment {
                TableAlignment::None => Alignment::None,
                TableAlignment::Left => Alignment::Left,
                TableAlignment::Center => Alignment::Center,
                TableAlignment::Right => Alignment::Right,
            })
            .collect();
        alignments.resize(columns, Alignment::None);
        Block::Table(Table {
            alignments,
            header,
            rows,
        })
    }

    /// The cells of a body row past the header's `columns`, which comrak drops (TBL-08).
    fn extra_cells(&mut self, row: &'a AstNode<'a>, columns: usize) -> Vec<Cell> {
        let start = row.data.borrow().sourcepos.start;
        // The row starts at its column: container prefixes such as `> ` are left out.
        let source = self
            .lines
            .get(start.line - 1)
            .and_then(|line| line.get(start.column - 1..))
            .unwrap_or_default();
        let cells = split_row(source);
        if cells.len() <= columns {
            return Vec::new();
        }
        self.parse_cells(&cells[columns..], start.line)
    }

    /// Parses raw cell texts as inline Markdown, with the GFM cell rules (`\|`).
    ///
    /// The cells become the body row of a table of their own, so that comrak reads them
    /// as it reads any cell. Blank lines put that row on `line`, the line warnings give.
    fn parse_cells(&mut self, cells: &[&str], line: usize) -> Vec<Cell> {
        let source = format!(
            "{}{}|\n{}|\n| {} |\n",
            "\n".repeat(line.saturating_sub(3)),
            "| x ".repeat(cells.len()),
            "| - ".repeat(cells.len()),
            cells.join(" | "),
        );
        let root = parse_document(self.arena, &source, &options());
        let body_row = root
            .descendants()
            .find(|node| matches!(node.data.borrow().value, NodeValue::TableRow(false)));
        body_row.map_or_else(Vec::new, |row| {
            row.children().map(|cell| self.inlines(cell)).collect()
        })
    }

    /// Maps an HTML block: leading comments become markers, other HTML keeps its text (HTM-01).
    fn html_block(&mut self, literal: &str, line: Location, out: &mut Vec<Block>) {
        let mut rest = literal.trim();
        while let Some(comment) = rest.strip_prefix("<!--").and_then(|r| r.split_once("-->")) {
            let (comment, after) = comment;
            let comment = comment.trim();
            rest = after.trim_start();
            // An empty comment only keeps adjacent lists apart (LST-10).
            if comment.is_empty() {
                continue;
            }
            out.push(if comment.eq_ignore_ascii_case("pagebreak") {
                Block::PageBreak
            } else if comment.eq_ignore_ascii_case("toc") {
                Block::Toc
            } else {
                Block::Comment(comment.to_string())
            });
        }
        if rest.is_empty() {
            return;
        }
        self.warnings.push(
            Warning::new("HTM-01", "HTML is not supported; its text content is kept").at(line),
        );
        let text = strip_tags(rest);
        let text = text.trim();
        if !text.is_empty() {
            out.push(Block::Paragraph(vec![Inline::Text(text.to_string())]));
        }
    }

    /// Converts the children of an inline container, pairing the start and end tags
    /// of `PAIRED_TAGS`.
    fn inlines(&mut self, parent: &'a AstNode<'a>) -> Vec<Inline> {
        let mut open: Vec<OpenTag> = Vec::new();
        let mut root = Vec::new();
        for node in parent.children() {
            let value = node.data.borrow().value.clone();
            let inline = match value {
                NodeValue::HtmlInline(html) => {
                    self.html_inline(&html, line_of(node), &mut open, &mut root);
                    continue;
                }
                NodeValue::Text(text) => Inline::Text(text.to_string()),
                NodeValue::SoftBreak => Inline::Text(" ".to_string()),
                NodeValue::LineBreak => Inline::LineBreak,
                NodeValue::Code(code) => Inline::Code(code.literal),
                NodeValue::Emph => Inline::Emphasis(self.inlines(node)),
                NodeValue::Strong => Inline::Strong(self.inlines(node)),
                NodeValue::Strikethrough => Inline::Strikethrough(self.inlines(node)),
                NodeValue::Link(link) => Inline::Link {
                    url: link.url,
                    title: Some(link.title).filter(|title| !title.is_empty()),
                    content: self.inlines(node),
                },
                NodeValue::Image(image) => Inline::Image {
                    src: image.url,
                    alt: plain_text(node),
                    title: Some(image.title).filter(|title| !title.is_empty()),
                },
                NodeValue::FootnoteReference(reference) => {
                    match self.footnote(&reference.name, line_of(node)) {
                        Some(footnote) => footnote,
                        None => continue,
                    }
                }
                _ => continue,
            };
            push_inline(sink(&mut open, &mut root), inline);
        }
        // Start tags without an end tag: keep their content.
        while let Some(tag) = open.pop() {
            self.warn_unpaired(&tag.name, tag.line);
            let target = sink(&mut open, &mut root);
            for inline in tag.content {
                push_inline(target, inline);
            }
        }
        root
    }

    /// Handles one inline HTML tag or comment.
    fn html_inline(
        &mut self,
        html: &str,
        line: Location,
        open: &mut Vec<OpenTag>,
        root: &mut Vec<Inline>,
    ) {
        let html = html.trim();
        if let Some(comment) = single_comment(html) {
            if comment.eq_ignore_ascii_case("pagebreak") {
                self.warnings.push(
                    Warning::new(
                        "BRK-02",
                        "Page break marker must be on its own line; it stays a comment here",
                    )
                    .at(line),
                );
            }
            push_inline(sink(open, root), Inline::Comment(comment.to_string()));
            return;
        }
        let (closing, name) = tag_name(html);
        match (closing, name.as_str()) {
            (false, "br") => push_inline(sink(open, root), Inline::LineBreak),
            (false, name) if PAIRED_TAGS.contains(&name) => open.push(OpenTag {
                name: name.to_string(),
                line,
                content: Vec::new(),
            }),
            (true, name)
                if PAIRED_TAGS.contains(&name) && open.iter().any(|tag| tag.name == name) =>
            {
                // Tags opened inside the one being closed have no end tag: keep their content.
                while let Some(tag) = open.pop() {
                    if tag.name == name {
                        let inline = self.wrap(&tag.name, tag.content, tag.line);
                        push_inline(sink(open, root), inline);
                        break;
                    }
                    self.warn_unpaired(&tag.name, tag.line);
                    let target = sink(open, root);
                    for inline in tag.content {
                        push_inline(target, inline);
                    }
                }
            }
            _ => self.warnings.push(
                Warning::new(
                    "HTM-01",
                    format!("HTML tag `{html}` is not supported; its text content is kept"),
                )
                .at(line),
            ),
        }
    }

    fn warn_unpaired(&mut self, name: &str, line: Location) {
        self.warnings.push(
            Warning::new(
                "HTM-01",
                format!("HTML tag <{name}> has no matching end tag; its text content is kept"),
            )
            .at(line),
        );
    }

    /// Maps an alert type; an unknown one becomes a note (QUO-04).
    fn alert_kind(&mut self, name: &str, line: Location) -> AlertKind {
        match name.to_ascii_lowercase().as_str() {
            "note" => AlertKind::Note,
            "tip" => AlertKind::Tip,
            "important" => AlertKind::Important,
            "warning" => AlertKind::Warning,
            "caution" => AlertKind::Caution,
            _ => {
                self.warnings.push(
                    Warning::new(
                        "QUO-04",
                        format!("Unknown alert type `{name}` becomes a NOTE"),
                    )
                    .at(line),
                );
                AlertKind::Note
            }
        }
    }

    /// Wraps content in the inline node of an HTML tag; `kbd` becomes code (INL-09).
    fn wrap(&mut self, tag: &str, content: Vec<Inline>, line: Location) -> Inline {
        match tag {
            "strong" => Inline::Strong(content),
            "em" => Inline::Emphasis(content),
            "del" => Inline::Strikethrough(content),
            "u" => Inline::Underline(content),
            "sub" => Inline::Subscript(content),
            "sup" => Inline::Superscript(content),
            _ => {
                if content
                    .iter()
                    .any(|i| !matches!(i, Inline::Text(_) | Inline::Code(_)))
                {
                    self.warnings.push(
                        Warning::new(
                            "INL-09",
                            "Formatting inside <kbd> is dropped; its text is kept",
                        )
                        .at(line),
                    );
                }
                Inline::Code(inlines_text(&content))
            }
        }
    }

    /// Warns about footnote definitions that no reference uses (FTN-02).
    fn warn_unreferenced_footnotes(&mut self) {
        let mut unused: Vec<_> = self
            .footnotes
            .iter()
            .filter(|(name, _)| !self.referenced_footnotes.contains(*name))
            .map(|(name, node)| (node.data.borrow().sourcepos.start.line, name))
            .collect();
        unused.sort();
        for (line, name) in unused {
            self.warnings.push(
                Warning::new(
                    "FTN-02",
                    format!("Footnote `{name}` is never referenced and is dropped"),
                )
                .at(Location::Line(line)),
            );
        }
    }

    /// Converts a footnote reference to a footnote holding its definition.
    fn footnote(&mut self, name: &str, line: Location) -> Option<Inline> {
        let definition = *self.footnotes.get(name)?;
        self.referenced_footnotes.insert(name.to_string());
        if self.open_footnotes.iter().any(|open| open == name) {
            self.warnings.push(
                Warning::new(
                    "FTN-01",
                    format!("Footnote `{name}` references itself; the repeated reference is cut"),
                )
                .at(line),
            );
            return None;
        }
        self.open_footnotes.push(name.to_string());
        let content = self.blocks(definition);
        self.open_footnotes.pop();
        Some(Inline::Footnote(content))
    }
}

/// Text content of inlines, formatting dropped.
fn inlines_text(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) | Inline::Code(text) => text.clone(),
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => inlines_text(content),
            _ => String::new(),
        })
        .collect()
}

/// The raw cells of a table row, split as comrak and GFM do: on each `|` not right after
/// a `\`, code spans included (TBL-03). `\\|` is an escaped pipe too. The outer pipes
/// are optional and cells are trimmed; `\|` stays in the cell text.
fn split_row(row: &str) -> Vec<&str> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let mut cells = Vec::new();
    let mut start = 0;
    for (at, c) in row.char_indices() {
        if c == '|' && !row[..at].ends_with('\\') {
            cells.push(row[start..at].trim());
            start = at + 1;
        }
    }
    // Text after the last pipe is a cell; nothing after it means a closing pipe.
    let last = row[start..].trim();
    if !last.is_empty() {
        cells.push(last);
    }
    cells
}

/// Whether a paragraph is only `\newpage` (BRK-02).
fn is_newpage(content: &[Inline]) -> bool {
    matches!(content, [Inline::Text(text)] if text.trim() == "\\newpage")
}

/// The inline list currently being filled: the innermost open tag, else the root.
fn sink<'b>(open: &'b mut [OpenTag], root: &'b mut Vec<Inline>) -> &'b mut Vec<Inline> {
    open.last_mut().map_or(root, |tag| &mut tag.content)
}

/// The text of an HTML comment, trimmed, when `html` is exactly one comment.
fn single_comment(html: &str) -> Option<&str> {
    let inner = html.strip_prefix("<!--")?.strip_suffix("-->")?;
    (!inner.contains("-->")).then(|| inner.trim())
}

/// Whether an HTML tag is an end tag, and its lowercase name.
fn tag_name(tag: &str) -> (bool, String) {
    let tag = tag.trim_start_matches('<');
    let (closing, tag) = tag.strip_prefix('/').map_or((false, tag), |t| (true, t));
    let name = tag
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    (closing, name)
}

/// The text of an HTML fragment, tags and comments removed.
fn strip_tags(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map(|i| i + 3)
        } else {
            rest.find('>').map(|i| i + 1)
        };
        match end {
            Some(end) => rest = &rest[end..],
            None => break,
        }
    }
    text.push_str(rest);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(src: &str) -> Vec<Block> {
        parse(src).value
    }

    fn warning_ids(src: &str) -> Vec<&'static str> {
        parse(src).warnings.iter().map(|w| w.id).collect()
    }

    fn lint_ids(src: &str) -> Vec<&'static str> {
        lint(src).iter().map(|w| w.id).collect()
    }

    fn text(s: &str) -> Inline {
        Inline::Text(s.to_string())
    }

    fn para(content: Vec<Inline>) -> Block {
        Block::Paragraph(content)
    }

    fn item(task: Option<bool>, content: Vec<Block>) -> ListItem {
        ListItem { task, content }
    }

    #[test]
    fn headings_and_paragraphs() {
        assert_eq!(
            blocks("# Title\n\nSome *em* and **strong** and `code`.\n"),
            vec![
                Block::Heading {
                    level: 1,
                    content: vec![text("Title")]
                },
                para(vec![
                    text("Some "),
                    Inline::Emphasis(vec![text("em")]),
                    text(" and "),
                    Inline::Strong(vec![text("strong")]),
                    text(" and "),
                    Inline::Code("code".into()),
                    text("."),
                ]),
            ]
        );
    }

    #[test]
    fn inl_12_single_and_double_tilde_strike() {
        let strike = Inline::Strikethrough(vec![text("x")]);
        assert_eq!(blocks("~x~"), vec![para(vec![strike.clone()])]);
        assert_eq!(blocks("~~x~~"), vec![para(vec![strike])]);
    }

    #[test]
    fn txt_04_soft_break_is_space_hard_break_is_kept() {
        assert_eq!(blocks("a\nb"), vec![para(vec![text("a b")])]);
        assert_eq!(
            blocks("a\\\nb"),
            vec![para(vec![text("a"), Inline::LineBreak, text("b")])]
        );
    }

    #[test]
    fn txt_06_non_breaking_spaces_are_kept() {
        let src = "« Bonjour\u{202f}»\u{a0}: oui\u{a0}?";
        assert_eq!(blocks(src), vec![para(vec![text(src)])]);
    }

    #[test]
    fn txt_07_typography_is_kept() {
        let src = "“quoted” – dash — and… \"plain\" 'x' -- ...";
        assert_eq!(blocks(src), vec![para(vec![text(src)])]);
    }

    #[test]
    fn hdg_06_setext_heading() {
        assert_eq!(
            blocks("Title\n=====\n\nSub\n---\n\n---\n"),
            vec![
                Block::Heading {
                    level: 1,
                    content: vec![text("Title")]
                },
                Block::Heading {
                    level: 2,
                    content: vec![text("Sub")]
                },
                Block::ThematicBreak,
            ]
        );
    }

    #[test]
    fn lst_02_ordered_list_start() {
        assert_eq!(
            blocks("3. a\n4. b\n"),
            vec![Block::List(List {
                kind: ListKind::Ordered { start: 3 },
                items: vec![
                    item(None, vec![para(vec![text("a")])]),
                    item(None, vec![para(vec![text("b")])]),
                ],
            })]
        );
    }

    #[test]
    fn lst_03_nested_lists() {
        let inner = Block::List(List {
            kind: ListKind::Ordered { start: 1 },
            items: vec![item(None, vec![para(vec![text("inner")])])],
        });
        assert_eq!(
            blocks("- outer\n  1. inner\n"),
            vec![Block::List(List {
                kind: ListKind::Bullet,
                items: vec![item(None, vec![para(vec![text("outer")]), inner])],
            })]
        );
    }

    #[test]
    fn lst_04_item_with_several_blocks() {
        assert_eq!(
            blocks("- one\n\n  two\n\n  ```\n  code\n  ```\n"),
            vec![Block::List(List {
                kind: ListKind::Bullet,
                items: vec![item(
                    None,
                    vec![
                        para(vec![text("one")]),
                        para(vec![text("two")]),
                        Block::CodeBlock {
                            language: None,
                            code: "code".into()
                        },
                    ]
                )],
            })]
        );
    }

    #[test]
    fn lst_05_loose_and_tight_lists_give_the_same_model() {
        assert_eq!(blocks("- a\n- b\n"), blocks("- a\n\n- b\n"));
    }

    #[test]
    fn lst_06_task_list() {
        assert_eq!(
            blocks("- [ ] todo\n- [x] done\n- plain\n"),
            vec![Block::List(List {
                kind: ListKind::Bullet,
                items: vec![
                    item(Some(false), vec![para(vec![text("todo")])]),
                    item(Some(true), vec![para(vec![text("done")])]),
                    item(None, vec![para(vec![text("plain")])]),
                ],
            })]
        );
    }

    #[test]
    fn enc_03_tab_indentation_counts_as_four_columns() {
        let nested = blocks("- a\n\t- b\n");
        assert_eq!(nested, blocks("- a\n    - b\n"));
        let Block::List(list) = &nested[0] else {
            panic!("expected a list");
        };
        assert!(matches!(list.items[0].content[1], Block::List(_)));
    }

    #[test]
    fn cod_08_indented_code_block() {
        assert_eq!(
            blocks("    let x = 1;\n    let y = 2;\n"),
            vec![Block::CodeBlock {
                language: None,
                code: "let x = 1;\nlet y = 2;".into()
            }]
        );
    }

    #[test]
    fn fenced_code_block_with_language() {
        assert_eq!(
            blocks("```rust title=\"x\"\nfn main() {}\n```\n"),
            vec![Block::CodeBlock {
                language: Some("rust".into()),
                code: "fn main() {}".into()
            }]
        );
    }

    #[test]
    fn quote_nests() {
        assert_eq!(
            blocks("> a\n>\n> > b\n"),
            vec![Block::Quote(vec![
                para(vec![text("a")]),
                Block::Quote(vec![para(vec![text("b")])]),
            ])]
        );
    }

    #[test]
    fn quo_03_github_alerts() {
        for (name, kind) in [
            ("NOTE", AlertKind::Note),
            ("TIP", AlertKind::Tip),
            ("IMPORTANT", AlertKind::Important),
            ("WARNING", AlertKind::Warning),
            ("CAUTION", AlertKind::Caution),
        ] {
            let out = parse(&format!("> [!{name}]\n> Careful\n"));
            assert_eq!(
                out.value,
                vec![Block::Alert {
                    kind,
                    content: vec![para(vec![text("Careful")])]
                }]
            );
            assert!(out.warnings.is_empty());
        }
    }

    #[test]
    fn quo_04_unknown_alert_becomes_note() {
        let out = parse("> [!info]-\n> Hello\n");
        assert_eq!(
            out.value,
            vec![Block::Alert {
                kind: AlertKind::Note,
                content: vec![para(vec![text("Hello")])]
            }]
        );
        assert_eq!(out.warnings[0].id, "QUO-04");
        assert_eq!(out.warnings[0].location, Some(Location::Line(1)));
    }

    #[test]
    fn quo_04_bold_note_stays_a_quote() {
        let out = parse("> **Note**\n> Hello\n");
        assert!(matches!(out.value[0], Block::Quote(_)));
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn table_with_alignments() {
        let cell = |s: &str| vec![text(s)];
        assert_eq!(
            blocks("| a | b | c | d |\n|---|:--|:-:|--:|\n| 1 | 2 | 3 | 4 |\n"),
            vec![Block::Table(Table {
                alignments: vec![
                    Alignment::None,
                    Alignment::Left,
                    Alignment::Center,
                    Alignment::Right
                ],
                header: vec![cell("a"), cell("b"), cell("c"), cell("d")],
                rows: vec![vec![cell("1"), cell("2"), cell("3"), cell("4")]],
            })]
        );
    }

    #[test]
    fn table_cell_line_break() {
        let Block::Table(table) = &blocks("| a |\n|---|\n| x<br>y |\n")[0] else {
            panic!("expected a table");
        };
        assert_eq!(
            table.rows[0][0],
            vec![text("x"), Inline::LineBreak, text("y")]
        );
    }

    #[test]
    fn tbl_08_long_rows_keep_their_extra_cells() {
        let cell = |s: &str| vec![text(s)];
        let out = parse(
            "| A | B |\n|---|:-:|\n| x |\n| une cellule | deux | trois |\n| 1 | 2 | 3 | 4 |\n",
        );
        assert_eq!(
            out.value,
            vec![Block::Table(Table {
                alignments: vec![
                    Alignment::None,
                    Alignment::Center,
                    Alignment::None,
                    Alignment::None
                ],
                header: vec![cell("A"), cell("B"), vec![], vec![]],
                rows: vec![
                    vec![cell("x"), vec![], vec![], vec![]],
                    vec![cell("une cellule"), cell("deux"), cell("trois"), vec![]],
                    vec![cell("1"), cell("2"), cell("3"), cell("4")],
                ],
            })]
        );
        // One warning per table, at the first long row.
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(out.warnings[0].id, "TBL-08");
        assert_eq!(out.warnings[0].location, Some(Location::Line(4)));
    }

    #[test]
    fn tbl_08_extra_cells_are_inline_markdown() {
        let Block::Table(table) = &blocks("| A |\n|---|\n| a | `x \\| y` | **b** \\| c\n")[0]
        else {
            panic!("expected a table");
        };
        assert_eq!(
            table.rows[0],
            vec![
                vec![text("a")],
                vec![Inline::Code("x | y".into())],
                vec![Inline::Strong(vec![text("b")]), text(" | c")],
            ]
        );
    }

    #[test]
    fn tbl_08_extra_cells_in_a_quote_keep_their_warning_lines() {
        let out = parse("text\n\n> | A |\n> |---|\n> | a | <span>b</span> |\n");
        let Block::Quote(quote) = &out.value[1] else {
            panic!("expected a quote");
        };
        let Block::Table(table) = &quote[0] else {
            panic!("expected a table");
        };
        assert_eq!(table.rows[0], vec![vec![text("a")], vec![text("b")]]);
        let lines: Vec<_> = out.warnings.iter().map(|w| (w.id, &w.location)).collect();
        let line = Some(Location::Line(5));
        assert_eq!(
            lines,
            [("HTM-01", &line), ("HTM-01", &line), ("TBL-08", &line)]
        );
    }

    #[test]
    fn tbl_08_backslash_before_an_escaped_pipe_is_no_extra_cell() {
        let out = parse("| A | B |\n|---|---|\n| a \\\\| b | c |\n");
        let Block::Table(table) = &out.value[0] else {
            panic!("expected a table");
        };
        assert_eq!(table.rows[0].len(), 2);
        assert_eq!(table.header.len(), 2);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }

    #[test]
    fn tbl_03_split_row_follows_gfm() {
        assert_eq!(split_row("| a | b |"), ["a", "b"]);
        assert_eq!(split_row("a | b"), ["a", "b"]);
        assert_eq!(split_row("| a \\| b | |"), ["a \\| b", ""]);
        assert_eq!(split_row("| a \\\\| b |"), ["a \\\\| b"]);
        // A pipe splits cells even inside a code span.
        assert_eq!(split_row("| `x|y` |"), ["`x", "y`"]);
    }

    #[test]
    fn check_reports_file_lines() {
        let warnings = check("---\ntitle: T\n---\n| A |\n|---|\n| a | b |\n").expect("valid");
        assert_eq!(warnings[0].id, "TBL-08");
        assert_eq!(warnings[0].location, Some(Location::Line(6)));
    }

    #[test]
    fn brk_02_page_break_markers() {
        let expected = vec![Block::PageBreak];
        assert_eq!(blocks("<!-- pagebreak -->"), expected);
        assert_eq!(blocks("\\newpage"), expected);
    }

    #[test]
    fn toc_marker() {
        assert_eq!(blocks("<!-- toc -->"), vec![Block::Toc]);
    }

    #[test]
    fn htm_02_other_comment() {
        let out = parse("<!-- remember this -->\n\ntext <!-- inline --> more\n");
        assert_eq!(
            out.value,
            vec![
                Block::Comment("remember this".into()),
                para(vec![
                    text("text "),
                    Inline::Comment("inline".into()),
                    text(" more")
                ]),
            ]
        );
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn htm_01_inline_tags() {
        let src = "<u>a</u> H<sub>2</sub>O x<sup>2</sup> <kbd>Ctrl</kbd> l1<br>l2 <br/>";
        assert_eq!(
            blocks(src),
            vec![para(vec![
                Inline::Underline(vec![text("a")]),
                text(" H"),
                Inline::Subscript(vec![text("2")]),
                text("O x"),
                Inline::Superscript(vec![text("2")]),
                text(" "),
                Inline::Code("Ctrl".into()),
                text(" l1"),
                Inline::LineBreak,
                text("l2 "),
                Inline::LineBreak,
            ])]
        );
        assert!(warning_ids(src).is_empty());
    }

    #[test]
    fn htm_01_formatting_inside_underline() {
        assert_eq!(
            blocks("<u>a **b**</u>"),
            vec![para(vec![Inline::Underline(vec![
                text("a "),
                Inline::Strong(vec![text("b")])
            ])])]
        );
    }

    #[test]
    fn inl_04_fallback_tags_are_formatting() {
        let src = "a<strong>\"b\"</strong>c <em>(d)</em> <del>e</del>";
        assert_eq!(
            blocks(src),
            vec![para(vec![
                text("a"),
                Inline::Strong(vec![text("\"b\"")]),
                text("c "),
                Inline::Emphasis(vec![text("(d)")]),
                text(" "),
                Inline::Strikethrough(vec![text("e")]),
            ])]
        );
        assert!(warning_ids(src).is_empty());
    }

    #[test]
    fn lst_10_empty_comment_separates_lists() {
        let item = |s: &str| item(None, vec![para(vec![text(s)])]);
        let list = |s: &str| {
            Block::List(List {
                kind: ListKind::Bullet,
                items: vec![item(s)],
            })
        };
        assert_eq!(
            blocks("- a\n\n<!-- -->\n\n- b\n"),
            vec![list("a"), list("b")]
        );
    }

    #[test]
    fn htm_01_unsupported_inline_tag_keeps_text() {
        let src = "a <span>b</span> c";
        assert_eq!(blocks(src), vec![para(vec![text("a b c")])]);
        assert_eq!(warning_ids(src), ["HTM-01", "HTM-01"]);
    }

    #[test]
    fn htm_01_unclosed_tag_keeps_text() {
        let out = parse("a <u>b");
        assert_eq!(out.value, vec![para(vec![text("a b")])]);
        assert_eq!(out.warnings[0].id, "HTM-01");
    }

    #[test]
    fn htm_01_html_block_keeps_text() {
        let out = parse("<details>\n<summary>More</summary>\n</details>\n");
        assert_eq!(out.value, vec![para(vec![text("More")])]);
        assert_eq!(out.warnings[0].id, "HTM-01");
        assert_eq!(out.warnings[0].location, Some(Location::Line(1)));
    }

    #[test]
    fn lnk_04_reference_links_and_autolinks() {
        let link = |url: &str, title: Option<&str>, content: &str| Inline::Link {
            url: url.into(),
            title: title.map(Into::into),
            content: vec![text(content)],
        };
        assert_eq!(
            blocks(
                "[ref][a] <https://b.example> https://c.example\n\n[a]: https://a.example \"T\"\n"
            ),
            vec![para(vec![
                link("https://a.example", Some("T"), "ref"),
                text(" "),
                link("https://b.example", None, "https://b.example"),
                text(" "),
                link("https://c.example", None, "https://c.example"),
            ])]
        );
    }

    #[test]
    fn inline_link_keeps_formatting_and_internal_anchor() {
        assert_eq!(
            blocks("[**x**](#intro)"),
            vec![para(vec![Inline::Link {
                url: "#intro".into(),
                title: None,
                content: vec![Inline::Strong(vec![text("x")])],
            }])]
        );
    }

    #[test]
    fn image() {
        assert_eq!(
            blocks("![alt *text*](a.png \"Title\")"),
            vec![para(vec![Inline::Image {
                src: "a.png".into(),
                alt: "alt text".into(),
                title: Some("Title".into()),
            }])]
        );
    }

    #[test]
    fn footnote_is_inlined_at_its_reference() {
        assert_eq!(
            blocks("Text[^n].\n\n[^n]: The note.\n"),
            vec![para(vec![
                text("Text"),
                Inline::Footnote(vec![para(vec![text("The note.")])]),
                text("."),
            ])]
        );
    }

    #[test]
    fn ftn_01_footnote_cycle_is_cut_with_warning() {
        let out = parse("x[^1]\n\n[^1]: self[^1]\n");
        assert_eq!(
            out.value,
            vec![para(vec![
                text("x"),
                Inline::Footnote(vec![para(vec![text("self")])])
            ])]
        );
        assert_eq!(warning_ids("x[^1]\n\n[^1]: self[^1]\n"), ["FTN-01"]);
        assert_eq!(out.warnings[0].location, Some(Location::Line(3)));
    }

    #[test]
    fn ftn_02_unreferenced_footnote_is_dropped_with_warning() {
        let out = parse("text\n\n[^a]: unused\n");
        assert_eq!(out.value, vec![para(vec![text("text")])]);
        assert_eq!(out.warnings[0].id, "FTN-02");
        assert_eq!(out.warnings[0].location, Some(Location::Line(3)));
    }

    #[test]
    fn quo_04_custom_alert_title_becomes_bold_paragraph() {
        let out = parse("> [!NOTE] Custom title\n> Body\n");
        assert_eq!(
            out.value,
            vec![Block::Alert {
                kind: AlertKind::Note,
                content: vec![
                    para(vec![Inline::Strong(vec![text("Custom title")])]),
                    para(vec![text("Body")]),
                ]
            }]
        );
        assert_eq!(out.warnings[0].id, "QUO-04");
    }

    #[test]
    fn inl_09_formatting_inside_kbd_is_dropped() {
        let out = parse("<kbd>**Ctrl**</kbd>");
        assert_eq!(out.value, vec![para(vec![Inline::Code("Ctrl".into())])]);
        assert_eq!(out.warnings[0].id, "INL-09");
    }

    #[test]
    fn htm_02_comment_followed_by_text_in_one_html_block() {
        let out = parse("<!-- pagebreak -->\n<div>text</div>\n");
        assert_eq!(out.value, vec![Block::PageBreak, para(vec![text("text")])]);
        assert_eq!(out.warnings[0].id, "HTM-01");
    }

    #[test]
    fn brk_02_inline_page_break_marker_warns() {
        let out = parse("text <!-- pagebreak -->\n");
        assert_eq!(
            out.value,
            vec![para(vec![
                text("text "),
                Inline::Comment("pagebreak".into())
            ])]
        );
        assert_eq!(out.warnings[0].id, "BRK-02");
    }

    #[test]
    fn math_stays_text() {
        assert_eq!(blocks("$x$"), vec![para(vec![text("$x$")])]);
    }

    #[test]
    fn warnings_carry_lines() {
        let out = parse("a\n\nb <span>c</span>\n");
        assert_eq!(out.warnings[0].location, Some(Location::Line(3)));
    }

    #[test]
    fn fld_02_leading_link_list() {
        for title in ["Table of contents", "Sommaire"] {
            let src = format!("# Doc\n\n## {title}\n\n- [A](#a)\n- [B](#b)\n\n## A\n");
            assert_eq!(lint_ids(&src), ["FLD-02"], "{title}");
        }
        assert!(lint_ids("# Doc\n\n## Notes\n\n- [A](#a)\n").is_empty());
        assert!(lint_ids("# Doc\n\ntext\n\n## Sommaire\n\n- [A](#a)\n").is_empty());
        assert!(lint_ids("## Sommaire\n\n- plain\n").is_empty());
    }

    #[test]
    fn hdg_04_manual_number() {
        assert_eq!(lint_ids("## 1.2 Scope\n"), ["HDG-04"]);
        assert_eq!(lint_ids("# 1. Intro\n"), ["HDG-04"]);
        assert!(lint_ids("# 2024 results\n").is_empty());
        assert!(lint_ids("# Scope 1.2\n").is_empty());
    }

    #[test]
    fn lnk_08_relative_md_link() {
        assert_eq!(
            lint_ids("[x](other.md) [y](docs/b.md#sec) [z](c.markdown)"),
            ["LNK-08", "LNK-08", "LNK-08"]
        );
        assert!(
            lint_ids("[x](https://a.example/b.md) [y](#a) [z](b.pdf) [m](mailto:a@b.c)").is_empty()
        );
    }

    #[test]
    fn img_08_remote_image() {
        assert_eq!(lint_ids("![a](https://a.example/x.png)"), ["IMG-08"]);
        assert_eq!(lint_ids("![a](ftp://a.example/x.png)"), ["IMG-08"]);
        assert_eq!(lint_ids("![a](//a.example/x.png)"), ["IMG-08"]);
        assert!(lint_ids("![a](x.png)").is_empty());
    }

    #[test]
    fn lint_reports_lines() {
        let warnings = lint("ok\n\n## 1. Intro\n");
        assert_eq!(warnings[0].location, Some(Location::Line(3)));
    }
}
