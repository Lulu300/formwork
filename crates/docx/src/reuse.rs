//! Source reuse: DOCX → MD gives back the original Markdown text of each top-level
//! block left unchanged in Word (SPEC §8; TXT-05, QUO-01, IMG-08).
//!
//! At MD → DOCX, the generated document is read back, and each source block gets the
//! hash of the model it reads back as. At DOCX → MD, the blocks read from Word are
//! aligned with those hashes: a block whose model hash matches reuses its source text.
//! Equality is on the model, so a change of Markdown style alone is never an edit.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::mem::discriminant;
use std::ops::Range;
use std::path::Path;

use formwork_core::{EmbeddedMetadata, Error, Output, Profile, Warning, message};
use similar::{Algorithm, DiffTag, capture_diff_slices};

use crate::emit::emit;
use crate::markdown::{SourceNode, parse, parse_sourced};
use crate::model::Block;
use crate::package::{Package, sha256_hex};
use crate::read::ImagePlacer;

/// Warnings about structure Word cannot hold, which the source restores (QUO-01, QUO-02).
const RESTORED: [&str; 2] = ["QUO-01", "QUO-02"];

/// Fills `block_hashes` in the metadata of a generated DOCX. The body is read back
/// as DOCX → MD reads it, with images found in `base_dir`.
pub(crate) fn add_block_hashes(
    docx: &mut Package,
    profile: &Profile,
    base_dir: &Path,
) -> Result<(), Error> {
    let Some(mut metadata) = docx.metadata()? else {
        return Ok(());
    };
    let mut placer = ImagePlacer::new(&base_dir.join("source.md"), metadata.images.clone());
    let read = crate::read_body(docx, profile, Some(&metadata), &mut placer)?.value;
    metadata.block_hashes = read_back_hashes(&parse(&metadata.source).value, &read);
    docx.set_metadata(&metadata)
}

/// Emits the body read from Word as Markdown, reusing the source text of the blocks
/// left unchanged. Plain mode (no metadata) gives canonical Markdown.
pub(crate) fn emit_body(
    read: Output<Vec<Block>>,
    metadata: Option<&EmbeddedMetadata>,
) -> Output<String> {
    let Output {
        value: blocks,
        mut warnings,
    } = read;
    let Some(metadata) = metadata else {
        return canonical(&blocks, warnings);
    };
    let source = Source::new(&metadata.source);
    let stored = source.stored_hashes(&metadata.block_hashes);
    let segments = source.segments(&align(&stored, &hashes(&blocks)));
    if !segments.iter().any(|s| matches!(s, Segment::Reused(_))) {
        return canonical(&blocks, warnings);
    }
    // Every block that may hold a flattened quote comes from the source.
    let restored = segments.iter().all(|segment| match segment {
        Segment::Edited(i) => !matches!(
            blocks[*i],
            Block::Quote(_) | Block::Alert { .. } | Block::List(_)
        ),
        Segment::Reused(_) => true,
    });
    if restored {
        warnings.retain(|warning| !RESTORED.contains(&warning.id));
    }
    let model = source.model(&segments, &blocks);
    if let Some(text) = source.whole(&segments, &stored)
        && (text == source.text || means(&text, &model))
    {
        return Output {
            value: text,
            warnings,
        };
    }
    if let Some(mixed) = source.mixed(&segments, &blocks) {
        let emitted = emit(&mixed);
        if means(&emitted.value, &model) {
            warnings.extend(emitted.warnings);
            return Output {
                value: emitted.value,
                warnings,
            };
        }
        warnings.push(Warning::new(message::txt_05_not_reused()));
    }
    canonical(&model, warnings)
}

/// Canonical Markdown for `blocks`, after the warnings raised so far.
fn canonical(blocks: &[Block], mut warnings: Vec<Warning>) -> Output<String> {
    let emitted = emit(blocks);
    warnings.extend(emitted.warnings);
    Output {
        value: emitted.value,
        warnings,
    }
}

/// The hash of each block's model.
fn hashes(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .map(|block| sha256_hex(format!("{block:?}").as_bytes()))
        .collect()
}

/// For each source block, the hash of the block it reads back as, or an empty string
/// when Word holds no such block (e.g. a first heading moved to the title, HDG-05).
fn read_back_hashes(source: &[Block], read: &[Block]) -> Vec<String> {
    let new = hashes(read);
    let mut paired = vec![String::new(); source.len()];
    for op in capture_diff_slices(Algorithm::Myers, &hashes(source), &new) {
        let (old_range, new_range) = (op.old_range(), op.new_range());
        if op.tag() == DiffTag::Equal {
            for (old, new_index) in old_range.zip(new_range) {
                paired[old].clone_from(&new[new_index]);
            }
            continue;
        }
        // What Word cannot hold reads back as another block of the same kind, with no
        // more text (QUO-01, IMG-08). Only a kind found once on each side of the
        // changed run pairs: a block split in two, or two merged, is no match.
        let (old_blocks, new_blocks) = (&source[old_range.clone()], &read[new_range.clone()]);
        for (old, block) in old_blocks.iter().enumerate() {
            let same_kind = |b: &&Block| discriminant(*b) == discriminant(block);
            let mut matches = new_blocks.iter().enumerate().filter(|(_, b)| same_kind(b));
            if let (Some((new_index, read_block)), None) = (matches.next(), matches.next())
                && old_blocks.iter().filter(same_kind).count() == 1
                && letters(block).contains(&letters(read_block))
            {
                paired[old_range.start + old].clone_from(&new[new_range.start + new_index]);
            }
        }
    }
    paired
}

