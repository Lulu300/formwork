//! The formatting of flat runs as nested inlines.

use std::ops::Range;

use super::paragraph::trim_edges;
use super::{Atom, BOLD, ITALIC, Leaf, STRIKE, SUBSCRIPT, SUPERSCRIPT, UNDERLINE};
use crate::model::{Inline, push_inline};

/// Run formats, outermost first when spans are equally long (bold + italic is `*` around `**`).
type Wrapper = fn(Vec<Inline>) -> Inline;

pub(super) const FORMATS: [(u8, Wrapper); 6] = [
    (ITALIC, Inline::Emphasis),
    (BOLD, Inline::Strong),
    (STRIKE, Inline::Strikethrough),
    (UNDERLINE, Inline::Underline),
    (SUBSCRIPT, Inline::Subscript),
    (SUPERSCRIPT, Inline::Superscript),
];

// ---- Building nested inlines from flat runs ----

/// Inlines in the form this reader gives back for the runs Formwork writes from them:
/// formats nested by [`nest`], edge spaces outside formats, the content trimmed. The cells
/// of an HTML table are stored in this form, so that a table reads back equal (TBL-09).
pub(crate) fn canonical(inlines: &[Inline]) -> Vec<Inline> {
    let mut atoms = Vec::new();
    flatten(inlines, 0, &mut atoms);
    let mut content = nest(atoms);
    trim_edges(&mut content);
    content
}

/// Turns inlines into atoms with the formats that apply to them, as runs give them.
/// Code, links, pictures, comments and notes carry no format, as the reader reads them.
fn flatten(inlines: &[Inline], fmt: u8, out: &mut Vec<Atom>) {
    for inline in inlines {
        let atom = |fmt, leaf| Atom { fmt, leaf };
        match inline {
            Inline::Emphasis(content) => flatten(content, fmt | ITALIC, out),
            Inline::Strong(content) => flatten(content, fmt | BOLD, out),
            Inline::Strikethrough(content) => flatten(content, fmt | STRIKE, out),
            Inline::Underline(content) => flatten(content, fmt | UNDERLINE, out),
            Inline::Subscript(content) => flatten(content, fmt | SUBSCRIPT, out),
            Inline::Superscript(content) => flatten(content, fmt | SUPERSCRIPT, out),
            Inline::Text(text) => out.push(atom(fmt, Leaf::Text(text.clone()))),
            Inline::Code(code) => out.push(atom(0, Leaf::Code(code.clone()))),
            Inline::LineBreak => out.push(atom(fmt, Leaf::Inline(Inline::LineBreak))),
            Inline::Link {
                url,
                title,
                content,
            } => {
                let mut inner = Vec::new();
                flatten(content, fmt, &mut inner);
                let link = Inline::Link {
                    url: url.clone(),
                    title: title.clone(),
                    content: nest(inner),
                };
                out.push(atom(0, Leaf::Inline(link)));
            }
            Inline::Image { .. } | Inline::Comment(_) | Inline::Footnote(_) | Inline::Math(_) => {
                out.push(atom(0, Leaf::Inline(inline.clone())));
            }
        }
    }
}

/// Rebuilds nesting from flat formatted atoms: the longest span of one format
/// becomes the outer element, then the rest is nested inside and around it (INL-01).
pub(super) fn nest(mut atoms: Vec<Atom>) -> Vec<Inline> {
    let runs = FormatRuns::new(&atoms);
    let mut out = Vec::new();
    let all = 0..atoms.len();
    runs.nest(&mut atoms, all, 0, &mut out);
    out
}

/// The runs of consecutive atoms that have each format, indexed so that the first longest
/// run within any range is found without scanning the range.
struct FormatRuns {
    /// For each of `FORMATS`: its runs, in order, and their sparse table.
    formats: Vec<(Vec<Range<usize>>, SparseTable)>,
}

/// Level `k` holds, for each run, the index of the first longest of the `2^k` runs from it.
type SparseTable = Vec<Vec<usize>>;

impl FormatRuns {
    fn new(atoms: &[Atom]) -> Self {
        let formats = FORMATS
            .iter()
            .map(|(bit, _)| {
                let mut runs: Vec<Range<usize>> = Vec::new();
                for (index, atom) in atoms.iter().enumerate() {
                    if atom.fmt & bit == 0 {
                        continue;
                    }
                    match runs.last_mut() {
                        Some(run) if run.end == index => run.end += 1,
                        _ => runs.push(index..index + 1),
                    }
                }
                let mut levels = vec![(0..runs.len()).collect::<Vec<_>>()];
                while let Some(last) = levels.last()
                    && 2 << (levels.len() - 1) <= runs.len()
                {
                    let half = 1 << (levels.len() - 1);
                    let level = (0..=runs.len() - 2 * half)
                        .map(|i| longer(&runs, last[i], last[i + half]))
                        .collect();
                    levels.push(level);
                }
                (runs, levels)
            })
            .collect();
        Self { formats }
    }

