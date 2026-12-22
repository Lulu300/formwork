//! Markdown → document model, with comrak (WP-03).
//!
//! Also holds the Markdown lint behind `formwork check`.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use comrak::arena_tree::NodeEdge;
use comrak::nodes::{AstNode, LineColumn, NodeValue, Sourcepos, TableAlignment};
use comrak::{Arena, Options, parse_document};
use formwork_core::diagram::DiagramRenderer;
use formwork_core::message::Text;
use formwork_core::warning::Location;
use formwork_core::{Error, Output, Warning, message};

use crate::model::{
    AlertKind, Alignment, Block, Cell, Inline, List, ListItem, ListKind, Table, push_inline,
};

use crate::PreparedMarkdown;
use crate::html_table;
use crate::math::Display;

/// Parses a Markdown body, without front matter, into the document model, math on
/// (MTH-01).
///
/// Warning lines are relative to `body`.
pub fn parse(body: &str) -> Output<Vec<Block>> {
    parse_with_math(body, true)
}

/// Parses a Markdown body as [`parse`] does, with math on or off (MTH-01).
pub(crate) fn parse_with_math(body: &str, math: bool) -> Output<Vec<Block>> {
    blocks_of(parse_sourced(body, math))
}

/// The blocks of the top-level nodes, in order.
fn blocks_of(nodes: Output<Vec<SourceNode>>) -> Output<Vec<Block>> {
    let Output { value, warnings } = nodes;
    Output {
        value: value.into_iter().flat_map(|node| node.blocks).collect(),
        warnings,
    }
}

/// A top-level node of a Markdown body: the blocks it gives and where its text is,
/// for source reuse (SPEC §8).
pub(crate) struct SourceNode {
    /// Byte range of the node's whole lines in the body, without trailing white space.
    pub(crate) range: Range<usize>,
    /// The blocks the node gives. Definitions and empty comments give none.
    pub(crate) blocks: Vec<Block>,
    /// The label of a footnote definition, without `^`.
    pub(crate) footnote: Option<String>,
}

/// Parses a Markdown body as [`parse`] does, keeping the blocks of each top-level node
/// together with the node's source text range.
pub(crate) fn parse_sourced(body: &str, math: bool) -> Output<Vec<SourceNode>> {
    let arena = Arena::new();
    let root = parse_tree(&arena, body, math);
    convert(&arena, root, body, math)
}

/// The top-level nodes of `root`, the tree [`parse_tree`] gives for `body`, with their
/// blocks and source ranges.
fn convert<'a>(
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
const FOOTNOTE_SLACK: usize = 10_000;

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

/// What the lint reads from the tree of a body besides its blocks: the warnings of
/// [`lint_leading_toc`] and the Mermaid fences, so that a document parsed once serves the
/// lint and the conversion. Lines are relative to the body.
#[derive(Debug, Clone)]
pub(crate) struct Lint {
    pub warnings: Vec<Warning>,
    pub fences: Vec<(String, Location)>,
}

/// [`parse_with_math`], with what the lint reads from the same tree.
pub(crate) fn parse_linted(body: &str, math: bool) -> (Output<Vec<Block>>, Lint) {
    let arena = Arena::new();
    let root = parse_tree(&arena, body, math);
    let parsed = blocks_of(convert(&arena, root, body, math));
    let mut warnings = Vec::new();
    lint_leading_toc(root, &mut warnings);
    let lint = Lint {
        warnings,
        fences: mermaid_fences(root),
    };
    (parsed, lint)
}

/// Lints Markdown, front matter included, against the pitfalls (`formwork check`).
///
/// Reports the front matter warnings, the parse warnings and the lint warnings,
/// with lines relative to the whole file, then the diagrams `diagrams` refuses (MER-02).
/// `options` are those of the profile variant the document converts with; the front
/// matter's `formwork:` options win over them, as in a conversion. Math is read and
/// diagrams are drawn unless they turn them off (MTH-01, MER-01).
pub fn check(
    markdown: &str,
    options: &formwork_core::profile::Options,
    diagrams: &dyn DiagramRenderer,
) -> Result<Vec<Warning>, Error> {
    PreparedMarkdown::for_check(markdown, options)?.check(diagrams)
}

/// The diagrams `diagrams` refuses in `blocks`, each at the line of its fence in
/// `fences`, taken in order (MER-02).
pub(crate) fn refused_diagrams(
    blocks: &[Block],
    mut fences: Vec<(String, Location)>,
    diagrams: &dyn DiagramRenderer,
) -> Vec<Warning> {
    crate::diagram::check(blocks, diagrams)
        .into_iter()
        .map(
            |(source, warning)| match fences.iter().position(|(code, _)| code == source) {
                Some(at) => warning.at(fences.remove(at).1),
                None => warning,
            },
        )
        .collect()
}

/// The code of each ```` ```mermaid ```` fence of a body's tree, as the model holds it,
/// with its line, in source order.
fn mermaid_fences<'a>(root: &'a AstNode<'a>) -> Vec<(String, Location)> {
    root.descendants()
        .filter_map(|node| match &node.data.borrow().value {
            NodeValue::CodeBlock(code)
                if code.info.split_whitespace().next() == Some(crate::diagram::LANGUAGE) =>
            {
                Some((code_text(&code.literal), line_of(node)))
            }
            _ => None,
        })
        .collect()
}

/// The code of a code block as the model holds it: CRLF lines as LF ones (ENC-02), without
/// the last line end.
fn code_text(literal: &str) -> String {
    let literal = literal.replace("\r\n", "\n");
    literal.strip_suffix('\n').unwrap_or(&literal).to_string()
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

/// Parses Markdown with the Formwork options, math on or off (MTH-01).
///
/// With math on, comrak reads `$…$` with Pandoc's rules. Formwork adds its own, so that
/// amounts stay text: an inline `$…$` is text when its opening `$` comes right after a
/// letter or a digit (`12 M$`, `US$`, `5$`) or right before closing punctuation or a
/// slash (`.,;:!?)»/`, as in `7 $),` or `5 $/mois`), or when its closing `$` comes right
/// before a letter or a digit. It is text too with a Unicode space, such as a no-break
/// space, inside either `$`: Pandoc's rule, which comrak applies to ASCII spaces only.
/// The opening `$` of the first such formula of each block is escaped and the text parsed
/// again, until none is left: the text between keeps its other inline Markdown, and a
/// later `$` may still open a formula. Escapes add no line, so lines stay right. When a
/// block or a table cell holds plain text, emphasis and links, the `$` that later rounds
/// would escape in it are found without parsing again ([`block_text_openers`]), so that a
/// block of many amounts takes one more round, not one per amount.
fn parse_tree<'a>(arena: &'a Arena<'a>, text: &str, math: bool) -> &'a AstNode<'a> {
    let mut text = Cow::Borrowed(text);
    loop {
        let root = parse_document(arena, &text, &options(math));
        let mut openers = Vec::new();
        // Without a `$` there is no formula to read as text.
        if math && text.contains('$') {
            for (open, block) in text_formulas(root, &text) {
                match block_text_openers(&text, block) {
                    Some(block) => openers.extend(block),
                    None => openers.push(open),
                }
            }
        }
        // The tree is in source order already; this keeps the one-pass escape safe.
        openers.sort_unstable();
        if openers.is_empty() {
            return root;
        }
        text = Cow::Owned(escape_at(&text, &openers));
    }
}

