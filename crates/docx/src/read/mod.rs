//! DOCX → document model: styles, runs, tracked changes, images (SPEC §8).
//!
//! The body XML becomes a flat list of [`Item`]s (paragraphs, finished blocks and
//! quote bounds), which [`Reader::group`] folds into code blocks, lists, quotes and alerts.

mod images;
mod inline;
mod list;
mod math;
mod quote;
mod review;
#[cfg(test)]
mod review_tests;
mod sizes;
mod styles;
mod table;
#[cfg(test)]
mod tests;
pub(crate) mod xml;

pub(crate) use images::ImagePlacer;
pub(crate) use inline::{TASK_GLYPHS, canonical as canonical_inlines, on_off};
pub use review::Review;
pub(crate) use review::read as read_review;
pub(crate) use styles::{PropertySource, Role, Styles, body_font_family};

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use formwork_core::message::Text;
use formwork_core::metadata::Bookmark;
use formwork_core::warning::Location;
use formwork_core::{EmbeddedMetadata, Error, Output, Profile, Warning, message};
use inline::{Field, Following};
use styles::Numbering;
use xml::Node;

use self::list::continues;
use self::quote::{alert, nest_quotes};
use crate::html_table::Room;
use crate::markdown::FOOTNOTE_SLACK;
use crate::model::{Block, Inline, ListKind};
use crate::package::{Package, Relationship};
use crate::template::{heading_break, toc_break};
use crate::write::slug::Slugger;
use crate::write::xml::INDENT_STEP;
use crate::write::{CAPTION_BOOKMARK, CODE_BOOKMARK};

const REL_FOOTNOTES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";

const REL_ENDNOTES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";

/// One indentation step of quotes and list levels, in twips, as paragraph indents are read.
const STEP: i32 = INDENT_STEP as i32;

/// Reads the body at `range` of `document`, the text of the main document of `package`,
/// into blocks, with the warnings raised on the way (SPEC §8). `range` is the body range of
/// the profile, found once by the caller: what comes before it is read without looking for
/// the body again, to tell whether it starts right after the template TOC (TPL-18).
///
/// Images found in the body are placed through `images`. `metadata` is `None` in plain mode.
/// `profile` holds the options the document was written with, front matter overrides included.
pub(crate) fn read_body_at(
    package: &Package,
    document: &str,
    range: Range<usize>,
    profile: &Profile,
    metadata: Option<&EmbeddedMetadata>,
    images: &mut ImagePlacer,
) -> Result<Output<Vec<Block>>, Error> {
    let pieces = vec![Piece::Xml(range.clone())];
    read_pieces(package, document, range, pieces, profile, metadata, images)
}

/// A piece of the body to read: XML of the main document, or a block its XML is known to
/// read back as, which is then not read (source reuse, SPEC §8).
pub(crate) enum Piece {
    /// The XML at this range of the main document.
    Xml(Range<usize>),
    /// The block the XML at this place reads back as.
    Block(Block),
}

/// A [`Piece`] with its XML parsed.
enum Parsed {
    Nodes(Vec<Node>),
    Block(Block),
}

