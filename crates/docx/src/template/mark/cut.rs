//! A run cut in two where a mark starts or ends inside it.

use quick_xml::escape::unescape;

use super::{CHANGE, Rank};
use crate::template::xml::{Edit, Element, Paragraph, set_attr};

/// Where a mark starts or ends: at the edge of a run, or inside it, which splits the run
/// in two with the same properties.
pub(super) struct Cut<'a> {
    pub(super) run: &'a Element,
    /// The byte where the mark's tags go.
    at: usize,
    /// The start of the text where the cut is, to compare the controls around it.
    pub(super) text_at: usize,
    split: Split<'a>,
}

pub(super) enum Split<'a> {
    /// At the edge of the run.
    None,
    /// Between two children of the run.
    Children,
    /// Inside the text of this `w:t`.
    Text(&'a Element),
}

impl<'a> Cut<'a> {
    /// Adds the edits that put `tags` at the cut, splitting its run as needed.
    pub(super) fn insert(&self, xml: &str, tags: &str, rank: Rank, edits: &mut Vec<(Edit, Rank)>) {
        let reopen = || {
            let start = &xml[self.run.span.start..self.run.inner.start];
            let rpr = self.run.child("w:rPr").map_or("", |r| r.raw(xml));
            format!("{start}{rpr}")
        };
        let text = match self.split {
            Split::None => tags.to_owned(),
            Split::Children => format!("</w:r>{tags}{}", reopen()),
            Split::Text(t) => {
                // Both halves keep their spaces.
                if let Some(edit) = set_attr(t, xml, "xml:space", Some("preserve"))
                    && !edits.iter().any(|((range, _), _)| *range == edit.0)
                {
                    edits.push((edit, CHANGE));
                }
                format!(
                    r#"</w:t></w:r>{tags}{}<w:t xml:space="preserve">"#,
                    reopen()
                )
            }
        };
        edits.push(((self.at..self.at, text), rank));
    }
}

/// The cut at byte `at` of the text of `paragraph`: where a mark `start`s, else where it
/// ends. `None` when the text there is not straight in a run.
pub(super) fn cut<'a>(
    paragraph: &Paragraph<'a>,
    xml: &str,
    at: usize,
    start: bool,
) -> Option<Cut<'a>> {
    let text = paragraph.runs.iter().find(|r| {
        if start {
            r.range.start <= at && at < r.range.end
        } else {
            r.range.start < at && at <= r.range.end
        }
    })?;
    let t = text.element;
    let run = paragraph.element.enclosing("w:r", t.span.start)?;
    if !run.children.iter().any(|c| c.span == t.span) {
        return None;
    }
    let k = at - text.range.start;
    let length = text.range.len();
    let content = || run.children.iter().filter(|c| c.name != "w:rPr");
    let before = k > 0 || content().any(|c| c.span.end <= t.span.start);
    let after = k < length || content().any(|c| c.span.start >= t.span.end);
    let (at, split) = if !before {
        (run.span.start, Split::None)
    } else if !after {
        (run.span.end, Split::None)
    } else if k == 0 {
        (t.span.start, Split::Children)
    } else if k == length {
        (t.span.end, Split::Children)
    } else {
        let raw = &xml[t.inner.clone()];
        (t.inner.start + raw_offset(raw, k), Split::Text(t))
    };
    Some(Cut {
        run,
        at,
        text_at: t.span.start,
        split,
    })
}

/// The byte of the escaped text `raw` where byte `k` of its unescaped text is.
pub(super) fn raw_offset(raw: &str, k: usize) -> usize {
    let (mut plain, mut at) = (0, 0);
    while plain < k && at < raw.len() {
        let length = match raw[at..].strip_prefix('&') {
            Some(entity) => entity.find(';').map_or(1, |end| end + 2),
            None => raw[at..].chars().next().map_or(1, char::len_utf8),
        };
        let piece = &raw[at..at + length];
        plain += unescape(piece).map_or(piece.len(), |text| text.len());
        at += length;
    }
    at
}