/// `text` with a backslash before each byte offset of `at`, which go up, in one pass.
fn escape_at(text: &str, at: &[usize]) -> String {
    let mut escaped = String::with_capacity(text.len() + at.len());
    let mut last = 0;
    for &at in at {
        escaped.push_str(&text[last..at]);
        escaped.push('\\');
        last = at;
    }
    escaped.push_str(&text[last..]);
    escaped
}

/// The byte offsets in `text` of the opening `$` of the first inline formula of each block
/// or table cell of `root` that [`parse_tree`] reads as text, each with its block. Only
/// the first: escaping it can pair the other `$` of its block differently (`x$^2$ and
/// ($x$)`). A formula whose position comrak gives wrong is left as it is.
fn text_formulas<'a>(root: &'a AstNode<'a>, text: &str) -> Vec<(usize, TextBlock)> {
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let offset = |at: LineColumn| {
        let start = line_starts.get(at.line.checked_sub(1)?)?;
        (start + at.column).checked_sub(1)
    };
    let mut cells = CellReader::default();
    let mut blocks = HashSet::new();
    root.descendants()
        .filter_map(|node| {
            let data = node.data.borrow();
            let NodeValue::Math(math) = &data.value else {
                return None;
            };
            if !math.dollar_math || math.display_math {
                return None;
            }
            // comrak places the inlines of a table cell as if its `\|` were `|`.
            let cell = match node
                .ancestors()
                .find(|n| matches!(n.data.borrow().value, NodeValue::TableCell))
            {
                Some(cell) => Some(offset(cell.data.borrow().sourcepos.start)?),
                None => None,
            };
            let mut at = |position: LineColumn| {
                let at = offset(position)?;
                Some(cell.map_or(at, |cell| cells.source(text, cell, at)))
            };
            let (open, close) = (at(data.sourcepos.start)?, at(data.sourcepos.end)?);
            // Never escape anything but an unescaped `$`, so that each round has fewer.
            if !is_dollar(text, open)
                || !is_dollar(text, close)
                || !reads_as_text(text, open, close)
            {
                return None;
            }
            let block = node.ancestors().find(|n| n.data.borrow().value.block())?;
            let position = block.data.borrow().sourcepos;
            let range = offset(position.start)?..offset(position.end)? + 1;
            let block_of = TextBlock {
                range,
                cell: cell.is_some(),
            };
            Some((block, open, block_of))
        })
        .filter(|(block, _, _)| blocks.insert(std::ptr::from_ref(*block)))
        .map(|(_, open, block)| (open, block))
        .collect()
}

/// Whether the inline formula from the `$` at `open` to the one at `close` of `text` is
/// text, by the rules of [`parse_tree`] (MTH-01).
pub(crate) fn reads_as_text(text: &str, open: usize, close: usize) -> bool {
    let before = text[..open].chars().next_back();
    let after = text[close + 1..].chars().next();
    let first = text[open + 1..].chars().next();
    let last = text[..close].chars().next_back();
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let is_space = |c: Option<char>| c.is_some_and(char::is_whitespace);
    // No formula starts with closing punctuation or a slash, which follow an amount
    // (`7 $),`, `5 $/mois`). `]` may start one: `$]0,1[$`.
    let follows_amount = first.is_some_and(|c| ".,;:!?)»/".contains(c));
    let amount = is_word(before) || follows_amount || is_word(after);
    amount || is_space(first) || is_space(last)
}

/// A block or a table cell holding inline formulas: its byte range in the text parsed.
struct TextBlock {
    range: Range<usize>,
    /// A table cell, where `\|` reads as `|`.
    cell: bool,
}

/// What a link that ends makes of the links around it: comrak reads no link inside a
/// link, so a `]` after it closes none of the `[` before it, until a new `[`.
#[derive(Clone, Copy, Default, PartialEq)]
enum LinkMade {
    #[default]
    No,
    Yes,
    /// A `[…]` that a reference definition may make a link.
    Maybe,
}

/// An open `[` or `![`, as comrak keeps it.
#[derive(Clone)]
struct Bracket {
    image: bool,
    /// Another bracket opened after it.
    bracket_after: bool,
}

/// Where the scan of [`block_text_openers`] is: the next special character, the open
/// brackets, and whether a link was just made.
#[derive(Clone, Default)]
struct Scan {
    next: usize,
    brackets: Vec<Bracket>,
    link_made: LinkMade,
}

/// The `$` the rounds of [`parse_tree`] escape in `block` of `text`, in the order they
/// escape them. `None` when the block holds anything but text, emphasis, links, images
/// and `\$` (and `\|` in a cell), which could take a `$` out of the pairing (a code span,
/// a tag, an autolink, `$$`, a reference definition or a full reference, a footnote, a
/// quote's `>`), or when a reference definition could change which brackets make a link:
/// the rounds parse it.
///
/// Reads the block as comrak does, from left to right. An opener is not followed by a
/// space, and its closer is the next `$` that no backslash escapes, unless that one
/// follows a space or comes before a digit; a `$` that opens nothing stays text. A formula
/// takes in the brackets it spans, and an inline link its destination and title. Escaping
/// a `$` lets the `$` before it, if it opened nothing, look further for its closer: the
/// scan goes back to it, unless a space follows it.
fn block_text_openers(text: &str, block: TextBlock) -> Option<Vec<usize>> {
    let TextBlock { range, cell } = block;
    if !holds_simple_text(text.get(range.clone())?, cell) {
        return None;
    }
    let bytes = text.as_bytes();
    let specials: Vec<usize> = range
        .clone()
        .filter(|&at| matches!(bytes[at], b'$' | b'[' | b']' | b'!'))
        .collect();
    let dollars: Vec<usize> = specials
        .iter()
        .copied()
        .filter(|&at| bytes[at] == b'$')
        .collect();
    let mut escaped: Vec<bool> = dollars
        .iter()
        .map(|&at| at > 0 && bytes[at - 1] == b'\\')
        .collect();
    let after = |at: usize| specials.partition_point(|&special| special < at);
    let mut scan = Scan::default();
    // The `$` tried as openers that opened nothing but still may, each with the scan as it
    // was there.
    let mut failed: Vec<Scan> = Vec::new();
    let mut openers = Vec::new();
    while let Some(&at) = specials.get(scan.next) {
        match bytes[at] {
            b'$' => {
                let index = dollars.partition_point(|&dollar| dollar < at);
                if escaped[index] {
                    scan.next += 1;
                    continue;
                }
                match closing_dollar(bytes, &dollars, &escaped, index) {
                    Some(close) if reads_as_text(text, at, close) => {
                        escaped[index] = true;
                        openers.push(at);
                        match failed.pop() {
                            Some(back) => scan = back,
                            None => scan.next += 1,
                        }
                    }
                    Some(close) => {
                        failed.clear();
                        scan.next = after(close + 1);
                    }
                    None => {
                        if is_space_at(bytes, at + 1) {
                            // It never opens a formula, whatever is escaped after it, so
                            // the `$` before it have nothing new to find either.
                            failed.clear();
                        } else {
                            failed.push(scan.clone());
                        }
                        scan.next += 1;
                    }
                }
            }
            b'[' => {
                scan.open_bracket(false);
                scan.next += 1;
            }
            b'!' => {
                scan.next += 1;
                if bytes.get(at + 1) == Some(&b'[') {
                    scan.open_bracket(true);
                    scan.next += 1;
                }
            }
            _ => {
                scan.next += 1;
                let Some(last) = scan.brackets.last().cloned() else {
                    continue;
                };
                if !last.image && scan.link_made != LinkMade::No {
                    if scan.link_made == LinkMade::Maybe {
                        return None;
                    }
                    scan.brackets.pop();
                    continue;
                }
                scan.brackets.pop();
                if let Some(end) = inline_link_end(bytes, at + 1, range.end) {
                    // comrak places what follows a destination or title on several lines
                    // wrong, which the rounds leave as it is.
                    if bytes[at + 1..end].iter().any(|&b| b == b'\n' || b == b'\r') {
                        return None;
                    }
                    if !last.image {
                        scan.link_made = LinkMade::Yes;
                    }
                    // A `$` in the destination or the title was the closer the `$` before
                    // it tried: no later escape changes what they opened.
                    let taken = dollars.partition_point(|&dollar| dollar < at)
                        ..dollars.partition_point(|&dollar| dollar < end);
                    if escaped[taken].contains(&false) {
                        failed.clear();
                    }
                    scan.next = after(end);
                } else if !last.image && !last.bracket_after {
                    // A shortcut reference, `[text]`, is a link if it is defined.
                    scan.link_made = LinkMade::Maybe;
                }
            }
        }
    }
    Some(openers)
}