/// [`read_body_at`] for the body at `range` given as `pieces`, in order: a piece of XML is
/// read as part of the body around it, and a block stands for XML that reads back as it.
/// The pieces cover `range`.
pub(crate) fn read_pieces(
    package: &Package,
    document: &str,
    range: Range<usize>,
    pieces: Vec<Piece>,
    profile: &Profile,
    metadata: Option<&EmbeddedMetadata>,
    images: &mut ImagePlacer,
) -> Result<Output<Vec<Block>>, Error> {
    let pieces = pieces
        .into_iter()
        .map(|piece| match piece {
            Piece::Xml(at) => xml::parse(&document[at]).map(Parsed::Nodes),
            Piece::Block(block) => Ok(Parsed::Block(block)),
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let nodes = || {
        pieces.iter().flat_map(|piece| match piece {
            Parsed::Nodes(nodes) => nodes.as_slice(),
            Parsed::Block(_) => &[],
        })
    };
    let mut reader = Reader::new(package, profile, metadata, images)?;
    // The blocks given are top-level ones that read back as written. A code block among
    // them was written with its bookmark, as every code block is (COD-02). Their headings
    // are left out of the heading slugs, which serve only bookmarks the metadata lacks:
    // the metadata holds every heading bookmark the writer wrote (LNK-01).
    reader.collect_heading_targets(nodes());
    reader.code_bookmarks = has_code_bookmark(nodes())
        || (reader.notes.values()).any(|note| has_code_bookmark(note.elements()))
        || (pieces.iter()).any(|piece| matches!(piece, Parsed::Block(Block::CodeBlock { .. })));
    let mut items = Vec::new();
    for piece in pieces {
        match piece {
            Parsed::Nodes(nodes) => reader.blocks_of(nodes.iter(), &mut items),
            Parsed::Block(block) => items.push(Item::Block(block)),
        }
    }
    let mut blocks = reader.group(items, Scope::Body);
    reader.settle_equations(&mut blocks);
    reader.warn_unmatched_diagrams();
    reader.warn_sizes();
    debug_assert!(
        !math::holds_placeholder(&mut blocks),
        "an equation placeholder is left in the body"
    );
    if profile.options.page_break_after_toc != Some(false) {
        let template_toc = follows_toc(document, &range)?;
        toc_break::remove_breaks(&mut blocks, template_toc, package, profile)?;
    }
    heading_break::remove_breaks(&mut blocks, package, profile)?;
    Ok(Output {
        value: blocks,
        warnings: reader.warnings,
    })
}

/// Whether the body at `range` of the main document `document` starts right after the
/// template TOC (TPL-18).
fn follows_toc(document: &str, range: &Range<usize>) -> Result<bool, Error> {
    Ok(toc_break::follows_toc(document, range)? == toc_break::TocGap::Empty)
}

/// A paragraph waiting to be grouped with its neighbours.
struct Para {
    role: Role,
    list: Option<ListRef>,
    /// Left indent in twips, used to tell continuation paragraphs and nested quotes.
    indent: i32,
    content: Vec<Inline>,
    /// A list item typed by hand (LST-07).
    fake: bool,
    /// Index of the code block whose Formwork bookmark spans this paragraph (COD-02).
    code: Option<usize>,
    /// The bookmark of a code block starts here, or a code separator comes just before:
    /// a new block begins (COD-02, COD-12).
    code_start: bool,
    /// The blocks of a paragraph that holds display equations only, which it reads as
    /// where blocks fit; `content` holds them inline (MTH-02).
    display: Vec<Block>,
}

impl Para {
    /// The blocks the paragraph reads as, taken out of it: its display equations, or a
    /// paragraph.
    fn take_blocks(&mut self) -> Vec<Block> {
        if self.display.is_empty() {
            vec![Block::Paragraph(std::mem::take(&mut self.content))]
        } else {
            std::mem::take(&mut self.display)
        }
    }
}

/// Where a paragraph sits in a list.
#[derive(Clone)]
struct ListRef {
    kind: ListKind,
    num_id: String,
    level: u32,
    task: Option<bool>,
}

/// Which first line of a callout run is read as the alert's type label (QUO-03).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Label {
    /// A line with the label text.
    Any,
    /// A line with the label text in bold, as Formwork writes it.
    Bold,
    /// None: the run carries on an alert.
    None,
}

/// What a run of items is grouped for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// The body, a note or a table cell.
    Body,
    /// A Formwork quote range: an indented quote paragraph continues a list item (QUO-02).
    Quote,
    /// A Formwork alert range: callout paragraphs after a code block or a list carry on
    /// the alert, with no label (QUO-05).
    Alert,
}

/// One step of the body, before grouping.
enum Item {
    Block(Block),
    Para(Para),
    /// Start of a Formwork quote or alert bookmark, by bookmark id (QUO-02, QUO-05).
    QuoteStart {
        id: String,
        alert: bool,
    },
    /// End of a Formwork quote or alert bookmark, by bookmark id.
    QuoteEnd(String),
    /// The items between the bounds of a Formwork quote or alert.
    Quote {
        content: Vec<Item>,
        alert: bool,
    },
}

