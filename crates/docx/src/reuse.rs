//! Source reuse: DOCX → MD gives back the original Markdown text of each top-level
//! block left unchanged in Word (SPEC §8; TXT-05, QUO-01, QUO-02, LST-04, IMG-08, TBL-09).
//!
//! At MD → DOCX, the generated document is read back, and each source block gets the
//! hash of the model it reads back as, or of the run of blocks it reads back as when Word
//! keeps part of it apart. At DOCX → MD, the blocks read from Word are aligned with those
//! hashes: a block, or a run, whose hash matches reuses its source text.
//! Equality is on the model, so a change of Markdown style alone is never an edit.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt::{self, Write as _};
use std::hash::Hash;
use std::mem::discriminant;
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use formwork_core::layout::LayoutRules;
use formwork_core::{EmbeddedMetadata, Error, Output, Profile, Warning, message};
use regex::Regex;
use sha2::{Digest, Sha256};
use similar::{Algorithm, DiffTag, capture_diff_slices};

use crate::emit::emit;
use crate::html_table::HtmlTable;
use crate::markdown::{SourceNode, parse_sourced, parse_with_math};
use crate::model::{Block, Inline};
use crate::package::Package;
use crate::read::{ImagePlacer, Piece, TASK_GLYPHS, canonical_inlines};
use crate::typography::Typographer;
use crate::write::xml::is_xml_char;
use crate::write::{html_text, visit_blocks};

/// Warnings about structure Word cannot hold, which the source restores (QUO-01, QUO-02),
/// and the header row a table without one gets (TBL-04).
const RESTORED: [&str; 3] = ["QUO-01", "QUO-02", "TBL-04"];

/// The `block_hashes` of the metadata of a generated DOCX: for each block of `source`, the
/// body as written, the hash of what it reads back as. The body, at `range` of the main
/// document, is read as DOCX → MD reads it with `metadata`, with images found in
/// `base_dir`, and with the heading of `moved_title`, a title the leading heading gave, on
/// top. Only the XML of the `written` blocks that may read back otherwise is read: the
/// others stand for themselves ([`reads_back_as_written`]), unless the template's Normal
/// style is numbered, which reads the whole body. Source blocks are paired with
/// the blocks read back after the typography the body was written with, so a block that
/// differs from its source only by typography still pairs (TYP-04).
#[allow(
    clippy::too_many_arguments,
    reason = "what the conversion knows of the body it wrote"
)]
pub(crate) fn block_hashes(
    docx: &Package,
    metadata: &EmbeddedMetadata,
    source: &[Block],
    written: Written,
    range: Range<usize>,
    profile: &Profile,
    base_dir: &Path,
    moved_title: Option<&str>,
) -> Result<Vec<String>, Error> {
    let main = docx.main_document()?;
    let document = docx
        .part_str(&main)
        .ok_or_else(|| Error::Docx(format!("{main} is missing")))?;
    let Written {
        blocks,
        typography,
        ranges,
    } = written;
    let shown = typography
        .as_ref()
        .map_or(blocks, |typeset| typeset.typeset.as_slice());
    // A numbered Normal style numbers every plain paragraph: each reads back as a list
    // item, so no block stands for itself. The style is found by its name, as the writer finds
    // the one it bases added styles on (`added_style_base`), whatever its id. The styles are parsed once more here: the
    // writer's parse is not kept.
    let numbered = match docx.find_style_id("Normal")? {
        Some(id) => crate::read::Styles::read(docx, profile)?
            .numbering_of(&id)
            .is_some(),
        None => false,
    };
    let pieces = match numbered {
        true => vec![Piece::Xml(range.clone())],
        false => pieces(document, shown, &ranges, &range, &profile.layout.rules()),
    };
    // The full read-back the selective one must agree with, for the tests only.
    #[cfg(test)]
    let pieces = match tests::FULL_READ_BACK.get() {
        true => vec![Piece::Xml(range.clone())],
        false => pieces,
    };
    let typeset = typography.map(|typeset| typeset.of(blocks, source));
    let mut placer = ImagePlacer::new(&base_dir.join("source.md"), metadata.images.clone());
    let mut read = crate::read::read_pieces(
        docx,
        document,
        range,
        pieces,
        profile,
        Some(metadata),
        &mut placer,
    )?
    .value;
    read.splice(0..0, moved_title.map(title_heading));
    Ok(read_back_hashes(
        typeset.as_deref().unwrap_or(source),
        &read,
    ))
}

/// The body as the conversion wrote it.
pub(crate) struct Written<'a> {
    /// The blocks written, before typography.
    pub blocks: &'a [Block],
    /// The typography they were written with.
    pub typography: Option<Typeset<'a>>,
    /// Where the XML of each block lies in the main document, the paragraph written
    /// before it included.
    pub ranges: Vec<Range<usize>>,
}

/// The typography a body was written with: its rules, and the blocks written after they
/// applied.
pub(crate) struct Typeset<'a> {
    /// The rules.
    pub typographer: &'a Typographer,
    /// The blocks written, after the rules applied.
    pub typeset: Vec<Block>,
}

impl Typeset<'_> {
    /// How many written blocks a source block may be ahead of its own: those the conversion
    /// adds, such as a TOC or a page break, before it.
    const LOOKAHEAD: usize = 4;

    /// The `source` blocks with the rules applied. The rules apply to each block apart, so a
    /// source block written as it is, among the `written` blocks, takes its typeset copy;
    /// any other, such as the leading heading moved to the title or a heading whose number
    /// was stripped, is typeset alone.
    fn of(self, written: &[Block], source: &[Block]) -> Vec<Block> {
        let Self {
            typographer,
            typeset,
        } = self;
        let mut typeset: Vec<Option<Block>> = typeset.into_iter().map(Some).collect();
        let mut next = 0;
        let mut copy = |block: &Block| {
            let found = (next..written.len().min(next + Self::LOOKAHEAD))
                .find(|&at| written[at] == *block)?;
            next = found + 1;
            typeset[found].take()
        };
        source
            .iter()
            .map(|block| {
                copy(block).unwrap_or_else(|| {
                    let mut alone = vec![block.clone()];
                    typographer.apply(&mut alone);
                    alone.remove(0)
                })
            })
            .collect()
    }
}

