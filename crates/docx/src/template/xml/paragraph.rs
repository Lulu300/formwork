//! The text of paragraphs, across their runs.

use std::ops::Range;

use formwork_core::edit::Edit;

use super::control::{control_name, is_checkbox};
use super::{CONTROL_MARK, Element, Replacement, is_line_break, text_lines};

/// A paragraph with its visible text, as needed to find and replace placeholders.
#[derive(Debug)]
pub(crate) struct Paragraph<'a> {
    /// The `w:p` element.
    pub element: &'a Element,
    /// Text of its own runs; nested text box paragraphs are separate.
    /// A checkbox content control shows as [`CONTROL_MARK`].
    pub text: String,
    /// The `w:t` elements and where their text sits in `text`.
    pub runs: Vec<TextRun<'a>>,
    /// Where the line breaks (`w:br`, `w:cr`) sit in `text`, which leaves them out.
    pub breaks: Vec<usize>,
    /// Checkbox content controls, with their offset in `text`.
    pub controls: Vec<(usize, &'a Element)>,
    /// The other content controls with a tag or title inside the paragraph, outermost
    /// first, with the byte range of `text` each one holds: a field's mark around its
    /// text, or a container around checkboxes.
    pub marks: Vec<(Range<usize>, &'a Element)>,
    /// The innermost content control with a tag or title around the whole paragraph.
    pub control: Option<&'a Element>,
    /// Where the paragraph sits.
    pub scope: Scope,
}

/// One `w:t` element of a [`Paragraph`].
#[derive(Debug)]
pub(crate) struct TextRun<'a> {
    pub element: &'a Element,
    /// Byte range of its text in [`Paragraph::text`].
    pub range: Range<usize>,
}

/// The table row and cell around a paragraph.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Scope {
    /// Start of the enclosing `w:tr`.
    pub row: Option<usize>,
    /// Start of the enclosing `w:tc`.
    pub cell: Option<usize>,
}

/// Every paragraph below `root`, in document order.
pub(crate) fn paragraphs<'a>(root: &'a Element, xml: &str) -> Vec<Paragraph<'a>> {
    let mut out = Vec::new();
    collect_paragraphs(root, xml, Scope::default(), None, &mut out);
    out
}

fn collect_paragraphs<'a>(
    element: &'a Element,
    xml: &str,
    scope: Scope,
    control: Option<&'a Element>,
    out: &mut Vec<Paragraph<'a>>,
) {
    for child in &element.children {
        match child.name.as_str() {
            "w:p" => push_paragraph(child, xml, scope, control, out),
            "w:tr" => {
                let row = Scope {
                    row: Some(child.span.start),
                    cell: None,
                };
                collect_paragraphs(child, xml, row, control, out);
            }
            "w:tc" => {
                let cell = Scope {
                    cell: Some(child.span.start),
                    ..scope
                };
                collect_paragraphs(child, xml, cell, control, out);
            }
            "w:sdt" => {
                let tagged = control_name(child, xml).map(|_| child).or(control);
                collect_paragraphs(child, xml, scope, tagged, out);
            }
            _ => collect_paragraphs(child, xml, scope, control, out),
        }
    }
}

fn push_paragraph<'a>(
    p: &'a Element,
    xml: &str,
    scope: Scope,
    control: Option<&'a Element>,
    out: &mut Vec<Paragraph<'a>>,
) {
    let index = out.len();
    out.push(Paragraph {
        element: p,
        text: String::new(),
        runs: Vec::new(),
        breaks: Vec::new(),
        controls: Vec::new(),
        marks: Vec::new(),
        control,
        scope,
    });
    collect_text(p, xml, scope, control, index, out);
}

/// Appends the text below `element` to paragraph `index`; nested paragraphs get their own
/// entry, inside the same `control`.
fn collect_text<'a>(
    element: &'a Element,
    xml: &str,
    scope: Scope,
    control: Option<&'a Element>,
    index: usize,
    out: &mut Vec<Paragraph<'a>>,
) {
    for child in &element.children {
        match child.name.as_str() {
            "w:t" => {
                let text = child.text(xml);
                let paragraph = &mut out[index];
                let start = paragraph.text.len();
                paragraph.text.push_str(&text);
                paragraph.runs.push(TextRun {
                    element: child,
                    range: start..paragraph.text.len(),
                });
            }
            _ if is_line_break(child, xml) => {
                let paragraph = &mut out[index];
                paragraph.breaks.push(paragraph.text.len());
            }
            "w:sdt" if is_checkbox(child) => {
                let paragraph = &mut out[index];
                paragraph.controls.push((paragraph.text.len(), child));
                paragraph.text.push(CONTROL_MARK);
            }
            "w:sdt" if control_name(child, xml).is_some() => {
                let start = out[index].text.len();
                let at = out[index].marks.len();
                collect_text(child, xml, scope, control, index, out);
                let paragraph = &mut out[index];
                let end = paragraph.text.len();
                paragraph.marks.insert(at, (start..end, child));
            }
            "w:p" => push_paragraph(child, xml, scope, control, out),
            _ => collect_text(child, xml, scope, control, index, out),
        }
    }
}

impl<'a> Paragraph<'a> {
    /// The content control with a tag or title around byte `at` of [`Paragraph::text`]:
    /// the innermost one inside the paragraph, else the one around the paragraph.
    pub(crate) fn control_at(&self, at: usize) -> Option<&'a Element> {
        self.marks
            .iter()
            .rev()
            .find(|(range, _)| range.contains(&at))
            .map(|(_, sdt)| *sdt)
            .or(self.control)
    }

    /// The text at `range` of [`Paragraph::text`] with its line breaks as `\n`: what a
    /// field shows there, one value per line (TPL-41). A break at either end is left out.
    pub(crate) fn text_with_breaks(&self, range: Range<usize>) -> String {
        let mut out = String::new();
        let mut at = range.start;
        for &line_end in self
            .breaks
            .iter()
            .filter(|&&b| range.start < b && b < range.end)
        {
            out.push_str(&self.text[at..line_end]);
            out.push('\n');
            at = line_end;
        }
        out.push_str(&self.text[at..range.end]);
        out
    }

    /// Edits that replace byte ranges of [`Paragraph::text`] with new text, across runs.
    ///
    /// The new text goes into the run where its range starts, so that run's formatting
    /// carries it; later runs only lose the replaced characters (TPL-01, TPL-03). A line
    /// break in the new text is a `w:br` (TPL-41).
    pub(crate) fn replace(&self, replacements: &[Replacement]) -> Vec<Edit> {
        let mut edits = Vec::new();
        for run in &self.runs {
            let text = &self.text[run.range.clone()];
            let mut new = String::new();
            let mut at = 0;
            let mut touched = false;
            for (range, value) in replacements {
                if range.end <= run.range.start || range.start >= run.range.end {
                    continue;
                }
                touched = true;
                let start = range.start.saturating_sub(run.range.start);
                new.push_str(&text[at..start]);
                if range.start >= run.range.start {
                    new.push_str(value);
                }
                at = (range.end - run.range.start).min(text.len());
            }
            if touched {
                new.push_str(&text[at..]);
                edits.push((run.element.span.clone(), text_lines(&new)));
            }
        }
        edits
    }
}
