//! The Markdown a document was made from, cut into the texts of its blocks, and what of it can
//! be written again as it was.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::hashes;
use crate::emit::emit;
use crate::markdown::{SourceNode, parse_sourced, parse_with_math};
use crate::model::Block;

/// A run of the body read from Word.
pub(super) enum Segment {
    /// The blocks of a source unit, unchanged.
    Reused(usize),
    /// A read block that matches no source unit: changed or new.
    Edited(usize),
}

/// The source body, cut into its top-level nodes and its definitions.
pub(super) struct Source<'a> {
    pub(super) text: &'a str,
    /// Whether the source is read with math (MTH-01).
    math: bool,
    nodes: Vec<SourceNode>,
    /// The nodes that give blocks, the units of reuse.
    pub(super) units: Vec<usize>,
    /// Unit and position in the unit of each source block, in order.
    pub(super) blocks: Vec<(usize, usize)>,
    /// Footnote and link reference definitions, in source order.
    definitions: Vec<Definition>,
}

/// The source text of footnote or link reference definitions.
struct Definition {
    range: Range<usize>,
    /// Normalized labels, `^` first for a footnote.
    labels: Vec<String>,
}

impl<'a> Source<'a> {
    pub(super) fn new(text: &'a str, math: bool) -> Self {
        let nodes = parse_sourced(text, math).value;
        let units: Vec<usize> = (0..nodes.len())
            .filter(|&n| !nodes[n].blocks.is_empty())
            .collect();
        let blocks = units
            .iter()
            .enumerate()
            .flat_map(|(unit, &n)| (0..nodes[n].blocks.len()).map(move |k| (unit, k)))
            .collect();
        let mut definitions: Vec<Definition> = nodes
            .iter()
            .filter_map(|node| {
                let name = node.footnote.as_ref()?;
                Some(Definition {
                    range: node.range.clone(),
                    labels: vec![normalize(&format!("^{name}"))],
                })
            })
            .chain(link_definitions(text, &nodes))
            .collect();
        definitions.sort_by_key(|definition| definition.range.start);
        Self {
            text,
            math,
            nodes,
            units,
            blocks,
            definitions,
        }
    }

    /// The model of a unit.
    pub(super) fn unit(&self, unit: usize) -> &[Block] {
        &self.nodes[self.units[unit]].blocks
    }

    /// The source text range of a unit.
    fn range(&self, unit: usize) -> Range<usize> {
        self.nodes[self.units[unit]].range.clone()
    }

    /// The read-back hashes of the source blocks. A file without them (written by
    /// 1.0.0) compares each block's own model: blocks Word cannot hold never match.
    pub(super) fn stored_hashes(&self, block_hashes: &[String]) -> Vec<String> {
        if block_hashes.len() == self.blocks.len() {
            return block_hashes.to_vec();
        }
        hashes(&self.model_of_all())
    }

    /// Cuts the read body into reused units and edited blocks. A unit is reused when
    /// all its blocks match, in order.
    pub(super) fn segments(&self, matched: &[Option<usize>]) -> Vec<Segment> {
        let mut segments = Vec::new();
        let mut i = 0;
        while i < matched.len() {
            if let Some(first) = matched[i] {
                let (unit, position) = self.blocks[first];
                let len = self.unit(unit).len();
                if position == 0 && (0..len).all(|k| matched.get(i + k) == Some(&Some(first + k))) {
                    segments.push(Segment::Reused(unit));
                    i += len;
                    continue;
                }
            }
            segments.push(Segment::Edited(i));
            i += 1;
        }
        segments
    }

    /// The model the output must have: the source model of reused units, which
    /// restores what Word cannot hold, and the read model of edited blocks.
    pub(super) fn model(&self, segments: &[Segment], read: &[Block]) -> Vec<Block> {
        segments
            .iter()
            .flat_map(|segment| match segment {
                Segment::Reused(unit) => self.unit(*unit).to_vec(),
                Segment::Edited(i) => vec![read[*i].clone()],
            })
            .collect()
    }

    /// The model of every unit, in order.
    pub(super) fn model_of_all(&self) -> Vec<Block> {
        (0..self.units.len())
            .flat_map(|unit| self.unit(unit).iter().cloned())
            .collect()
    }