    /// The first longest run of the format `FORMATS[format]` within `range`.
    fn first_longest(&self, format: usize, range: &Range<usize>) -> Option<Range<usize>> {
        let (runs, levels) = &self.formats[format];
        let first = runs.partition_point(|run| run.end <= range.start);
        let end = runs.partition_point(|run| run.start < range.end);
        if first >= end {
            return None;
        }
        let clip = |run: &Range<usize>| run.start.max(range.start)..run.end.min(range.end);
        let mut best = clip(&runs[first]);
        // The runs between the first and the last lie wholly in `range`.
        if first + 1 < end - 1 {
            let (from, to) = (first + 1, end - 1);
            let level = (to - from).ilog2() as usize;
            let middle = longer(runs, levels[level][from], levels[level][to - (1 << level)]);
            if runs[middle].len() > best.len() {
                best = runs[middle].clone();
            }
        }
        if end - 1 > first && clip(&runs[end - 1]).len() > best.len() {
            best = clip(&runs[end - 1]);
        }
        Some(best)
    }

    /// Pushes the inlines of `atoms[range]` to `out`, the formats of `done` taken out by
    /// the spans around it. The range after each outer span is read in the same loop.
    fn nest(&self, atoms: &mut [Atom], mut range: Range<usize>, done: u8, out: &mut Vec<Inline>) {
        while !range.is_empty() {
            let mut best: Option<(Range<usize>, usize)> = None;
            for (index, (bit, _)) in FORMATS.iter().enumerate() {
                if done & bit != 0 {
                    continue;
                }
                if let Some(span) = self.first_longest(index, &range)
                    && best
                        .as_ref()
                        .is_none_or(|(best, _)| span.len() > best.len())
                {
                    best = Some((span, index));
                }
            }
            let Some((span, index)) = best else {
                let mut leaves = Vec::new();
                for atom in &mut atoms[range] {
                    push_leaf(
                        &mut leaves,
                        std::mem::replace(&mut atom.leaf, Leaf::PageBreak),
                    );
                }
                for inline in leaves {
                    push_inline(out, inline);
                }
                return;
            };
            let (bit, make) = FORMATS[index];
            self.nest(atoms, range.start..span.start, done, out);
            let mut inner = Vec::new();
            self.nest(atoms, span.clone(), done | bit, &mut inner);
            for inline in wrap(make, inner) {
                push_inline(out, inline);
            }
            range.start = span.end;
        }
    }
}

/// Of the runs at `a` and `b`, `a` first, the longer one; `a` when they are as long.
fn longer(runs: &[Range<usize>], a: usize, b: usize) -> usize {
    if runs[b].len() > runs[a].len() { b } else { a }
}

pub(super) fn push_leaf(out: &mut Vec<Inline>, leaf: Leaf) {
    match leaf {
        Leaf::Text(text) => push_inline(out, Inline::Text(text)),
        Leaf::Code(code) => match out.last_mut() {
            Some(Inline::Code(previous)) => previous.push_str(&code),
            _ => out.push(Inline::Code(code)),
        },
        Leaf::Inline(Inline::Math(latex)) | Leaf::DisplayMath(latex) => {
            // `$a$$b$` would read as other Markdown: equations side by side are apart.
            if matches!(out.last(), Some(Inline::Math(_))) {
                push_inline(out, Inline::Text(" ".to_owned()));
            }
            push_inline(out, Inline::Math(latex));
        }
        Leaf::Inline(inline) => push_inline(out, inline),
        // Inline content cannot hold a block: a display equation is inline math there,
        // or its text inline code on one line.
        Leaf::DisplayText(lines) => push_leaf(out, Leaf::Code(lines.replace('\n', " "))),
        // Diagrams are placed as images before inlines are built; the source stands in for
        // one that is not, so that nothing is lost.
        Leaf::Diagram(diagram) => push_leaf(out, Leaf::Code(diagram.source.replace('\n', " "))),
        Leaf::Hidden(_) | Leaf::PageBreak => {}
    }
}

/// Wraps inlines in a format, moving the spaces at the edges outside it (INL-02).
pub(super) fn wrap(make: Wrapper, mut inner: Vec<Inline>) -> Vec<Inline> {
    let leading = take_edge_space(&mut inner, true);
    let trailing = take_edge_space(&mut inner, false);
    let mut out = Vec::new();
    push_inline(&mut out, Inline::Text(leading));
    if !inner.is_empty() {
        out.push(make(inner));
    }
    push_inline(&mut out, Inline::Text(trailing));
    out
}

/// Removes and returns the whitespace at the start or end of the inlines.
fn take_edge_space(inlines: &mut Vec<Inline>, start: bool) -> String {
    let mut taken = String::new();
    loop {
        let element = if start {
            inlines.first_mut()
        } else {
            inlines.last_mut()
        };
        let Some(Inline::Text(text)) = element else {
            break;
        };
        let kept = if start {
            text.trim_start()
        } else {
            text.trim_end()
        }
        .to_owned();
        let removed = if start {
            text[..text.len() - text.trim_start().len()].to_owned()
        } else {
            text[text.trim_end().len()..].to_owned()
        };
        taken = if start {
            taken + &removed
        } else {
            removed + &taken
        };
        if kept.is_empty() {
            inlines.remove(if start { 0 } else { inlines.len() - 1 });
        } else {
            *text = kept;
            break;
        }
    }
    taken
}
