//! What `formwork check` reports on a body beyond the warnings of its conversion: link lists
//! that stand for a table of contents, manual numbers, Mermaid diagrams a renderer refuses.

use comrak::Arena;
use comrak::nodes::{AstNode, NodeValue};
use formwork_core::diagram::DiagramRenderer;
use formwork_core::warning::Location;
use formwork_core::{Error, Output, Warning, message};

use super::convert::convert;
use super::{blocks_of, code_text, line_of, parse_tree, plain_text};
use crate::PreparedMarkdown;
use crate::model::Block;

/// What the lint reads from the tree of a body besides its blocks: the warnings of
/// [`lint_leading_toc`] and the Mermaid fences, so that a document parsed once serves the
/// lint and the conversion. Lines are relative to the body.
#[derive(Debug, Clone)]
pub(crate) struct Lint {
    pub warnings: Vec<Warning>,
    pub fences: Vec<(String, Location)>,
}

/// [`parse_with_math`](super::parse_with_math), with what the lint reads from the same tree.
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

/// Warns about a leading list of links titled "Table of contents" or "Sommaire" (FLD-02):
/// a problem that neither parsing nor the conversion reports.
///
/// Looks at the blocks before the first one that is neither a heading nor such a title.
/// Warning lines are relative to the body.
pub(super) fn lint_leading_toc<'a>(root: &'a AstNode<'a>, warnings: &mut Vec<Warning>) {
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