/// State of one DOCX → blocks read.
struct Reader<'a> {
    package: &'a Package,
    styles: Styles,
    numbering: Numbering,
    metadata: Option<&'a EmbeddedMetadata>,
    images: &'a mut ImagePlacer,
    /// Relationships of the part being read, by id: the main document, or a notes part.
    rels: HashMap<String, Relationship>,
    part: String,
    notes: HashMap<String, Node>,
    /// The elements of each note read so far, and how many more its repeated references may
    /// give (FTN-01).
    note_sizes: HashMap<String, usize>,
    note_budget: usize,
    /// What its tables may still add to what they hold (TBL-09).
    table_room: Room,
    /// Relationships of the footnotes (`f`) and endnotes (`e`) parts, by id.
    note_rels: HashMap<String, HashMap<String, Relationship>>,
    /// Word bookmark name → heading slug, derived from the headings (LNK-01).
    heading_targets: HashMap<String, String>,
    warnings: Vec<Warning>,
    warned: HashSet<&'static str>,
    location: Option<Location>,
    paragraphs_seen: usize,
    code_blocks_seen: usize,
    /// True when the body or notes hold Formwork code bookmarks (COD-02).
    code_bookmarks: bool,
    note_depth: usize,
    fields: Vec<Field>,
    link_depth: usize,
    in_code: bool,
    /// The paragraph being read is a heading (MTH-02).
    in_heading: bool,
    toc_here: bool,
    /// Bookmark ids of the Formwork quotes open at this point of the body (QUO-02).
    open_quotes: HashSet<String>,
    /// Ids of the quote and alert bookmarks of list items open at this point (QUO-02).
    open_list_quotes: HashSet<String>,
    /// The Formwork code bookmark whose range is open: its id and block index (COD-02).
    open_code: Option<(String, usize)>,
    /// Blocks found inside text boxes, placed after the paragraph that holds them (WRD-03).
    pending: Vec<Item>,
    /// The paragraph just read separates two code blocks: the next code line starts a
    /// new block, even without bookmarks (COD-12).
    separated: bool,
    /// Word equations kept as text, outside the TOC (MTH-03).
    equations: usize,
    /// The text and place of the first one, for the warning.
    first_equation: Option<(String, Option<Location>)>,
    /// The equations found outside the TOC, in document order, settled once the body is
    /// read (MTH-02).
    found: Vec<math::Found>,
    /// The HTML tables read, written once their equations are settled (MTH-02).
    html_tables: Vec<crate::html_table::HtmlTable>,
    /// The code marks of refused formulas open at this point of a paragraph: bookmark id,
    /// bookmark name, where their atoms start, and in which list (MTH-02).
    math_marks: Vec<(String, String, usize, usize)>,
    /// Which diagrams of the metadata a picture has matched so far (MER-01).
    diagrams_matched: Vec<bool>,
    /// The sizes that Markdown drops, and what tells them (TBL-06, IMG-02, MER-01).
    sizes: sizes::Sizes,
}

