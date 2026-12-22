//! Which blocks read back from Word are the ones written, by their hashes.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::hash::Hash;
use std::mem::discriminant;
use std::sync::LazyLock;

use regex::Regex;
use sha2::{Digest, Sha256};
use similar::{Algorithm, DiffTag, capture_diff_slices};

use super::hashes;
use super::source::Source;
use crate::emit::emit;
use crate::html_table::HtmlTable;
use crate::model::Block;
use crate::write::{html_text, visit_blocks};

/// For each source block, the hash of the block it reads back as, or an empty string
/// when Word holds no such block (e.g. a first heading moved to the title, HDG-05).
pub(super) fn read_back_hashes(source: &[Block], read: &[Block]) -> Vec<String> {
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
        let (old_blocks, new_blocks) = (&source[old_range.clone()], &read[new_range.clone()]);
        // A container Word splits reads back as a run: the next block of its kind, with
        // part of its text, then blocks that hold exactly the rest, whichever item held
        // them (LST-04, QUO-02). It pairs with the run's group hash.
        let (mut grouped_old, mut grouped_new) = (BTreeSet::new(), BTreeSet::new());
        let mut from = 0;
        let containers = old_blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| is_container(b));
        for (old, block) in containers {
            let Some(first) = (from..new_blocks.len()).find(|&k| same_kind(&new_blocks[k], block))
            else {
                continue;
            };
            if !is_subsequence(&letters(&new_blocks[first]), &letters(block)) {
                continue;
            }
            from = first + 1;
            if let Some(count) =
                lost_blocks(block, &new_blocks[first], new_blocks[from..].iter(), false)
            {
                let start = new_range.start + first;
                paired[old_range.start + old] = group_hash(&new[start..=start + count]);
                grouped_old.insert(old);
                grouped_new.extend(first..=first + count);
                from += count;
            }
        }
        // What Word cannot hold reads back as another block of the same kind, with no
        // text the source lacks (QUO-01, IMG-08, INL-01, TBL-09). The blocks of a kind pair
        // in order when the changed run has as many on each side: a block split in two, or
        // two merged, is no match.
        let old_rest: Vec<usize> = (0..old_blocks.len())
            .filter(|old| !grouped_old.contains(old))
            .collect();
        let new_rest: Vec<usize> = (0..new_blocks.len())
            .filter(|new_index| !grouped_new.contains(new_index))
            .collect();
        for &old in &old_rest {
            let block = &old_blocks[old];
            let of_kind = |blocks: &[Block], rest: &[usize]| -> Vec<usize> {
                rest.iter()
                    .copied()
                    .filter(|&i| same_kind(&blocks[i], block))
                    .collect()
            };
            let (olds, news) = (
                of_kind(old_blocks, &old_rest),
                of_kind(new_blocks, &new_rest),
            );
            let rank = olds
                .iter()
                .position(|&o| o == old)
                .expect("the block is of its kind");
            if olds.len() == news.len()
                && is_subsequence(&letters(&new_blocks[news[rank]]), &letters(block))
            {
                paired[old_range.start + old].clone_from(&new[new_range.start + news[rank]]);
            }
        }
    }
    paired
}

/// The hash of each leading run of `hashes`, shortest first. The hash of a run of read
/// blocks that one source block reads back as is its group hash.
fn group_hashes(hashes: &[String]) -> impl Iterator<Item = String> + '_ {
    let mut hasher = Sha256::new();
    hashes.iter().enumerate().map(move |(index, hash)| {
        if index > 0 {
            hasher.update(b",");
        }
        hasher.update(hash);
        format!("{:x}", hasher.clone().finalize())
    })
}

/// The group hash of a run of read blocks.
pub(super) fn group_hash(hashes: &[String]) -> String {
    group_hashes(hashes).last().unwrap_or_default()
}