/// The letters and digits of a block's canonical Markdown: its text, markup left out.
fn letters(block: &Block) -> String {
    emit(std::slice::from_ref(block))
        .value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// The index pairs of the equal elements of two sequences, aligned in order.
fn equal_pairs<T: Eq + Hash + Ord>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    capture_diff_slices(Algorithm::Myers, old, new)
        .into_iter()
        .filter(|op| op.tag() == DiffTag::Equal)
        .flat_map(|op| op.old_range().zip(op.new_range()))
        .collect()
}

/// For each read block, the index of the source block it is unchanged from. Blocks are
/// aligned in order; a read block left over takes an unmatched source block elsewhere
/// with the same hash (a moved block).
fn align(stored: &[String], read: &[String]) -> Vec<Option<usize>> {
    let mut matched = vec![None; read.len()];
    let mut used = vec![false; stored.len()];
    for (old, new) in equal_pairs(stored, read) {
        matched[new] = Some(old);
        used[old] = true;
    }
    let mut unused: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (index, hash) in stored.iter().enumerate() {
        if !used[index] && !hash.is_empty() {
            unused.entry(hash).or_default().push_back(index);
        }
    }
    for (slot, hash) in matched.iter_mut().zip(read) {
        if slot.is_none() {
            *slot = unused.get_mut(hash.as_str()).and_then(VecDeque::pop_front);
        }
    }
    matched
}

/// A run of the body read from Word.
enum Segment {
    /// The blocks of a source unit, unchanged.
    Reused(usize),
    /// A read block that matches no source unit: changed or new.
    Edited(usize),
}

/// The source body, cut into its top-level nodes.
struct Source<'a> {
    text: &'a str,
    nodes: Vec<SourceNode>,
    /// The nodes that give blocks, the units of reuse.
    units: Vec<usize>,
    /// Unit and position in the unit of each source block, in order.
    blocks: Vec<(usize, usize)>,
}

impl<'a> Source<'a> {
    fn new(text: &'a str) -> Self {
        let nodes = parse_sourced(text).value;
        let units: Vec<usize> = (0..nodes.len())
            .filter(|&n| !nodes[n].blocks.is_empty())
            .collect();
        let blocks = units
            .iter()
            .enumerate()
            .flat_map(|(unit, &n)| (0..nodes[n].blocks.len()).map(move |k| (unit, k)))
            .collect();
        Self {
            text,
            nodes,
            units,
            blocks,
        }
    }

    /// The model of a unit.
    fn unit(&self, unit: usize) -> &[Block] {
        &self.nodes[self.units[unit]].blocks
    }

    /// The source text range of a unit.
    fn range(&self, unit: usize) -> Range<usize> {
        self.nodes[self.units[unit]].range.clone()
    }

    /// The read-back hashes of the source blocks. A file without them (written by
    /// 1.0.0) compares each block's own model: blocks Word cannot hold never match.
    fn stored_hashes(&self, block_hashes: &[String]) -> Vec<String> {
        if block_hashes.len() == self.blocks.len() {
            return block_hashes.to_vec();
        }
        let own: Vec<Block> = (0..self.units.len())
            .flat_map(|unit| self.unit(unit).iter().cloned())
            .collect();
        hashes(&own)
    }