impl<'a> Reader<'a> {
    fn new(
        package: &'a Package,
        profile: &Profile,
        metadata: Option<&'a EmbeddedMetadata>,
        images: &'a mut ImagePlacer,
    ) -> Result<Self, Error> {
        let part = package.main_document()?;
        let by_id = |source: &str| -> Result<HashMap<String, Relationship>, Error> {
            Ok(package
                .relationships(source)?
                .into_iter()
                .map(|r| (r.id.clone(), r))
                .collect())
        };
        let rels = by_id(&part)?;
        let mut notes = HashMap::new();
        let mut note_rels = HashMap::new();
        for (rel_type, prefix, tag) in [
            (REL_FOOTNOTES, "f", "w:footnote"),
            (REL_ENDNOTES, "e", "w:endnote"),
        ] {
            if let Some(name) = package.main_related(rel_type)? {
                note_rels.insert(prefix.to_owned(), by_id(&name)?);
            }
            if let Some(root) = styles::related_part(package, rel_type)? {
                for note in root.elements().filter(|n| n.name == tag) {
                    if let Some(id) = note.attr("w:id") {
                        notes.insert(format!("{prefix}{id}"), note.clone());
                    }
                }
            }
        }
        Ok(Self {
            package,
            styles: Styles::read(package, profile)?,
            numbering: Numbering::read(package)?,
            metadata,
            images,
            rels,
            part,
            notes,
            note_sizes: HashMap::new(),
            note_budget: FOOTNOTE_SLACK,
            table_room: Room::DOCUMENT,
            note_rels,
            heading_targets: HashMap::new(),
            warnings: Vec::new(),
            warned: HashSet::new(),
            location: None,
            paragraphs_seen: 0,
            code_blocks_seen: 0,
            code_bookmarks: false,
            note_depth: 0,
            fields: Vec::new(),
            link_depth: 0,
            in_code: false,
            in_heading: false,
            toc_here: false,
            open_quotes: HashSet::new(),
            open_list_quotes: HashSet::new(),
            open_code: None,
            pending: Vec::new(),
            separated: false,
            equations: 0,
            first_equation: None,
            found: Vec::new(),
            html_tables: Vec::new(),
            math_marks: Vec::new(),
            diagrams_matched: vec![false; metadata.map_or(0, |m| m.mermaid.len())],
            sizes: sizes::Sizes::new(package)?,
        })
    }

    fn warn(&mut self, text: Text) {
        if self.in_toc() {
            return;
        }
        let mut warning = Warning::new(text);
        if let Some(location) = &self.location {
            warning = warning.at(location.clone());
        }
        self.warnings.push(warning);
    }

    /// One warning per diagram of the metadata that no picture matched: its picture was
    /// changed (it reads as an image) or removed in Word, and its source is lost (MER-01).
    fn warn_unmatched_diagrams(&mut self) {
        let Some(metadata) = self.metadata else {
            return;
        };
        for (entry, matched) in metadata.mermaid.iter().zip(&self.diagrams_matched) {
            if !matched {
                let text = crate::diagram::changed(&entry.source);
                self.warnings.push(Warning::new(text));
            }
        }
    }

    /// Warns once per document for this message, not once per occurrence.
    fn warn_once(&mut self, text: Text) {
        if !self.in_toc() && self.warned.insert(text.key()) {
            self.warn(text);
        }
    }

