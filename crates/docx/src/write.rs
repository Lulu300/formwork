//! Document model → DOCX body (WP-07, SPEC §7).

pub(crate) mod code;
mod grid;
pub(crate) mod image;
mod numbering;
mod numbers;
pub(crate) mod slug;
mod styles;

pub(crate) use self::numbering::ensure_numbering_part;
pub(crate) use self::styles::{
    CAPTION_STYLE, StyleKey, TableStyleFacts, body_style_or_base, default_borders,
    ensure_styles_part, style_id, table_style_facts,
};
pub use self::styles::{default_heading_list, default_styles};
#[cfg(test)]
mod tests;
pub(crate) mod xml;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

use formwork_core::diagram::{DiagramRenderer, DiagramResult};
use formwork_core::layout::{BODY_STYLE, LayoutRules, Padding, TableWidth, Toggle};
use formwork_core::message::{self, Language, Text};
use formwork_core::metadata::{Bookmark, Equation, ImageEntry, MermaidEntry};
use formwork_core::profile::{StyleRole, ThematicBreak};
use formwork_core::{Error, Output, Profile, Warning};
use percent_encoding::percent_decode_str;
use quick_xml::escape::unescape;
use syntect::highlighting::Theme;

use self::image::{Drawing, EMU_PER_TWIP, Picture};
pub(crate) use self::numbering::MAX_LEVEL;
use self::numbering::Numbering;
use self::slug::{Slugger, bookmark_name};
use self::styles::{HeaderRule, Styles, header_rule};
use self::xml::{
    HANGING, HIDDEN_MARK, Indent, ParaProps, RunProps, checkbox, declare_math, declare_w14,
    element, esc, first_attr, first_element, push_text_run, run, text_run,
};
use crate::diagram;
use crate::html_table::{self, HtmlCell, HtmlTable, alignment_name};
use crate::markdown::is_relative_md_link;
use crate::math::{self, Display};
use crate::model::{AlertKind, Block, Inline, List, ListKind};
use crate::package::{Package, REL_BASE, REL_STYLES, max_attr_value, sha256_hex};
use crate::template::page_numbers::jc_value;
use crate::typography::Typographer;

const REL_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
const REL_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const REL_FOOTNOTES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";
const FOOTNOTES_PART: &str = "word/footnotes.xml";
const FOOTNOTES_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml";
/// A new footnotes part: the separator footnotes Word expects, then nothing.
const FOOTNOTES_XML: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p></w:footnote>"#,
    r#"<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#,
    r#"</w:footnotes>"#,
);
/// Name prefix of the hidden bookmark around each code block; the suffix is its
/// index in the code languages of the metadata (COD-02).
pub(crate) const CODE_BOOKMARK: &str = "_FormworkCode";
/// Name prefix of the hidden bookmark around the code span of each refused inline
/// formula; the suffix is its index in the formulas of the metadata (MTH-02).
pub(crate) const MATH_BOOKMARK: &str = "_FormworkMath";
/// Name prefix of the hidden bookmark around each top-level quote (QUO-02).
pub(crate) const QUOTE_BOOKMARK: &str = "_FormworkQuote";
/// Name prefix of the hidden bookmark around each alert outside list items, so the
/// blocks it holds that are not in its callout style read back inside it (QUO-05).
pub(crate) const ALERT_BOOKMARK: &str = "_FormworkAlert";
/// Name prefix of the hidden bookmark around each quote or alert inside a list item,
/// which the reader does not restore and reports (QUO-02, QUO-05).
pub(crate) const LIST_QUOTE_BOOKMARK: &str = "_FormworkListQuote";
/// Name prefix of the hidden bookmark around each figure caption, followed by its number:
/// the reader drops the caption and gives its text back as the picture's title (LAY-19).
pub(crate) const CAPTION_BOOKMARK: &str = "_FormworkCaption";
/// Heading levels listed by a `<!-- toc -->` field when the layout sets no depth.
const TOC_DEPTH: u8 = 3;
/// Code blocks with at most this many lines are kept on one page (COD-09).
const KEEP_TOGETHER_LINES: usize = 10;
/// Lists with at most this many items, nested ones included, are kept on one page with
/// `layout.lists.keep_with_intro` (LAY-21).
const KEEP_TOGETHER_ITEMS: usize = 8;
/// Text width in twips when the document has no section properties: A4, 2.5 cm margins.
const DEFAULT_TEXT_WIDTH: u32 = 9071;
/// Text height in twips when the document has no section properties: A4, 2.5 cm margins.
const DEFAULT_TEXT_HEIGHT: u32 = 14004;
/// Room left under a diagram as tall as the text, for the spacing of its paragraph: 1 cm.
const DIAGRAM_SPACING: u32 = 567;
/// Heading roles by level.
pub(crate) const HEADINGS: [StyleRole; 6] = [
    StyleRole::Heading1,
    StyleRole::Heading2,
    StyleRole::Heading3,
    StyleRole::Heading4,
    StyleRole::Heading5,
    StyleRole::Heading6,
];

/// The body XML written from the model, and what the embedded metadata needs to restore it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WrittenBody {
    /// `w:p` and `w:tbl` elements, in order, ready to insert inside `w:body`.
    pub xml: String,
    /// Headings, in order, for tables of contents.
    pub headings: Vec<TocEntry>,
    /// One entry per distinct embedded image (SPEC §9).
    pub images: Vec<ImageEntry>,
    /// Language of each code block, in document order (COD-04).
    pub code_languages: Vec<Option<String>>,
    /// Heading slug to Word bookmark name (LNK-01).
    pub bookmarks: Vec<Bookmark>,
    /// Each formula written, in document order, refused ones included (MTH-02).
    pub equations: Vec<Equation>,
    /// Each Mermaid diagram drawn as a picture, in document order (MER-01).
    pub mermaid: Vec<MermaidEntry>,
    /// The blocks written, with the typography applied, when there is typography: source
    /// reuse takes them rather than typesetting the blocks again (TYP-04).
    pub typeset: Option<Vec<Block>>,
    /// The range in `xml` of each block written, the separator paragraph before it
    /// included: the ranges follow one another and cover `xml`. Source reuse reads back
    /// only the ranges of the blocks Word or the writer transforms.
    pub block_ranges: Vec<Range<usize>>,
}

/// One heading listed in a table of contents.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TocEntry {
    /// Heading level, 1 to 6.
    pub level: u8,
    /// Heading content, as displayed.
    pub content: Vec<TocPiece>,
    /// Bookmark on the heading, the target of the entry.
    pub bookmark: String,
}

/// A piece of a TOC entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TocPiece {
    /// Text.
    Text(String),
    /// The OMML of a formula, as in the heading (MTH-02).
    Equation(String),
}

/// Writes the body blocks as DOCX XML into `package` (SPEC §7).
///
/// Adds what the body needs to the package: missing styles, numbering instances,
/// hyperlink relationships, images and footnotes. `base_dir` resolves relative
/// image paths (SPEC §9). `typography` applies to the text written; heading slugs
/// still come from the Markdown text, so `#slug` links keep their target (TYP-01).
/// `diagrams` draws the Mermaid diagrams, all in one call, and `lang`, the variant's
/// language, says their default alt text (MER-01). The characters a Word document cannot
/// hold become U+FFFD; the conversion lists them in one warning (TXT-12).
pub(crate) fn write_body(
    blocks: &[Block],
    package: &mut Package,
    profile: &Profile,
    base_dir: &Path,
    typography: Option<&Typographer>,
    diagrams: &dyn DiagramRenderer,
    lang: &str,
) -> Result<Output<WrittenBody>, Error> {
    let typed = typography.map(|typographer| {
        let mut typed = blocks.to_vec();
        typographer.apply(&mut typed);
        typed
    });
    let written = typed.as_deref().unwrap_or(blocks);
    let mut writer = Writer::new(
        package, profile, base_dir, lang, typography, written, blocks,
    )?;
    writer.draw_diagrams(written, diagrams)?;
    let mut xml = String::new();
    let block_ranges = writer.blocks(&mut xml, written, Ctx::BODY)?;
    writer.declare_namespaces();
    let mut output = writer.finish(xml);
    output.value.typeset = typed;
    output.value.block_ranges = block_ranges;
    Ok(output)
}

/// The entry paragraphs of a TOC field listing `entries` down to `depth` (FLD-01).
///
/// Entries are pre-filled so the TOC reads right before Word refreshes page numbers.
/// Used for the template TOC (TPL-10).
pub(crate) fn toc_entries_xml(
    package: &Package,
    profile: &Profile,
    entries: &[TocEntry],
    depth: u8,
) -> Result<String, Error> {
    let styles = (1..=depth.min(9))
        .map(|level| package.find_style_id(&format!("TOC {level}")))
        .collect::<Result<Vec<_>, _>>()?;
    toc_xml(package, profile, entries, depth, &styles, None)
}

/// TOC entry paragraphs, each in the TOC style of its level in `styles`. With `field`,
/// the first paragraph opens a TOC field with that instruction and the last one closes it.
///
/// An entry of a numbered heading starts with its number and a tab, as Word shows it
/// (TPL-16). A left tab stop past the number keeps the dot leader between the title
/// and the page number, as Word writes it, unless the TOC style already places the
/// title with a hanging indent or a left tab stop of its own: Word adds none then.
fn toc_xml(
    package: &Package,
    profile: &Profile,
    entries: &[TocEntry],
    depth: u8,
    styles: &[Option<String>],
    field: Option<&str>,
) -> Result<String, Error> {
    let numbers = crate::template::toc::heading_numbers(package, profile, entries)?;
    let indents = crate::read::Styles::read(package, profile)?;
    let right_tab = text_width(package)?;
    let shown: Vec<(&TocEntry, Option<String>)> = entries
        .iter()
        .zip(numbers)
        .filter(|(e, _)| (1..=depth).contains(&e.level))
        .collect();
    let (begin, end) = match field {
        Some(instruction) => {
            let (begin, end) = field_runs(instruction, "");
            (mark_toc_dirty(profile, &begin), end)
        }
        None => Default::default(),
    };
    if shown.is_empty() {
        return Ok(if field.is_some() {
            format!("<w:p>{begin}{end}</w:p>")
        } else {
            String::new()
        });
    }
    let mut x = String::new();
    for (i, (entry, number)) in shown.iter().enumerate() {
        let style = styles.get(usize::from(entry.level - 1)).cloned().flatten();
        // A style with a hanging indent or a left tab stop places the title itself.
        let own_stop = style
            .as_deref()
            .is_some_and(|id| indents.places_tabbed_text(id));
        let number_tab = number.as_deref().filter(|_| !own_stop).map(|number| {
            let start = style
                .as_deref()
                .map_or(0, |id| indents.first_line_start(id));
            start + number_room(number)
        });
        let props = ParaProps {
            style,
            right_tab: Some(right_tab),
            number_tab,
            ..ParaProps::default()
        };
        let number = number.as_ref().map(|number| format!("{number}\t"));
        let text = toc_runs(number.unwrap_or_default(), &entry.content);
        let bookmark = esc(&entry.bookmark);
        let (page_begin, page_end) = field_runs(&format!("PAGEREF {} \\h", entry.bookmark), "");
        x += &format!(
            r#"<w:p>{}{}<w:hyperlink w:anchor="{bookmark}" w:history="1">{}<w:r><w:tab/></w:r>{page_begin}{page_end}</w:hyperlink>{}</w:p>"#,
            props.xml(),
            if i == 0 { begin.as_str() } else { "" },
            text,
            if i + 1 == shown.len() {
                end.as_str()
            } else {
                ""
            },
        );
    }
    Ok(x)
}

