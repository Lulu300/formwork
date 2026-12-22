//! Walks over the blocks of the model, and the plain text of its content.

use quick_xml::escape::unescape;

use crate::model::{Block, Inline};

/// The heading blocks, nested ones included, in document order, each with whether it
/// sits in a footnote.
pub(super) fn headings(blocks: &[Block]) -> Vec<(&Block, bool)> {
    let mut found = Vec::new();
    visit_placed(blocks, false, &mut |block, in_note| {
        if matches!(block, Block::Heading { .. }) {
            found.push((block, in_note));
        }
    });
    found
}

/// Calls `f` on every block, nested ones and footnote content included, in document order.
pub(crate) fn visit_blocks<'b>(blocks: &'b [Block], f: &mut impl FnMut(&'b Block)) {
    visit_placed(blocks, false, &mut |block, _| f(block));
}

/// Like [`visit_blocks`], also telling `f` whether the block sits in a footnote;
/// `in_note` says it for `blocks`.
fn visit_placed<'b>(blocks: &'b [Block], in_note: bool, f: &mut impl FnMut(&'b Block, bool)) {
    for block in blocks {
        f(block, in_note);
        match block {
            Block::Heading { content, .. } | Block::Paragraph(content) => {
                visit_inlines(content, f);
            }
            Block::List(list) => {
                for item in &list.items {
                    visit_placed(&item.content, in_note, f);
                }
            }
            Block::Quote(content) | Block::Alert { content, .. } => {
                visit_placed(content, in_note, f);
            }
            Block::Table(table) => {
                for cell in table.header.iter().chain(table.rows.iter().flatten()) {
                    visit_inlines(cell, f);
                }
            }
            _ => {}
        }
    }
}

/// The blocks of the footnotes in `inlines`, nested ones included.
fn visit_inlines<'b>(inlines: &'b [Inline], f: &mut impl FnMut(&'b Block, bool)) {
    for inline in inlines {
        match inline {
            Inline::Footnote(content) => visit_placed(content, true, f),
            other => visit_inlines(other.children(), f),
        }
    }
}

/// Displayed text of inlines, as GitHub reads it for slugs: no footnotes,
/// comments or image alt text; a formula is its LaTeX (LNK-01).
pub(crate) fn plain_text(inlines: &[Inline]) -> String {
    text_with_math(inlines, &mut |latex| latex.to_owned())
}

/// Displayed text of inlines as [`plain_text`] gives it, each formula as `math` gives
/// its LaTeX.
pub(crate) fn text_with_math(inlines: &[Inline], math: &mut dyn FnMut(&str) -> String) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) | Inline::Code(text) => text.clone(),
            Inline::Math(latex) => math(latex),
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => text_with_math(content, math),
            Inline::LineBreak => " ".to_owned(),
            Inline::Image { .. } | Inline::Footnote(_) | Inline::Comment(_) => String::new(),
        })
        .collect()
}

/// Text of blocks joined with spaces, for a footnote flattened into a footnote (FTN-01).
pub(super) fn blocks_text(blocks: &[Block]) -> String {
    let parts: Vec<String> = blocks
        .iter()
        .map(|block| match block {
            Block::Heading { content, .. } | Block::Paragraph(content) => plain_text(content),
            Block::CodeBlock { code: text, .. } | Block::Math(text) => text.clone(),
            Block::Html(html) => html_text(html),
            Block::List(list) => {
                let items: Vec<String> =
                    list.items.iter().map(|i| blocks_text(&i.content)).collect();
                items.join(" ")
            }
            Block::Quote(content) | Block::Alert { content, .. } => blocks_text(content),
            Block::Table(table) => {
                let cells: Vec<String> = table
                    .header
                    .iter()
                    .chain(table.rows.iter().flatten())
                    .map(|cell| plain_text(cell))
                    .collect();
                cells.join(" ")
            }
            Block::ThematicBreak | Block::PageBreak | Block::Toc | Block::Comment(_) => {
                String::new()
            }
        })
        .filter(|text| !text.is_empty())
        .collect();
    parts.join(" ")
}

/// Text content of HTML: tags removed, entities decoded when they are XML ones (HTM-01).
pub(crate) fn html_text(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    match unescape(&text) {
        Ok(decoded) => decoded.into_owned(),
        Err(_) => text,
    }
}