/// The read blocks with each run that one source block reads back as (its group hash is
/// stored) replaced by that source block, and the hash of each.
pub(super) fn join_groups(
    source: &Source,
    stored: &[String],
    read: Vec<Block>,
) -> (Vec<Block>, Vec<String>) {
    let single = hashes(&read);
    let known: BTreeSet<&str> = stored.iter().map(String::as_str).collect();
    let mut owner: HashMap<&str, usize> = HashMap::new();
    for (index, hash) in stored.iter().enumerate().rev() {
        owner.insert(hash, index);
    }
    // A run is no longer than the largest source container has parts, so that edited
    // blocks after a list cost little.
    let longest = (0..source.units.len())
        .flat_map(|unit| source.unit(unit))
        .filter(|block| is_container(block))
        .map(parts)
        .max()
        .unwrap_or(0);
    let (mut blocks, mut out) = (Vec::new(), Vec::new());
    let mut read = read.into_iter().enumerate().peekable();
    while let Some((start, block)) = read.next() {
        let group = is_container(&block)
            .then(|| {
                let limit = single.len().min(start + longest);
                // A run never holds a block Word gave back on its own.
                let end = (start + 1..limit)
                    .find(|&end| known.contains(single[end].as_str()))
                    .unwrap_or(limit);
                group_hashes(&single[start..end])
                    .enumerate()
                    .skip(1)
                    .find_map(|(last, hash)| Some((*owner.get(hash.as_str())?, hash, start + last)))
            })
            .flatten();
        match group {
            Some((index, hash, last)) => {
                let (unit, position) = source.blocks[index];
                blocks.push(source.unit(unit)[position].clone());
                out.push(hash);
                while read.next_if(|(next, _)| *next <= last).is_some() {}
            }
            None => {
                blocks.push(block);
                out.push(single[start].clone());
            }
        }
    }
    (blocks, out)
}

/// The blocks and list items `block` holds, itself included: the most read blocks Word
/// can split it into.
pub(super) fn parts(block: &Block) -> usize {
    let mut count = 0;
    visit_blocks(std::slice::from_ref(block), &mut |b| {
        count += 1 + match b {
            Block::List(list) => list.items.len(),
            _ => 0,
        }
    });
    count
}

/// An alert, a quote or a list: a block that holds other blocks.
fn is_container(block: &Block) -> bool {
    matches!(
        block,
        Block::Alert { .. } | Block::Quote(_) | Block::List(_)
    )
}

/// Whether `block` or a block nested in it passes `test`.
pub(super) fn holds(block: &Block, test: fn(&Block) -> bool) -> bool {
    let mut found = false;
    visit_blocks(std::slice::from_ref(block), &mut |b| found |= test(b));
    found
}

/// A quote or an alert, which Word keeps outside a list item (QUO-02, QUO-05).
pub(super) fn is_quote_or_alert(block: &Block) -> bool {
    matches!(block, Block::Alert { .. } | Block::Quote(_))
}

/// A list with an item holding a table or a heading, which Word keeps outside the list
/// (LST-04).
pub(super) fn has_item_apart(block: &Block) -> bool {
    let Block::List(list) = block else {
        return false;
    };
    list.items
        .iter()
        .flat_map(|item| &item.content)
        .any(|b| matches!(b, Block::Table(_) | Block::Html(_) | Block::Heading { .. }))
}

/// Whether two blocks are of the same kind for pairing: a table is one, written as HTML
/// or as a pipe table (TBL-09, TBL-04).
fn same_kind(a: &Block, b: &Block) -> bool {
    let table = |block: &Block| matches!(block, Block::Html(_) | Block::Table(_));
    discriminant(a) == discriminant(b) || (table(a) && table(b))
}

