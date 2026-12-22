//! Markdown → document model, with comrak: the options it parses with, and the entry
//! points of a body, a field value and the lint behind `formwork check`.

mod convert;
mod lint;
mod tags;
#[cfg(test)]
mod tests;
mod text_dollars;

pub(crate) use self::convert::FOOTNOTE_SLACK;
pub use self::lint::check;
pub(crate) use self::lint::{Lint, has_manual_number, parse_linted, refused_diagrams};
pub(crate) use self::tags::{TagStack, attribute};
pub(crate) use text_dollars::reads_as_text;

use std::borrow::Cow;
use std::ops::Range;

use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, Options, parse_document};
use formwork_core::warning::Location;
use formwork_core::{Output, Warning};
use text_dollars::{block_text_openers, text_formulas};

use self::convert::{convert, math_literal};
use crate::model::{Block, Inline};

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
/// block or a table cell holds only common inline Markdown, the `$` that later rounds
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

/// The deepest nesting of formatting, links and paired tags one inline container keeps,
/// as for formulas in `crates/math`, of quotes and of lists. Deeper ones are flattened,
/// their text kept (HTM-01, QUO-01, LST-03), so that no recursive walk of the model, nor
/// its drop, overflows the stack.
pub(crate) const MAX_DEPTH: usize = 64;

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
