//! Document model → DOCX body (WP-07, SPEC §7).

pub(crate) mod code;
mod container;
mod grid;
pub(crate) mod image;
mod inline;
mod numbering;
mod numbers;
mod picture;
pub(crate) mod slug;
mod styles;
mod table;
#[cfg(test)]
mod tests;
mod toc;
mod walk;
pub(crate) mod xml;

pub(crate) use self::numbering::MAX_LEVEL;
pub(crate) use self::numbering::ensure_numbering_part;
pub(crate) use self::styles::{
    CAPTION_STYLE, StyleKey, TableStyleFacts, body_style_or_base, default_borders,
    ensure_styles_part, style_id, table_style_facts,
};
pub use self::styles::{default_heading_list, default_styles};
pub(crate) use self::table::{html_only_table, jc_name};
#[cfg(test)]
pub(crate) use self::toc::TocPiece;
pub(crate) use self::toc::{TocEntry, field_runs, mark_toc_dirty, toc_entries_xml};
pub(crate) use self::walk::{html_text, plain_text, text_with_math, visit_blocks};

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

use formwork_core::diagram::{DiagramRenderer, DiagramResult};
use formwork_core::layout::{BODY_STYLE, LayoutRules};
use formwork_core::message::Text;
use formwork_core::metadata::{Bookmark, Equation, ImageEntry, MermaidEntry};
use formwork_core::profile::{StyleRole, ThematicBreak};
use formwork_core::{Error, Output, Profile, Warning, message};
use syntect::highlighting::Theme;

use self::container::{
    Callout, ends_with_table, keep_last_with_next, starts_with_code, starts_with_table,
};
use self::inline::{Footnotes, comment_run};
use self::numbering::Numbering;
use self::picture::{Media, is_picture_paragraph, picture_title};
use self::slug::{Slugger, bookmark_name};
use self::styles::Styles;
use self::toc::toc_content;
use self::walk::headings;
use self::xml::{
    Indent, ParaProps, RunProps, declare_math, declare_w14, esc, first_attr, text_run,
};
use crate::html_table::HtmlTable;
use crate::math::Display;
use crate::model::{Block, Inline};
use crate::package::{Package, max_attr_value};
use crate::typography::Typographer;
use crate::{diagram, math};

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

/// Text width in twips when the document has no section properties: A4, 2.5 cm margins.
const DEFAULT_TEXT_WIDTH: u32 = 9071;

/// Text height in twips when the document has no section properties: A4, 2.5 cm margins.
const DEFAULT_TEXT_HEIGHT: u32 = 14004;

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

    fn part_name(&self, part: Part) -> String {
        match (part, &self.footnotes) {
            (Part::Footnotes, Some(footnotes)) => footnotes.part.clone(),
            _ => self.main.clone(),
        }
    }
}
