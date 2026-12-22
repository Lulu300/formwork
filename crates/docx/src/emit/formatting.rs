//! Formatting in canonical form before it is written: adjacent spans merged, spaces moved out
//! of the marks, line edges trimmed (INL-02, INL-06).

use super::{Context, comment_text};
use crate::model::{Inline, push_inline};

// ---------------------------------------------------------------------------
// Normalization: the model as it will read back.
// ---------------------------------------------------------------------------

/// A formatting container of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Emphasis,
    Strong,
    Strikethrough,
    Underline,
    Subscript,
    Superscript,
}

/// The format and children of a formatting container.
pub(super) fn format_of(inline: &Inline) -> Option<(Format, &[Inline])> {
    match inline {
        Inline::Emphasis(c) => Some((Format::Emphasis, c)),
        Inline::Strong(c) => Some((Format::Strong, c)),
        Inline::Strikethrough(c) => Some((Format::Strikethrough, c)),
        Inline::Underline(c) => Some((Format::Underline, c)),
        Inline::Subscript(c) => Some((Format::Subscript, c)),
        Inline::Superscript(c) => Some((Format::Superscript, c)),
        _ => None,
    }
}

/// The format and children of a formatting container, or the inline itself.
fn into_format(inline: Inline) -> Result<(Format, Vec<Inline>), Inline> {
    match inline {
        Inline::Emphasis(c) => Ok((Format::Emphasis, c)),
        Inline::Strong(c) => Ok((Format::Strong, c)),
        Inline::Strikethrough(c) => Ok((Format::Strikethrough, c)),
        Inline::Underline(c) => Ok((Format::Underline, c)),
        Inline::Subscript(c) => Ok((Format::Subscript, c)),
        Inline::Superscript(c) => Ok((Format::Superscript, c)),
        other => Err(other),
    }
}

/// The children of a formatting container, to change.
fn children_mut(inline: &mut Inline) -> Option<&mut Vec<Inline>> {
    match inline {
        Inline::Emphasis(c)
        | Inline::Strong(c)
        | Inline::Strikethrough(c)
        | Inline::Underline(c)
        | Inline::Subscript(c)
        | Inline::Superscript(c) => Some(c),
        _ => None,
    }
}

/// Builds a formatting container.
pub(super) fn build(format: Format, children: Vec<Inline>) -> Inline {
    match format {
        Format::Emphasis => Inline::Emphasis(children),
        Format::Strong => Inline::Strong(children),
        Format::Strikethrough => Inline::Strikethrough(children),
        Format::Underline => Inline::Underline(children),
        Format::Subscript => Inline::Subscript(children),
        Format::Superscript => Inline::Superscript(children),
    }
}

/// Rewrites inlines into the equivalent form that canonical Markdown reads back:
/// edge spaces outside delimiters (INL-02), `***x***` as emphasis around strong
/// (INL-05), adjacent identical formatting merged (INL-06), no empty containers,
/// tabs as spaces (TXT-08), soft hyphens dropped (TXT-09), and no spaces at line edges.
pub(super) fn normalize(inlines: &[Inline], context: Context) -> Vec<Inline> {
    let mut out = normalize_nested(inlines);
    trim_line_edges(&mut out, context);
    out
}

/// The context-free part of `normalize`.
fn normalize_nested(inlines: &[Inline]) -> Vec<Inline> {
    let mut out = Vec::new();
    for inline in inlines {
        match inline {
            Inline::Text(text) => push_inline(&mut out, Inline::Text(normalize_text(text))),
            Inline::Code(code) if !code.is_empty() => {
                out.push(Inline::Code(code.replace('\n', " ")));
            }
            Inline::Code(_) => {}
            Inline::Comment(text) => out.push(Inline::Comment(comment_text(text))),
            Inline::Link {
                url,
                title,
                content,
            } => out.push(Inline::Link {
                url: url.clone(),
                title: title.clone(),
                content: normalize_nested(content),
            }),
            _ => match format_of(inline) {
                Some((format, children)) => push_formatted(&mut out, format, children),
                None => out.push(inline.clone()),
            },
        }
    }
    out
}