/// Whether `content`, a block or a table `cell`, holds only what [`block_text_openers`]
/// reads by itself.
fn holds_simple_text(content: &str, cell: bool) -> bool {
    let escapes_only = content.match_indices('\\').all(|(at, _)| {
        let escaped = content[at + 1..].chars().next();
        escaped == Some('$') || (cell && escaped == Some('|'))
    });
    escapes_only
        && !content.contains(['`', '<', '>'])
        && !["www.", "://", "$$", "[^", "][", "]:"]
            .iter()
            .any(|syntax| content.contains(syntax))
}

/// Where the formula that `dollars[index]` opens in `bytes` closes, if it opens one:
/// `escaped` says which of the `dollars` a backslash escapes.
fn closing_dollar(
    bytes: &[u8],
    dollars: &[usize],
    escaped: &[bool],
    index: usize,
) -> Option<usize> {
    if is_space_at(bytes, dollars[index] + 1) {
        return None;
    }
    (index + 1..dollars.len())
        .find(|&next| !escaped[next])
        .map(|next| dollars[next])
        .filter(|&close| {
            !is_space_at(bytes, close - 1) && !bytes.get(close + 1).is_some_and(u8::is_ascii_digit)
        })
}

impl Scan {
    /// Opens a `[`, or a `![` when `image` is set.
    fn open_bracket(&mut self, image: bool) {
        if let Some(last) = self.brackets.last_mut() {
            last.bracket_after = true;
        }
        self.brackets.push(Bracket {
            image,
            bracket_after: false,
        });
        if !image {
            self.link_made = LinkMade::No;
        }
    }
}

/// Whether `bytes` hold comrak's white space at `at`.
fn is_space_at(bytes: &[u8], at: usize) -> bool {
    bytes.get(at).copied().is_some_and(is_comrak_space)
}

/// comrak's white space.
fn is_comrak_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Where the inline link destination and title that `bytes` hold at `at`, after a `]`,
/// end, as comrak reads them in a block that ends at `end`: past the `)`. `None` when no
/// `(…)` follows. Angle brackets and backslashes before anything but `$` or `|` are left
/// to the rounds.
fn inline_link_end(bytes: &[u8], at: usize, end: usize) -> Option<usize> {
    if at >= end || bytes[at] != b'(' {
        return None;
    }
    let spaces = |from: usize| {
        from + bytes[from..end]
            .iter()
            .take_while(|&&b| is_comrak_space(b))
            .count()
    };
    let url = spaces(at + 1);
    if url >= end {
        return None;
    }
    // The destination: up to a space, a control character or an unbalanced `)`.
    let mut url_end = url;
    let mut depth = 0;
    while url_end < end {
        match bytes[url_end] {
            b'\\' if url_end + 1 < end && bytes[url_end + 1].is_ascii_punctuation() => {
                url_end += 2;
                continue;
            }
            b'(' => {
                depth += 1;
                if depth > 32 {
                    return None;
                }
            }
            b')' if depth == 0 => break,
            b')' => depth -= 1,
            b if is_comrak_space(b) || (b.is_ascii_control() && b != 0) => {
                if url_end == url {
                    return None;
                }
                break;
            }
            _ => {}
        }
        url_end += 1;
    }
    if depth != 0 {
        return None;
    }
    let title = spaces(url_end);
    let title_end = match (title > url_end, bytes.get(title)) {
        // The title runs to its closing mark: no backslash can escape one here.
        (true, Some(&open @ (b'"' | b'\'' | b'('))) => {
            let close = if open == b'(' { b')' } else { open };
            match bytes[title + 1..end]
                .iter()
                .position(|&b| b == close || (open == b'(' && b == b'('))
            {
                Some(length) if bytes[title + 1 + length] == close => title + length + 2,
                _ => title,
            }
        }
        _ => title,
    };
    let last = spaces(title_end);
    (last < end && bytes[last] == b')').then_some(last + 1)
}

/// Finds where the bytes of table cells are in the source text, where a `|` of a cell is
/// written `\|`. It goes on from the byte it found last, so that asking for the bytes of a
/// cell in order reads the cell once.
#[derive(Default)]
struct CellReader {
    /// Where the cell starts.
    cell: usize,
    /// The byte found last, counted as if each `\|` of the cell were `|`.
    at: usize,
    /// Where that byte is in the source text.
    source: usize,
}

impl CellReader {
    /// The offset in `text` of the byte that comes `at - cell` bytes after the start of a
    /// table cell at `cell` once each `\|` of the cell is read as `|`.
    fn source(&mut self, text: &str, cell: usize, at: usize) -> usize {
        if cell != self.cell || at < self.at {
            *self = Self {
                cell,
                at: cell,
                source: cell,
            };
        }
        let bytes = text.as_bytes();
        while self.at < at {
            let escaped_pipe = bytes.get(self.source..self.source + 2) == Some(b"\\|");
            self.source += if escaped_pipe { 2 } else { 1 };
            self.at += 1;
        }
        self.source
    }
}

/// Whether the byte at `at` of `text` is a `$` that no backslash escapes.
fn is_dollar(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    bytes.get(at) == Some(&b'$')
        && bytes[..at]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count()
            % 2
            == 0
}

/// The comrak options for Formwork: GFM extensions, math when `math` is set (`$…$`,
/// `$$…$$` and `` $`…`$ ``, MTH-01), no smart typography.
///
/// The `underline`, `subscript` and `superscript` extensions stay off: they would
/// change the meaning of `__x__`, `~x~` (INL-12) and `^x^`.
fn options(math: bool) -> Options<'static> {
    let mut options = Options::default();
    let extension = &mut options.extension;
    extension.math_dollars = math;
    extension.math_code = math;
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