    /// The source text when the read body is the source body: every unit reused, in
    /// order. Units Word does not hold (empty hash) may be left out anywhere, such as HTML
    /// without text (HTM-01); the definitions before the first unit stay.
    pub(super) fn whole(&self, segments: &[Segment], stored: &[String]) -> Option<String> {
        let units = segments
            .iter()
            .map(|segment| match segment {
                Segment::Reused(unit) => Some(*unit),
                Segment::Edited(_) => None,
            })
            .collect::<Option<Vec<_>>>()?;
        let (&first, &last) = (units.first()?, units.last()?);
        if units.windows(2).any(|pair| pair[1] <= pair[0]) {
            return None;
        }
        let in_word = |unit: usize| {
            self.blocks
                .iter()
                .zip(stored)
                .any(|(&(u, _), hash)| u == unit && !hash.is_empty())
        };
        if (0..self.units.len()).any(|unit| in_word(unit) && units.binary_search(&unit).is_err()) {
            return None;
        }
        let all = (0..self.definitions.len()).collect();
        let start = self.range(first).start;
        let (leading, _) = self.between(0..start, &all);
        let mut text = without_leading_blank_lines(&leading).to_owned();
        // The text after the last unit holds its definitions (footnotes, links).
        if last + 1 == self.units.len() {
            text.push_str(&self.text[start..]);
        } else {
            text.push_str(&self.text[start..self.range(last).end]);
            text.push('\n');
        }
        Some(text)
    }

    /// The blocks to emit when only some units are reused: each run of reused units
    /// that were adjacent in the source becomes one raw `Html` block holding their
    /// source text. The definitions they use stay in place when the text around them
    /// is kept, else they follow the body. `None` when no unit can keep its text.
    pub(super) fn mixed(&self, segments: &[Segment], read: &[Block]) -> Option<Vec<Block>> {
        let uses: HashMap<usize, BTreeSet<usize>> = segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::Reused(unit) => Some(*unit),
                Segment::Edited(_) => None,
            })
            .filter_map(|unit| Some((unit, self.reusable(unit)?)))
            .collect();
        let needed: BTreeSet<usize> = uses.values().flatten().copied().collect();
        let mut placed = BTreeSet::new();
        // Each piece is its source text, if kept, and its model.
        let mut pieces: Vec<(Option<String>, Vec<Block>)> = Vec::new();
        let mut previous = None;
        for segment in segments {
            let current = match segment {
                Segment::Reused(unit) if uses.contains_key(unit) => *unit,
                Segment::Reused(unit) => {
                    pieces.push((None, self.unit(*unit).to_vec()));
                    previous = None;
                    continue;
                }
                Segment::Edited(i) => {
                    pieces.push((None, vec![read[*i].clone()]));
                    previous = None;
                    continue;
                }
            };
            let range = self.range(current);
            match (pieces.last_mut(), previous) {
                (Some((Some(text), model)), Some(unit)) if unit + 1 == current => {
                    let (gap, kept) = self.between(self.range(unit).end..range.start, &needed);
                    placed.extend(kept);
                    text.push_str(&gap);
                    text.push_str(&self.text[range]);
                    model.extend_from_slice(self.unit(current));
                }
                _ => pieces.push((
                    Some(self.text[range].to_owned()),
                    self.unit(current).to_vec(),
                )),
            }
            previous = Some(current);
        }
        if pieces.iter().all(|(text, _)| text.is_none()) {
            return None;
        }
        // Two adjacent lists would merge: the emitter only parts the lists it writes (LST-10).
        for k in 1..pieces.len() {
            let (before, after) = pieces.split_at_mut(k);
            let (left, right) = (&mut before[k - 1], &mut after[0]);
            if !matches!(left.1.last(), Some(Block::List(_)))
                || !matches!(right.1.first(), Some(Block::List(_)))
            {
                continue;
            }
            match (&mut left.0, &mut right.0) {
                (Some(text), _) => text.push_str("\n\n<!-- -->"),
                (None, Some(text)) => text.insert_str(0, "<!-- -->\n\n"),
                (None, None) => {}
            }
        }
        let rest: Vec<usize> = needed.difference(&placed).copied().collect();
        if !rest.is_empty() {
            pieces.push((Some(self.definition_text(&rest)), Vec::new()));
        }
        Some(
            pieces
                .into_iter()
                .flat_map(|(text, model)| match text {
                    Some(text) => vec![Block::Html(text)],
                    None => model,
                })
                .collect(),
        )
    }

    /// The definitions a unit uses, when its text with them gives its model; `None`
    /// when it does not, and its text cannot be reused.
    fn reusable(&self, unit: usize) -> Option<BTreeSet<usize>> {
        let text = &self.text[self.range(unit)];
        let uses = self.uses(text);
        let with = format!("{text}\n\n{}", self.definition_text(&uses));
        (parse_with_math(&with, self.math).value == self.unit(unit)).then_some(uses)
    }

    /// The definitions `text` refers to, and those they refer to in turn.
    fn uses(&self, text: &str) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let mut pending = vec![text];
        while let Some(text) = pending.pop() {
            for label in references(text) {
                for (index, definition) in self.definitions.iter().enumerate() {
                    if definition.labels.contains(&label) && found.insert(index) {
                        pending.push(&self.text[definition.range.clone()]);
                    }
                }
            }
        }
        found
    }

    /// The source text of some definitions, one blank line apart.
    fn definition_text<'s>(&self, definitions: impl IntoIterator<Item = &'s usize>) -> String {
        definitions
            .into_iter()
            .map(|&index| &self.text[self.definitions[index].range.clone()])
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// The source text of `range`, which lies between units, with only the definitions
    /// in `keep`. When a unit or another definition is left out, what remains is one
    /// blank line apart. Also gives the definitions kept.
    fn between(&self, range: Range<usize>, keep: &BTreeSet<usize>) -> (String, Vec<usize>) {
        let inside = |r: &Range<usize>| range.start <= r.start && r.end <= range.end;
        let definitions: Vec<usize> = (0..self.definitions.len())
            .filter(|&index| inside(&self.definitions[index].range))
            .collect();
        let kept: Vec<usize> = definitions
            .iter()
            .copied()
            .filter(|index| keep.contains(index))
            .collect();
        let has_unit = self.units.iter().any(|&n| inside(&self.nodes[n].range));
        if !has_unit && kept.len() == definitions.len() {
            return (self.text[range].to_owned(), kept);
        }
        // Nodes without blocks, such as `<!-- -->`, and the kept definitions.
        let mut items: Vec<Range<usize>> = self
            .nodes
            .iter()
            .filter(|node| node.blocks.is_empty() && node.footnote.is_none())
            .map(|node| node.range.clone())
            .filter(|r| inside(r))
            .chain(
                kept.iter()
                    .map(|&index| self.definitions[index].range.clone()),
            )
            .collect();
        items.sort_by_key(|r| r.start);
        let mut text = String::from("\n\n");
        for item in items {
            text.push_str(&self.text[item]);
            text.push_str("\n\n");
        }
        (text, kept)
    }
}

