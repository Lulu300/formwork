//! The comrak tree of a body as the blocks and inlines of the model.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use comrak::Arena;
use comrak::arena_tree::NodeEdge;
use comrak::nodes::{AstNode, NodeValue, Sourcepos, TableAlignment};
use formwork_core::message::Text;
use formwork_core::warning::Location;
use formwork_core::{Output, Warning, message};

use super::tags::{PAIRED_TAGS, TagStack, paired_tags, strip_tags, tag_name};
use super::{MAX_DEPTH, SourceNode, code_text, line_of, parse_tree, plain_text, script_scheme};
use crate::html_table;
use crate::math::Display;
use crate::model::{AlertKind, Alignment, Block, Cell, Inline, List, ListItem, ListKind, Table};

/// The top-level nodes of `root`, the tree [`parse_tree`] gives for `body`, with their
/// blocks and source ranges.
pub(super) fn convert<'a>(
    arena: &'a Arena<'a>,
    root: &'a AstNode<'a>,
    body: &'a str,
    math: bool,
) -> Output<Vec<SourceNode>> {
    let (footnotes, warnings) = footnote_definitions(root);
    let mut converter = Converter {
        arena,
        math,
        lines: body.lines().collect(),
        warnings,
        footnotes,
        open_footnotes: Vec::new(),
        referenced_footnotes: HashSet::new(),
        footnote_budget: root.descendants().count() + FOOTNOTE_SLACK,
        table_room: html_table::Room::DOCUMENT,
        footnotes_cut: false,
        quote_depth: 0,
        quotes_flattened: false,
        list_depth: 0,
        lists_flattened: false,
        line_offset: 0,
    };
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(body.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let value = root
        .children()
        .map(|node| {
            let mut blocks = Vec::new();
            converter.block(node, &mut blocks);
            let data = node.data.borrow();
            SourceNode {
                range: line_range(body, &line_starts, data.sourcepos),
                blocks,
                footnote: match &data.value {
                    NodeValue::FootnoteDefinition(def) => Some(def.name.clone()),
                    _ => None,
                },
            }
        })
        .collect();
    converter.warn_unreferenced_footnotes();
    Output {
        value,
        warnings: converter.warnings,
    }
}

/// The deepest nesting of footnotes inside footnotes: deeper references are cut (FTN-01).
const MAX_FOOTNOTE_DEPTH: usize = 16;

/// The footnote nodes a document may expand beyond its own node count, for the footnotes
/// it references more than once: further references are cut (FTN-01).
pub(crate) const FOOTNOTE_SLACK: usize = 10_000;

/// The footnote definitions of `root` by label. A label defined again replaces its
/// earlier definition, which is dropped with a warning (FTN-02).
fn footnote_definitions<'a>(
    root: &'a AstNode<'a>,
) -> (HashMap<String, &'a AstNode<'a>>, Vec<Warning>) {
    let mut definitions = HashMap::new();
    let mut warnings = Vec::new();
    for node in root.descendants() {
        if let NodeValue::FootnoteDefinition(def) = &node.data.borrow().value
            && let Some(earlier) = definitions.insert(def.name.clone(), node)
        {
            let text = message::ftn_02_duplicate(&def.name);
            warnings.push(Warning::new(text).at(line_of(earlier)));
        }
    }
    (definitions, warnings)
}

/// The byte range of the whole lines a node spans, without trailing white space.
fn line_range(body: &str, line_starts: &[usize], position: Sourcepos) -> Range<usize> {
    let start_of = |line: usize| line_starts.get(line.saturating_sub(1)).copied();
    let start = start_of(position.start.line).unwrap_or(body.len());
    let end = start_of(position.end.line + 1).map_or(body.len(), |next| next.max(start));
    start..start + body[start..end].trim_end().len()
}