/// The formulas of a line of text read as Markdown with math, e.g. a field value that
/// would show them as LaTeX (MTH-04).
pub(crate) fn formulas(text: &str) -> Vec<String> {
    let arena = Arena::new();
    let root = parse_tree(&arena, text, true);
    root.descendants()
        .filter_map(|node| match &node.data.borrow().value {
            NodeValue::Math(math) => Some(math.literal.clone()),
            _ => None,
        })
        .collect()
}

/// 1-based line where a node starts.
fn line_of(node: &AstNode) -> Location {
    Location::Line(node.data.borrow().sourcepos.start.line)
}

/// Text content of a node, formatting and markup left out; a formula keeps its `$…$`.
fn plain_text<'a>(node: &'a AstNode<'a>) -> String {
    node.descendants()
        .filter_map(|n| match &n.data.borrow().value {
            NodeValue::Text(text) => Some(text.to_string()),
            NodeValue::Code(code) => Some(code.literal.clone()),
            NodeValue::Math(math) => {
                let dollars = if math.display_math { "$$" } else { "$" };
                Some(format!("{dollars}{}{dollars}", math_literal(&math.literal)))
            }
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

/// The schemes whose links run code: every output keeps the text of such a link without
/// the link (LNK-10).
const SCRIPT_SCHEMES: [&str; 3] = ["javascript", "vbscript", "data"];

/// The scheme of `url` as a browser reads it, in lower case: without the leading spaces
/// and control characters, and the tabs and line breaks, it ignores. `None` when `url`
/// has no scheme.
pub fn link_scheme(url: &str) -> Option<String> {
    let cleaned: String = url
        .trim_start_matches(|c: char| c.is_ascii_control() || c == ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let (scheme, _) = cleaned.split_once(':')?;
    let is_scheme = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    is_scheme.then(|| scheme.to_ascii_lowercase())
}

/// The scheme of `url` when it runs code (LNK-10).
fn script_scheme(url: &str) -> Option<String> {
    link_scheme(url).filter(|scheme| SCRIPT_SCHEMES.contains(&scheme.as_str()))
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

/// Warns about a leading list of links titled "Table of contents" or "Sommaire" (FLD-02):
/// a problem that neither parsing nor the conversion reports.
///
/// Looks at the blocks before the first one that is neither a heading nor such a title.
/// Warning lines are relative to the body.
fn lint_leading_toc<'a>(root: &'a AstNode<'a>, warnings: &mut Vec<Warning>) {
    for node in root.children() {
        let is_title = matches!(
            plain_text(node).trim().to_lowercase().as_str(),
            "table of contents" | "sommaire"
        );
        let is_heading = matches!(node.data.borrow().value, NodeValue::Heading(_));
        if is_title && node.next_sibling().is_some_and(is_link_list) {
            warnings.push(Warning::new(message::fld_02_own_toc()).at(line_of(node)));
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

/// The deepest nesting of formatting, links and paired tags one inline container keeps,
/// as for formulas in `crates/math`, of quotes and of lists. Deeper ones are flattened,
/// their text kept (HTM-01, QUO-01, LST-03), so that no recursive walk of the model, nor
/// its drop, overflows the stack.
const MAX_DEPTH: usize = 64;

/// Inline HTML tags paired into formatting, code or links: the open tags of one inline
/// container, shared by Markdown paragraphs and HTML table cells (HTM-01, INL-09). `L` is
/// where a tag was found, given back with the warnings about it.
///
/// In a Markdown paragraph, Markdown formatting and links open here too, so that a tag
/// may cross them: `*a <u>b* c</u>` underlines `b` and `c`.
pub(crate) struct TagStack<L> {
    /// The tags this container pairs; the caller handles the others.
    paired: &'static [&'static str],
    /// The open tags, outermost first. Those past `MAX_DEPTH` hold no content: theirs
    /// goes to the deepest one that does.
    open: Vec<OpenTag<L>>,
    /// How many HTML tags of each name are open, so that an end tag that matches none is
    /// told apart without scanning them all.
    open_names: HashMap<String, usize>,
    root: Vec<Inline>,
    warnings: Vec<(Text, L)>,
    /// Whether a tag past `MAX_DEPTH` was flattened, which warns once.
    flattened: bool,
}

/// An inline container being filled between a start tag and its end tag.
struct OpenTag<L> {
    name: String,
    attributes: Vec<(String, String)>,
    at: L,
    content: Vec<Inline>,
    /// Markdown formatting or a link, named after its HTML tag: no end tag closes it.
    markdown: bool,
    /// Started again after a crossing end: it gives nothing if it ends empty.
    resumed: bool,
}

impl<L: Clone> TagStack<L> {
    /// An empty container that pairs the tags in `paired`.
    pub(crate) fn new(paired: &'static [&'static str]) -> Self {
        Self {
            paired,
            open: Vec::new(),
            open_names: HashMap::new(),
            root: Vec::new(),
            warnings: Vec::new(),
            flattened: false,
        }
    }

    /// Whether `name` is a tag this container pairs.
    pub(crate) fn pairs(&self, name: &str) -> bool {
        self.paired.contains(&name)
    }

    /// The inline list being filled: the innermost open tag within `MAX_DEPTH`, else
    /// the root.
    pub(crate) fn sink(&mut self) -> &mut Vec<Inline> {
        let depth = self.open.len().min(MAX_DEPTH);
        match depth.checked_sub(1) {
            Some(innermost) => &mut self.open[innermost].content,
            None => &mut self.root,
        }
    }

    /// Adds an inline where content goes now.
    pub(crate) fn push(&mut self, inline: Inline) {
        push_inline(self.sink(), inline);
    }

    /// Opens the paired tag `name`, found at `at`.
    pub(crate) fn open(&mut self, name: &str, attributes: Vec<(String, String)>, at: L) {
        self.start(name, attributes, at, false);
    }

    /// Opens Markdown formatting or a link as the tag `name` with `attributes` (`em`,
    /// `strong`, `del`, `a`): [`Self::close_markdown`] closes it.
    pub(crate) fn open_markdown(&mut self, name: &str, attributes: Vec<(String, String)>, at: L) {
        self.start(name, attributes, at, true);
    }

    fn start(&mut self, name: &str, attributes: Vec<(String, String)>, at: L, markdown: bool) {
        if self.open.len() >= MAX_DEPTH && !self.flattened {
            self.flattened = true;
            self.warnings
                .push((message::htm_01_too_deep(MAX_DEPTH), at.clone()));
        }
        self.push_open(OpenTag {
            name: name.to_owned(),
            attributes,
            at,
            content: Vec::new(),
            markdown,
            resumed: false,
        });
    }

    fn push_open(&mut self, tag: OpenTag<L>) {
        if !tag.markdown {
            *self.open_names.entry(tag.name.clone()).or_default() += 1;
        }
        self.open.push(tag);
    }

    fn pop_open(&mut self) -> Option<OpenTag<L>> {
        let tag = self.open.pop()?;
        if !tag.markdown
            && let Some(count) = self.open_names.get_mut(&tag.name)
        {
            *count -= 1;
        }
        Some(tag)
    }

    /// Closes the innermost open tag `name`. False when none is open.
    pub(crate) fn close(&mut self, name: &str) -> bool {
        if self.open_names.get(name).is_none_or(|&count| count == 0) {
            return false;
        }
        match self
            .open
            .iter()
            .rposition(|tag| !tag.markdown && tag.name == name)
        {
            Some(index) => {
                self.end(index);
                true
            }
            None => false,
        }
    }

    /// Closes the innermost Markdown formatting or link.
    pub(crate) fn close_markdown(&mut self) {
        if let Some(index) = self.open.iter().rposition(|tag| tag.markdown) {
            self.end(index);
        }
    }

    /// Ends the open tag at `index`. A tag of the other kind, Markdown or HTML, opened
    /// inside it crosses its end: it ends there too, and starts again after it. An HTML
    /// tag opened inside an HTML tag has no end tag: its content is kept.
    fn end(&mut self, index: usize) {
        let markdown = self.open[index].markdown;
        let mut crossing = Vec::new();
        while self.open.len() > index + 1 {
            let Some(tag) = self.pop_open() else { break };
            if tag.markdown == markdown {
                self.unpaired(tag);
                continue;
            }
            crossing.push(OpenTag {
                name: tag.name.clone(),
                attributes: tag.attributes.clone(),
                at: tag.at.clone(),
                content: Vec::new(),
                markdown: tag.markdown,
                resumed: true,
            });
            self.wrap_into_sink(tag);
        }
        if let Some(tag) = self.pop_open() {
            self.wrap_into_sink(tag);
        }
        for tag in crossing.into_iter().rev() {
            self.push_open(tag);
        }
    }

    /// The warnings raised since the last call, each with where its tag was found.
    pub(crate) fn take_warnings(&mut self) -> Vec<(Text, L)> {
        std::mem::take(&mut self.warnings)
    }

    /// The content and the last warnings. Start tags without an end tag keep their
    /// content, with a warning each.
    pub(crate) fn finish(mut self) -> (Vec<Inline>, Vec<(Text, L)>) {
        while let Some(tag) = self.open.pop() {
            if tag.markdown {
                self.wrap_into_sink(tag);
            } else {
                self.unpaired(tag);
            }
        }
        (self.root, self.warnings)
    }

    /// Keeps the content of a tag that has no end tag, with a warning. A flattened tag
    /// holds nothing and was warned about already.
    fn unpaired(&mut self, tag: OpenTag<L>) {
        if self.open.len() >= MAX_DEPTH {
            return;
        }
        self.warnings
            .push((message::htm_01_unclosed(&tag.name), tag.at));
        for inline in tag.content {
            self.push(inline);
        }
    }

    /// Adds what a closed tag gives where content goes now. A flattened tag, or one
    /// started again that stayed empty, gives nothing.
    fn wrap_into_sink(&mut self, tag: OpenTag<L>) {
        if self.open.len() >= MAX_DEPTH || (tag.resumed && tag.content.is_empty()) {
            return;
        }
        for inline in self.wrap(tag) {
            self.push(inline);
        }
    }

    /// The inlines a closed tag gives. `kbd` and `code` become code, keeping their text
    /// only, with a warning when that drops formatting or content (INL-09). An `a` without
    /// `href` gives its content, and so does one whose `href` runs code, with a warning
    /// (LNK-10).
    fn wrap(&mut self, tag: OpenTag<L>) -> Vec<Inline> {
        let content = tag.content;
        let inline = match tag.name.as_str() {
            "strong" | "b" => Inline::Strong(content),
            "em" | "i" => Inline::Emphasis(content),
            "del" | "s" | "strike" => Inline::Strikethrough(content),
            "u" => Inline::Underline(content),
            "sub" => Inline::Subscript(content),
            "sup" => Inline::Superscript(content),
            "kbd" | "code" => {
                let (formatting, dropped) = code_losses(&content);
                if formatting {
                    let text = if tag.name == "kbd" {
                        message::inl_09_kbd()
                    } else {
                        message::inl_09_code()
                    };
                    self.warnings.push((text, tag.at.clone()));
                }
                if dropped {
                    let text = message::inl_09_dropped(&tag.name);
                    self.warnings.push((text, tag.at));
                }
                Inline::Code(inlines_text(&content))
            }
            _ => match attribute(&tag.attributes, "href") {
                Some(url) => match script_scheme(url) {
                    Some(scheme) => {
                        let text = message::lnk_10_script_link(&scheme);
                        self.warnings.push((text, tag.at));
                        return content;
                    }
                    None => Inline::Link {
                        url: url.to_owned(),
                        title: attribute(&tag.attributes, "title").map(str::to_owned),
                        content,
                    },
                },
                None => return content,
            },
        };
        vec![inline]
    }
}

/// What code drops of inlines that become its text (INL-09): whether they hold
/// formatting, a link or a formula, and whether they hold a line break, an image, a
/// footnote or a comment, which code cannot hold.
fn code_losses(inlines: &[Inline]) -> (bool, bool) {
    let (mut formatting, mut dropped) = (false, false);
    for inline in inlines {
        match inline {
            Inline::Text(_) | Inline::Code(_) => {}
            Inline::Math(_) => formatting = true,
            Inline::LineBreak | Inline::Image { .. } | Inline::Footnote(_) | Inline::Comment(_) => {
                dropped = true
            }
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => {
                let (_, inner) = code_losses(content);
                formatting = true;
                dropped |= inner;
            }
        }
    }
    (formatting, dropped)
}

/// The value of an HTML attribute.
pub(crate) fn attribute<'a>(attributes: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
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
            let Some(table) = html_table::parse(rest) else {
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
fn inline_edges<'a>(parent: &'a AstNode<'a>) -> impl Iterator<Item = NodeEdge<&'a AstNode<'a>>> {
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

/// For each paired HTML tag of an inline container, in source order, whether it has a
/// partner: a start tag that its end tag closes, as [`TagStack`] pairs HTML tags, across
/// Markdown formatting and links. A start tag without one keeps its text, as an end tag
/// without one does (HTM-01).
fn paired_tags<'a>(parent: &'a AstNode<'a>) -> Vec<bool> {
    let tags: Vec<Tag> = inline_edges(parent)
        .filter_map(|edge| match edge {
            NodeEdge::Start(node) => match &node.data.borrow().value {
                NodeValue::HtmlInline(html) => paired_tag(html),
                _ => None,
            },
            NodeEdge::End(_) => None,
        })
        .collect();
    let mut paired = vec![false; tags.len()];
    // The open start tags, by index, and how many of each name are open.
    let mut open: Vec<usize> = Vec::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (index, tag) in tags.iter().enumerate() {
        if !tag.closing {
            open.push(index);
            *counts.entry(&tag.name).or_default() += 1;
            continue;
        }
        if counts
            .get(tag.name.as_str())
            .is_none_or(|&count| count == 0)
        {
            continue;
        }
        // Start tags opened after the partner have no end tag.
        while let Some(start) = open.pop() {
            let start_tag = &tags[start];
            if let Some(count) = counts.get_mut(start_tag.name.as_str()) {
                *count -= 1;
            }
            if start_tag.name == tag.name {
                paired[start] = true;
                paired[index] = true;
                break;
            }
        }
    }
    paired
}

/// The tag `html` holds when it is one of `PAIRED_TAGS`, not empty as `<u/>`.
fn paired_tag(html: &str) -> Option<Tag> {
    let html = html.trim();
    let tag = tag_name(html);
    (single_comment(html).is_none() && !tag.empty && PAIRED_TAGS.contains(&tag.name.as_str()))
        .then_some(tag)
}

/// Text content of inlines, formatting dropped: a formula keeps its `$…$` and a line
/// break is a space.
pub(crate) fn inlines_text(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) | Inline::Code(text) => text.clone(),
            Inline::Math(latex) => format!("${latex}$"),
            Inline::LineBreak => " ".to_owned(),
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

/// The LaTeX of a formula as comrak gives it, CRLF line endings read as LF (ENC-02).
/// Inside inline math, comrak writes a line end as a space, after the `\r` it keeps.
fn math_literal(literal: &str) -> String {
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
fn single_comment(html: &str) -> Option<&str> {
    let inner = html.strip_prefix("<!--")?.strip_suffix("-->")?;
    (!inner.contains("-->")).then(|| inner.trim())
}

/// An inline HTML tag.
struct Tag {
    /// An end tag, `</u>`.
    closing: bool,
    /// The lowercase name.
    name: String,
    /// A start tag closed in itself, `<u/>`: it holds nothing.
    empty: bool,
}

/// The kind and name of an inline HTML tag.
fn tag_name(tag: &str) -> Tag {
    let inner = tag.trim_start_matches('<');
    let (closing, inner) = inner
        .strip_prefix('/')
        .map_or((false, inner), |t| (true, t));
    let name = inner
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let empty = !closing && tag.trim_end_matches('>').trim_end().ends_with('/');
    Tag {
        closing,
        name,
        empty,
    }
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
    use formwork_core::diagram::NoRenderer;

    fn blocks(src: &str) -> Vec<Block> {
        parse(src).value
    }

    fn warning_ids(src: &str) -> Vec<&'static str> {
        parse(src).warnings.iter().map(|w| w.id).collect()
    }

    fn lint_ids(src: &str) -> Vec<&'static str> {
        lint_body(src).iter().map(|w| w.id).collect()
    }

    fn lint_body(src: &str) -> Vec<Warning> {
        let mut warnings = Vec::new();
        lint_leading_toc(parse_tree(&Arena::new(), src, true), &mut warnings);
        warnings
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
        let warnings = check(
            "---\ntitle: T\n---\n| A |\n|---|\n| a | b |\n",
            &Default::default(),
            &NoRenderer,
        )
        .expect("valid");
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
    fn tbl_09_html_tables_are_kept_as_canonical_html() {
        let out = parse(concat!(
            "Text.\n\n<!-- note -->\n<table class=\"x\">\n<caption>Cap</caption>\n",
            "<tr><td rowspan=2>a</td></tr>\n</table>\n<div>after</div>\n"
        ));
        assert_eq!(
            out.value,
            vec![
                para(vec![text("Text.")]),
                Block::Comment("note".into()),
                Block::Html("<table>\n<tr><td>a</td></tr>\n</table>".into()),
                para(vec![text("Cap")]),
                para(vec![text("after")]),
            ]
        );
        let warnings: Vec<_> = out.warnings.iter().map(|w| w.text.key()).collect();
        assert_eq!(
            warnings,
            [
                "HTM-01.attribute",
                "HTM-01.tag",
                "HTM-01.tag",
                // `rowspan=2` in a one-row table.
                "TBL-09.span",
                "HTM-01.html",
                "HTM-01.html"
            ]
        );
        assert!(
            out.warnings
                .iter()
                .all(|w| w.location == Some(Location::Line(4)))
        );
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
    fn mth_01_prices_and_variables_are_not_math() {
        // The probes of the WP-48 spike.
        for src in [
            "It costs $5 and $10.",
            "Pay $5, then $10 more.",
            "$10-$20",
            "$100/$200",
            "US$5 and US$10",
            "$5–$10",
            "cost $5/month or $50/year",
            "The $HOME and $PATH variables",
            "a $ sign and another $ sign",
            "price $ 5 $ here",
            "$x $ y",
            "$x$5",
            "`$x$`",
            r"\$x\$",
        ] {
            let parsed = blocks(src);
            assert!(
                !format!("{parsed:?}").contains("Math("),
                "{src}: {parsed:?}"
            );
        }
    }

    /// The MTH-01 corpus: business text in French and English, each case with the
    /// formulas it holds. `\u{a0}` and `\u{202f}` are French no-break spaces.
    const AMOUNTS: &[(&str, &[&str])] = &[
        // Currencies and units: text.
        (
            "Montants en M$. Le matériel d'Acme représente 12 217 M$ sur 5 ans.",
            &[],
        ),
        (
            "Montants en M$.\u{a0}Le matériel représente 12\u{202f}217\u{a0}M$ sur 5\u{a0}ans.",
            &[],
        ),
        ("Budget 2027 : 5 k€, 3 M$, 2 k$ et 4 £ par poste.", &[]),
        ("Orbis paie US$5 et CA$7, puis 10 US$ et 12 CA$.", &[]),
        ("Globex costs $5–$10 a seat, or $50 a year.", &[]),
        ("Le prix (5 $) passe à (7 $) en 2027.", &[]),
        ("Le prix (5\u{a0}$) passe à (7\u{a0}$) en 2027.", &[]),
        ("Le prix est de 7 $, soit 0,5 M$ par an.", &[]),
        ("Le prix (7\u{a0}$), soit 5$/mois.", &[]),
        ("Coût : 7 $; total : 9 M$ ! Puis 3 $: soit 2 k$.", &[]),
        ("Abonnement à 5$/mois ou 50$/an.", &[]),
        ("Le prix est de 5 $/mois, soit 60$/an.", &[]),
        ("Prix 5\u{a0}$/mois et 3$/an.", &[]),
        ("Une hausse de 5 % à 12 M$ et de 3 % à 4 M$.", &[]),
        ("Un débit de 5 Mo/s pour 3 M$, 2 kg pour 4 k$.", &[]),
        ("the $n$th row, then $x$2", &[]),
        // Other inline Markdown around amounts stays.
        ("En **M$**, le *total* est 12 M$.", &[]),
        ("[Tarifs en M$](https://acme.example/tarifs) et 5 M$.", &[]),
        // URLs, code, link titles, tables and footnotes.
        (
            "Voir https://acme.example/prix?a=5M$&b=3M$ pour le détail.",
            &[],
        ),
        ("Voir <https://acme.example/$x$> et 5 M$.", &[]),
        (
            "[Lien](https://acme.example/a$b$c \"5 M$ et $x$\") à 3 M$.",
            &[],
        ),
        ("Code `5 M$ et $x$` et `12 M$`.", &[]),
        ("```\ntotal = 5 M$ + $x$\n```\n", &[]),
        (
            "| Poste | Montant |\n| --- | --- |\n| Matériel | 12 217 M$ ou 3 M$ |\n\
             | Services \\| conseil | 5 k$ et 2 k$ |\n",
            &[],
        ),
        ("Le coût[^1].\n\n[^1]: En M$, soit 12 M$ sur 5 ans.\n", &[]),
        (
            "Le coût[^1].\n\n[^1]: En M$, soit 12 M$.\n\nMontants en M$. Total 3 M$.\n",
            &[],
        ),
        // Formulas next to amounts.
        (r"Le coût $C = n \cdot p$ vaut 5 M$.", &[r"C = n \cdot p"]),
        ("Pour 5 M$, la marge $m$ suffit.", &["m"]),
        ("Avec $x$ et 3 M$ en plus de $y$.", &["x", "y"]),
        ("«\u{a0}$x$\u{a0}» vaut 12\u{a0}M$.", &["x"]),
        (r"Une remise de $r = 5\%$ sur 12 M$.", &[r"r = 5\%"]),
        (
            "| Formule | Montant |\n| --- | --- |\n| $a + b$ | 5 M$ |\n",
            &["a + b"],
        ),
        ("Le gain[^1].\n\n[^1]: Soit $g$ sur 12 M$.\n", &["g"]),
        ("Étape 2 $x$ et P1 $(a+b)$ pour 7 $.", &["x", "(a+b)"]),
        // French open intervals.
        ("Pour $]0,1[$ et $]a,b]$, soit 5 M$.", &["]0,1[", "]a,b]"]),
    ];

    #[test]
    fn mth_01_amounts_are_text_next_to_formulas() {
        for (src, expected) in AMOUNTS {
            assert_eq!(formulas(src), *expected, "{src}");
            // Text reads as with math off: nothing else changes.
            if expected.is_empty() {
                assert_eq!(blocks(src), parse_with_math(src, false).value, "{src}");
            }
            let warnings = check(src, &Default::default(), &NoRenderer).unwrap();
            assert!(warnings.is_empty(), "{src}: {warnings:?}");
        }
    }

    #[test]
    fn mth_01_an_amount_lets_a_later_dollar_open_a_formula() {
        assert_eq!(
            blocks("En M$ (**$x$**) et 5 M$."),
            [para(vec![
                text("En M$ ("),
                Inline::Strong(vec![Inline::Math("x".into())]),
                text(") et 5 M$.")
            ])]
        );
    }

    #[test]
    fn mth_01_text_dollars_before_a_formula_leave_it_a_formula() {
        assert_eq!(
            formulas(r#"Next to text: x$^2$ and $2$x and ($x$) and "$y$"."#),
            ["x", "y"]
        );
        assert_eq!(
            formulas("5 M$ et 3 M$, puis $a$ et 2 M$ ($b$)."),
            ["a", "b"]
        );
    }

    /// [`parse_tree`] as 4.0.4 ran it: one round per text formula of a block.
    fn parse_tree_by_rounds<'a>(arena: &'a Arena<'a>, text: &str) -> &'a AstNode<'a> {
        let mut text = text.to_owned();
        loop {
            let root = parse_document(arena, &text, &options(true));
            let mut openers: Vec<usize> = text_formulas(root, &text)
                .into_iter()
                .map(|(open, _)| open)
                .collect();
            openers.sort_unstable();
            if openers.is_empty() {
                return root;
            }
            text = escape_at(&text, &openers);
        }
    }

    /// The nodes of a tree, in order, with their values.
    fn tree_nodes<'a>(root: &'a AstNode<'a>) -> Vec<String> {
        root.descendants()
            .map(|node| format!("{:?}", node.data.borrow().value))
            .collect()
    }

    /// Asserts that [`parse_tree`] reads as the rounds do `count` texts made of `pieces`,
    /// each between one of `before` and one of `after`.
    fn assert_one_pass_reads_as_rounds(
        pieces: &[&str],
        before: &[&str],
        after: &[&str],
        count: usize,
    ) {
        let mut seed: u64 = 7;
        let mut next = |below: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        for _ in 0..count {
            let mut text = before[next(before.len())].to_owned();
            for _ in 0..next(16) + 4 {
                text.push_str(pieces[next(pieces.len())]);
            }
            text.push_str(after[next(after.len())]);
            let (fast, rounds) = (Arena::new(), Arena::new());
            assert_eq!(
                tree_nodes(parse_tree(&fast, &text, true)),
                tree_nodes(parse_tree_by_rounds(&rounds, &text)),
                "{text:?}"
            );
        }
    }

    #[test]
    fn mth_01_text_dollars_found_without_rounds_are_those_the_rounds_find() {
        let pieces = [
            "x", "$", "$", "y", " ", ".", "2", "\\$", "*", "\n", "M$", "(", ")", ",", "\u{a0}",
            "-", "`", ">", "\n\n", "- ",
        ];
        assert_one_pass_reads_as_rounds(&pieces, &[""], &[""], 3000);
    }

    #[test]
    fn mth_01_links_colons_and_cells_need_no_rounds_either() {
        let pieces = [
            "x",
            "$",
            "$",
            " ",
            "2",
            "\\$",
            "M$",
            ":",
            "|",
            "\\|",
            "[",
            "]",
            "](",
            "](u$)",
            "![",
            "[a]",
            "](u \"t$\")",
            "(x$)",
            "'",
            ")",
            "\n",
            "\r\n",
            "*",
            "[[",
            "![a](u$ 't$')",
        ];
        let before = ["", "", "| a | b |\n|---|---|\n| ", "- ", "# ", "1. x\n   "];
        let after = ["", "", "\n\n[a]: /u\n"];
        assert_one_pass_reads_as_rounds(&pieces, &before, &after, 3000);
    }

    #[test]
    fn mth_01_escaped_pipes_before_a_dollar_leave_it_in_its_place() {
        // Each cell with its formulas and its text.
        let cases: &[(&str, &[&str], &str)] = &[
            (
                r"\| 5 M$, $x$ \| 3 M$, $y$",
                &["x", "y"],
                "| 5 M$, $x$ | 3 M$, $y$",
            ),
            (r"\|\|$x$\|\|a$b$ \| $z$", &["x", "z"], "||$x$||a$b$ | $z$"),
            (
                r"$a\|b$ \| 5$ \| $c\|d$",
                &["a|b", "c|d"],
                "$a|b$ | 5$ | $c|d$",
            ),
            (
                "é\\|€ 5\u{a0}M$ \\| 漢$x$ \\| $y$",
                &["y"],
                "é|€ 5\u{a0}M$ | 漢$x$ | $y$",
            ),
            (
                r"`a\|$b$` 5 M$ \| 3 M$ $x$",
                &["x"],
                "a|$b$ 5 M$ | 3 M$ $x$",
            ),
            (r"\$5 \| 5 M$ \| \$ $x$", &["x"], "$5 | 5 M$ | $ $x$"),
            (
                r"&amp;\|5 M$ &#36; \| 3 M$, $x$",
                &["x"],
                "&|5 M$ $ | 3 M$, $x$",
            ),
            (r"$$x$$ \| 5 M$ \| 3 M$", &["x"], "$$x$$ | 5 M$ | 3 M$"),
            (r"$x \| 5 $ \| 3 M$, $", &[], "$x | 5 $ | 3 M$, $"),
        ];
        for (cell, math, plain) in cases {
            // Twice in the row: the second cell is read from its own start.
            let table = format!("| a | b |\n|---|---|\n| {cell} | {cell} |\n");
            assert_eq!(formulas(&table), [*math, *math].concat(), "{cell}");
            let arena = Arena::new();
            let cells: Vec<String> = parse_tree(&arena, &table, true)
                .descendants()
                .filter(|node| matches!(node.data.borrow().value, NodeValue::TableCell))
                .skip(2)
                .map(plain_text)
                .collect();
            assert_eq!(cells, [*plain, *plain], "{cell}");
        }
    }

    #[test]
    fn mth_01_many_amounts_in_one_block_parse_in_linear_time() {
        // One round per amount took 15 s in a release build for the first one.
        for (amounts, count) in [("x$y$", 3000), ("a$b", 2000)] {
            crate::linear_time::assert_linear(count, |n| {
                let blocks = parse(&amounts.repeat(n)).value;
                assert!(!format!("{blocks:?}").contains("Math("));
            });
        }
    }

    #[test]
    fn mth_01_math_follows_the_pandoc_rules() {
        let math = |latex: &str| Inline::Math(latex.into());
        assert_eq!(
            blocks("$x$ is a variable"),
            [para(vec![math("x"), text(" is a variable")])]
        );
        assert_eq!(
            blocks("$a$-$b$"),
            [para(vec![math("a"), text("-"), math("b")])]
        );
        assert_eq!(
            blocks(r"Use $\alpha$, $\beta$."),
            [para(vec![
                text("Use "),
                math(r"\alpha"),
                text(", "),
                math(r"\beta"),
                text(".")
            ])]
        );
        assert_eq!(blocks("$`a+b`$"), [para(vec![math("a+b")])]);
        // The false positives: the one the spike found, and a spaced `$` before a suffix
        // amount. `\$` forces text.
        assert_eq!(
            blocks("from $10 to 20$ more"),
            [para(vec![text("from "), math("10 to 20"), text(" more")])]
        );
        assert_eq!(formulas("$5, or 3 M$ a seat"), ["5, or 3 M"]);
        assert_eq!(formulas("5 $US, soit 12 M$."), ["US, soit 12 M"]);
        assert_eq!(formulas("$5–$10 et 10 k$."), ["10 et 10 k"]);
        assert!(formulas(r"from \$10 to 20$, \$5, or 3 M$, 5 \$US, \$5–\$10").is_empty());
    }

    #[test]
    fn mth_02_display_math_alone_in_its_paragraph_is_a_block() {
        let display = |latex: &str| vec![Block::Math(latex.into())];
        assert_eq!(blocks("$$x^2$$"), display("x^2"));
        assert_eq!(blocks("$$\nx^2\n$$\n"), display("x^2"));
        assert_eq!(blocks("```math\na \\\\ b\n```\n"), display(r"a \\ b"));
        // Display math among other content is inline.
        assert_eq!(
            blocks("a $$x$$ b"),
            [para(vec![text("a "), Inline::Math("x".into()), text(" b")])]
        );
        assert_eq!(
            blocks("$$a$$ $$b$$"),
            [para(vec![
                Inline::Math("a".into()),
                text(" "),
                Inline::Math("b".into())
            ])]
        );
    }

    #[test]
    fn enc_02_crlf_math_reads_as_lf() {
        // A multi-line display block: its LaTeX keeps no `\r`.
        let crlf = "$$\r\na \\\\\r\nb\r\n$$\r\n";
        assert_eq!(blocks(crlf), blocks("$$\na \\\\\nb\n$$\n"));
        assert_eq!(blocks(crlf), [Block::Math("a \\\\\nb".into())]);
        assert_eq!(blocks("x $a\r\nb$"), blocks("x $a\nb$"));
    }

    #[test]
    fn mth_01_math_off_keeps_dollars_as_text() {
        let src = "$x$ and $$y$$\n\n```math\nz\n```\n";
        assert_eq!(
            parse_with_math(src, false).value,
            [
                para(vec![text("$x$ and $$y$$")]),
                Block::CodeBlock {
                    language: Some("math".into()),
                    code: "z".into()
                }
            ]
        );
    }

    #[test]
    fn mth_02_a_refused_formula_warns_with_its_line() {
        let out = parse("a\n\nb $\\foo{x}$\n\n$$\n\\bar\n$$\n\n$x$\n");
        let refused: Vec<_> = out
            .warnings
            .iter()
            .map(|w| (w.id, w.location.clone(), w.message.clone()))
            .collect();
        assert_eq!(refused.len(), 2, "{refused:?}");
        assert_eq!(refused[0].0, "MTH-02");
        assert_eq!(refused[0].1, Some(Location::Line(3)));
        assert!(refused[0].2.contains(r"`\foo{x}`"), "{}", refused[0].2);
        assert_eq!(refused[1].1, Some(Location::Line(5)));
        // `formwork check` reports them too, unless math is off.
        assert_eq!(
            check("$\\foo$\n", &Default::default(), &NoRenderer).unwrap()[0].id,
            "MTH-02"
        );
        assert!(
            check(
                "---\nformwork:\n  math: false\n---\n$\\foo$\n",
                &Default::default(),
                &NoRenderer
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn mth_04_formulas_of_a_value() {
        assert_eq!(formulas("Energy $E=mc^2$ and $x$"), ["E=mc^2", "x"]);
        assert!(formulas("It costs $5 and $10").is_empty());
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
        assert!(has_manual_number("1.2 Scope"));
        assert!(has_manual_number("1. Intro"));
        assert!(!has_manual_number("2024 results"));
        assert!(!has_manual_number("Scope 1.2"));
    }

    #[test]
    fn lnk_08_relative_md_link() {
        for url in ["other.md", "docs/b.md#sec", "c.markdown"] {
            assert!(is_relative_md_link(url), "{url}");
        }
        for url in ["https://a.example/b.md", "#a", "b.pdf", "mailto:a@b.c"] {
            assert!(!is_relative_md_link(url), "{url}");
        }
    }

    #[test]
    fn img_08_remote_image() {
        for url in [
            "https://a.example/x.png",
            "ftp://a.example/x.png",
            "//a.example/x.png",
        ] {
            assert!(is_remote(url), "{url}");
        }
        assert!(!is_remote("x.png"));
    }

    #[test]
    fn lnk_10_script_links_keep_their_text_only() {
        let src = "[a](javascript:alert(1)) [b](  VBScript:x) <data:text/html,x> \
                   [c](jav&#x61;script:y) [d](https://a.example) [e](#x)\n";
        let out = parse(src);
        let ids: Vec<_> = out.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["LNK-10"; 4]);
        let Block::Paragraph(content) = &out.value[0] else {
            panic!("a paragraph")
        };
        let links: Vec<_> = content
            .iter()
            .filter_map(|inline| match inline {
                Inline::Link { url, .. } => Some(url.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(links, ["https://a.example", "#x"]);
        assert!(inlines_text(content).starts_with("a b data:text/html,x c d"));
        assert_eq!(
            link_scheme("  java\tscript:x").as_deref(),
            Some("javascript")
        );
        assert_eq!(link_scheme("docs/a.md"), None);
        assert_eq!(link_scheme("1x:y"), None);
        // An HTML table's links follow the same rule.
        let table = parse("<table><tr><td><a href=\"vbscript:x\">f</a></td></tr></table>\n");
        let ids: Vec<_> = table.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["LNK-10"]);
        assert!(!format!("{:?}", table.value).contains("Link"));
    }

    #[test]
    fn lint_reports_lines() {
        let warnings = lint_body("# Doc\n\n## Sommaire\n\n- [A](#a)\n");
        assert_eq!(warnings[0].location, Some(Location::Line(3)));
    }
}