/// The link reference definitions of a body: the lines outside its nodes, which
/// comrak takes out of the tree, cut at blank lines.
fn link_definitions(text: &str, nodes: &[SourceNode]) -> Vec<Definition> {
    static LABEL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^ {0,3}\[((?:[^\[\]\\]|\\.)+)\]:").expect("valid regex"));
    let ranges = nodes.iter().map(|node| node.range.clone());
    let mut definitions = Vec::new();
    let mut at = 0;
    for node in ranges.chain(std::iter::once(text.len()..text.len())) {
        let mut start = None;
        let mut position = at;
        let gap = &text[at..node.start.max(at)];
        // A last empty line closes a definition that runs to the next node.
        for line in gap.split_inclusive('\n').chain(std::iter::once("")) {
            let blank = line.trim().is_empty();
            if let (true, Some(from)) = (blank, start) {
                let end = from + text[from..position].trim_end().len();
                definitions.push(Definition {
                    range: from..end,
                    labels: LABEL
                        .captures_iter(&text[from..end])
                        .map(|c| normalize(&c[1]))
                        .collect(),
                });
                start = None;
            } else if !blank && start.is_none() {
                start = Some(position);
            }
            position += line.len();
        }
        at = node.end.max(at);
    }
    definitions
}

/// The normalized texts between square brackets: the labels a text may use.
fn references(text: &str) -> Vec<String> {
    static BRACKETS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\[((?:[^\[\]\\]|\\.)*)\]").expect("valid regex"));
    BRACKETS
        .captures_iter(text)
        .map(|c| normalize(&c[1]))
        .collect()
}

/// A label as Markdown matches it: case and runs of white space do not count.
fn normalize(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `text` from its first line that is not blank.
fn without_leading_blank_lines(text: &str) -> &str {
    let content = text.len() - text.trim_start().len();
    if content == text.len() {
        return "";
    }
    &text[text[..content].rfind('\n').map_or(0, |at| at + 1)..]
}

/// Whether `markdown` gives `model`, or what canonical Markdown for `model` gives.
pub(super) fn means(markdown: &str, model: &[Block], math: bool) -> bool {
    let parsed = parse_with_math(markdown, math).value;
    parsed == model || parsed == parse_with_math(&emit(model).value, math).value
}