    /// Cuts the read body into reused units and edited blocks. A unit is reused when
    /// all its blocks match, in order.
    fn segments(&self, matched: &[Option<usize>]) -> Vec<Segment> {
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
    fn model(&self, segments: &[Segment], read: &[Block]) -> Vec<Block> {
        segments
            .iter()
            .flat_map(|segment| match segment {
                Segment::Reused(unit) => self.unit(*unit).to_vec(),
                Segment::Edited(i) => vec![read[*i].clone()],
            })
            .collect()
    }

    /// The source text from the first reused unit on, when the read body is the
    /// source body: every unit reused, in order. Units Word does not hold (empty
    /// hash) may be left out at either end.
    fn whole(&self, segments: &[Segment], stored: &[String]) -> Option<String> {
        let units = segments
            .iter()
            .map(|segment| match segment {
                Segment::Reused(unit) => Some(*unit),
                Segment::Edited(_) => None,
            })
            .collect::<Option<Vec<_>>>()?;
        let (&first, &last) = (units.first()?, units.last()?);
        if units.windows(2).any(|pair| pair[1] != pair[0] + 1) {
            return None;
        }
        let in_word = |unit: usize| {
            self.blocks
                .iter()
                .zip(stored)
                .any(|(&(u, _), hash)| u == unit && !hash.is_empty())
        };
        if (0..first).chain(last + 1..self.units.len()).any(in_word) {
            return None;
        }
        let start = self.range(first).start;
        // The text after the last unit holds its definitions (footnotes, links).
        if last + 1 == self.units.len() {
            return Some(self.text[start..].to_owned());
        }
        Some(format!("{}\n", &self.text[start..self.range(last).end]))
    }

    /// The blocks to emit when only some units are reused: each run of reused units
    /// that were adjacent in the source becomes one raw `Html` block holding their
    /// source text. `None` when no unit can keep its text.
    fn mixed(&self, segments: &[Segment], read: &[Block]) -> Option<Vec<Block>> {
        // Each piece is its source text, if kept, and its model.
        let mut pieces: Vec<(Option<String>, Vec<Block>)> = Vec::new();
        let mut previous = None;
        for segment in segments {
            let current = match segment {
                Segment::Reused(unit) if self.standalone(*unit) => *unit,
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
                (Some((Some(text), model)), Some(unit))
                    if unit + 1 == current && self.plain_gap(unit) =>
                {
                    text.push_str(&self.text[self.range(unit).end..range.end]);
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

    /// Whether a unit's text alone gives its model: it uses no footnote or link
    /// definition from elsewhere in the source.
    fn standalone(&self, unit: usize) -> bool {
        parse(&self.text[self.range(unit)]).value == self.unit(unit)
    }

    /// Whether the source text between a unit and the next one holds no definition,
    /// only blank lines and nodes that give no blocks, such as `<!-- -->`.
    fn plain_gap(&self, unit: usize) -> bool {
        let (from, to) = (self.units[unit], self.units[unit + 1]);
        let mut at = self.nodes[from].range.end;
        for node in &self.nodes[from + 1..=to] {
            if node.footnote || !self.text[at..node.range.start].trim().is_empty() {
                return false;
            }
            at = node.range.end;
        }
        true
    }
}

/// Whether `markdown` gives `model`, or what canonical Markdown for `model` gives.
fn means(markdown: &str, model: &[Block]) -> bool {
    let parsed = parse(markdown).value;
    parsed == model || parsed == parse(&emit(model).value).value
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The body emitted for the blocks `read` gives, against a source without block
    /// hashes, as a 1.0.0 file has.
    fn reused(source: &str, read: &str) -> Output<String> {
        let metadata = EmbeddedMetadata {
            source: source.into(),
            ..EmbeddedMetadata::default()
        };
        emit_body(parse(read), Some(&metadata))
    }

    #[test]
    fn an_edited_block_brings_its_footnote_once() {
        let source = "Text[^1] here.\n\nOther\nline.\n\n[^1]: Note.\n";
        let out = reused(source, "Edited[^1] here.\n\nOther line.\n\n[^1]: Note.\n");
        assert_eq!(
            out.value,
            "Edited[^1] here.\n\nOther\nline.\n\n[^1]: Note.\n"
        );
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }

    #[test]
    fn lst_10_a_reused_list_stays_apart_from_an_edited_one() {
        let out = reused(
            "* a\n* b\n\n<!-- -->\n\n* c\n",
            "- a\n- b\n\n<!-- -->\n\n- d\n",
        );
        assert_eq!(out.value, "* a\n* b\n\n<!-- -->\n\n- d\n");
    }

    #[test]
    fn txt_05_text_that_would_change_meaning_falls_back_to_canonical() {
        // Next to the edited list, the indented code would become part of the item.
        let source = "- a\n\n<!-- -->\n\n    code\n";
        let out = reused(source, "- b\n\n<!-- -->\n\n    code\n");
        assert_eq!(out.value, "- b\n\n```\ncode\n```\n");
        let ids: Vec<_> = out.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["TXT-05"]);
    }

    #[test]
    fn plain_mode_and_unmatched_blocks_give_canonical_markdown() {
        let read = parse("* a\n\nText\nwrapped.\n");
        assert_eq!(emit_body(read, None).value, "- a\n\nText wrapped.\n");
        assert_eq!(reused("Other.\n", "* a\n").value, "- a\n");
    }

    #[test]
    fn a_block_word_cannot_hold_pairs_with_the_block_it_reads_back_as() {
        let source = parse("Text.\n\n> a\n>\n> > b\n\n# Title\n").value;
        let read = parse("Text.\n\n> a\n>\n> b\n").value;
        let paired = read_back_hashes(&source, &read);
        assert_eq!(paired[..2], hashes(&read));
        assert_eq!(paired[2], "");
        // Two quotes read back as one: neither is that block.
        let source = parse("> a\n\n> b\n").value;
        let read = parse("> a\n>\n> b\n").value;
        assert_eq!(read_back_hashes(&source, &read), ["", ""]);
        // A list split by the quote it holds (QUO-02): no part is the whole list.
        let source = parse("- a\n\n  > q\n- b\n").value;
        let read = parse("- a\n\n> q\n\n- b\n").value;
        assert_eq!(read_back_hashes(&source, &read), [""]);
    }
}