    /// Maps the Word bookmark of every heading to the GitHub slug of its text (LNK-01).
    fn collect_heading_targets<'n>(&mut self, nodes: impl IntoIterator<Item = &'n Node>) {
        let mut slugger = Slugger::default();
        for p in xml::descendants_of(nodes, "w:p", &["mc:Fallback"]) {
            let style = p.child("w:pPr").and_then(|n| n.child_val("w:pStyle"));
            if !matches!(self.styles.role(style), Role::Heading(_)) {
                continue;
            }
            let unique = slugger.slug(&plain_text(p));
            for bookmark in p.descendants("w:bookmarkStart", &[]) {
                if let Some(name) = bookmark.attr("w:name") {
                    self.heading_targets.insert(name.to_owned(), unique.clone());
                }
            }
        }
    }

    /// The `#slug` a Word bookmark stands for, if it marks a heading (LNK-01).
    fn anchor_slug(&self, name: &str) -> Option<String> {
        let from_metadata = self.metadata.and_then(|m| {
            m.bookmarks
                .iter()
                .find(|b: &&Bookmark| b.name == name)
                .map(|b| b.slug.clone())
        });
        from_metadata.or_else(|| self.heading_targets.get(name).cloned())
    }

    /// Turns block-level XML into items: paragraphs, tables, content controls.
    fn blocks_of<'n>(&mut self, nodes: impl Iterator<Item = &'n Node>, out: &mut Vec<Item>) {
        let nodes: Vec<&Node> = nodes.collect();
        for (index, node) in nodes.iter().copied().enumerate() {
            match node.name.as_str() {
                "w:p" => {
                    let following = Following::of(nodes[index + 1..].iter().copied());
                    if is_caption(node) {
                        self.caption(node, following, out);
                    } else {
                        self.paragraph(node, following, out);
                    }
                }
                "w:tbl" => {
                    // Word moves the bound of a quote that starts or ends with a table
                    // into its cells: the quote still holds the table (QUO-02).
                    for start in node.descendants("w:bookmarkStart", &[]) {
                        out.extend(self.quote_bound(start));
                    }
                    if let Some(table) = self.table(node) {
                        out.push(Item::Block(table));
                    }
                    for end in node.descendants("w:bookmarkEnd", &[]) {
                        out.extend(self.quote_bound(end));
                    }
                }
                "w:sdt" => {
                    let is_toc = node
                        .child("w:sdtPr")
                        .is_some_and(|p| p.child("w:docPartObj").is_some())
                        && node
                            .descendants("w:instrText", &[])
                            .iter()
                            .any(|t| t.text().trim_start().starts_with("TOC"));
                    if is_toc {
                        out.push(Item::Block(Block::Toc));
                    } else if let Some(content) = node.child("w:sdtContent") {
                        self.blocks_of(content.elements(), out);
                    }
                }
                "w:ins" | "w:moveTo" | "w:customXml" | "w:smartTag" => {
                    self.blocks_of(node.elements(), out);
                }
                "w:bookmarkStart" | "w:bookmarkEnd" => out.extend(self.quote_bound(node)),
                _ => {}
            }
        }
    }

    /// A caption Formwork wrote, `p` (LAY-19). Right after a picture paragraph it is no
    /// block: its text after the label, the number and the colon is the picture's title,
    /// so an edit in Word changes the title. Elsewhere, its picture deleted or moved in
    /// Word, it reads as a paragraph, with a warning. A caption that lost its shape (a
    /// deleted number or colon) gives its whole text as the title, with a warning. Its
    /// quote and alert bounds stay.
    fn caption(&mut self, p: &Node, following: Option<Following>, out: &mut Vec<Item>) {
        let mut items = Vec::new();
        self.paragraph(p, following, &mut items);
        let text = items.iter().find_map(|item| match item {
            Item::Para(para) => Some(flat_text(&para.content)),
            _ => None,
        });
        // A caption that lost its `Label n: ` shape in Word gives its whole text.
        let shaped = text.as_deref().map(|text| (text, caption_title(text)));
        let title = shaped
            .map(|(text, title)| title.unwrap_or(text).trim().to_owned())
            .filter(|title| !title.is_empty());
        if out.last_mut().is_some_and(|last| retitle(last, title)) {
            items.retain(|item| !matches!(item, Item::Para(_)));
            if let Some((text, None)) = shaped {
                self.warn(message::lay_19_shape(text.trim()));
            }
        } else if let Some(text) = text {
            self.warn(message::lay_19_moved(text.trim()));
        }
        out.extend(items);
    }

    /// Folds paragraphs into code blocks, lists, quotes and alerts, for the items of
    /// `scope`.
    fn group(&mut self, items: Vec<Item>, scope: Scope) -> Vec<Block> {
        let in_quote = scope == Scope::Quote;
        let mut labelled = false;
        let mut blocks = Vec::new();
        let mut items = nest_quotes(items).into_iter().peekable();
        while let Some(item) = items.next() {
            let mut first = match item {
                Item::Block(block) => {
                    blocks.push(block);
                    continue;
                }
                Item::Quote { content, alert } => {
                    if alert {
                        blocks.extend(self.marked_alert(content));
                    } else {
                        blocks.push(self.marked_quote(content));
                    }
                    continue;
                }
                // Bounds are all folded into quotes by now.
                Item::QuoteStart { .. } | Item::QuoteEnd(_) => continue,
                Item::Para(para) => para,
            };
            if !matches!(first.role, Role::CodeBlock | Role::Quote | Role::Callout(_))
                && first.list.is_none()
            {
                blocks.extend(first.take_blocks());
                continue;
            }
            let mut run = vec![];
            while let Some(Item::Para(next)) =
                items.next_if(|i| matches!(i, Item::Para(p) if continues(&first, p, in_quote)))
            {
                run.push(next);
            }
            let role = first.role;
            run.insert(0, first);
            if run[0].list.is_some() && role == Role::Quote && !in_quote {
                // The list of a quote in a list item, read apart (QUO-02, LST-06). Its
                // items sit one level below the item that held the quote.
                let base = run
                    .iter()
                    .filter_map(|p| p.list.as_ref())
                    .map(|l| l.level)
                    .min();
                for list in run.iter_mut().filter_map(|p| p.list.as_mut()) {
                    list.level -= base.unwrap_or(0);
                }
                let mut lists = Vec::new();
                self.lists(run, &mut lists);
                blocks.push(Block::Quote(lists));
            } else if run[0].list.is_some() {
                self.lists(run, &mut blocks);
            } else if role == Role::CodeBlock {
                let lines: Vec<_> = run.iter().map(|p| p.content.clone()).collect();
                blocks.push(self.code_block(run[0].code, &lines));
            } else if role == Role::Quote {
                blocks.push(self.quote(run));
            } else if let Role::Callout(kind) = role {
                let label = match scope {
                    // In an alert range, only the first callout run starts with the label.
                    Scope::Alert if labelled => Label::None,
                    Scope::Alert => Label::Any,
                    // Without a range, a run right after a block an alert can hold may
                    // carry on that alert: only a bold label, as written, starts a new one.
                    _ if matches!(
                        blocks.last(),
                        Some(
                            Block::CodeBlock { .. }
                                | Block::List(_)
                                | Block::Table(_)
                                | Block::Html(_)
                        )
                    ) =>
                    {
                        Label::Bold
                    }
                    _ => Label::Any,
                };
                labelled = true;
                blocks.push(alert(kind, run, label));
            }
        }
        blocks
    }

    /// A code block from its lines. Its language comes from the metadata, by the
    /// index of its bookmark, or in document order when the document has no code
    /// bookmarks at all (COD-04).
    fn code_block(&mut self, index: Option<usize>, lines: &[Vec<Inline>]) -> Block {
        // The bookmark of a refused formula's code block marks it (MTH-02).
        let mark = index.map(|i| format!("{CODE_BOOKMARK}{i}"));
        let code = lines
            .iter()
            .map(|line| match line.as_slice() {
                [Inline::Text(line)] => line.as_str(),
                _ => "",
            })
            .collect::<Vec<_>>()
            .join("\n");
        // With bookmarks in the document, a block without one was added in Word:
        // it has no language rather than a neighbour's.
        let index = match index {
            None if !self.code_bookmarks => Some(self.code_blocks_seen),
            index => index,
        };
        let language = index
            .and_then(|i| self.metadata?.code_languages.get(i).cloned())
            .flatten();
        self.code_blocks_seen += 1;
        // A formula refused at MD → DOCX was written as a `latex` code block (MTH-02).
        if language.as_deref() == Some("latex")
            && let Some(latex) = mark.and_then(|mark| self.refused_formula(&mark, &code))
        {
            return Block::Math(latex);
        }
        Block::CodeBlock { language, code }
    }
}