/// The pieces the body at `range` of `document` is read back as: each block of `blocks`,
/// as written at its range among `ranges` with the layout `rules`, stands for itself when
/// it reads back as written; the XML of the others, and what `range` holds around the blocks, is read.
/// The whole range is read when the blocks do not lie in it as written, or when it holds
/// more than bookmarks around them.
fn pieces(
    document: &str,
    blocks: &[Block],
    ranges: &[Range<usize>],
    range: &Range<usize>,
    rules: &LayoutRules,
) -> Vec<Piece> {
    let whole = || vec![Piece::Xml(range.clone())];
    let (Some(first), Some(last)) = (ranges.first(), ranges.last()) else {
        return whole();
    };
    let inside = range.start <= first.start && last.end <= range.end;
    if blocks.len() != ranges.len()
        || !inside
        || !only_bookmarks(&document[range.start..first.start])
        || !only_bookmarks(&document[last.end..range.end])
    {
        return whole();
    }
    let mut pieces = Vec::new();
    let mut xml = range.start..first.start;
    // A block written at the top level starts with no indent and no list level: the last
    // paragraph of the block before it reads the same without it (LST-04).
    for (block, at) in blocks.iter().zip(ranges) {
        if reads_back_as_written(block, rules) {
            if !xml.is_empty() {
                pieces.push(Piece::Xml(xml));
            }
            pieces.push(Piece::Block(block.clone()));
            xml = at.end..at.end;
        } else {
            xml.end = at.end;
        }
    }
    xml.end = range.end;
    if !xml.is_empty() {
        pieces.push(Piece::Xml(xml));
    }
    pieces
}

/// Whether `xml` holds bookmark tags only, such as those of the body (TPL-09).
fn only_bookmarks(mut xml: &str) -> bool {
    loop {
        xml = xml.trim_start();
        if xml.is_empty() {
            return true;
        }
        let tag = xml.starts_with("<w:bookmarkStart ") || xml.starts_with("<w:bookmarkEnd ");
        match xml.find("/>") {
            Some(end) if tag => xml = &xml[end + 2..],
            _ => return false,
        }
    }
}

/// Whether `block`, written at the top level of the body with the layout `rules`, reads
/// back as itself, its hash then needing no read-back. The one place that says which
/// blocks are lossless: text with plain formatting, links and code, in a paragraph, a
/// heading, a list of one level whose items each hold such a paragraph, or a table; a
/// code block; a break, a TOC or a comment. Word or the writer transforms the others,
/// which are read back: quotes and alerts (QUO-01, QUO-02), nested lists and items with
/// more than one paragraph (LST-04), raw HTML (HTM-01, TBL-09), formulas and refused ones
/// (MTH-02), footnotes (FTN-01), pictures and diagrams (IMG-08, MER-01, LAY-19), tables
/// whose columns of numbers the layout aligns (LAY-20), empty paragraphs (TXT-11), inline
/// comments (HTM-02), list items that start with a task glyph (LST-06), and text Word
/// cannot hold (TXT-12) or gives back otherwise, such as a tab in a paragraph.
fn reads_back_as_written(block: &Block, rules: &LayoutRules) -> bool {
    let text = |content: &[Inline]| !content.is_empty() && plain_inlines(content);
    match block {
        Block::Paragraph(content) | Block::Heading { content, .. } => text(content),
        Block::CodeBlock { code, .. } => crate::diagram::source(block).is_none() && xml_text(code),
        // An item whose text starts with a task glyph reads back as a task (LST-06).
        Block::List(list) => list.items.iter().all(|item| match item.content.as_slice() {
            [Block::Paragraph(content)] => {
                let glyph =
                    matches!(content.first(), Some(Inline::Text(t)) if t.starts_with(TASK_GLYPHS));
                text(content) && !glyph
            }
            _ => false,
        }),
        Block::Table(table) => {
            !rules.align_numbers
                && (table.header.iter())
                    .chain(table.rows.iter().flatten())
                    .all(|cell| plain_inlines(cell))
        }
        Block::ThematicBreak | Block::PageBreak | Block::Toc => true,
        Block::Comment(text) => xml_text(text),
        Block::Quote(_) | Block::Alert { .. } | Block::Html(_) | Block::Math(_) => false,
    }
}

/// Whether `inlines` read back as written: text, plain formatting, links to other
/// documents, code and line breaks, with no picture, footnote, formula or comment (hidden
/// runs merge and stand alone as blocks, HTM-02), no tab, which reads back as a space, and
/// nothing Word cannot hold, in the form the reader gives them back, such as edge spaces
/// outside formats (INL-02) and a link title on one line.
fn plain_inlines(inlines: &[Inline]) -> bool {
    fn kinds(inlines: &[Inline]) -> bool {
        let text = |text: &str| xml_text(text) && !text.contains('\t');
        inlines.iter().all(|inline| match inline {
            Inline::Text(t) | Inline::Code(t) => text(t),
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content) => kinds(content),
            // A link to a heading reads back by the bookmark the writer found for it, if
            // any (LNK-01).
            Inline::Link {
                url,
                title,
                content,
            } => {
                !url.starts_with('#')
                    && xml_text(url)
                    && title.as_deref().is_none_or(|title| {
                        xml_text(title)
                            && title.split_whitespace().collect::<Vec<_>>().join(" ") == title
                            && !title.is_empty()
                    })
                    && kinds(content)
            }
            Inline::LineBreak => true,
            Inline::Image { .. } | Inline::Footnote(_) | Inline::Math(_) | Inline::Comment(_) => {
                false
            }
        })
    }
    kinds(inlines) && canonical_inlines(inlines) == inlines
}

