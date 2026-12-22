//! Whether Markdown just written reads back as the inlines it was written from.

use super::Context;
use super::formatting::{build, format_of};
use super::render::Rendered;
use crate::model::{Block, Inline, push_inline};

// ---------------------------------------------------------------------------
// Re-parse check (INL-04).
// ---------------------------------------------------------------------------

/// The characters that may be Markdown syntax anywhere in a line: inline syntax, math
/// (`$`, MTH-01), the closing `#` of a heading (HDG-07) and the `|` of a cell (TBL-03).
const INLINE_TRIGGERS: &[char] = &[
    '*', '_', '~', '`', '[', ']', '<', '>', '\\', '$', '&', '!', '#', '|',
];

/// Whether `text`, normalized text written as it is, reads back as this one text in a
/// paragraph, a heading or a table cell, so that no re-parse is needed (INL-04). It holds
/// no inline trigger, no control character and no web or e-mail address (LNK-09). It
/// neither starts nor ends with white space, and starts no block (TXT-02): its first
/// character is no ASCII punctuation but `(`, `"` or `'`, no byte order mark, and no
/// number followed by `.` or `)`. It is one line, as normalized text has no newline.
/// Anything else, `$` included, takes the re-parse.
pub(super) fn reads_back_as_is(text: &str) -> bool {
    let (Some(first), Some(last)) = (text.chars().next(), text.chars().next_back()) else {
        return false;
    };
    let edge_space = first.is_whitespace() || last.is_whitespace();
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let starts_block = (first.is_ascii_punctuation() && !matches!(first, '(' | '"' | '\''))
        || first == '\u{feff}'
        || (digits > 0 && matches!(text[digits..].chars().next(), Some('.' | ')')));
    let lowercase = text.to_ascii_lowercase();
    let address = text.contains('@') || lowercase.contains("://") || lowercase.contains("www.");
    !edge_space
        && !starts_block
        && !address
        && !text
            .chars()
            .any(|c| c.is_control() || INLINE_TRIGGERS.contains(&c))
}

/// Whether rendered inlines parse back to `expected` in their context.
pub(super) fn reparses_to(
    rendered: &Rendered,
    context: Context,
    first_label: usize,
    expected: &[Inline],
) -> bool {
    let markdown = &rendered.markdown;
    let mut document = match context {
        Context::Paragraph => markdown.clone(),
        Context::Heading => format!("# {markdown}"),
        Context::Cell => format!("| h |\n| --- |\n| {markdown} |"),
    };
    for label in first_label..first_label + rendered.footnotes.len() {
        document.push_str(&format!("\n\n[^{label}]: x"));
    }
    let blocks = crate::parse_markdown(&document).value;
    let parsed = match (context, blocks.as_slice()) {
        (Context::Paragraph, [Block::Paragraph(content)])
        | (Context::Heading, [Block::Heading { content, .. }]) => content,
        (Context::Cell, [Block::Table(table)]) => {
            match table.rows.first().and_then(|row| row.first()) {
                Some(cell) => cell,
                None => return false,
            }
        }
        _ => return false,
    };
    reads_as(&comparable(parsed), &comparable(expected))
}

/// Whether `parsed` equals `expected`, except that a web or e-mail address in the
/// expected text may read back as an autolink (LNK-09). Both sides come from `comparable`.
fn reads_as(parsed: &[Inline], expected: &[Inline]) -> bool {
    let mut parsed = parsed.iter();
    for inline in expected {
        if let Inline::Text(text) = inline {
            // The text may read back split around autolinks.
            let mut rest = text.as_str();
            while !rest.is_empty() {
                let piece = match parsed.next() {
                    Some(Inline::Text(piece)) => Some(piece.as_str()),
                    Some(other) => autolink_text(other),
                    None => None,
                };
                match piece.and_then(|piece| rest.strip_prefix(piece)) {
                    Some(remainder) => rest = remainder,
                    None => return false,
                }
            }
            continue;
        }
        let Some(actual) = parsed.next() else {
            return false;
        };
        let same = match (actual, inline) {
            (
                Inline::Link {
                    url,
                    title,
                    content,
                },
                Inline::Link {
                    url: expected_url,
                    title: expected_title,
                    content: expected_content,
                },
            ) => {
                url == expected_url
                    && title == expected_title
                    && reads_as(content, expected_content)
            }
            _ => match (format_of(actual), format_of(inline)) {
                (Some((format, children)), Some((expected_format, expected_children))) => {
                    format == expected_format && reads_as(children, expected_children)
                }
                _ => actual == inline,
            },
        };
        if !same {
            return false;
        }
    }
    parsed.next().is_none()
}

/// The text of a link that GFM makes from a bare address: `https://…` links to
/// itself, `www.…` to `http://www.…` and `a@b.fr` to `mailto:a@b.fr`.
pub(crate) fn autolink_text(inline: &Inline) -> Option<&str> {
    let Inline::Link {
        url,
        title: None,
        content,
    } = inline
    else {
        return None;
    };
    let [Inline::Text(text)] = content.as_slice() else {
        return None;
    };
    let www = text.starts_with("www.") && url.strip_prefix("http://") == Some(text.as_str());
    let email = url.strip_prefix("mailto:") == Some(text.as_str());
    (url == text || www || email).then_some(text.as_str())
}

/// Inlines reduced to what a re-parse can compare: footnotes without their content.
fn comparable(inlines: &[Inline]) -> Vec<Inline> {
    let mut out = Vec::new();
    for inline in inlines {
        let inline = match inline {
            Inline::Footnote(_) => Inline::Footnote(Vec::new()),
            Inline::Link {
                url,
                title,
                content,
            } => Inline::Link {
                url: url.clone(),
                title: title.clone(),
                content: comparable(content),
            },
            _ => match format_of(inline) {
                Some((format, children)) => build(format, comparable(children)),
                None => inline.clone(),
            },
        };
        push_inline(&mut out, inline);
    }
    out
}