/// True when `nodes` hold the bookmark of a Formwork code block (COD-02).
fn has_code_bookmark<'a>(nodes: impl IntoIterator<Item = &'a Node>) -> bool {
    xml::descendants_of(nodes, "w:bookmarkStart", &[])
        .iter()
        .any(|b| {
            b.attr("w:name")
                .is_some_and(|n| n.starts_with(CODE_BOOKMARK))
        })
}

/// True when the paragraph `p` is a caption Formwork wrote: it starts a caption bookmark
/// (LAY-19).
fn is_caption(p: &Node) -> bool {
    p.elements().any(|node| {
        node.name == "w:bookmarkStart"
            && node
                .attr("w:name")
                .is_some_and(|name| name.starts_with(CAPTION_BOOKMARK))
    })
}

/// The title a caption's text gives when it keeps the shape Formwork wrote: what follows
/// its label, its number and the colon (`Figure 1: Title`, `Figure 1 : Titre`). `None`
/// when the text lost that shape in Word, such as a deleted number or colon.
fn caption_title(text: &str) -> Option<&str> {
    let at = text.find(|c: char| c.is_ascii_digit())?;
    let (label, rest) = text.split_at(at);
    if label.contains(':') {
        return None;
    }
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    Some(rest.trim_start().strip_prefix(':')?.trim())
}