/// Text as it reads back: newlines and tabs become spaces (TXT-08), soft hyphens
/// are dropped and non-breaking hyphens become `-` (TXT-09).
fn normalize_text(text: &str) -> String {
    text.chars()
        .filter(|&c| c != '\u{ad}')
        .map(|c| match c {
            '\n' | '\t' => ' ',
            '\u{2011}' => '-',
            _ => c,
        })
        .collect()
}

/// Normalizes a formatting container and pushes it, with its edge spaces outside.
fn push_formatted(out: &mut Vec<Inline>, format: Format, children: &[Inline]) {
    let mut kids = Vec::new();
    for child in normalize_nested(children) {
        // Italic inside italic is still italic.
        match format_of(&child) {
            Some((inner, grandchildren)) if inner == format => {
                for grandchild in grandchildren {
                    merge_inline(&mut kids, grandchild.clone());
                }
            }
            _ => merge_inline(&mut kids, child),
        }
    }
    let delimited = matches!(
        format,
        Format::Emphasis | Format::Strong | Format::Strikethrough
    );
    let (leading, trailing) = if delimited {
        split_edge_spaces(&mut kids)
    } else {
        (String::new(), String::new())
    };
    push_inline(out, Inline::Text(leading));
    if !kids.is_empty() {
        let inline = match (format, kids.as_slice()) {
            (Format::Strong, [Inline::Emphasis(inner)]) => {
                Inline::Emphasis(vec![Inline::Strong(inner.clone())])
            }
            _ => build(format, kids),
        };
        merge_inline(out, inline);
    }
    push_inline(out, Inline::Text(trailing));
}

/// Removes the whitespace at both edges of `kids` and returns it (INL-02).
fn split_edge_spaces(kids: &mut Vec<Inline>) -> (String, String) {
    let mut leading = String::new();
    if let Some(Inline::Text(text)) = kids.first_mut() {
        let rest = text.trim_start().to_string();
        leading = text[..text.len() - rest.len()].to_string();
        *text = rest;
    }
    kids.retain(|kid| !matches!(kid, Inline::Text(t) if t.is_empty()));
    let mut trailing = String::new();
    if let Some(Inline::Text(text)) = kids.last_mut() {
        let rest = text.trim_end().to_string();
        trailing = text[rest.len()..].to_string();
        *text = rest;
    }
    kids.retain(|kid| !matches!(kid, Inline::Text(t) if t.is_empty()));
    (leading, trailing)
}

/// Pushes an inline, merging it into an identical formatting container before it (INL-06).
/// The containers of `out` are merged already: the children of `inline` join the last one.
fn merge_inline(out: &mut Vec<Inline>, inline: Inline) {
    let previous = out.last().and_then(format_of).map(|(format, _)| format);
    match into_format(inline) {
        Ok((format, children)) if previous == Some(format) => {
            if let Some(merged) = out.last_mut().and_then(children_mut) {
                for child in children {
                    merge_inline(merged, child);
                }
            }
        }
        Ok((format, children)) => out.push(build(format, children)),
        Err(inline) => push_inline(out, inline),
    }
}

/// Removes the spaces and tabs the parser strips at line edges, and the line
/// breaks that end a paragraph.
fn trim_line_edges(inlines: &mut Vec<Inline>, context: Context) {
    let len = inlines.len();
    for index in 0..len {
        let breaks = context == Context::Paragraph;
        let starts_line = index == 0 || (breaks && inlines[index - 1] == Inline::LineBreak);
        let ends_line = index + 1 == len || (breaks && inlines[index + 1] == Inline::LineBreak);
        if let Inline::Text(text) = &mut inlines[index] {
            let blank = [' ', '\t'];
            if starts_line {
                *text = text.trim_start_matches(blank).to_string();
            }
            if ends_line {
                *text = text.trim_end_matches(blank).to_string();
            }
        }
    }
    inlines.retain(|inline| !matches!(inline, Inline::Text(t) if t.is_empty()));
    if context == Context::Paragraph {
        while inlines.last() == Some(&Inline::LineBreak) {
            inlines.pop();
        }
    }
}