/// The letters and digits of a block's canonical Markdown: its text, markup and the
/// names of its formatting tags left out, since Word may split formatting into more tags
/// than the source has (HTM-01). A table counts the text of its HTML, so that
/// both forms of one table compare (TBL-09). A list counts its items' blocks, not their
/// numbers: the parts of a numbered list that Word splits read back numbered from 1
/// (LST-04).
fn letters(block: &Block) -> String {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"</?[A-Za-z][A-Za-z0-9]*>").expect("valid regex"));
    let text = match block {
        Block::List(list) => {
            return list
                .items
                .iter()
                .flat_map(|item| &item.content)
                .map(letters)
                .collect();
        }
        Block::Html(html) => html_text(html),
        Block::Table(table) => html_text(&HtmlTable::from(table).into_html()),
        _ => TAG
            .replace_all(&emit(std::slice::from_ref(block)).value, "")
            .into_owned(),
    };
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Unmatches each read block whose source is a container (an alert, a quote, a list) and
/// lost blocks that come back whole, in order, as the first unmatched read blocks right
/// after it, or right before it: reusing that source would give them twice (QUO-05).
/// That is where the blocks of an alert land when the alert has no bookmark (Formwork
/// 3.0.1 and before), and those of an alert, a quote, a table or a heading in a list item
/// in files without group hashes (before 4.1). Those of an item that starts with a
/// heading or a table come back right before it in files before 4.4. The lost text must
/// be exactly the text of whole blocks: a paragraph typed in Word that only starts with
/// it is no lost block. Returns the source blocks of the read blocks it unmatched.
pub(super) fn unmatch_lost_text<'s>(
    source: &'s Source,
    read: &[Block],
    matched: &mut [Option<usize>],
) -> Vec<&'s Block> {
    let found = matched.to_vec();
    let mut unmatched = Vec::new();
    for (index, block) in read.iter().enumerate() {
        let Some(source_index) = found[index] else {
            continue;
        };
        let (unit, position) = source.blocks[source_index];
        let source_block = &source.unit(unit)[position];
        if !is_container(source_block) {
            continue;
        }
        let after = read[index + 1..]
            .iter()
            .zip(&found[index + 1..])
            .take_while(|(_, found)| found.is_none())
            .map(|(block, _)| block);
        // Before 4.4, an item that starts with a heading or a table lost them before
        // the rest of its list (LST-04).
        let before = read[..index]
            .iter()
            .zip(&found[..index])
            .rev()
            .take_while(|(_, found)| found.is_none())
            .map(|(block, _)| block);
        if lost_blocks(source_block, block, after, false).is_some()
            || lost_blocks(source_block, block, before, true).is_some()
        {
            matched[index] = None;
            unmatched.push(source_block);
        }
    }
    unmatched
}

/// How many of `blocks` hold exactly the text `container` lost when it was read as
/// `read`, as whole blocks, in order; `None` when it lost nothing or they do not.
/// `blocks` follow `read`, or precede it, nearest first, when `before` is set.
fn lost_blocks<'b>(
    container: &Block,
    read: &Block,
    blocks: impl Iterator<Item = &'b Block>,
    before: bool,
) -> Option<usize> {
    let lost = lost_letters(&letters(container), &letters(read));
    let mut text = String::new();
    let mut count = 0;
    for block in blocks {
        if text.len() >= lost.len() {
            break;
        }
        if before {
            text.insert_str(0, &letters(block));
        } else {
            text += &letters(block);
        }
        count += 1;
    }
    (!lost.is_empty() && text == lost).then_some(count)
}

/// The letters of `whole` left over once `part` is matched in it, in order.
fn lost_letters(whole: &str, part: &str) -> String {
    let mut part = part.chars().peekable();
    whole
        .chars()
        .filter(|c| {
            let kept = part.peek() == Some(c);
            if kept {
                part.next();
            }
            !kept
        })
        .collect()
}

/// Whether the characters of `part` appear in `whole`, in order.
pub(super) fn is_subsequence(part: &str, whole: &str) -> bool {
    let mut rest = whole.chars();
    part.chars().all(|c| rest.any(|w| w == c))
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
pub(super) fn align(stored: &[String], read: &[String]) -> Vec<Option<usize>> {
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