/// Gives the picture of `item` the caption title `title`, when `item` is a picture
/// paragraph: a picture alone in its paragraph, or a diagram, whose title is the
/// `accTitle` of its source (MER-01). A title whose letters and digits are those of the
/// picture's stays as stored, so that typography alone is no edit (TYP-01). False when
/// `item` is no picture paragraph.
fn retitle(item: &mut Item, title: Option<String>) -> bool {
    let Item::Para(para) = item else {
        return false;
    };
    let new = letters(title.as_deref().unwrap_or_default());
    let edited = |old: Option<&str>| letters(old.unwrap_or_default()) != new;
    if let [Block::CodeBlock { language, code }] = para.display.as_mut_slice() {
        if language.as_deref() != Some(crate::diagram::LANGUAGE) {
            return false;
        }
        if edited(crate::diagram::alt_and_title(code, "en").1.as_deref()) {
            *code = with_acc_title(code, title.as_deref());
        }
        return true;
    }
    if !para.display.is_empty() {
        return false;
    }
    let mut shown = para
        .content
        .iter_mut()
        .filter(|inline| !matches!(inline, Inline::Text(text) if text.trim().is_empty()));
    match (shown.next(), shown.next()) {
        (Some(Inline::Image { title: old, .. }), None) => {
            if edited(old.as_deref()) {
                *old = title;
            }
            true
        }
        _ => false,
    }
}

/// The letters and digits of `text`, in order: what typography never changes (TYP-01).
fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The Mermaid `source` with its `accTitle` line set to `title`, or removed for `None`.
fn with_acc_title(source: &str, title: Option<&str>) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        let is_title = trimmed
            .strip_prefix("accTitle")
            .is_some_and(|rest| rest.trim_start().starts_with(':'));
        if !is_title {
            lines.push(line.to_owned());
        } else if let Some(title) = title {
            let indent = &line[..line.len() - trimmed.len()];
            lines.push(format!("{indent}accTitle: {title}"));
        }
    }
    let mut out = lines.join("\n");
    if source.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// The text of inlines, without formatting.
fn flat_text(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(t) | Inline::Code(t) => t.clone(),
            Inline::Emphasis(c)
            | Inline::Strong(c)
            | Inline::Strikethrough(c)
            | Inline::Underline(c)
            | Inline::Subscript(c)
            | Inline::Superscript(c)
            | Inline::Link { content: c, .. } => flat_text(c),
            Inline::LineBreak => "\n".into(),
            _ => String::new(),
        })
        .collect()
}

/// The visible text of a node, equations included, with insertions kept and deletions
/// dropped (WRD-01, MTH-03).
pub(super) fn plain_text(node: &Node) -> String {
    let mut text = String::new();
    for child in node.elements() {
        match child.name.as_str() {
            "w:t" | "m:t" => text.push_str(&child.text()),
            // As the equations read, so that a heading's slug matches its text (LNK-01).
            "m:oMath" | "m:oMathPara" => text.push_str(&math::latex_text(child)),
            "w:tab" => text.push(' '),
            "w:del" | "w:moveFrom" | "w:pPr" | "w:rPr" => {}
            _ => text.push_str(&plain_text(child)),
        }
    }
    text
}