/// Whether Word holds every character of `text` (TXT-12).
fn xml_text(text: &str) -> bool {
    text.chars().all(is_xml_char)
}

/// The heading a title taken from the leading `# Heading` gives back at the top of the
/// body (HDG-05). Built the same way at both ends, so that an unchanged title pairs with
/// the source heading and comes back as written.
pub(crate) fn title_heading(title: &str) -> Block {
    Block::Heading {
        level: 1,
        content: vec![Inline::Text(title.to_owned())],
    }
}

/// Emits the body read from Word as Markdown, reusing the source text of the blocks
/// left unchanged. Plain mode (no metadata) gives canonical Markdown. `math` says whether
/// the source is read with math (MTH-01), as it was written.
pub(crate) fn emit_body(
    read: Output<Vec<Block>>,
    metadata: Option<&EmbeddedMetadata>,
    math: bool,
) -> Output<String> {
    let Output {
        value: blocks,
        mut warnings,
    } = read;
    let Some(metadata) = metadata else {
        return canonical(&blocks, warnings);
    };
    let source = Source::new(&metadata.source, math);
    let stored = source.stored_hashes(&metadata.block_hashes);
    let (blocks, read_hashes) = join_groups(&source, &stored, blocks);
    let mut matched = align(&stored, &read_hashes);
    let unmatched = unmatch_lost_text(&source, &blocks, &mut matched);
    if unmatched
        .iter()
        .any(|block| holds(block, is_quote_or_alert))
    {
        warnings.push(Warning::new(message::quo_05_read_apart()));
    }
    let segments = source.segments(&matched);
    let reused: BTreeSet<usize> = segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Reused(unit) => Some(*unit),
            Segment::Edited(_) => None,
        })
        .collect();
    let apart = (0..source.units.len())
        .filter(|unit| !reused.contains(unit))
        .any(|unit| source.unit(unit).iter().any(|b| holds(b, has_item_apart)));
    if apart {
        warnings.push(Warning::new(message::lst_04_read_apart()));
    }
    if reused.is_empty() {
        return canonical(&blocks, warnings);
    }
    // A quote flattened by the reader is restored, unless an edited block holds it: a
    // quote for QUO-01, a quote or an alert for QUO-02. So is a table, for TBL-04.
    let mut kept = BTreeSet::new();
    for segment in &segments {
        if let Segment::Edited(i) = segment {
            visit_blocks(
                std::slice::from_ref(&blocks[*i]),
                &mut |block| match block {
                    Block::Quote(_) => kept.extend(RESTORED),
                    Block::Alert { .. } => {
                        kept.insert("QUO-02");
                    }
                    Block::Table(_) => {
                        kept.insert("TBL-04");
                    }
                    _ => {}
                },
            );
        }
    }
    warnings.retain(|warning| !RESTORED.contains(&warning.id) || kept.contains(warning.id));
    let model = source.model(&segments, &blocks);
    // Units Word does not hold are in the whole text, so its model is the source model.
    if let Some(text) = source.whole(&segments, &stored)
        && (text == source.text || means(&text, &source.model_of_all(), math))
    {
        return Output {
            value: text,
            warnings,
        };
    }
    if let Some(mixed) = source.mixed(&segments, &blocks) {
        let emitted = emit(&mixed);
        if means(&emitted.value, &model, math) {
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

/// The hash of each block's model: of its debug form, written straight into the hasher.
fn hashes(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .map(|block| {
            let mut hasher = Hasher(Sha256::new());
            write!(hasher, "{block:?}").expect("hashing cannot fail");
            format!("{:x}", hasher.0.finalize())
        })
        .collect()
}

/// A SHA-256 hasher that text can be written to.
struct Hasher(Sha256);

impl fmt::Write for Hasher {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.update(text.as_bytes());
        Ok(())
    }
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
fn group_hash(hashes: &[String]) -> String {
    group_hashes(hashes).last().unwrap_or_default()
}

/// The read blocks with each run that one source block reads back as (its group hash is
/// stored) replaced by that source block, and the hash of each.
fn join_groups(source: &Source, stored: &[String], read: Vec<Block>) -> (Vec<Block>, Vec<String>) {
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
fn parts(block: &Block) -> usize {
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
fn holds(block: &Block, test: fn(&Block) -> bool) -> bool {
    let mut found = false;
    visit_blocks(std::slice::from_ref(block), &mut |b| found |= test(b));
    found
}

/// A quote or an alert, which Word keeps outside a list item (QUO-02, QUO-05).
fn is_quote_or_alert(block: &Block) -> bool {
    matches!(block, Block::Alert { .. } | Block::Quote(_))
}

/// A list with an item holding a table or a heading, which Word keeps outside the list
/// (LST-04).
fn has_item_apart(block: &Block) -> bool {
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
fn unmatch_lost_text<'s>(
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
fn is_subsequence(part: &str, whole: &str) -> bool {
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

/// The source body, cut into its top-level nodes and its definitions.
struct Source<'a> {
    text: &'a str,
    /// Whether the source is read with math (MTH-01).
    math: bool,
    nodes: Vec<SourceNode>,
    /// The nodes that give blocks, the units of reuse.
    units: Vec<usize>,
    /// Unit and position in the unit of each source block, in order.
    blocks: Vec<(usize, usize)>,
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
    fn new(text: &'a str, math: bool) -> Self {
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
        hashes(&self.model_of_all())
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

    /// The model of every unit, in order.
    fn model_of_all(&self) -> Vec<Block> {
        (0..self.units.len())
            .flat_map(|unit| self.unit(unit).iter().cloned())
            .collect()
    }

    /// The source text when the read body is the source body: every unit reused, in
    /// order. Units Word does not hold (empty hash) may be left out anywhere, such as HTML
    /// without text (HTM-01); the definitions before the first unit stay.
    fn whole(&self, segments: &[Segment], stored: &[String]) -> Option<String> {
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
    fn mixed(&self, segments: &[Segment], read: &[Block]) -> Option<Vec<Block>> {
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
fn means(markdown: &str, model: &[Block], math: bool) -> bool {
    let parsed = parse_with_math(markdown, math).value;
    parsed == model || parsed == parse_with_math(&emit(model).value, math).value
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse;

    use std::cell::Cell;
    use std::path::PathBuf;

    use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult};
    use formwork_core::profile::{FirstH1, ProfileStore, ThematicBreak};
    use formwork_core::typography::Typography;
    use formwork_core::{FamilyPackage, ProfilePackage};

    thread_local! {
        /// Makes [`block_hashes`] read the whole body back, as it did before it read only
        /// the blocks that may read back otherwise.
        pub(super) static FULL_READ_BACK: Cell<bool> = const { Cell::new(false) };
    }

    /// A document with a block of every kind, and inlines of every kind, at the top level
    /// and nested, with what the selective read-back must read: an empty list item
    /// before a block, text Word cannot hold, a refused formula and a diagram.
    const EVERY_KIND: &str = "# Every kind

Text with *emphasis*, **strong *both***, ~~strike~~, <u>under</u>, H<sub>2</sub>O,
x<sup>2</sup>, `code`, a [link](https://example.com \"Title\"), a [heading
link](#lists), a line\\
break, an <!-- inline comment --> and $x^2$ inline.

A note[^1] and a picture ![Pixel](pixel.png \"A pixel\").

## Lists

- one
- two
  - nested
- three

3. three
4. four

- [ ] task
- [x] done

- ☐ glyph

1. ☑ x

- <!-- only a comment -->

# <!-- only a comment -->

A <!-- one --><!-- two --> b

| Comments | Text |
|---|---|
| <!-- a --><!-- b --> | c |

- first
-

Paragraph after the open item.

- item

  with a second paragraph

  ```
  code in item
  ```

> A quote
>
> - with a list
>
> > nested

> [!NOTE]
> An alert.

| Left | Center | Right | None |
|:---|:---:|---:|---|
| a | **b** | `c` | [d](https://e.org) |
| <br> | e<br>f | | g |

<table><tr><td colspan=\"2\">merged</td></tr></table>

<div>raw html</div>

---

<!-- pagebreak -->

<!-- toc -->

<!-- a comment -->

$$
\\frac{a}{b}
$$

$$
\\begin{unknown}x
$$

```rust
fn main() {}
```

```mermaid
graph TD; A-->B
```

```

  indented line
```

Text Word cannot hold: \u{1}.

[^1]: The note, with `code`.
";

    /// Draws every diagram as a box.
    struct Boxes;

    impl DiagramRenderer for Boxes {
        fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
            let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120"><rect width="320" height="120"/></svg>"#;
            (requests.iter())
                .map(|_| DiagramResult::Svg {
                    svg: svg.into(),
                    notes: Vec::new(),
                })
                .collect()
        }
    }

    /// The built-in default profile in `lang`, as `change` sets it.
    fn default_package(lang: &str, change: impl FnOnce(&mut Profile)) -> ProfilePackage {
        package_with_template(lang, change, |_| {})
    }

    /// As [`default_package`], with the built-in Word template changed by `edit`, as a
    /// company template differs from it.
    fn package_with_template(
        lang: &str,
        change: impl FnOnce(&mut Profile),
        edit: impl FnOnce(&mut Package),
    ) -> ProfilePackage {
        let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no-profiles");
        let built_in = ProfileStore::new(none)
            .load("default")
            .expect("built-in default")
            .resolve(None)
            .expect("default variant")
            .value;
        let mut profile = built_in.profile;
        change(&mut profile);
        let mut template = Package::open(&built_in.template.expect("built-in template"))
            .expect("built-in template opens");
        edit(&mut template);
        let template = template.save().expect("edited template");
        FamilyPackage::single(profile, lang.into(), template)
            .resolve(None)
            .expect("variant")
            .value
    }

    /// Replaces `from` with `to` in the part `name` of the template, which must hold it.
    fn replace_in(template: &mut Package, name: &str, from: &str, to: &str) {
        let xml = template.part_str(name).expect("part");
        assert!(xml.contains(from), "{name} lacks {from}");
        let edited = xml.replacen(from, to, 1);
        template.set_part(name, edited.into_bytes());
    }

    /// The `block_hashes` the conversion of `markdown` with `package` stores, with the
    /// whole body read back when `full`.
    fn stored_hashes(
        markdown: &str,
        dir: &Path,
        package: &ProfilePackage,
        full: bool,
    ) -> Vec<String> {
        FULL_READ_BACK.set(full);
        let docx = crate::markdown_to_docx(markdown, dir, package, &[], true, None, &Boxes);
        FULL_READ_BACK.set(false);
        let docx = docx.expect("MD → DOCX").value;
        crate::read_metadata(&docx)
            .expect("metadata")
            .expect("Formwork metadata")
            .block_hashes
    }

    /// The Markdown files of every fixture but the front matter ones, which test the front
    /// matter, not the body, and of the torture corpus.
    fn fixture_documents() -> Vec<PathBuf> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let entries = |dir: &Path| -> Vec<PathBuf> {
            let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            found.sort();
            found
        };
        let torture = entries(&root.join("torture")).into_iter().filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.strip_suffix(".md")
                .is_some_and(|name| !name.contains('.') && name != "README")
        });
        (entries(&root).into_iter())
            .filter(|category| !category.ends_with("fmt") && !category.ends_with("torture"))
            .flat_map(|category| entries(&category))
            .map(|dir| dir.join("input.md"))
            .filter(|input| input.is_file())
            .chain(torture)
            .collect()
    }

    /// How many generated documents each option set converts.
    const GENERATED: u64 = 150;

    /// A small deterministic random source (xorshift64), so that a seed always gives the
    /// same document.
    struct Random(u64);

    impl Random {
        fn new(seed: u64) -> Self {
            Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
        }

        /// A number below `n`.
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % n as u64).expect("below usize")
        }

        fn one_in(&mut self, n: usize) -> bool {
            self.below(n) == 0
        }

        fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
            items[self.below(items.len())]
        }
    }

    /// Inline Markdown pieces: text, formatting (adjacent, nested, with edge spaces),
    /// links, code, comments, formulas, pictures, task glyphs, tabs and characters Word
    /// cannot hold or typography changes.
    const INLINES: &[&str] = &[
        "plain words",
        "more text",
        "**bold**",
        "*em*",
        "***both***",
        "**a** **b**",
        "**a****b**",
        "*a*_b_",
        "**bold *nested* end**",
        "~~strike~~",
        "<u>under</u>",
        "<u> spaced </u>",
        "H<sub>2</sub>O",
        "x<sup>2</sup>",
        "`code`",
        "`` a `tick` ``",
        "**`bold code`**",
        "[link](https://example.com)",
        "[titled](https://example.com \"A title\")",
        "[odd title](https://example.com \"  two  spaces \")",
        "[*em link*](https://example.com/a#b)",
        "[to a heading](#section-1)",
        "[to nothing](#missing)",
        "<!-- note -->",
        "<!-- a --><!-- b -->",
        "$x^2$",
        "$\\begin{bad}$",
        "![pixel](pixel.png)",
        "![titled pixel](pixel.png \"Pixel\")",
        "☐ open",
        "☑ done",
        "☒",
        "tab\there",
        "bad\u{1}char",
        "line\\\nbreak",
        "&amp; &lt;tag&gt;",
        "\"quoted\" it's",
        "wait...",
        "dash -- and --- more",
        "1 234,50 €",
        "12 %",
        "a : b ; c ! d ?",
        "«guillemets»",
        "\u{a0}nbsp\u{202f}narrow",
        "https://bare.example.org",
        "*not em *",
        "\\*escaped\\*",
    ];

    /// One line of inline Markdown: one to four pieces, joined by a space or not, and a
    /// footnote now and then, whose definition goes to `notes`.
    fn inline_line(random: &mut Random, notes: &mut Vec<String>) -> String {
        let mut parts: Vec<String> = (0..1 + random.below(4))
            .map(|_| random.pick(INLINES).to_owned())
            .collect();
        if random.one_in(8) {
            notes.push(format!("Note {} with *text*.", notes.len() + 1));
            parts.push(format!("[^{}]", notes.len()));
        }
        let glue = if random.one_in(5) { "" } else { " " };
        parts.join(glue)
    }

    /// A list at `depth`: bullet, ordered or task items, some empty, some with a second
    /// paragraph, code or a nested list.
    fn list(random: &mut Random, depth: usize, notes: &mut Vec<String>) -> String {
        let indent = "  ".repeat(depth);
        let start = 1 + random.below(3);
        let kind = random.below(3);
        let mut out = String::new();
        for n in 0..1 + random.below(4) {
            let marker = match kind {
                0 => "-".to_owned(),
                1 => format!("{}.", start + n),
                _ => if random.one_in(2) { "- [ ]" } else { "- [x]" }.to_owned(),
            };
            let pad = " ".repeat(marker.len() + 1);
            if random.one_in(8) {
                out += &format!("{indent}{marker}\n");
                continue;
            }
            out += &format!("{indent}{marker} {}\n", inline_line(random, notes));
            match random.below(10) {
                0 => out += &format!("\n{indent}{pad}{}\n\n", inline_line(random, notes)),
                1 => out += &format!("\n{indent}{pad}```\n{indent}{pad}code\n{indent}{pad}```\n\n"),
                2 if depth < 2 => out += &list(random, depth + 1, notes),
                _ => {}
            }
        }
        out
    }

    /// A table, with aligned columns or numbers now and then.
    fn table(random: &mut Random, notes: &mut Vec<String>) -> String {
        let columns = 2 + random.below(3);
        let aligns = [":---", ":---:", "---:", "---"];
        let row = |random: &mut Random, notes: &mut Vec<String>| -> String {
            let cells: Vec<String> = (0..columns)
                .map(|_| match random.below(4) {
                    0 => random
                        .pick(&["1 234,50", "12", "3,5 %", "-", ""])
                        .to_owned(),
                    _ => inline_line(random, notes)
                        .replace('|', "\\|")
                        .replace('\n', " "),
                })
                .collect();
            format!("| {} |\n", cells.join(" | "))
        };
        let mut out = row(random, notes);
        let rule: Vec<&str> = (0..columns)
            .map(|_| {
                if random.one_in(3) {
                    random.pick(&aligns)
                } else {
                    "---"
                }
            })
            .collect();
        out += &format!("| {} |\n", rule.join(" | "));
        for _ in 0..1 + random.below(3) {
            out += &row(random, notes);
        }
        out
    }

    /// One block of any kind the writer supports.
    fn block(random: &mut Random, notes: &mut Vec<String>) -> String {
        match random.below(20) {
            0 => format!(
                "{} Section {}\n",
                "#".repeat(1 + random.below(6)),
                random.below(3)
            ),
            1 => format!("## {}\n", inline_line(random, notes)),
            2..=5 => format!("{}\n", inline_line(random, notes)),
            6 | 7 => list(random, 0, notes),
            8 => table(random, notes),
            9 => {
                let language = random.pick(&["", "rust", "mermaid", "latex", "math"]);
                format!("```{language}\nlet a = 1;\n\tindented\n\n  spaced\n```\n")
            }
            10 => format!(
                "> {}\n>\n> - item\n>\n> > nested\n",
                inline_line(random, notes)
            ),
            11 => {
                let kind = random.pick(&["NOTE", "TIP", "WARNING"]);
                format!("> [!{kind}]\n> {}\n", inline_line(random, notes))
            }
            12 => random
                .pick(&[
                    "<div>raw html</div>\n",
                    "<table><tr><td colspan=\"2\">m</td></tr></table>\n",
                ])
                .to_owned(),
            13 => random
                .pick(&["***\n", "<!-- pagebreak -->\n", "<!-- toc -->\n"])
                .to_owned(),
            14 => "<!-- a comment block -->\n".to_owned(),
            15 => random
                .pick(&["$$\n\\frac{a}{b}\n$$\n", "$$\n\\begin{bad}x\n$$\n"])
                .to_owned(),
            16 => "![pixel](pixel.png \"A pixel\")\n".to_owned(),
            _ => format!("{}\n", inline_line(random, notes)),
        }
    }

    /// The generated document of `seed`: a run of random blocks, with the definitions of
    /// its footnotes.
    fn generated(seed: u64) -> String {
        let mut random = Random::new(seed);
        let mut notes = Vec::new();
        let mut out = String::new();
        for _ in 0..4 + random.below(12) {
            out += &block(&mut random, &mut notes);
            out.push('\n');
        }
        for (n, note) in notes.iter().enumerate() {
            out += &format!("[^{}]: {note}\n\n", n + 1);
        }
        out
    }

    /// Converts every fixture, [`EVERY_KIND`] and the [`GENERATED`] documents with
    /// `package`, reading the body back selectively and whole, and panics with those whose
    /// stored hashes differ: the fixture, or the seed and the generated document.
    fn assert_selective_hashes_are_full_ones(package: &ProfilePackage) {
        let pixel = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/img/IMG-02-native-size");
        let mut documents: Vec<(String, String, PathBuf)> = (fixture_documents().into_iter())
            .map(|path| {
                let markdown = std::fs::read_to_string(&path).expect("fixture");
                let dir = path.parent().expect("folder").to_owned();
                (path.display().to_string(), markdown, dir)
            })
            .collect();
        assert!(documents.len() > 100, "the fixtures are missing");
        documents.push(("EVERY_KIND".into(), EVERY_KIND.into(), pixel.clone()));
        documents.extend(
            (0..GENERATED).map(|seed| (format!("seed {seed}"), generated(seed), pixel.clone())),
        );
        let differ: Vec<String> = (documents.iter())
            .filter(|(_, markdown, dir)| {
                stored_hashes(markdown, dir, package, false)
                    != stored_hashes(markdown, dir, package, true)
            })
            .map(|(name, markdown, _)| match name.starts_with("seed") {
                true => format!("{name}:\n{markdown}"),
                false => name.clone(),
            })
            .collect();
        assert!(differ.is_empty(), "hashes differ:\n{}", differ.join("\n"));
    }

    /// The layout `rules`, as a profile writes them.
    fn layout(rules: serde_json::Value) -> formwork_core::layout::Layout {
        serde_json::from_value(rules).expect("layout")
    }

    #[test]
    fn the_selective_read_back_stores_the_hashes_of_the_full_one() {
        // The leading heading stays in the body, as in the round trip.
        assert_selective_hashes_are_full_ones(&default_package("en", |profile| {
            profile.options.first_h1 = Some(FirstH1::Keep);
        }));
    }

    #[test]
    fn the_selective_read_back_agrees_with_typography_and_layout_rules() {
        // French typography, the leading heading taken as the title, and the layout rules
        // that change the Word output (TYP-04, HDG-05, LAY-19 to LAY-21).
        assert_selective_hashes_are_full_ones(&default_package("fr", |profile| {
            profile.typography = Typography::default();
            profile.layout = layout(serde_json::json!({
                "tables": {
                    "width": "content",
                    "split_rows": false,
                    "align_numbers": true,
                    "cell_padding": { "horizontal": "0.4cm", "vertical": "0.1cm" },
                    "borders": "horizontal"
                },
                "images": { "captions": true, "max_width": 40, "align": "center" },
                "lists": { "keep_with_intro": true },
                "headings": { "page_break_before": [1, 2], "keep_with_next": true }
            }));
        }));
    }

    #[test]
    fn the_selective_read_back_agrees_with_other_options() {
        assert_selective_hashes_are_full_ones(&default_package("en", |profile| {
            profile.options.first_h1 = Some(FirstH1::Keep);
            profile.options.thematic_break = Some(ThematicBreak::Hidden);
            profile.options.mermaid = Some(false);
            profile.options.page_break_after_toc = Some(false);
            profile.layout = layout(serde_json::json!({
                "tables": { "width": "page", "split_rows": true },
                "headings": {
                    "page_break_before": [],
                    "page_break_after": [1, 2, 3, 4, 5, 6],
                    "keep_with_next": false
                },
                "widow_control": false,
                "toc_levels": 1
            }));
        }));
    }

    #[test]
    fn the_selective_read_back_agrees_with_a_numbered_normal_style() {
        // A template whose Normal style carries a list: every plain paragraph is numbered.
        assert_selective_hashes_are_full_ones(&package_with_template(
            "en",
            |profile| profile.options.first_h1 = Some(FirstH1::Keep),
            |template| {
                let normal = r#"<w:name w:val="Normal"/><w:qFormat/></w:style>"#;
                let numbered = r#"<w:name w:val="Normal"/><w:qFormat/><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:style>"#;
                replace_in(template, "word/styles.xml", normal, numbered);
            },
        ));
    }

    #[test]
    fn the_selective_read_back_agrees_with_a_numbered_default_style_of_another_id() {
        // The default paragraph style is named Normal but has the id Standard.
        assert_selective_hashes_are_full_ones(&package_with_template(
            "en",
            |profile| profile.options.first_h1 = Some(FirstH1::Keep),
            |template| {
                let styles = template.part_str("word/styles.xml").expect("styles");
                let renamed = styles
                    .replace(r#"w:styleId="Normal""#, r#"w:styleId="Standard""#)
                    .replace(
                        r#"<w:basedOn w:val="Normal"/>"#,
                        r#"<w:basedOn w:val="Standard"/>"#,
                    )
                    .replace(
                        r#"<w:next w:val="Normal"/>"#,
                        r#"<w:next w:val="Standard"/>"#,
                    );
                template.set_part("word/styles.xml", renamed.into_bytes());
                let normal = r#"<w:name w:val="Normal"/><w:qFormat/></w:style>"#;
                let numbered = r#"<w:name w:val="Normal"/><w:qFormat/><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:style>"#;
                replace_in(template, "word/styles.xml", normal, numbered);
            },
        ));
    }

    #[test]
    fn the_selective_read_back_agrees_with_lists_of_the_wrong_kind() {
        // List Bullet is numbered with a decimal list and List Number with a bullet one.
        assert_selective_hashes_are_full_ones(&package_with_template(
            "en",
            |profile| profile.options.first_h1 = Some(FirstH1::Keep),
            |template| {
                let (bullet, number) = (r#"<w:numId w:val="2"/>"#, r#"<w:numId w:val="3"/>"#);
                replace_in(
                    template,
                    "word/styles.xml",
                    bullet,
                    "<w:numId w:val=\"9\"/>",
                );
                replace_in(template, "word/styles.xml", number, bullet);
                replace_in(
                    template,
                    "word/styles.xml",
                    "<w:numId w:val=\"9\"/>",
                    number,
                );
            },
        ));
    }

    /// The body emitted for the blocks `read` gives, against a source without block
    /// hashes, as a 1.0.0 file has.
    fn reused(source: &str, read: &str) -> Output<String> {
        let metadata = EmbeddedMetadata {
            source: source.into(),
            ..EmbeddedMetadata::default()
        };
        emit_body(parse(read), Some(&metadata), true)
    }

    /// The body emitted for the blocks `read` gives, against a source whose block hashes
    /// pair it with `generated`, the body as the DOCX was generated.
    fn reused_after(source: &str, generated: &str, read: &str) -> Output<String> {
        let metadata = EmbeddedMetadata {
            source: source.into(),
            block_hashes: read_back_hashes(&parse(source).value, &parse(generated).value),
            ..EmbeddedMetadata::default()
        };
        emit_body(parse(read), Some(&metadata), true)
    }

    /// A source block written as it is takes its typeset copy; one written otherwise, or
    /// past the lookahead, is typeset alone, to the same result.
    #[test]
    fn typeset_source_blocks_match_the_rules_applied_to_them() {
        let rules = formwork_core::typography::TypographyRules::defaults("fr");
        let typographer = crate::typography::Typographer::new(rules, "fr").value;
        let source =
            parse("# Titre : un\n\nIl dit « oui » !\n\nLe 1er mai 2024 ; fin ?\n\nRien").value;
        let mut written = source.clone();
        written.remove(0);
        written.insert(1, parse("Ajout : ici").value.remove(0));
        let mut typeset = written.clone();
        typographer.apply(&mut typeset);
        let mut expected = source.clone();
        typographer.apply(&mut expected);
        assert_ne!(expected, source);
        let made = Typeset {
            typographer: &typographer,
            typeset,
        };
        assert_eq!(made.of(&written, &source), expected);
    }

    fn ids(out: &Output<String>) -> Vec<&str> {
        out.warnings.iter().map(|w| w.id).collect()
    }

    #[test]
    fn lst_04_a_table_or_heading_of_a_list_item_is_restored_when_unchanged() {
        let source = "- a\n\n  | k |\n  |---|\n  | v |\n- # H\n";
        let generated = "- a\n\n| k |\n| --- |\n| v |\n\n# H\n";
        let out = reused_after(source, generated, generated);
        assert_eq!(out.value, source);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        // Edited in Word: the blocks stay where Word has them, with a warning.
        let edited = "- a\n\n| k |\n| --- |\n| w |\n\n# H\n";
        let out = reused_after(source, generated, edited);
        assert_eq!(out.value, edited);
        assert_eq!(ids(&out), ["LST-04"]);
    }

    #[test]
    fn lst_04_a_table_or_quote_of_a_middle_list_item_is_restored_when_unchanged() {
        let source = "- a\n\n  | k |\n  |---|\n  | v |\n- b\n\n  > q\n- c\n";
        let generated = "- a\n\n| k |\n| --- |\n| v |\n\n- b\n\n> q\n\n- c\n";
        let out = reused_after(source, generated, generated);
        assert_eq!(out.value, source);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        // Edited in Word: the blocks stay where Word has them, with a warning.
        let edited = "- a\n\n| k |\n| --- |\n| w |\n\n- b\n\n> q\n\n- c\n";
        let out = reused_after(source, generated, edited);
        assert_eq!(out.value, edited);
        assert_eq!(ids(&out), ["LST-04"]);
    }

    #[test]
    fn lst_04_an_item_that_starts_with_a_heading_comes_back_once_from_an_older_file() {
        // Before 4.4, the empty paragraph of such an item was dropped: its heading read
        // back before the list, and the stored hash pairs the list with its later items.
        let source = "- # H\n\n  t\n- b\n";
        let generated = "# H\n\nt\n\n- b\n";
        let read = "-\n\n# H\n\nt\n\n- b\n";
        let out = reused_after(source, generated, read);
        assert_eq!(out.value, read);
        assert_eq!(ids(&out), ["LST-04"]);
    }

    #[test]
    fn edited_blocks_after_many_lists_are_joined_fast() {
        // A global edit ("Replace all") leaves no block unchanged after 400 lists. This
        // takes under half a second in a debug build; the bound leaves room for a busy
        // CI runner and still catches a cost that grows out of hand.
        let source: String = (0..400)
            .map(|i| {
                format!(
                    "- item{i} wordy\n- second{i} wordy\n\n{}",
                    "Some wordy text.\n\n".repeat(4)
                )
            })
            .collect();
        let edited = source.replace("wordy", "wordz");
        let started = std::time::Instant::now();
        let out = reused_after(&source, &source, &edited);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert_eq!(out.value, edited.trim_end().to_owned() + "\n");
    }

    #[test]
    fn quo_02_a_quote_of_a_list_item_is_restored_when_unchanged() {
        let source = "- a\n- b\n\n  > q\n";
        let generated = "- a\n- b\n\n> q\n";
        let out = reused_after(source, generated, generated);
        assert_eq!(out.value, source);
    }

    #[test]
    fn htm_01_units_word_does_not_hold_stay_between_reused_ones() {
        let source = "a\n\n<iframe src=\"x\"></iframe>\n\nb\n";
        let out = reused_after(source, "a\n\nb\n", "a\n\nb\n");
        assert_eq!(out.value, source);
    }

    #[test]
    fn tbl_09_an_html_table_is_restored_without_a_header_warning() {
        let source = "<table><tr><td>a</td><td>b</td></tr></table>\n";
        let generated = "| a | b |\n| --- | --- |\n";
        let mut read = parse(generated);
        read.warnings
            .push(Warning::new(message::tbl_04_no_header()));
        let metadata = EmbeddedMetadata {
            source: source.into(),
            block_hashes: read_back_hashes(&parse(source).value, &read.value),
            ..EmbeddedMetadata::default()
        };
        let out = emit_body(read, Some(&metadata), true);
        assert_eq!(out.value, source);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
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
    fn txt_05_a_footnote_label_taken_by_an_edited_block_falls_back_to_canonical() {
        // The kept `[^1]` definition and the edited block's own `[^1]` would clash.
        let source = "Kept[^1]\nwrapped.\n\nOther[^2] here.\n\n[^1]: A.\n\n[^2]: B.\n";
        let read = "Kept[^1] wrapped.\n\nEdited[^2] here.\n\n[^1]: A.\n\n[^2]: B.\n";
        let out = reused(source, read);
        assert_eq!(out.value, read);
        let ids: Vec<_> = out.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["TXT-05"]);
    }

    #[test]
    fn plain_mode_and_unmatched_blocks_give_canonical_markdown() {
        let read = parse("* a\n\nText\nwrapped.\n");
        assert_eq!(emit_body(read, None, true).value, "- a\n\nText wrapped.\n");
        assert_eq!(reused("Other.\n", "* a\n").value, "- a\n");
    }

    #[test]
    fn a_block_word_cannot_hold_pairs_with_the_block_it_reads_back_as() {
        let source = parse("Text.\n\n> a\n>\n> > b\n\n# Title\n").value;
        let read = parse("Text.\n\n> a\n>\n> b\n").value;
        let paired = read_back_hashes(&source, &read);
        assert_eq!(paired[..2], hashes(&read));
        assert_eq!(paired[2], "");
        // Text lost from the middle of a block still pairs.
        assert!(is_subsequence("seeitherenote", "seeitttherenote"));
        assert!(!is_subsequence("ab", "ba"));
        // Two quotes read back as one: neither is that block.
        let source = parse("> a\n\n> b\n").value;
        let read = parse("> a\n>\n> b\n").value;
        assert_eq!(read_back_hashes(&source, &read), ["", ""]);
        // A list split by the quote of a middle item (QUO-02) pairs with the whole run.
        let source = parse("- a\n\n  > q\n- b\n").value;
        let read = parse("- a\n\n> q\n\n- b\n").value;
        assert_eq!(
            read_back_hashes(&source, &read),
            [group_hash(&hashes(&read))]
        );
        // Blocks of a kind pair in order when each side has as many (QUO-01, INL-01, IMG-08).
        let source = parse("> > a\n\n> > b\n\n*x **y** z* ![i](u.png)\n").value;
        let read = parse("> a\n\n> b\n\n*x y z* i\n").value;
        assert_eq!(read_back_hashes(&source, &read), hashes(&read));
        // An HTML table pairs with the pipe table Word gives back (TBL-09).
        let source = parse("<table><tr><td><a href=\"u\">a</a></td></tr></table>\n").value;
        let read = parse("| [a](u) |\n| --- |\n").value;
        assert_eq!(read_back_hashes(&source, &read), hashes(&read));
    }
}