/// Walks the comrak tree and builds the model, collecting warnings.
struct Converter<'a> {
    /// The arena of the parsed document, to parse the cells comrak drops (TBL-08).
    arena: &'a Arena<'a>,
    /// Whether math is read (MTH-01).
    math: bool,
    /// Source lines of the document.
    lines: Vec<&'a str>,
    warnings: Vec<Warning>,
    /// Footnote definitions by label, inlined where they are referenced.
    footnotes: HashMap<String, &'a AstNode<'a>>,
    /// Footnotes being converted, to stop self-referencing definitions.
    open_footnotes: Vec<String>,
    /// Labels of the footnotes referenced so far.
    referenced_footnotes: HashSet<String>,
    /// The footnote nodes the document may still expand, so that footnotes referenced
    /// over and over inside footnotes cannot exhaust memory (FTN-01).
    footnote_budget: usize,
    /// What its HTML tables may still add to what they hold (TBL-09).
    table_room: html_table::Room,
    /// Whether a reference was cut for the depth or the budget, which warns once.
    footnotes_cut: bool,
    /// The quotes and alerts being converted around the current block.
    quote_depth: usize,
    /// Whether quotes past `MAX_DEPTH` were flattened, which warns once (QUO-01).
    quotes_flattened: bool,
    /// The lists being converted around the current block.
    list_depth: usize,
    /// Whether lists past `MAX_DEPTH` were flattened, which warns once (LST-03).
    lists_flattened: bool,
    /// Added to the lines of the inline nodes: the cells comrak drops are parsed on their
    /// own (TBL-08), and their warnings give their line in the document.
    line_offset: usize,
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
                if let Some(latex) = display_math(node) {
                    self.check_formula(&latex, Display::Block, line_of(node));
                    out.push(Block::Math(latex));
                    return;
                }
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
            NodeValue::CodeBlock(code) => {
                let text = code_text(&code.literal);
                let language = code.info.split_whitespace().next().map(str::to_string);
                // A `math` fence is display math (MTH-02).
                if self.math && language.as_deref() == Some("math") {
                    self.check_formula(&text, Display::Block, line_of(node));
                    out.push(Block::Math(text));
                    return;
                }
                out.push(Block::CodeBlock {
                    language,
                    code: text,
                });
            }
            NodeValue::List(_) if self.is_too_deep(node) => self.flatten(node, out),
            NodeValue::List(list) => out.push(Block::List(List {
                kind: match list.list_type {
                    comrak::nodes::ListType::Bullet => ListKind::Bullet,
                    comrak::nodes::ListType::Ordered => ListKind::Ordered {
                        start: u32::try_from(list.start).unwrap_or(1),
                    },
                },
                items: self.items(node),
            })),
            NodeValue::BlockQuote => out.push(Block::Quote(self.quoted(node))),
            NodeValue::Callout(callout) => {
                let kind = self.alert_kind(&callout.callout_type, line_of(node));
                out.push(Block::Alert {
                    kind,
                    content: self.quoted(node),
                });
            }
            // A custom title becomes a bold first paragraph.
            NodeValue::CalloutTitle => {
                self.warnings
                    .push(Warning::new(message::quo_04_custom_title()).at(line_of(node)));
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

    /// Converts the items of a list.
    fn items(&mut self, list: &'a AstNode<'a>) -> Vec<ListItem> {
        self.list_depth += 1;
        let items = list
            .children()
            .map(|item| ListItem {
                task: match &item.data.borrow().value {
                    NodeValue::TaskItem(task) => Some(task.symbol.is_some()),
                    _ => None,
                },
                content: self.blocks(item),
            })
            .collect();
        self.list_depth -= 1;
        items
    }

    /// Converts the children of a quote or an alert. Past `MAX_DEPTH` nested quotes, the
    /// quotes and alerts inside are flattened into it (QUO-01).
    fn quoted(&mut self, node: &'a AstNode<'a>) -> Vec<Block> {
        if self.is_too_deep(node) {
            let mut out = Vec::new();
            self.flatten(node, &mut out);
            return out;
        }
        self.quote_depth += 1;
        let blocks = self.blocks(node);
        self.quote_depth -= 1;
        blocks
    }

    /// Whether `node` is a quote, an alert or a list inside `MAX_DEPTH` others, which
    /// [`Self::flatten`] then converts, or an item of such a list. Warns the first time
    /// for quotes and for lists (QUO-01, LST-03).
    fn is_too_deep(&mut self, node: &'a AstNode<'a>) -> bool {
        let (depth, flattened, text) = match node.data.borrow().value {
            NodeValue::BlockQuote | NodeValue::Callout(_) => (
                self.quote_depth,
                &mut self.quotes_flattened,
                message::quo_01_nested(),
            ),
            NodeValue::List(_) => (
                self.list_depth,
                &mut self.lists_flattened,
                message::lst_03_flattened(MAX_DEPTH),
            ),
            NodeValue::Item(_) | NodeValue::TaskItem(_) => return self.list_depth >= MAX_DEPTH,
            _ => return false,
        };
        if depth < MAX_DEPTH {
            return false;
        }
        if !*flattened {
            *flattened = true;
            self.warnings.push(Warning::new(text).at(line_of(node)));
        }
        true
    }

    /// Converts the blocks inside `node`, those of the quotes and lists in it that are too
    /// deep included, without recursion: comrak nests quotes and lists without limit.
    fn flatten(&mut self, node: &'a AstNode<'a>, out: &mut Vec<Block>) {
        let mut pending: Vec<_> = node.reverse_children().collect();
        while let Some(child) = pending.pop() {
            if self.is_too_deep(child) {
                pending.extend(child.reverse_children());
            } else {
                self.block(child, out);
            }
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
            self.warnings
                .push(Warning::new(message::tbl_08_extra_cells(columns)).at(line));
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
    /// as it reads any cell. That row is on line 3; its warnings give `line`.
    fn parse_cells(&mut self, cells: &[&str], line: usize) -> Vec<Cell> {
        let source = format!(
            "{}|\n{}|\n| {} |\n",
            "| x ".repeat(cells.len()),
            "| - ".repeat(cells.len()),
            cells.join(" | "),
        );
        let root = parse_tree(self.arena, &source, self.math);
        let body_row = root
            .descendants()
            .find(|node| matches!(node.data.borrow().value, NodeValue::TableRow(false)));
        let outer = std::mem::replace(&mut self.line_offset, line.saturating_sub(3));
        let cells = body_row.map_or_else(Vec::new, |row| {
            row.children().map(|cell| self.inlines(cell)).collect()
        });
        self.line_offset = outer;
        cells
    }

    /// Maps an HTML block: comments before a table or a text become markers, a table
    /// becomes its canonical HTML (TBL-09), other HTML keeps its text (HTM-01).
    fn html_block(&mut self, literal: &str, line: Location, out: &mut Vec<Block>) {
        let mut rest = literal.trim();
        while !rest.is_empty() {
            if let Some((comment, after)) = rest
                .strip_prefix("<!--")
                .and_then(|rest| rest.split_once("-->"))
            {
                out.extend(comment_block(comment.trim()));
                rest = after.trim_start();
                continue;
            }
            let Some(table) = html_table::parse(rest, &mut self.table_room) else {
                break;
            };
            for text in table.warnings {
                self.warnings.push(Warning::new(text).at(line.clone()));
            }
            out.push(Block::Html(table.table.into_html()));
            if !table.stray.is_empty() {
                self.warnings
                    .push(Warning::new(message::htm_01_html()).at(line.clone()));
                out.push(Block::Paragraph(table.stray));
            }
            rest = table.rest.trim_start();
        }
        if rest.is_empty() {
            return;
        }
        self.warnings
            .push(Warning::new(message::htm_01_html()).at(line));
        let text = strip_tags(rest);
        let text = text.trim();
        if !text.is_empty() {
            out.push(Block::Paragraph(vec![Inline::Text(text.to_string())]));
        }
    }

    /// Where an inline node is in the document.
    fn inline_line(&self, node: &AstNode) -> Location {
        Location::Line(node.data.borrow().sourcepos.start.line + self.line_offset)
    }

    /// Converts the children of an inline container, pairing the start and end tags
    /// of `PAIRED_TAGS`.
    fn inlines(&mut self, parent: &'a AstNode<'a>) -> Vec<Inline> {
        let mut scope = InlineScope {
            tags: TagStack::new(&PAIRED_TAGS),
            paired: paired_tags(parent).into_iter(),
        };
        self.walk(parent, &mut scope);
        let (root, warnings) = scope.tags.finish();
        self.tag_warnings(warnings);
        root
    }

    /// Converts the children of `parent` into `scope`, without recursion: comrak nests
    /// emphasis without limit. Formatting and links open in the tags of `scope`, so that
    /// inline HTML may cross them.
    fn walk(&mut self, parent: &'a AstNode<'a>, scope: &mut InlineScope) {
        for edge in inline_edges(parent) {
            match edge {
                NodeEdge::Start(node) => self.inline(node, scope),
                NodeEdge::End(node) => {
                    if markdown_tag(&node.data.borrow().value).is_some() {
                        scope.tags.close_markdown();
                    }
                }
            }
        }
    }

    /// Converts the start of an inline node into `scope`.
    fn inline(&mut self, node: &'a AstNode<'a>, scope: &mut InlineScope) {
        let value = node.data.borrow().value.clone();
        if let Some((name, attributes)) = markdown_tag(&value) {
            scope
                .tags
                .open_markdown(name, attributes, self.inline_line(node));
            return;
        }
        let inline = match value {
            NodeValue::HtmlInline(html) => {
                self.html_inline(&html, self.inline_line(node), scope);
                return;
            }
            NodeValue::Text(text) => Inline::Text(text.to_string()),
            NodeValue::SoftBreak => Inline::Text(" ".to_string()),
            NodeValue::LineBreak => Inline::LineBreak,
            NodeValue::Code(code) => Inline::Code(code.literal),
            // A link that runs code keeps its text only, which the walk reads next.
            NodeValue::Link(link) => {
                if let Some(scheme) = script_scheme(&link.url) {
                    let text = message::lnk_10_script_link(&scheme);
                    self.warnings
                        .push(Warning::new(text).at(self.inline_line(node)));
                }
                return;
            }
            NodeValue::Image(image) => Inline::Image {
                src: image.url,
                alt: plain_text(node),
                title: Some(image.title).filter(|title| !title.is_empty()),
            },
            NodeValue::FootnoteReference(reference) => {
                match self.footnote(&reference.name, self.inline_line(node)) {
                    Some(footnote) => footnote,
                    None => return,
                }
            }
            NodeValue::Math(math) => {
                let latex = math_literal(&math.literal);
                self.check_formula(&latex, Display::Inline, self.inline_line(node));
                Inline::Math(latex)
            }
            _ => return,
        };
        scope.tags.push(inline);
    }

    /// Handles one inline HTML tag or comment.
    fn html_inline(&mut self, html: &str, line: Location, scope: &mut InlineScope) {
        let html = html.trim();
        if let Some(comment) = single_comment(html) {
            if comment.eq_ignore_ascii_case("pagebreak") {
                self.warnings
                    .push(Warning::new(message::brk_02_inline_marker()).at(line));
            }
            scope.tags.push(Inline::Comment(comment.to_string()));
            return;
        }
        let tag = tag_name(html);
        let tags = &mut scope.tags;
        let handled = match (tag.closing, tag.name.as_str()) {
            (false, "br") => {
                tags.push(Inline::LineBreak);
                true
            }
            // An empty element such as `<u/>` holds nothing.
            (false, name) if tags.pairs(name) && tag.empty => true,
            (closing, name) if tags.pairs(name) => {
                let paired = scope.paired.next().unwrap_or(false);
                match (closing, paired) {
                    (false, true) => {
                        tags.open(name, Vec::new(), line.clone());
                        true
                    }
                    (false, false) => {
                        let text = message::htm_01_unclosed(name);
                        self.warnings.push(Warning::new(text).at(line.clone()));
                        true
                    }
                    (true, paired) => paired && tags.close(name),
                }
            }
            _ => false,
        };
        let warnings = scope.tags.take_warnings();
        self.tag_warnings(warnings);
        if !handled {
            self.warnings
                .push(Warning::new(message::htm_01_tag(html)).at(line));
        }
    }

    /// Adds the warnings of a [`TagStack`], at the line of their tag.
    fn tag_warnings(&mut self, warnings: Vec<(Text, Location)>) {
        for (text, line) in warnings {
            self.warnings.push(Warning::new(text).at(line));
        }
    }

    /// Warns, at its line, about a formula that cannot become a Word equation: the
    /// writer keeps it as code (MTH-02).
    fn check_formula(&mut self, latex: &str, display: Display, line: Location) {
        if crate::math::to_omml(latex, display).is_err() {
            let text = message::mth_02_refused(crate::math::shown(latex));
            self.warnings.push(Warning::new(text).at(line));
        }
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
                self.warnings
                    .push(Warning::new(message::quo_04_unknown_type(name)).at(line));
                AlertKind::Note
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
            self.warnings
                .push(Warning::new(message::ftn_02_unreferenced(name)).at(Location::Line(line)));
        }
    }

    /// Converts a footnote reference to a footnote holding its definition. A reference
    /// that closes a cycle is cut, and so is one past the depth or the budget of the
    /// footnotes inside footnotes (FTN-01).
    fn footnote(&mut self, name: &str, line: Location) -> Option<Inline> {
        let definition = *self.footnotes.get(name)?;
        self.referenced_footnotes.insert(name.to_string());
        if self.open_footnotes.iter().any(|open| open == name) {
            self.warnings
                .push(Warning::new(message::ftn_01_self_reference(name)).at(line));
            return None;
        }
        let size = definition.descendants().count();
        if self.open_footnotes.len() >= MAX_FOOTNOTE_DEPTH || size > self.footnote_budget {
            if !self.footnotes_cut {
                self.footnotes_cut = true;
                self.warnings
                    .push(Warning::new(message::ftn_01_cut(name)).at(line));
            }
            return None;
        }
        self.footnote_budget -= size;
        self.open_footnotes.push(name.to_string());
        let content = self.blocks(definition);
        self.open_footnotes.pop();
        Some(Inline::Footnote(content))
    }
}

/// The open tags of an inline container, and whether each of its paired HTML tags, in
/// source order, has a partner.
struct InlineScope {
    tags: TagStack<Location>,
    paired: std::vec::IntoIter<bool>,
}

/// The HTML tag that Markdown formatting or a link reads as, with its attributes. `None`
/// for other nodes, and for a link that runs code (LNK-10).
fn markdown_tag(value: &NodeValue) -> Option<(&'static str, Vec<(String, String)>)> {
    match value {
        NodeValue::Emph => Some(("em", Vec::new())),
        NodeValue::Strong => Some(("strong", Vec::new())),
        NodeValue::Strikethrough => Some(("del", Vec::new())),
        NodeValue::Link(link) if script_scheme(&link.url).is_none() => {
            let mut attributes = vec![("href".to_owned(), link.url.clone())];
            if !link.title.is_empty() {
                attributes.push(("title".to_owned(), link.title.clone()));
            }
            Some(("a", attributes))
        }
        _ => None,
    }
}

/// The start and end edges of the inline nodes inside `parent`, in source order, without
/// recursion. An image gives its start only: its alt text is read whole.
pub(super) fn inline_edges<'a>(
    parent: &'a AstNode<'a>,
) -> impl Iterator<Item = NodeEdge<&'a AstNode<'a>>> {
    let mut image: Option<&'a AstNode<'a>> = None;
    parent.traverse().filter(move |edge| {
        let (NodeEdge::Start(node) | NodeEdge::End(node)) = *edge;
        if std::ptr::eq(node, parent) {
            return false;
        }
        if let Some(open) = image {
            if std::ptr::eq(open, node) {
                image = None;
            }
            return false;
        }
        if matches!(edge, NodeEdge::Start(_))
            && matches!(node.data.borrow().value, NodeValue::Image(_))
        {
            image = Some(node);
        }
        true
    })
}