/// The runs of a TOC entry: its heading number `prefix` (with its tab), then its content,
/// the number in the run of the text that follows it.
fn toc_runs(mut prefix: String, content: &[TocPiece]) -> String {
    let mut runs = String::new();
    for piece in content {
        match piece {
            TocPiece::Text(text) => {
                runs += &text_run(&RunProps::default(), &(std::mem::take(&mut prefix) + text));
            }
            TocPiece::Equation(omml) => {
                runs += &text_run(&RunProps::default(), &std::mem::take(&mut prefix));
                runs += omml;
            }
        }
    }
    runs + &text_run(&RunProps::default(), &prefix)
}

/// The pieces of a TOC entry for heading content: its displayed text, as [`plain_text`]
/// gives it, and each formula as its equation, or as its LaTeX when it is refused.
fn toc_content(inlines: &[Inline]) -> Vec<TocPiece> {
    fn push(inlines: &[Inline], pieces: &mut Vec<TocPiece>) {
        for inline in inlines {
            let text = match inline {
                Inline::Math(latex) => match math::to_omml(latex, Display::Inline) {
                    Ok(omml) => {
                        pieces.push(TocPiece::Equation(omml));
                        continue;
                    }
                    Err(_) => latex.clone(),
                },
                Inline::Emphasis(content)
                | Inline::Strong(content)
                | Inline::Strikethrough(content)
                | Inline::Underline(content)
                | Inline::Subscript(content)
                | Inline::Superscript(content)
                | Inline::Link { content, .. } => {
                    push(content, pieces);
                    continue;
                }
                other => plain_text(std::slice::from_ref(other)),
            };
            match pieces.last_mut() {
                Some(TocPiece::Text(last)) => last.push_str(&text),
                _ if text.is_empty() => {}
                _ => pieces.push(TocPiece::Text(text)),
            }
        }
    }
    let mut pieces = Vec::new();
    push(inlines, &mut pieces);
    pieces
}

/// Twips from the start of a TOC entry to the tab stop after its heading number: Word's
/// 440 for `1.`, more for a longer number such as `1.2.3.` (TPL-16).
fn number_room(number: &str) -> u32 {
    /// Width allowed for one character of the number, about an 11 pt digit.
    const PER_CHAR: u32 = 110;
    /// Room after the number, before the title.
    const GAP: u32 = 220;
    let chars = u32::try_from(number.chars().count()).unwrap_or(u32::MAX / PER_CHAR);
    (chars * PER_CHAR + GAP).max(440)
}

/// Runs that open a field with `instruction` up to its result, and the run that closes it,
/// each with the raw run properties `rpr` (empty for none).
pub(crate) fn field_runs(instruction: &str, rpr: &str) -> (String, String) {
    (
        format!(
            r#"<w:r>{rpr}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{rpr}<w:instrText xml:space="preserve"> {} </w:instrText></w:r><w:r>{rpr}<w:fldChar w:fldCharType="separate"/></w:r>"#,
            esc(instruction)
        ),
        format!(r#"<w:r>{rpr}<w:fldChar w:fldCharType="end"/></w:r>"#),
    )
}

/// `begin_runs`, which start with the `begin` mark of a TOC field, flagged so that Word
/// fills the page numbers when it opens the file, if the profile asks for it (FLD-01).
pub(crate) fn mark_toc_dirty(profile: &Profile, begin_runs: &str) -> String {
    let flag = r#"w:dirty="true""#;
    if profile.options.toc_update_on_open != Some(true) || begin_runs.contains(flag) {
        return begin_runs.to_owned();
    }
    begin_runs.replacen("<w:fldChar ", &format!("<w:fldChar {flag} "), 1)
}

/// Start of the `w:id` attribute that numbers bookmarks.
pub(crate) const BOOKMARK_ID: &str = r#"w:id=""#;

/// The largest bookmark id in any part of `word/`: Word wants bookmark ids
/// unique across the main document and its notes.
pub(crate) fn max_bookmark_id(package: &Package) -> u32 {
    max_in_parts(package, BOOKMARK_ID)
}

/// The largest number after `attr_prefix` in the XML parts of `word/`.
fn max_in_parts(package: &Package, attr_prefix: &str) -> u32 {
    package
        .part_names()
        .filter(|name| name.starts_with("word/") && name.ends_with(".xml"))
        .filter_map(|name| package.part_str(name))
        .map(|xml| max_attr_value(xml, attr_prefix))
        .max()
        .unwrap_or(0)
}

/// Text width in twips, from the last section properties of the main document (IMG-02).
pub(crate) fn text_width(package: &Package) -> Result<u32, Error> {
    Ok(text_extent(package, ("w", "left", "right"))?.unwrap_or(DEFAULT_TEXT_WIDTH))
}

/// Text height in twips, from the last section properties of the main document (MER-01).
pub(crate) fn text_height(package: &Package) -> Result<u32, Error> {
    Ok(text_extent(package, ("h", "top", "bottom"))?.unwrap_or(DEFAULT_TEXT_HEIGHT))
}

/// The page size attribute of `side` less its two margins, from the last section
/// properties of the main document; `None` without them. A negative top or bottom margin
/// (text that may not push it) counts by its size.
fn text_extent(package: &Package, side: (&str, &str, &str)) -> Result<Option<u32>, Error> {
    let main = package.main_document()?;
    let document = package.part_str(&main).unwrap_or_default();
    let Some(start) = document.rfind("<w:sectPr") else {
        return Ok(None);
    };
    let section = &document[start..];
    let number = |name: &str, attr: &str| -> Option<u32> {
        let value: i64 = first_attr(section, name, attr)?.parse().ok()?;
        u32::try_from(value.unsigned_abs()).ok()
    };
    let (size, first, second) = side;
    let page = number("pgSz", size);
    let margins = number("pgMar", first).zip(number("pgMar", second));
    Ok(page
        .zip(margins)
        .and_then(|(page, (a, b))| page.checked_sub(a.checked_add(b)?))
        .filter(|extent| *extent > 0))
}

/// The part a piece of content goes to; relationships are per part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Main,
    Footnotes,
}

/// Where a block sits: its part, default paragraph style and nesting.
#[derive(Debug, Clone, Copy)]
struct Ctx {
    part: Part,
    /// Style role of plain paragraphs here.
    role: StyleRole,
    /// Block quote depth (QUO-01).
    quote: u8,
    /// List level of the enclosing list item.
    list: Option<u8>,
    /// Alert depth (QUO-03).
    alert: u8,
    /// Left indent of the callout style of the outermost alert, in twips.
    alert_left: u32,
}

impl Ctx {
    const BODY: Ctx = Ctx {
        part: Part::Main,
        role: StyleRole::Body,
        quote: 0,
        list: None,
        alert: 0,
        alert_left: 0,
    };

    /// The context of content that starts afresh in `part` with plain paragraphs in
    /// `role`: a footnote or a table cell.
    fn fresh(part: Part, role: StyleRole) -> Ctx {
        Ctx {
            part,
            role,
            ..Ctx::BODY
        }
    }

    /// Left indent from quotes, enclosing list items and nested alerts (QUO-02, LST-04).
    ///
    /// A nested quote is shifted by half a step, so that it never sits where the
    /// continuation of a list item in the quote does: the reader tells them apart (QUO-01).
    /// An alert inside another one is a step deeper than it; a first-level alert keeps
    /// the indent of its callout style.
    fn indent(self) -> u32 {
        let levels = u32::from(self.quote) + self.list.map_or(0, |l| u32::from(l) + 1);
        let shift = if self.quote > 1 {
            xml::INDENT_STEP / 2
        } else {
            0
        };
        let alert = match self.alert {
            0 | 1 => 0,
            depth => self.alert_left + xml::INDENT_STEP * (u32::from(depth) - 1),
        };
        xml::INDENT_STEP * levels + shift + alert
    }

    /// Where the text of the callout paragraphs here starts: the direct indent, else
    /// the callout style's own (QUO-03).
    fn callout_left(self) -> u32 {
        match self.indent() {
            0 => self.alert_left,
            indent => indent,
        }
    }

    /// Direct indent for a paragraph in style `style`; a first-level quote keeps
    /// the indent of the `Quote` style.
    fn indent_for(self, style: StyleRole) -> Option<Indent> {
        let left = self.indent();
        let style_indents = style == StyleRole::Quote && self.quote == 1 && self.list.is_none();
        (left > 0 && !style_indents).then_some(Indent { left, hanging: 0 })
    }
}

/// A picture placed in the document.
struct Placed {
    /// Its `w:drawing` element.
    xml: String,
    /// The hash of its part: the SVG when it has one (IMG-04).
    hash: String,
    /// The scale its native size was drawn at, 1 or less.
    scale: f64,
}

/// A picture read once for all its uses, with the hash of its part (IMG-07). Its
/// bytes move into the package when it is first embedded.
struct Media {
    picture: Picture,
    /// The hash of its part: the SVG when it has one (IMG-04).
    hash: String,
}

impl Media {
    fn new(picture: Picture) -> Self {
        let hash = sha256_hex(picture.svg.as_deref().unwrap_or(&picture.raster));
        Self { picture, hash }
    }
}

/// The look of a callout style that a list in its alert takes as direct formatting, so
/// that the list stays inside the alert's border and shading (QUO-03).
#[derive(Clone, Default)]
struct Callout {
    /// Its `w:pBdr` and `w:shd`.
    frame: String,
    /// Its `w:spacing`.
    spacing: String,
    /// Its left indent, in twips.
    left: u32,
    /// Its right indent, in twips.
    right: Option<u32>,
}

/// The footnotes part and the next free footnote id.
struct Footnotes {
    part: String,
    next_id: u32,
}

