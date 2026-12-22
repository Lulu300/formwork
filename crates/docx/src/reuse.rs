//! Source reuse: DOCX → MD gives back the original Markdown text of each top-level
//! block left unchanged in Word (SPEC §8; TXT-05, QUO-01, QUO-02, LST-04, IMG-08, TBL-09).
//!
//! At MD → DOCX, the generated document is read back, and each source block gets the
//! hash of the model it reads back as, or of the run of blocks it reads back as when Word
//! keeps part of it apart. At DOCX → MD, the blocks read from Word are aligned with those
//! hashes: a block, or a run, whose hash matches reuses its source text.
//! Equality is on the model, so a change of Markdown style alone is never an edit.

mod matching;
mod source;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Write as _;
use std::ops::Range;
use std::path::Path;

use formwork_core::layout::LayoutRules;
use formwork_core::{EmbeddedMetadata, Error, Output, Profile, Warning, message};
use sha2::{Digest, Sha256};

use self::matching::{
    align, has_item_apart, holds, is_quote_or_alert, join_groups, read_back_hashes,
    unmatch_lost_text,
};
use self::source::{Segment, Source, means};
use crate::emit::emit;
use crate::model::{Block, Inline};
use crate::package::Package;
use crate::read::{ImagePlacer, Piece, TASK_GLYPHS, canonical_inlines};
use crate::typography::Typographer;
use crate::write::visit_blocks;
use crate::write::xml::is_xml_char;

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