/// The raw cells of a table row, split as comrak and GFM do: on each `|` not right after
/// a `\`, code spans included (TBL-03). `\\|` is an escaped pipe too. The outer pipes
/// are optional and cells are trimmed; `\|` stays in the cell text.
pub(super) fn split_row(row: &str) -> Vec<&str> {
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

/// The LaTeX of a formula as comrak gives it, CRLF line endings read as LF (ENC-02).
/// Inside inline math, comrak writes a line end as a space, after the `\r` it keeps.
pub(super) fn math_literal(literal: &str) -> String {
    literal.replace("\r\n", "\n").replace("\r ", " ")
}

/// The LaTeX of a paragraph that holds one display formula `$$…$$` and nothing else but
/// white space (MTH-02).
fn display_math<'a>(paragraph: &'a AstNode<'a>) -> Option<String> {
    let mut latex = None;
    for child in paragraph.children() {
        match &child.data.borrow().value {
            NodeValue::Math(math) if math.display_math && latex.is_none() => {
                latex = Some(math_literal(math.literal.trim()));
            }
            NodeValue::Text(text) if text.trim().is_empty() => {}
            NodeValue::SoftBreak => {}
            _ => return None,
        }
    }
    latex
}

/// Whether a paragraph is only `\newpage` (BRK-02).
fn is_newpage(content: &[Inline]) -> bool {
    matches!(content, [Inline::Text(text)] if text.trim() == "\\newpage")
}

/// The block an HTML comment gives. `None` for an empty one, which only keeps adjacent
/// lists apart (LST-10).
fn comment_block(comment: &str) -> Option<Block> {
    if comment.is_empty() {
        None
    } else if comment.eq_ignore_ascii_case("pagebreak") {
        Some(Block::PageBreak)
    } else if comment.eq_ignore_ascii_case("toc") {
        Some(Block::Toc)
    } else {
        Some(Block::Comment(comment.to_string()))
    }
}

/// The text of an HTML comment, trimmed, when `html` is exactly one comment.
pub(super) fn single_comment(html: &str) -> Option<&str> {
    let inner = html.strip_prefix("<!--")?.strip_suffix("-->")?;
    (!inner.contains("-->")).then(|| inner.trim())
}