/// State of one `write_body` call.
struct Writer<'a> {
    package: &'a mut Package,
    profile: &'a Profile,
    base_dir: &'a Path,
    main: String,
    text_width: u32,
    text_height: u32,
    /// The layout rules of the conversion, for the tables and the TOC it writes.
    layout: LayoutRules,
    /// The id of `Formwork Body`, which the body paragraphs take when the output has it
    /// (LAY-17).
    body_paragraph: Option<String>,
    /// In a table cell being written, the width in twips of its widest picture, so that
    /// the grid of a table that fits its content leaves it room (LAY-04).
    cell_picture: Option<u32>,
    warnings: Vec<Warning>,
    styles: Styles,
    /// The styles part as read for the alignment of pictures, with how many styles had
    /// been added then: read again once one is (LAY-14).
    read_styles: Option<(usize, crate::read::Styles)>,
    numbering: Numbering,
    headings: Vec<TocEntry>,
    /// Index in `headings` of each heading block, by address.
    heading_index: HashMap<*const Block, usize>,
    bookmarks: Vec<Bookmark>,
    /// Bookmark name of each heading slug (LNK-01).
    bookmark_names: HashMap<String, String>,
    next_bookmark_id: u32,
    hyperlinks: HashMap<(Part, String), String>,
    /// The opening tag of the hyperlink being written, closed and opened again around
    /// a link inside it: Word has no nested hyperlinks (INL-10).
    link_open: Option<String>,
    /// The text color of the `Hyperlink` style, once looked up, for code in a link.
    hyperlink_color: Option<Option<String>>,
    /// Relationship ids of each embedded image (raster, SVG), per part and hash.
    images: HashMap<(Part, String), (String, Option<String>)>,
    image_entries: Vec<ImageEntry>,
    /// The hashes in `image_entries`.
    image_hashes: HashSet<String>,
    /// Each picture read, by source, so that a repeated one is read once. One that cannot
    /// be read is tried, and warned about, at each use, as `check` reports each.
    pictures: HashMap<String, Media>,
    /// Each diagram's picture, by Mermaid source, rasterized once (MER-01).
    diagram_media: HashMap<String, Media>,
    /// The look of each callout style a list in an alert takes, by style id (QUO-03).
    callouts: HashMap<String, Callout>,
    /// What each table style says, by style id, read once (LAY-09, LAY-16).
    table_styles: HashMap<String, TableStyleFacts>,
    next_drawing_id: u32,
    footnotes: Option<Footnotes>,
    code_languages: Vec<Option<String>>,
    theme: Option<&'static Theme>,
    /// Runs the next paragraph starts with: the number of a footnote.
    pending_runs: Option<String>,
    depth_warned: bool,
    /// Bookmarked quotes and alerts written so far, to name their bookmarks (QUO-02, QUO-05).
    quote_marks: u32,
    /// Parts that hold a checkbox content control and need the `w14` namespace (LST-06).
    w14_parts: HashSet<Part>,
    /// Parts that hold an equation and need the `m` namespace (MTH-02).
    math_parts: HashSet<Part>,
    /// Each formula written so far, in document order (MTH-02).
    equations: Vec<Equation>,
    /// The variant's language, for the default alt text of diagrams (MER-01) and the
    /// caption label (LAY-19).
    lang: &'a str,
    /// The typography rules of the body, for the caption titles (TYP-01).
    typography: Option<&'a Typographer>,
    /// Figure captions written so far, to number them (LAY-19).
    captions: u32,
    /// The item paragraphs left to write of the short list being kept whole, 0 when none
    /// is (LAY-21).
    list_kept: usize,
    /// The result of each Mermaid source, drawn up front (MER-01).
    diagrams: HashMap<String, DiagramResult>,
    /// Mermaid fences written so far, to number them in warnings (MER-02).
    diagrams_seen: usize,
    /// Each diagram drawn as a picture so far, in document order (MER-01).
    mermaid: Vec<MermaidEntry>,
}

impl<'a> Writer<'a> {
    fn new(
        package: &'a mut Package,
        profile: &'a Profile,
        base_dir: &'a Path,
        lang: &'a str,
        typography: Option<&'a Typographer>,
        blocks: &[Block],
        source: &[Block],
    ) -> Result<Self, Error> {
        let main = package.main_document()?;
        let next_bookmark_id = max_bookmark_id(package) + 1;
        let next_drawing_id = max_in_parts(package, r#" id=""#) + 1;
        let mut writer = Self {
            text_width: text_width(package)?,
            text_height: text_height(package)?,
            layout: profile.layout.rules(),
            body_paragraph: package.find_style_id(BODY_STYLE)?,
            cell_picture: None,
            package,
            profile,
            base_dir,
            main,
            warnings: Vec::new(),
            styles: Styles::default(),
            read_styles: None,
            numbering: Numbering::default(),
            headings: Vec::new(),
            heading_index: HashMap::new(),
            bookmarks: Vec::new(),
            bookmark_names: HashMap::new(),
            next_bookmark_id,
            hyperlinks: HashMap::new(),
            link_open: None,
            hyperlink_color: None,
            images: HashMap::new(),
            image_entries: Vec::new(),
            image_hashes: HashSet::new(),
            pictures: HashMap::new(),
            diagram_media: HashMap::new(),
            callouts: HashMap::new(),
            table_styles: HashMap::new(),
            next_drawing_id,
            footnotes: None,
            code_languages: Vec::new(),
            theme: None,
            pending_runs: None,
            depth_warned: false,
            quote_marks: 0,
            w14_parts: HashSet::new(),
            math_parts: HashSet::new(),
            equations: Vec::new(),
            lang,
            typography,
            captions: 0,
            list_kept: 0,
            diagrams: HashMap::new(),
            diagrams_seen: 0,
            mermaid: Vec::new(),
        };
        writer.collect_headings(blocks, source);
        Ok(writer)
    }

    /// Gives every heading its slug and bookmark up front, so links and TOCs
    /// placed before a heading find it (LNK-01…03). Slugs come from the `source`
    /// headings: the same blocks before typography. A heading in a footnote takes its
    /// slug, so that the next ones keep theirs, but no bookmark and no TOC entry: a Word
    /// TOC cannot reach the footnotes part.
    fn collect_headings(&mut self, blocks: &[Block], source: &[Block]) {
        let mut slugger = Slugger::default();
        let mut taken = HashSet::new();
        for ((block, in_note), (source, _)) in headings(blocks).into_iter().zip(headings(source)) {
            let (
                Block::Heading { level, content },
                Block::Heading {
                    content: source, ..
                },
            ) = (block, source)
            else {
                continue;
            };
            let slug = slugger.slug(&plain_text(source));
            if in_note {
                continue;
            }
            let name = bookmark_name(&slug, &mut taken);
            self.bookmark_names.insert(slug.clone(), name.clone());
            self.heading_index
                .insert(std::ptr::from_ref(block), self.headings.len());
            self.headings.push(TocEntry {
                level: (*level).clamp(1, 6),
                content: toc_content(content),
                bookmark: name.clone(),
            });
            self.bookmarks.push(Bookmark { slug, name });
        }
    }

    fn finish(self, xml: String) -> Output<WrittenBody> {
        Output {
            value: WrittenBody {
                xml,
                headings: self.headings,
                images: self.image_entries,
                code_languages: self.code_languages,
                bookmarks: self.bookmarks,
                equations: self.equations,
                mermaid: self.mermaid,
                typeset: None,
                block_ranges: Vec::new(),
            },
            warnings: self.warnings,
        }
    }

    /// Draws the Mermaid diagrams of `blocks` with one call to `renderer`, their text in
    /// the template's body font, unless `mermaid: false` (MER-01, MER-03).
    fn draw_diagrams(
        &mut self,
        blocks: &[Block],
        renderer: &dyn DiagramRenderer,
    ) -> Result<(), Error> {
        if !diagram::enabled(&self.profile.options) {
            return Ok(());
        }
        let sources = diagram::sources(blocks);
        if sources.is_empty() {
            return Ok(());
        }
        let font = diagram::font(self.package, self.profile)?;
        self.warnings.extend(font.warnings);
        self.diagrams = diagram::draw(&sources, renderer, &font.value);
        Ok(())
    }

    fn style(&mut self, key: StyleKey) -> Result<String, Error> {
        self.styles
            .id(self.package, self.profile, key, &mut self.warnings)
    }

    fn role(&mut self, role: StyleRole) -> Result<String, Error> {
        self.style(StyleKey::Role(role))
    }

    fn warn(&mut self, text: Text) {
        self.warnings.push(Warning::new(text));
    }

    /// Writes a paragraph, starting with the pending runs if any.
    fn paragraph(&mut self, out: &mut String, props: &ParaProps, runs: &str) {
        out.push_str("<w:p>");
        props.push(out);
        self.paragraph_end(out, runs);
    }

    /// Like [`Self::paragraph`], with its `w:pPr` element written out.
    fn paragraph_xml(&mut self, out: &mut String, ppr: &str, runs: &str) {
        out.push_str("<w:p>");
        out.push_str(ppr);
        self.paragraph_end(out, runs);
    }

    /// Ends the paragraph whose properties `out` ends with: the pending runs, `runs`, and
    /// the closing tag.
    fn paragraph_end(&mut self, out: &mut String, runs: &str) {
        if let Some(pending) = self.pending_runs.take() {
            out.push_str(&pending);
        }
        out.push_str(runs);
        out.push_str("</w:p>");
    }

    /// A paragraph in the style of `role`, indented for the context.
    fn styled_paragraph(
        &mut self,
        out: &mut String,
        role: StyleRole,
        ctx: Ctx,
        runs: &str,
    ) -> Result<(), Error> {
        self.paragraph_in_style(out, role, ctx, false, runs)
    }

    /// Like [`Self::styled_paragraph`], with the paragraph mark hidden when `hidden`.
    fn paragraph_in_style(
        &mut self,
        out: &mut String,
        role: StyleRole,
        ctx: Ctx,
        hidden: bool,
        runs: &str,
    ) -> Result<(), Error> {
        let props = ParaProps {
            indent: ctx.indent_for(role),
            hidden,
            ..ParaProps::styled(&self.role(role)?)
        };
        self.paragraph(out, &props, runs);
        Ok(())
    }

    /// Writes `blocks` in order. A table right after another gets an empty paragraph
    /// between them, or Word joins the two (TBL-10). A code block right after another
    /// gets a collapsed one, or Word and LibreOffice draw the two as one box (COD-12).
    /// The paragraph goes before a quote that starts with a table or code, so it stays
    /// out of the quote's bookmark range. With `lists.keep_with_intro`, a paragraph right
    /// before a list keeps with it (LAY-21). Gives the range in `out` of each block, the
    /// paragraph before it included.
    fn blocks(
        &mut self,
        out: &mut String,
        blocks: &[Block],
        ctx: Ctx,
    ) -> Result<Vec<Range<usize>>, Error> {
        let mut ranges = Vec::with_capacity(blocks.len());
        for (index, block) in blocks.iter().enumerate() {
            let before = out.len();
            if starts_with_table(block) && ends_with_table(out) {
                self.paragraph(out, &ParaProps::default(), "");
            } else if self.ends_with_code(out)? && starts_with_code(block) {
                let separator = ParaProps {
                    collapsed: true,
                    ..ParaProps::default()
                };
                self.paragraph(out, &separator, "");
            }
            let start = out.len();
            self.block(out, block, ctx)?;
            let intro = matches!(block, Block::Paragraph(_))
                && matches!(blocks.get(index + 1), Some(Block::List(_)));
            if intro && self.layout.keep_list_intro && ctx.part == Part::Main {
                keep_last_with_next(out, start);
            }
            ranges.push(before..out.len());
        }
        Ok(ranges)
    }

    fn block(&mut self, out: &mut String, block: &Block, ctx: Ctx) -> Result<(), Error> {
        match block {
            Block::Heading { level, content } => self.heading(out, block, *level, content, ctx),
            Block::Paragraph(content) => {
                let runs = self.inlines(content, &RunProps::default(), ctx)?;
                // A picture paragraph keeps the body style, so that an indent never shifts
                // it (LAY-17).
                if is_picture_paragraph(content, &runs) {
                    self.picture_paragraph(out, ctx, &runs, picture_title(content))
                } else if let Some(style) = self.body_paragraph_style(ctx) {
                    self.paragraph(out, &ParaProps::styled(&style), &runs);
                    Ok(())
                } else {
                    self.styled_paragraph(out, ctx.role, ctx, &runs)
                }
            }
            Block::CodeBlock { language, code } => {
                // Diagrams are drawn up front, unless `mermaid: false` (MER-01).
                match diagram::source(block).filter(|_| !self.diagrams.is_empty()) {
                    Some(source) => self.diagram(out, source, ctx),
                    None => self.code_block(out, language.as_deref(), true, code, ctx),
                }
            }
            Block::List(list) => self.list(out, list, ctx),
            Block::Quote(content) => {
                let quote = Ctx {
                    role: StyleRole::Quote,
                    quote: ctx.quote.saturating_add(1),
                    ..ctx
                };
                let start = out.len();
                self.blocks(out, content, quote)?;
                // Nested quotes are flattened on the way back (QUO-01): only the
                // outermost ones are marked, apart when they sit in a list item.
                if ctx.quote == 0 {
                    self.quote_marks += 1;
                    let prefix = match ctx.list {
                        Some(_) => LIST_QUOTE_BOOKMARK,
                        None => QUOTE_BOOKMARK,
                    };
                    let name = format!("{prefix}{}", self.quote_marks);
                    self.wrap_in_bookmark(out, start, &name);
                }
                Ok(())
            }
            Block::Alert { kind, content } => self.alert(out, *kind, content, ctx),
            Block::Table(table) => self.table(out, HtmlTable::from(table), ctx),
            Block::ThematicBreak => {
                let hidden = self.profile.options.thematic_break == Some(ThematicBreak::Hidden);
                self.paragraph_in_style(out, StyleRole::HorizontalRule, ctx, hidden, "")
            }
            Block::PageBreak => {
                self.paragraph(
                    out,
                    &ParaProps::default(),
                    r#"<w:r><w:br w:type="page"/></w:r>"#,
                );
                Ok(())
            }
            Block::Toc => self.toc(out),
            Block::Comment(text) => {
                let runs = comment_run(&RunProps::default(), text);
                self.paragraph_in_style(out, ctx.role, ctx, true, &runs)
            }
            Block::Html(html) => {
                if let Some(table) = html_only_table(html) {
                    for text in table.warnings {
                        self.warn(text);
                    }
                    return self.table(out, table.table, ctx);
                }
                self.warn(message::htm_01_block());
                for line in html_text(html).lines().filter(|l| !l.trim().is_empty()) {
                    let runs = text_run(&RunProps::default(), line.trim());
                    self.styled_paragraph(out, ctx.role, ctx, &runs)?;
                }
                Ok(())
            }
            // A refused formula is kept as code; parsing warned, with its line (MTH-02).
            Block::Math(latex) => match math::to_omml(latex, Display::Block) {
                Ok(omml) => {
                    self.record_equation(latex, &omml, ctx.part);
                    self.styled_paragraph(out, ctx.role, ctx, &omml)
                }
                Err(_) => {
                    // The code block's own bookmark marks it.
                    let mark = format!("{CODE_BOOKMARK}{}", self.code_languages.len());
                    self.record_refused(latex, mark);
                    self.code_block(out, Some("latex"), false, latex, ctx)
                }
            },
        }
    }

    /// The style of a text paragraph here: `Formwork Body` when the output has it and the
    /// paragraph is a top-level one of the main part (LAY-17).
    fn body_paragraph_style(&self, ctx: Ctx) -> Option<String> {
        let top_level = ctx.part == Part::Main && ctx.role == StyleRole::Body && ctx.list.is_none();
        if top_level {
            self.body_paragraph.clone()
        } else {
            None
        }
    }

    /// A heading in its level's style, wrapped in its bookmark (HDG-01, LNK-01). A
    /// heading in a footnote has no bookmark: nothing in the body can reach it.
    fn heading(
        &mut self,
        out: &mut String,
        block: &Block,
        level: u8,
        content: &[Inline],
        ctx: Ctx,
    ) -> Result<(), Error> {
        let Some(&index) = self.heading_index.get(&std::ptr::from_ref(block)) else {
            let role = HEADINGS[usize::from(level.clamp(1, 6) - 1)];
            let runs = self.inlines(content, &RunProps::default(), ctx)?;
            return self.styled_paragraph(out, role, ctx, &runs);
        };
        let entry = &self.headings[index];
        let role = HEADINGS[usize::from(entry.level - 1)];
        let bookmark = esc(&entry.bookmark);
        let id = self.next_bookmark_id;
        self.next_bookmark_id += 1;
        let runs = format!(
            r#"<w:bookmarkStart w:id="{id}" w:name="{bookmark}"/>{}<w:bookmarkEnd w:id="{id}"/>"#,
            self.inlines(content, &RunProps::default(), ctx)?
        );
        self.styled_paragraph(out, role, ctx, &runs)
    }

    /// One `Code Block` paragraph per line, colored when `highlight` is set and the
    /// language is known (COD-01, COD-06). Short blocks stay on one page (COD-09).
    ///
    /// The language goes to the metadata (COD-04), and a hidden bookmark named after
    /// its index spans the paragraphs, so adjacent blocks stay apart on the way back (COD-02).
    fn code_block(
        &mut self,
        out: &mut String,
        language: Option<&str>,
        highlight: bool,
        code: &str,
        ctx: Ctx,
    ) -> Result<(), Error> {
        let name = format!("{CODE_BOOKMARK}{}", self.code_languages.len());
        self.code_languages.push(language.map(str::to_owned));
        let start = out.len();
        let style = self.role(StyleRole::CodeBlock)?;
        let lines = match language.filter(|_| highlight) {
            Some(language) => code::highlight(code, Some(language), self.theme()),
            // Plain code needs no theme: the bundled ones stay unloaded.
            None => code::highlight(code, None, &Theme::default()),
        };
        let keep_together = lines.len() <= KEEP_TOGETHER_LINES;
        for (i, tokens) in lines.iter().enumerate() {
            let props = ParaProps {
                keep_next: keep_together && i + 1 < lines.len(),
                indent: ctx.indent_for(StyleRole::CodeBlock),
                ..ParaProps::styled(&style)
            };
            let mut runs = String::new();
            for token in tokens {
                let props = RunProps {
                    color: token.color.clone(),
                    bold: token.bold,
                    italic: token.italic,
                    ..RunProps::default()
                };
                push_text_run(&mut runs, &props, &token.text);
            }
            self.paragraph(out, &props, &runs);
        }
        self.wrap_in_bookmark(out, start, &name);
        Ok(())
    }

    /// Whether the last visible paragraph in `out` is a code block line, bookmark tags
    /// apart (COD-12). Hidden paragraphs, such as HTML comments, take no room in Word.
    fn ends_with_code(&mut self, out: &str) -> Result<bool, Error> {
        if self.code_languages.is_empty() {
            // No code block written yet.
            return Ok(false);
        }
        let style = self.role(StyleRole::CodeBlock)?;
        let code_line = format!(r#"<w:p><w:pPr><w:pStyle w:val="{}"/>"#, esc(&style));
        let hidden = format!("{HIDDEN_MARK}</w:pPr>");
        let mut rest = without_trailing_bookmarks(out);
        while rest.ends_with("</w:p>")
            && let Some(at) = rest.rfind("<w:p>")
        {
            let last = &rest[at..];
            if !last.contains(&hidden) {
                return Ok(last.starts_with(&code_line));
            }
            rest = without_trailing_bookmarks(&rest[..at]);
        }
        Ok(false)
    }

    /// Wraps what was written to `out` since `start` in a hidden bookmark: its start
    /// goes into the first paragraph and its end into the last one, as Word places them.
    fn wrap_in_bookmark(&mut self, out: &mut String, start: usize, name: &str) {
        if out.len() == start {
            return;
        }
        let id = self.next_bookmark_id;
        self.next_bookmark_id += 1;
        let end = format!(r#"<w:bookmarkEnd w:id="{id}"/>"#);
        match out.strip_suffix("</w:p>") {
            Some(body) => out.insert_str(body.len(), &end),
            None => out.push_str(&end),
        }
        let mut at = start;
        if out[at..].starts_with("<w:p>") {
            at += "<w:p>".len();
            if out[at..].starts_with("<w:pPr>") {
                at += out[at..].find("</w:pPr>").expect("closed w:pPr") + "</w:pPr>".len();
            }
        }
        out.insert_str(
            at,
            &format!(r#"<w:bookmarkStart w:id="{id}" w:name="{}"/>"#, esc(name)),
        );
    }

    /// Declares the `w14` namespace in each part that holds a checkbox content control,
    /// and the `m` namespace in each part that holds an equation.
    fn declare_namespaces(&mut self) {
        for part in std::mem::take(&mut self.w14_parts) {
            self.declare(part, declare_w14);
        }
        for part in std::mem::take(&mut self.math_parts) {
            self.declare(part, declare_math);
        }
    }

    /// Rewrites the root of `part` with `declare`.
    fn declare(&mut self, part: Part, declare: fn(&str) -> String) {
        let name = self.part_name(part);
        let declared = declare(self.package.part_str(&name).unwrap_or_default());
        self.package.set_part(&name, declared.into_bytes());
    }

    /// The profile's code theme, or `InspiredGitHub` with a warning when unknown.
    fn theme(&mut self) -> &'static Theme {
        if let Some(theme) = self.theme {
            return theme;
        }
        let name = self
            .profile
            .options
            .code_theme
            .as_deref()
            .unwrap_or(code::DEFAULT_THEME);
        let theme = code::theme(name).unwrap_or_else(|| {
            self.warn(message::cod_11_unknown_theme(name, code::DEFAULT_THEME));
            code::theme(code::DEFAULT_THEME).expect("bundled theme")
        });
        self.theme = Some(theme);
        theme
    }

    /// A list with its own numbering instance (LST-01…04, LST-06). With
    /// `lists.keep_with_intro`, the item paragraphs of a short list, nested ones included,
    /// keep with the next one and their lines together, all but the last (LAY-21).
    fn list(&mut self, out: &mut String, list: &List, ctx: Ctx) -> Result<(), Error> {
        // A list in a list item is part of the outer list's count.
        let outermost = self.layout.keep_list_intro && ctx.part == Part::Main && ctx.list.is_none();
        if outermost {
            let items = item_count(list);
            self.list_kept = if items <= KEEP_TOGETHER_ITEMS {
                items
            } else {
                0
            };
        }
        let mut level = ctx.list.map_or(0, |l| l + 1);
        if level > MAX_LEVEL {
            level = MAX_LEVEL;
            if !self.depth_warned {
                self.depth_warned = true;
                self.warn(message::lst_03_too_deep());
            }
        }
        let (role, ordered, start) = match list.kind {
            ListKind::Bullet => (StyleRole::ListBullet, false, 1),
            ListKind::Ordered { start } => (StyleRole::ListNumber, true, start),
        };
        let list_style = self.role(role)?;
        // Inside a quote the paragraphs look like the quote; the list style only
        // supplies the numbering (QUO-02).
        let style = if ctx.quote > 0 && !is_callout(ctx.role) {
            self.role(StyleRole::Quote)?
        } else {
            list_style.clone()
        };
        // Inside an alert the items keep the list style, which reads back as a list, and
        // take the callout's frame, so that they stay inside it (QUO-03).
        let callout = match is_callout(ctx.role) {
            true => Some(self.callout(ctx.role)?),
            false => None,
        };
        let num_id = self.numbering.instance(
            self.package,
            &list_style,
            ordered,
            level,
            start,
            &mut self.warnings,
        )?;
        let item_ctx = Ctx {
            list: Some(level),
            ..ctx
        };
        for item in &list.items {
            let (first, rest) = match item.content.split_first() {
                Some((Block::Paragraph(content), rest)) => (Some(content), rest),
                _ => (None, item.content.as_slice()),
            };
            let mut runs = String::new();
            if let Some(checked) = item.task {
                self.w14_parts.insert(ctx.part);
                runs += &checkbox(checked);
                runs += &text_run(&RunProps::default(), " ");
            }
            if let Some(content) = first {
                runs += &self.inlines(content, &RunProps::default(), item_ctx)?;
            }
            let kept = self.list_kept > 1;
            self.list_kept = self.list_kept.saturating_sub(1);
            let props = ParaProps {
                keep_next: kept,
                keep_lines: kept,
                num: Some((level, num_id)),
                // Inside a quote, the quote indent adds to the list indent (QUO-02).
                indent: (ctx.quote > 0 && callout.is_none()).then_some(Indent {
                    left: item_ctx.indent(),
                    hanging: HANGING,
                }),
                ..ParaProps::styled(&style)
            };
            let mut ppr = props.xml();
            if let Some(callout) = &callout {
                // The number starts where the callout text does, one step in per level.
                let outer = Ctx { list: None, ..ctx };
                let left = outer.callout_left() + xml::INDENT_STEP * u32::from(level) + HANGING;
                let right = callout
                    .right
                    .map(|right| format!(r#" w:right="{right}""#))
                    .unwrap_or_default();
                let end = ppr.len() - "</w:pPr>".len();
                ppr.insert_str(
                    end,
                    &format!(
                        r#"{}<w:ind w:left="{left}"{right} w:hanging="{HANGING}"/>"#,
                        callout.spacing
                    ),
                );
                let at = ppr.find("</w:numPr>").expect("numbered") + "</w:numPr>".len();
                ppr.insert_str(at, &callout.frame);
            }
            self.paragraph_xml(out, &ppr, &runs);
            // Continuation blocks: indented under the item, without a number (LST-04).
            self.blocks(out, rest, item_ctx)?;
        }
        if outermost {
            self.list_kept = 0;
        }
        Ok(())
    }

    /// An alert: a bold label line, then the content, all in the callout style (QUO-03).
    /// The alert is wrapped in a hidden bookmark, also inside a quote (QUO-05).
    fn alert(
        &mut self,
        out: &mut String,
        kind: AlertKind,
        content: &[Block],
        ctx: Ctx,
    ) -> Result<(), Error> {
        let (role, label) = match kind {
            AlertKind::Note => (StyleRole::CalloutNote, "Note"),
            AlertKind::Tip => (StyleRole::CalloutTip, "Tip"),
            AlertKind::Important => (StyleRole::CalloutImportant, "Important"),
            AlertKind::Warning => (StyleRole::CalloutWarning, "Warning"),
            AlertKind::Caution => (StyleRole::CalloutCaution, "Caution"),
        };
        let bold = RunProps {
            bold: true,
            ..RunProps::default()
        };
        let alert_left = match ctx.alert {
            0 => self.callout(role)?.left,
            _ => ctx.alert_left,
        };
        let inner = Ctx {
            role,
            alert: ctx.alert.saturating_add(1),
            alert_left,
            ..ctx
        };
        let start = out.len();
        self.styled_paragraph(out, role, inner, &text_run(&bold, label))?;
        self.blocks(out, content, inner)?;
        // In a list item, the alert is marked as a quote there: not restored, reported.
        let prefix = match ctx.list {
            Some(_) => LIST_QUOTE_BOOKMARK,
            None => ALERT_BOOKMARK,
        };
        self.quote_marks += 1;
        let name = format!("{prefix}{}", self.quote_marks);
        self.wrap_in_bookmark(out, start, &name);
        Ok(())
    }

    /// The look of the callout style of `role`, from the styles part (QUO-03).
    fn callout(&mut self, role: StyleRole) -> Result<Callout, Error> {
        let id = self.role(role)?;
        if let Some(callout) = self.callouts.get(&id) {
            return Ok(callout.clone());
        }
        let styles = match self.package.main_related(REL_STYLES)? {
            Some(part) => self.package.part_str(&part).unwrap_or_default(),
            None => "",
        };
        let ppr = element(styles, "style", "styleId", &id).and_then(|s| first_element(s, "pPr"));
        let callout = ppr.map_or_else(Callout::default, |ppr| {
            let twips = |attr| first_attr(ppr, "ind", attr).and_then(|v| v.parse().ok());
            let part = |name| first_element(ppr, name).unwrap_or_default();
            Callout {
                frame: format!("{}{}", part("pBdr"), part("shd")),
                // Not the character spacing of the paragraph mark (`w:val`).
                spacing: Some(part("spacing"))
                    .filter(|spacing| !spacing.contains("w:val"))
                    .unwrap_or_default()
                    .to_owned(),
                left: twips("left").unwrap_or(0),
                right: twips("right"),
            }
        });
        self.callouts.insert(id, callout.clone());
        Ok(callout)
    }

    /// A table in the profile table style, with repeating header rows, aligned cells and
    /// merged cells (TBL-05…07, TBL-09). It fits its content or spans the text width, as
    /// the layout says (LAY-04), and keeps its rows whole when asked.
    fn table(&mut self, out: &mut String, mut table: HtmlTable, ctx: Ctx) -> Result<(), Error> {
        let table_style = self.role(StyleRole::Table)?;
        let cell_style = self.role(StyleRole::TableText)?;
        let grid = table.layout();
        if self.layout.align_numbers {
            numbers::align_number_columns(&mut table, &grid);
        }
        let columns = grid.first().map_or(1, Vec::len).max(1);
        let indent = ctx.indent();
        let width = self.text_width.saturating_sub(indent);
        // Unset width and split rows follow the table style, written on each table so that
        // LibreOffice, which reads neither from a style, gives the same table (LAY-09).
        let style = self.table_style_facts(&table_style)?;
        let fits = match self.layout.table_width {
            Some(table_width) => table_width == TableWidth::Content,
            None => !style.full_width,
        };
        let equal_width = width / columns as u32;
        // LibreOffice draws the header rule under each header row, Word under the last.
        let header_rule = if table.header_rows > 1 {
            header_rule(self.package, &table_style)?
        } else {
            None
        };
        let cell_ctx = Ctx::fresh(ctx.part, StyleRole::TableText);
        let cant_split = match self.layout.split_rows {
            Toggle::Template if style.cant_split == Some(true) => "<w:cantSplit/>",
            Toggle::Template => "",
            Toggle::On => r#"<w:cantSplit w:val="0"/>"#,
            Toggle::Off => "<w:cantSplit/>",
        };
        // The rows come first: the grid of a table that fits its content needs the room
        // their text and pictures take.
        let mut rows = String::new();
        let mut cell_texts = Vec::new();
        for (index, slots) in grid.iter().enumerate() {
            rows += "<w:tr>";
            let header = index < table.header_rows;
            if !cant_split.is_empty() || header {
                let repeat = if header { "<w:tblHeader/>" } else { "" };
                rows += &format!("<w:trPr>{cant_split}{repeat}</w:trPr>");
            }
            let mut column = 0;
            while let Some(&(row, cell_index)) = slots.get(column) {
                let cell = &table.rows[row][cell_index];
                // A cell spanning rows starts a vertical merge that the rows below continue.
                let starts = row == index;
                let border = header_rule.as_ref().and_then(|rule| {
                    header_cell_bottom(rule, index, row + cell.rows - 1, table.header_rows, starts)
                });
                let cell_width = (!fits).then(|| equal_width * cell.columns as u32);
                let props = cell_properties(cell, cell_width, starts, border);
                rows += &format!("<w:tc><w:tcPr>{props}</w:tcPr>");
                let runs = if starts {
                    self.cell_picture = Some(0);
                    let runs = self.inlines(&cell.content, &RunProps::default(), cell_ctx);
                    let picture = self.cell_picture.take().unwrap_or(0);
                    let runs = runs?;
                    cell_texts.push(grid::CellText::new(
                        &cell.content,
                        column,
                        cell.columns,
                        header,
                        picture,
                    ));
                    runs
                } else {
                    String::new()
                };
                let props = ParaProps {
                    align: alignment_name(cell.align),
                    ..ParaProps::styled(&cell_style)
                };
                self.paragraph(&mut rows, &props, &runs);
                rows += "</w:tc>";
                column += cell.columns;
            }
            rows += "</w:tr>";
        }

        let columns_width = if fits {
            grid::estimate(&cell_texts, columns, width)
        } else {
            vec![equal_width; columns]
        };
        // An indented table keeps its right edge on the margin.
        let table_width = match (fits, indent > 0) {
            (true, _) => r#"<w:tblW w:w="0" w:type="auto"/>"#.to_owned(),
            (false, true) => format!(r#"<w:tblW w:w="{width}" w:type="dxa"/>"#),
            (false, false) => r#"<w:tblW w:w="5000" w:type="pct"/>"#.to_owned(),
        };
        let table_indent = if indent > 0 {
            format!(r#"<w:tblInd w:w="{indent}" w:type="dxa"/>"#)
        } else {
            String::new()
        };
        let borders = self.default_borders(style.borders.is_some());
        let cell_margins = cell_margins(self.layout.cell_padding);
        *out += &format!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="{}"/>{table_width}{table_indent}{borders}<w:tblLayout w:type="autofit"/>{cell_margins}<w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>"#,
            esc(&table_style)
        );
        for column_width in &columns_width {
            *out += &format!(r#"<w:gridCol w:w="{column_width}"/>"#);
        }
        *out += "</w:tblGrid>";
        *out += &rows;
        *out += "</w:tbl>";
        Ok(())
    }

    /// What the table style `id` says about borders, width and rows, read once per style.
    fn table_style_facts(&mut self, id: &str) -> Result<TableStyleFacts, Error> {
        if let Some(facts) = self.table_styles.get(id) {
            return Ok(facts.clone());
        }
        let facts = table_style_facts(self.package, Some(id))?;
        self.table_styles.insert(id.to_owned(), facts.clone());
        Ok(facts)
    }

    /// The `w:tblBorders` of `layout.tables.borders`, when the table style draws no border
    /// (`drawn`); empty otherwise (LAY-16).
    fn default_borders(&self, drawn: bool) -> String {
        match self.layout.table_borders {
            Some(borders) if !drawn => default_borders(borders),
            _ => String::new(),
        }
    }

    /// A TOC field listing the document headings down to the layout's depth, else
    /// [`TOC_DEPTH`], entries pre-filled (FLD-01).
    fn toc(&mut self, out: &mut String) -> Result<(), Error> {
        let depth = self.layout.toc_levels.unwrap_or(TOC_DEPTH);
        let styles = (1..=depth)
            .map(|level| self.style(StyleKey::Toc(level)).map(Some))
            .collect::<Result<Vec<_>, _>>()?;
        let instruction = format!(r#"TOC \o "1-{depth}" \h \z \u"#);
        *out += &toc_xml(
            self.package,
            self.profile,
            &self.headings,
            depth,
            &styles,
            Some(&instruction),
        )?;
        Ok(())
    }

    fn inlines(&mut self, inlines: &[Inline], props: &RunProps, ctx: Ctx) -> Result<String, Error> {
        let mut out = String::new();
        for inline in inlines {
            self.inline(&mut out, inline, props, ctx)?;
        }
        Ok(out)
    }

    /// Writes one inline; nested formatting adds to `props`, so runs come out flat (INL-01).
    fn inline(
        &mut self,
        out: &mut String,
        inline: &Inline,
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<(), Error> {
        let nested = |change: fn(&mut RunProps)| {
            let mut props = props.clone();
            change(&mut props);
            props
        };
        match inline {
            Inline::Text(text) => push_text_run(out, props, text),
            Inline::Emphasis(content) => {
                *out += &self.inlines(content, &nested(|p| p.italic = true), ctx)?;
            }
            Inline::Strong(content) => {
                *out += &self.inlines(content, &nested(|p| p.bold = true), ctx)?;
            }
            Inline::Strikethrough(content) => {
                *out += &self.inlines(content, &nested(|p| p.strike = true), ctx)?;
            }
            Inline::Underline(content) => {
                *out += &self.inlines(content, &nested(|p| p.underline = true), ctx)?;
            }
            Inline::Subscript(content) => {
                let props = nested(|p| p.vert_align = Some("subscript"));
                *out += &self.inlines(content, &props, ctx)?;
            }
            Inline::Superscript(content) => {
                let props = nested(|p| p.vert_align = Some("superscript"));
                *out += &self.inlines(content, &props, ctx)?;
            }
            Inline::Code(code) => *out += &self.code_run(props, code)?,
            Inline::Link {
                url,
                title,
                content,
            } => self.link(out, url, title.as_deref(), content, props, ctx)?,
            Inline::Image { src, alt, title } => {
                *out += &self.image(src, alt, title.as_deref(), props, ctx)?;
            }
            Inline::Footnote(content) => self.footnote(out, content, props, ctx)?,
            Inline::LineBreak => *out += &run(props, "<w:br/>"),
            Inline::Comment(text) => *out += &comment_run(props, text),
            Inline::Math(latex) => match math::to_omml(latex, Display::Inline) {
                Ok(omml) => {
                    let omml = with_run_props(&omml, props);
                    self.record_equation(latex, &omml, ctx.part);
                    *out += &omml;
                }
                Err(_) => {
                    let mark = format!("{MATH_BOOKMARK}{}", self.equations.len());
                    self.record_refused(latex, mark.clone());
                    let start = out.len();
                    *out += &self.code_run(props, latex)?;
                    self.wrap_in_bookmark(out, start, &mark);
                }
            },
        }
        Ok(())
    }

    /// Records a formula written as the equation `omml` for the metadata, with its
    /// fingerprint (MTH-02).
    fn record_equation(&mut self, latex: &str, omml: &str, part: Part) {
        self.math_parts.insert(part);
        self.equations.push(Equation {
            latex: latex.to_owned(),
            fingerprint: math::fingerprint(omml),
            ..Equation::default()
        });
    }

    /// Records a refused formula, kept as code, for the metadata, with the bookmark that
    /// marks its code (MTH-02).
    fn record_refused(&mut self, latex: &str, mark: String) {
        self.equations.push(Equation {
            latex: latex.to_owned(),
            refused: true,
            code: Some(mark),
            ..Equation::default()
        });
    }

    /// Inline code in the `Code Char` style (INL-07, INL-08). In a link it keeps the
    /// link's color and underline as direct formatting, since a run has one character
    /// style (INL-10).
    fn code_run(&mut self, props: &RunProps, code: &str) -> Result<String, Error> {
        let mut props = RunProps {
            style: Some(self.role(StyleRole::CodeChar)?),
            ..props.clone()
        };
        if self.link_open.is_some() {
            props.underline = true;
            props.color = self.hyperlink_color()?;
        }
        Ok(text_run(&props, code))
    }

    /// The text color the `Hyperlink` style sets, if any.
    fn hyperlink_color(&mut self) -> Result<Option<String>, Error> {
        if let Some(color) = &self.hyperlink_color {
            return Ok(color.clone());
        }
        let id = self.role(StyleRole::Hyperlink)?;
        let styles = match self.package.main_related(REL_STYLES)? {
            Some(part) => self.package.part_str(&part).unwrap_or_default(),
            None => "",
        };
        let color = element(styles, "style", "styleId", &id)
            .and_then(|style| first_attr(style, "color", "val"))
            .filter(|color| color.len() == 6 && color.chars().all(|c| c.is_ascii_hexdigit()));
        self.hyperlink_color = Some(color.clone());
        Ok(color)
    }

    /// A hyperlink: `#slug` to a heading bookmark, anything else through an
    /// external relationship (LNK-01, LNK-08). A link inside another one, which Word
    /// cannot nest, closes the outer hyperlink and opens it again after itself (INL-10).
    fn link(
        &mut self,
        out: &mut String,
        url: &str,
        title: Option<&str>,
        content: &[Inline],
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<(), Error> {
        let link_props = RunProps {
            style: Some(self.role(StyleRole::Hyperlink)?),
            ..props.clone()
        };
        let target = if let Some(slug) = url.strip_prefix('#') {
            let anchor = match self.bookmark_for(slug) {
                Some(bookmark) => bookmark,
                None => {
                    self.warn(message::lnk_01_no_heading(url));
                    slug.to_owned()
                }
            };
            format!(r#"w:anchor="{}""#, esc(&anchor))
        } else {
            if is_relative_md_link(url) {
                self.warn(message::lnk_08_relative(url));
            }
            let rid = self.hyperlink_relationship(ctx.part, url)?;
            format!(r#"r:id="{rid}" xmlns:r="{REL_BASE}""#)
        };
        let tooltip = title
            .map(|t| format!(r#" w:tooltip="{}""#, esc(t)))
            .unwrap_or_default();
        let open = format!(r#"<w:hyperlink {target}{tooltip} w:history="1">"#);
        let outer = self.link_open.replace(open.clone());
        let runs = self.inlines(content, &link_props, ctx);
        self.link_open.clone_from(&outer);
        // Closing and opening it again around inner links can leave it empty there.
        let link =
            format!("{open}{}</w:hyperlink>", runs?).replace(&format!("{open}</w:hyperlink>"), "");
        match outer {
            Some(outer) => *out += &format!("</w:hyperlink>{link}{outer}"),
            None => *out += &link,
        }
        Ok(())
    }

    /// Bookmark of the heading with this slug, as written or percent-encoded.
    fn bookmark_for(&self, slug: &str) -> Option<String> {
        let decoded = percent_decode_str(slug).decode_utf8_lossy();
        self.bookmark_names
            .get(slug)
            .or_else(|| self.bookmark_names.get(decoded.as_ref()))
            .cloned()
    }

    fn hyperlink_relationship(&mut self, part: Part, url: &str) -> Result<String, Error> {
        let key = (part, url.to_owned());
        if let Some(rid) = self.hyperlinks.get(&key) {
            return Ok(rid.clone());
        }
        let source = self.part_name(part);
        let rid = self
            .package
            .add_external_relationship(&source, REL_HYPERLINK, url)?;
        self.hyperlinks.insert(key, rid.clone());
        Ok(rid)
    }

    fn part_name(&self, part: Part) -> String {
        match (part, &self.footnotes) {
            (Part::Footnotes, Some(footnotes)) => footnotes.part.clone(),
            _ => self.main.clone(),
        }
    }

    /// An inline picture, read once and embedded once per part (IMG-07). An image that
    /// cannot be embedded leaves its alt text.
    fn image(
        &mut self,
        src: &str,
        alt: &str,
        title: Option<&str>,
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<String, Error> {
        let loaded = match self.pictures.remove(src) {
            Some(media) => Some(media),
            None => image::load(src, self.base_dir, &mut self.warnings).map(Media::new),
        };
        let Some(mut media) = loaded else {
            return Ok(text_run(props, alt));
        };
        let placed = self.picture(&mut media, alt, title, u64::MAX, ctx);
        self.pictures.insert(src.to_owned(), media);
        let placed = placed?;
        if self.image_hashes.insert(placed.hash.clone()) {
            self.image_entries.push(ImageEntry {
                hash: placed.hash,
                path: src.to_owned(),
                alt: alt.to_owned(),
            });
        }
        Ok(run(props, &placed.xml))
    }

    /// A Mermaid fence: a picture of its diagram in its own paragraph, recorded for the way
    /// back, or its code with a warning when the diagram was not drawn (MER-01, MER-02).
    fn diagram(&mut self, out: &mut String, source: &str, ctx: Ctx) -> Result<(), Error> {
        self.diagrams_seen += 1;
        let number = self.diagrams_seen;
        let (notes, drawn) = match self.diagrams.get_mut(source) {
            Some(DiagramResult::Svg { svg, notes }) => {
                let media = match self.diagram_media.remove(source) {
                    Some(media) => Ok(media),
                    // Rasterized once: the cache keeps the picture from now on.
                    None => {
                        image::render_svg(&format!("Mermaid diagram {number}"), std::mem::take(svg))
                            .map(Media::new)
                            .map_err(|text| text.render(Language::En))
                    }
                };
                (notes.clone(), media)
            }
            Some(DiagramResult::Refused(reason)) => (Vec::new(), Err(reason.clone())),
            None => (Vec::new(), Err("not drawn".to_owned())),
        };
        for text in notes {
            self.warn(diagram::note(number, source, &text));
        }
        let drawn = drawn.map_err(|reason| {
            // Its next fences give the same reason.
            self.diagrams
                .insert(source.to_owned(), DiagramResult::Refused(reason.clone()));
            diagram::refusal(number, source, &reason)
        });
        let mut media = match drawn {
            Ok(media) => media,
            Err(text) => {
                self.warn(text);
                return self.code_block(out, Some(diagram::LANGUAGE), true, source, ctx);
            }
        };
        let (alt, title) = diagram::alt_and_title(source, self.lang);
        let max_height = u64::from(self.text_height.saturating_sub(DIAGRAM_SPACING)) * EMU_PER_TWIP;
        let placed = self.picture(&mut media, &alt, title.as_deref(), max_height, ctx);
        self.diagram_media.insert(source.to_owned(), media);
        let placed = placed?;
        if let Some(text) = diagram::small_text(number, source, placed.scale) {
            self.warn(text);
        }
        self.mermaid.push(MermaidEntry {
            source: source.to_owned(),
            hash: placed.hash,
        });
        let runs = run(&RunProps::default(), &placed.xml);
        self.picture_paragraph(out, ctx, &runs, title.as_deref())
    }

    /// A paragraph that holds a picture and nothing else, in the style of `ctx`, with the
    /// alignment `images.align` asks for unless its style already gives it (LAY-14, LAY-05).
    /// With `images.captions`, a picture of the main part with a `title` keeps with the
    /// caption written under it (LAY-19).
    fn picture_paragraph(
        &mut self,
        out: &mut String,
        ctx: Ctx,
        runs: &str,
        title: Option<&str>,
    ) -> Result<(), Error> {
        let caption = title
            .map(str::trim)
            .filter(|title| self.layout.captions && ctx.part == Part::Main && !title.is_empty());
        let style = self.role(ctx.role)?;
        let props = ParaProps {
            indent: ctx.indent_for(ctx.role),
            align: self.image_alignment(&style)?,
            keep_next: caption.is_some(),
            ..ParaProps::styled(&style)
        };
        self.paragraph(out, &props, runs);
        match caption {
            Some(title) => self.caption(out, ctx, title),
            None => Ok(()),
        }
    }

    /// The `w:jc` a paragraph in the style `style` needs for `images.align`: none when the
    /// rule is unset or the style already gives it (LAY-14, LAY-05).
    fn image_alignment(&mut self, style: &str) -> Result<Option<&'static str>, Error> {
        let Some(wanted) = self.layout.image_align else {
            return Ok(None);
        };
        let wanted = jc_value(wanted);
        let added = self.styles.added();
        let styles = match &mut self.read_styles {
            Some((at, styles)) if *at == added => styles,
            slot => {
                let styles = crate::read::Styles::read(self.package, self.profile)?;
                &slot.insert((added, styles)).1
            }
        };
        let given = styles
            .paragraph_property(Some(style), "w:jc")
            .and_then(|(jc, _)| jc.attr("w:val"));
        Ok((jc_name(given) != wanted).then_some(wanted))
    }

    /// The caption under a picture whose title is `title` (LAY-19): `Label n: title` in
    /// the caption style, added when the template lacks it (TPL-15), with `n` a `SEQ`
    /// field, the title typeset (TYP-01), in a hidden bookmark named after `n`. The label
    /// is the variant language's, else `Figure` with one warning per document.
    fn caption(&mut self, out: &mut String, ctx: Ctx, title: &str) -> Result<(), Error> {
        self.captions += 1;
        let number = self.captions.to_string();
        let label = caption_label(self.lang).unwrap_or_else(|| {
            if self.captions == 1 {
                self.warn(message::lay_19_label(self.lang));
            }
            "Figure"
        });
        // The colon is typeset with the title, as in `1 : Titre` in French.
        let plain = format!("{number}: {title}");
        let typeset = self.typography.map(|t| t.text(&plain, true));
        let rest = typeset
            .as_deref()
            .unwrap_or(&plain)
            .strip_prefix(number.as_str())
            .map_or_else(|| format!(": {title}"), str::to_owned);
        let (open, close) = field_runs(&format!("SEQ {label} \\* ARABIC"), "");
        let text = |text: &str| text_run(&RunProps::default(), text);
        let runs = format!(
            "{}{open}{}{close}{}",
            text(&format!("{label} ")),
            text(&number),
            text(&rest)
        );
        let style = self.style(StyleKey::Caption)?;
        let props = ParaProps {
            indent: ctx.indent_for(ctx.role),
            align: self.image_alignment(&style)?,
            ..ParaProps::styled(&style)
        };
        let start = out.len();
        self.paragraph(out, &props, &runs);
        self.wrap_in_bookmark(out, start, &format!("{CAPTION_BOOKMARK}{number}"));
        Ok(())
    }

    /// Embeds the picture of `media` once per part (IMG-07) and gives its drawing, at its
    /// native size capped to the text width left in `ctx` and to `max_height` EMUs (IMG-02).
    /// Its bytes move into the package on its first embedding.
    fn picture(
        &mut self,
        media: &mut Media,
        alt: &str,
        title: Option<&str>,
        max_height: u64,
        ctx: Ctx,
    ) -> Result<Placed, Error> {
        let hash = media.hash.clone();
        let native = (media.picture.width, media.picture.height);
        let picture = &mut media.picture;
        let key = (ctx.part, hash.clone());
        let (raster_rid, svg_rid) = match self.images.get(&key) {
            Some(rids) => rids.clone(),
            None => {
                let stem = format!("word/media/formwork-{}", &hash[..16]);
                let raster_name = format!("{stem}.{}", picture.ext);
                let raster = std::mem::take(&mut picture.raster);
                let raster_rid = self.embed(ctx.part, &raster_name, raster)?;
                let svg_rid = match picture.svg.as_mut().map(std::mem::take) {
                    Some(svg) => Some(self.embed(ctx.part, &format!("{stem}.svg"), svg)?),
                    None => None,
                };
                self.images
                    .insert(key, (raster_rid.clone(), svg_rid.clone()));
                (raster_rid, svg_rid)
            }
        };
        let room = self.text_width.saturating_sub(ctx.indent());
        let max_width = image::max_width(room, self.layout.image_max_width);
        let id = self.next_drawing_id;
        self.next_drawing_id += 1;
        let (extent, scale) = image::extent(native, max_width, max_height);
        if let Some(widest) = &mut self.cell_picture {
            let width = u32::try_from(extent.0 / EMU_PER_TWIP).unwrap_or(u32::MAX);
            *widest = (*widest).max(width);
        }
        let drawing = Drawing {
            raster_rid: &raster_rid,
            svg_rid: svg_rid.as_deref(),
            extent,
            id,
            alt,
            title,
        };
        Ok(Placed {
            xml: drawing.xml(),
            hash,
            scale,
        })
    }

    /// Adds the media part `name` with `data`, or links to it when another part already
    /// embedded it. Returns the relationship id.
    fn embed(&mut self, part: Part, name: &str, data: Vec<u8>) -> Result<String, Error> {
        let source = self.part_name(part);
        if self.package.part(name).is_some() {
            return self.package.link_part(&source, REL_IMAGE, name);
        }
        let ext = name.rsplit('.').next().unwrap_or_default();
        self.package
            .add_part(name, image::content_type(ext), &source, REL_IMAGE, data)
    }

    /// A Word footnote. A footnote inside a footnote cannot exist in Word: its
    /// text is written in parentheses instead (FTN-01). The footnote number goes in the
    /// first paragraph when the note starts with text; else in a paragraph of its own,
    /// never in a table cell, a hidden comment or a code line.
    fn footnote(
        &mut self,
        out: &mut String,
        content: &[Block],
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<(), Error> {
        if ctx.part == Part::Footnotes {
            self.warn(message::ftn_01_nested());
            *out += &text_run(props, &format!(" ({})", blocks_text(content)));
            return Ok(());
        }
        let reference_style = esc(&self.style(StyleKey::FootnoteReference)?);
        let id = self.next_footnote_id()?;
        self.pending_runs = Some(format!(
            r#"<w:r><w:rPr><w:rStyle w:val="{reference_style}"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>"#
        ));
        let footnote_ctx = Ctx::fresh(Part::Footnotes, StyleRole::FootnoteText);
        let mut xml = String::new();
        if !content.first().is_some_and(starts_with_text) {
            self.styled_paragraph(&mut xml, StyleRole::FootnoteText, footnote_ctx, "")?;
        }
        // The note is no part of a link the reference sits in.
        let link = self.link_open.take();
        let written = self.blocks(&mut xml, content, footnote_ctx);
        self.link_open = link;
        written?;
        if self.pending_runs.is_some() {
            // No paragraph took the footnote number: give it one.
            self.styled_paragraph(&mut xml, StyleRole::FootnoteText, footnote_ctx, "")?;
        }
        let part = self.part_name(Part::Footnotes);
        self.package.append_to_part(
            &part,
            &format!(r#"<w:footnote w:id="{id}">{xml}</w:footnote>"#),
        )?;
        *out += &format!(
            r#"<w:r><w:rPr><w:rStyle w:val="{reference_style}"/></w:rPr><w:footnoteReference w:id="{id}"/></w:r>"#
        );
        Ok(())
    }

    /// The next footnote id, creating the footnotes part when the template has none.
    fn next_footnote_id(&mut self) -> Result<u32, Error> {
        if self.footnotes.is_none() {
            let part = match self.package.main_related(REL_FOOTNOTES)? {
                Some(part) => part,
                None => {
                    self.package.add_part(
                        FOOTNOTES_PART,
                        FOOTNOTES_CONTENT_TYPE,
                        &self.main,
                        REL_FOOTNOTES,
                        FOOTNOTES_XML.as_bytes().to_vec(),
                    )?;
                    FOOTNOTES_PART.to_owned()
                }
            };
            let xml = self.package.part_str(&part).unwrap_or_default();
            let next_id = max_attr_value(xml, r#"w:id=""#) + 1;
            self.footnotes = Some(Footnotes { part, next_id });
        }
        let footnotes = self.footnotes.as_mut().expect("footnotes part just set");
        let id = footnotes.next_id;
        footnotes.next_id += 1;
        Ok(id)
    }
}

/// The items of `list`, those of the lists nested in its items included (LAY-21).
fn item_count(list: &List) -> usize {
    list.items
        .iter()
        .map(|item| {
            let nested: usize = item
                .content
                .iter()
                .map(|block| match block {
                    Block::List(list) => item_count(list),
                    _ => 0,
                })
                .sum();
            1 + nested
        })
        .sum()
}

/// Gives the last paragraph of `xml` from `start` a `w:keepNext`, right after its style as
/// the schema orders it, unless it has one (LAY-21).
fn keep_last_with_next(xml: &mut String, start: usize) {
    const KEEP_NEXT: &str = "<w:keepNext/>";
    let Some(found) = xml[start..].rfind("<w:p>") else {
        return;
    };
    let at = start + found + "<w:p>".len();
    let Some(props) = xml[at..].strip_prefix("<w:pPr>") else {
        xml.insert_str(at, &format!("<w:pPr>{KEEP_NEXT}</w:pPr>"));
        return;
    };
    let style = match props.strip_prefix("<w:pStyle ") {
        Some(rest) => rest
            .find("/>")
            .map_or(0, |end| "<w:pStyle ".len() + end + 2),
        None => 0,
    };
    let insert = at + "<w:pPr>".len() + style;
    if !xml[insert..].starts_with(KEEP_NEXT) {
        xml.insert_str(insert, KEEP_NEXT);
    }
}

/// Whether `role` is the style of an alert's paragraphs (QUO-03).
fn is_callout(role: StyleRole) -> bool {
    matches!(
        role,
        StyleRole::CalloutNote
            | StyleRole::CalloutTip
            | StyleRole::CalloutImportant
            | StyleRole::CalloutWarning
            | StyleRole::CalloutCaution
    )
}

/// The table `html` holds when it holds nothing else.
pub(crate) fn html_only_table(html: &str) -> Option<html_table::Parsed<'_>> {
    // The tables of a document were bounded when it was read.
    let mut spare = usize::MAX;
    html_table::parse(html, &mut spare)
        .filter(|table| table.stray.is_empty() && table.rest.trim().is_empty())
}

/// Whether the first paragraph `block` writes shows text that can follow the number of
/// its footnote: a paragraph, a heading, a list item, an alert's label, also inside quotes.
fn starts_with_text(block: &Block) -> bool {
    match block {
        Block::Paragraph(_) | Block::Heading { .. } | Block::List(_) | Block::Alert { .. } => true,
        Block::Quote(content) => content.first().is_some_and(starts_with_text),
        _ => false,
    }
}

/// The equation `omml` with the direct formatting of `props` on each of its runs, as
/// Word formats an equation in bold or struck text (INL-01). A character style, such as
/// a link's, stays on the text: equations keep their own font.
fn with_run_props(omml: &str, props: &RunProps) -> String {
    let direct = RunProps {
        style: None,
        ..props.clone()
    };
    let rpr = direct.xml();
    if rpr.is_empty() {
        return omml.to_owned();
    }
    let mut out = String::with_capacity(omml.len());
    let mut rest = omml;
    while let Some(at) = rest.find("<m:r>") {
        let mut end = at + "<m:r>".len();
        // The math properties of the run come before the run properties.
        if rest[end..].starts_with("<m:rPr>")
            && let Some(close) = rest[end..].find("</m:rPr>")
        {
            end += close + "</m:rPr>".len();
        }
        out += &rest[..end];
        out += &rpr;
        rest = &rest[end..];
    }
    out + rest
}

/// Whether the first thing `block` writes is a table, also inside quotes (TBL-10).
fn starts_with_table(block: &Block) -> bool {
    match block {
        Block::Table(_) => true,
        Block::Html(html) => html_only_table(html).is_some(),
        Block::Quote(content) => content.first().is_some_and(starts_with_table),
        _ => false,
    }
}

/// Whether the last thing in `xml` is a table, bookmark tags apart (TBL-10).
fn ends_with_table(xml: &str) -> bool {
    without_trailing_bookmarks(xml).ends_with("</w:tbl>")
}

/// Whether the first thing `block` writes is a code block, also inside quotes (COD-12).
/// A refused display formula is written as one (MTH-02).
fn starts_with_code(block: &Block) -> bool {
    match block {
        Block::CodeBlock { .. } => true,
        Block::Math(latex) => math::to_omml(latex, Display::Block).is_err(),
        Block::Quote(content) => content.first().is_some_and(starts_with_code),
        _ => false,
    }
}

/// `xml` without the bookmark tags it ends with.
fn without_trailing_bookmarks(xml: &str) -> &str {
    let mut rest = xml;
    while rest.ends_with("/>")
        && let Some(at) = rest.rfind('<')
        && (rest[at..].starts_with("<w:bookmarkEnd") || rest[at..].starts_with("<w:bookmarkStart"))
    {
        rest = &rest[..at];
    }
    rest
}

/// The `w:tblCellMar` of `layout.tables.cell_padding`: the sides of each pair that is set,
/// in twips (LAY-15).
fn cell_margins(padding: Padding) -> String {
    let side = |name: &str, twips: Option<u32>| {
        twips.map_or_else(String::new, |twips| {
            format!(r#"<w:{name} w:w="{twips}" w:type="dxa"/>"#)
        })
    };
    let (h, v) = (padding.horizontal, padding.vertical);
    if h.is_none() && v.is_none() {
        return String::new();
    }
    let sides = [("top", v), ("left", h), ("bottom", v), ("right", h)];
    let sides: String = sides
        .iter()
        .map(|(name, twips)| side(name, *twips))
        .collect();
    format!("<w:tblCellMar>{sides}</w:tblCellMar>")
}

/// The alignment a `w:jc` value gives, as `left`, `center`, `right` or `both`; `left`
/// without one (the default of a paragraph) and for the `start` and `end` spellings.
pub(crate) fn jc_name(value: Option<&str>) -> &str {
    match value {
        None | Some("start") => "left",
        Some("end") => "right",
        Some(other) => other,
    }
}

/// Whether `content` is a picture and nothing else but spaces, and the picture is
/// embedded in `runs` (not left as its alt text): a *picture paragraph* (LAY-14).
fn is_picture_paragraph(content: &[Inline], runs: &str) -> bool {
    let mut pictures = 0;
    for inline in content {
        match inline {
            Inline::Image { .. } => pictures += 1,
            Inline::Text(text) if text.trim().is_empty() => {}
            _ => return false,
        }
    }
    pictures == 1 && runs.contains("<w:drawing>")
}

/// The title of the picture of a picture paragraph's `content` (IMG-05).
fn picture_title(content: &[Inline]) -> Option<&str> {
    content.iter().find_map(|inline| match inline {
        Inline::Image { title, .. } => title.as_deref(),
        _ => None,
    })
}

/// The caption label of the language `lang` (LAY-19); `None` for a language without one.
fn caption_label(lang: &str) -> Option<&'static str> {
    let primary = lang.split(['-', '_']).next().unwrap_or_default();
    match primary.to_ascii_lowercase().as_str() {
        "en" | "fr" => Some("Figure"),
        "de" => Some("Abbildung"),
        "es" | "it" | "pt" => Some("Figura"),
        "nl" => Some("Figuur"),
        _ => None,
    }
}

/// The bottom border a header cell needs, so that LibreOffice draws the header rule
/// once, under the whole header, as Word does (TBL-11). Word draws the same with or
/// without it.
///
/// `index` is the row of the cell slot, `last` the last row the cell spans, and `starts`
/// is false on the rows a vertical merge continues.
fn header_cell_bottom(
    rule: &HeaderRule,
    index: usize,
    last: usize,
    header_rows: usize,
    starts: bool,
) -> Option<&str> {
    if index != last || index >= header_rows {
        return None;
    }
    if index + 1 < header_rows {
        // A row inside the header: the border between rows, not the rule.
        Some(&rule.inner)
    } else if !starts {
        // LibreOffice takes the bottom of a merged cell from its last row, where it
        // leaves out the table style's first-row borders.
        Some(&rule.rule)
    } else {
        None
    }
}

/// The `w:tcPr` content of one slot of `cell`: its `width` in twips (automatic when unset),
/// the merges (`starts` as in [`header_cell_bottom`]) and its bottom `border`.
fn cell_properties(
    cell: &HtmlCell,
    width: Option<u32>,
    starts: bool,
    border: Option<&str>,
) -> String {
    let mut props = match width {
        Some(width) => format!(r#"<w:tcW w:w="{width}" w:type="dxa"/>"#),
        None => r#"<w:tcW w:w="0" w:type="auto"/>"#.to_owned(),
    };
    if cell.columns > 1 {
        props += &format!(r#"<w:gridSpan w:val="{}"/>"#, cell.columns);
    }
    if cell.rows > 1 {
        props += if starts {
            r#"<w:vMerge w:val="restart"/>"#
        } else {
            "<w:vMerge/>"
        };
    }
    if let Some(border) = border {
        props += &format!("<w:tcBorders>{border}</w:tcBorders>");
    }
    props
}

/// The heading blocks, nested ones included, in document order, each with whether it
/// sits in a footnote.
fn headings(blocks: &[Block]) -> Vec<(&Block, bool)> {
    let mut found = Vec::new();
    visit_placed(blocks, false, &mut |block, in_note| {
        if matches!(block, Block::Heading { .. }) {
            found.push((block, in_note));
        }
    });
    found
}

/// Calls `f` on every block, nested ones and footnote content included, in document order.
pub(crate) fn visit_blocks<'b>(blocks: &'b [Block], f: &mut impl FnMut(&'b Block)) {
    visit_placed(blocks, false, &mut |block, _| f(block));
}

/// Like [`visit_blocks`], also telling `f` whether the block sits in a footnote;
/// `in_note` says it for `blocks`.
fn visit_placed<'b>(blocks: &'b [Block], in_note: bool, f: &mut impl FnMut(&'b Block, bool)) {
    for block in blocks {
        f(block, in_note);
        match block {
            Block::Heading { content, .. } | Block::Paragraph(content) => {
                visit_inlines(content, f);
            }
            Block::List(list) => {
                for item in &list.items {
                    visit_placed(&item.content, in_note, f);
                }
            }
            Block::Quote(content) | Block::Alert { content, .. } => {
                visit_placed(content, in_note, f);
            }
            Block::Table(table) => {
                for cell in table.header.iter().chain(table.rows.iter().flatten()) {
                    visit_inlines(cell, f);
                }
            }
            _ => {}
        }
    }
}

/// The blocks of the footnotes in `inlines`, nested ones included.
fn visit_inlines<'b>(inlines: &'b [Inline], f: &mut impl FnMut(&'b Block, bool)) {
    for inline in inlines {
        match inline {
            Inline::Footnote(content) => visit_placed(content, true, f),
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => visit_inlines(content, f),
            _ => {}
        }
    }
}

/// Displayed text of inlines, as GitHub reads it for slugs: no footnotes,
/// comments or image alt text; a formula is its LaTeX (LNK-01).
pub(crate) fn plain_text(inlines: &[Inline]) -> String {
    text_with_math(inlines, &mut |latex| latex.to_owned())
}

/// Displayed text of inlines as [`plain_text`] gives it, each formula as `math` gives
/// its LaTeX.
pub(crate) fn text_with_math(inlines: &[Inline], math: &mut dyn FnMut(&str) -> String) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) | Inline::Code(text) => text.clone(),
            Inline::Math(latex) => math(latex),
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => text_with_math(content, math),
            Inline::LineBreak => " ".to_owned(),
            Inline::Image { .. } | Inline::Footnote(_) | Inline::Comment(_) => String::new(),
        })
        .collect()
}

/// Text of blocks joined with spaces, for a footnote flattened into a footnote (FTN-01).
fn blocks_text(blocks: &[Block]) -> String {
    let parts: Vec<String> = blocks
        .iter()
        .map(|block| match block {
            Block::Heading { content, .. } | Block::Paragraph(content) => plain_text(content),
            Block::CodeBlock { code: text, .. } | Block::Math(text) => text.clone(),
            Block::Html(html) => html_text(html),
            Block::List(list) => {
                let items: Vec<String> =
                    list.items.iter().map(|i| blocks_text(&i.content)).collect();
                items.join(" ")
            }
            Block::Quote(content) | Block::Alert { content, .. } => blocks_text(content),
            Block::Table(table) => {
                let cells: Vec<String> = table
                    .header
                    .iter()
                    .chain(table.rows.iter().flatten())
                    .map(|cell| plain_text(cell))
                    .collect();
                cells.join(" ")
            }
            Block::ThematicBreak | Block::PageBreak | Block::Toc | Block::Comment(_) => {
                String::new()
            }
        })
        .filter(|text| !text.is_empty())
        .collect();
    parts.join(" ")
}

/// Hidden run holding an HTML comment with its delimiters, restored on return (HTM-02).
fn comment_run(props: &RunProps, text: &str) -> String {
    let hidden = RunProps {
        hidden: true,
        ..props.clone()
    };
    text_run(&hidden, &format!("<!--{text}-->"))
}

/// Text content of HTML: tags removed, entities decoded when they are XML ones (HTM-01).
pub(crate) fn html_text(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    match unescape(&text) {
        Ok(decoded) => decoded.into_owned(),
        Err(_) => text,
    }
}
