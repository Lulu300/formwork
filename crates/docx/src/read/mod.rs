//! DOCX → document model: styles, runs, tracked changes, images (WP-09).
//!
//! The body XML becomes a flat list of [`Item`]s (paragraphs and finished blocks),
//! which [`Reader::group`] folds into code blocks, lists, quotes and alerts.

use std::collections::{HashMap, HashSet};

use formwork_core::metadata::Bookmark;
use formwork_core::warning::Location;
use formwork_core::{EmbeddedMetadata, Error, Output, Profile, Warning};

use crate::model::{AlertKind, Block, Inline, List, ListItem, ListKind};
use crate::package::{Package, Relationship};

mod images;
mod inline;
mod styles;
mod table;
mod xml;

#[cfg(test)]
mod tests;

pub use images::ImagePlacer;
use inline::Field;
use styles::{Numbering, Role, Styles};
use xml::Node;

const REL_FOOTNOTES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";
const REL_ENDNOTES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";

/// Reads the body XML of a document (the elements between `w:body` tags, or a body
/// range) into blocks, with the warnings raised on the way (SPEC §8).
///
/// Images found in the body are placed through `images`. `metadata` is `None` in plain mode.
pub fn read_body(
    package: &Package,
    body_xml: &str,
    profile: &Profile,
    metadata: Option<&EmbeddedMetadata>,
    images: &mut ImagePlacer,
) -> Result<Output<Vec<Block>>, Error> {
    let nodes = xml::parse(body_xml)?;
    let mut reader = Reader::new(package, profile, metadata, images)?;
    reader.collect_heading_targets(&nodes);
    let mut items = Vec::new();
    reader.blocks_of(nodes.iter(), &mut items);
    let blocks = reader.group(items);
    Ok(Output {
        value: blocks,
        warnings: reader.warnings,
    })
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
}

/// Where a paragraph sits in a list.
#[derive(Clone)]
struct ListRef {
    kind: ListKind,
    num_id: String,
    level: u32,
    task: Option<bool>,
}

/// One step of the body, before grouping.
enum Item {
    Block(Block),
    Para(Para),
}

/// State of one DOCX → blocks read.
struct Reader<'a> {
    package: &'a Package,
    styles: Styles,
    numbering: Numbering,
    metadata: Option<&'a EmbeddedMetadata>,
    images: &'a mut ImagePlacer,
    rels: HashMap<String, Relationship>,
    part: String,
    notes: HashMap<String, Node>,
    /// Word bookmark name → heading slug, derived from the headings (LNK-01).
    heading_targets: HashMap<String, String>,
    warnings: Vec<Warning>,
    warned: HashSet<&'static str>,
    location: Option<Location>,
    paragraphs_seen: usize,
    code_blocks_seen: usize,
    note_depth: usize,
    fields: Vec<Field>,
    link_depth: usize,
    in_code: bool,
    toc_here: bool,
    /// Blocks found inside text boxes, placed after the paragraph that holds them (WRD-03).
    pending: Vec<Item>,
}

impl<'a> Reader<'a> {
    fn new(
        package: &'a Package,
        profile: &Profile,
        metadata: Option<&'a EmbeddedMetadata>,
        images: &'a mut ImagePlacer,
    ) -> Result<Self, Error> {
        let part = package.main_document()?;
        let rels = package
            .relationships(&part)?
            .into_iter()
            .map(|r| (r.id.clone(), r))
            .collect();
        let mut notes = HashMap::new();
        for (rel_type, prefix, tag) in [
            (REL_FOOTNOTES, "f", "w:footnote"),
            (REL_ENDNOTES, "e", "w:endnote"),
        ] {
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
            heading_targets: HashMap::new(),
            warnings: Vec::new(),
            warned: HashSet::new(),
            location: None,
            paragraphs_seen: 0,
            code_blocks_seen: 0,
            note_depth: 0,
            fields: Vec::new(),
            link_depth: 0,
            in_code: false,
            toc_here: false,
            pending: Vec::new(),
        })
    }

    fn warn(&mut self, id: &'static str, message: impl Into<String>) {
        let mut warning = Warning::new(id, message);
        if let Some(location) = &self.location {
            warning = warning.at(location.clone());
        }
        self.warnings.push(warning);
    }

    /// Warns once per document for this kind of problem, not once per occurrence.
    fn warn_once(&mut self, kind: &'static str, id: &'static str, message: &str) {
        if self.warned.insert(kind) {
            self.warn(id, message);
        }
    }

    /// Maps the Word bookmark of every heading to the GitHub slug of its text (LNK-01).
    fn collect_heading_targets(&mut self, nodes: &[Node]) {
        let root = Node::wrapping(nodes);
        let mut seen: HashMap<String, usize> = HashMap::new();
        for p in root.descendants("w:p", &["mc:Fallback"]) {
            let style = p.child("w:pPr").and_then(|n| n.child_val("w:pStyle"));
            if !matches!(self.styles.role(style), Role::Heading(_)) {
                continue;
            }
            let base = slug(&plain_text(p));
            let count = seen.entry(base.clone()).or_insert(0);
            let unique = if *count == 0 {
                base
            } else {
                format!("{base}-{count}")
            };
            *count += 1;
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
        for node in nodes {
            match node.name.as_str() {
                "w:p" => self.paragraph(node, out),
                "w:tbl" => {
                    if let Some(table) = self.table(node) {
                        out.push(Item::Block(table));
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
                _ => {}
            }
        }
    }

    /// Folds paragraphs into code blocks, lists, quotes and alerts.
    fn group(&mut self, items: Vec<Item>) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut items = items.into_iter().peekable();
        while let Some(item) = items.next() {
            let first = match item {
                Item::Block(block) => {
                    blocks.push(block);
                    continue;
                }
                Item::Para(para) => para,
            };
            if !matches!(first.role, Role::CodeBlock | Role::Quote | Role::Callout(_))
                && first.list.is_none()
            {
                blocks.push(Block::Paragraph(first.content));
                continue;
            }
            let mut run = vec![];
            while let Some(Item::Para(next)) =
                items.next_if(|i| matches!(i, Item::Para(p) if continues(&first, p)))
            {
                run.push(next);
            }
            let role = first.role;
            run.insert(0, first);
            if run[0].list.is_some() {
                self.lists(run, &mut blocks);
            } else if role == Role::CodeBlock {
                blocks.push(
                    self.code_block(&run.iter().map(|p| p.content.clone()).collect::<Vec<_>>()),
                );
            } else if role == Role::Quote {
                blocks.push(self.quote(run));
            } else if let Role::Callout(kind) = role {
                blocks.push(alert(kind, run));
            }
        }
        blocks
    }

    fn code_block(&mut self, lines: &[Vec<Inline>]) -> Block {
        let code = lines
            .iter()
            .map(|line| match line.as_slice() {
                [Inline::Text(line)] => line.as_str(),
                _ => "",
            })
            .collect::<Vec<_>>()
            .join("\n");
        let language = self
            .metadata
            .and_then(|m| m.code_languages.get(self.code_blocks_seen))
            .cloned()
            .flatten();
        self.code_blocks_seen += 1;
        Block::CodeBlock { language, code }
    }

    fn quote(&mut self, paragraphs: Vec<Para>) -> Block {
        let first_indent = paragraphs[0].indent;
        if paragraphs.iter().any(|p| p.indent != first_indent) {
            self.warn("QUO-01", "nested quotes were flattened into one quote");
        }
        Block::Quote(
            paragraphs
                .into_iter()
                .map(|p| Block::Paragraph(p.content))
                .collect(),
        )
    }

    /// Builds the lists of a run of list items and continuation paragraphs (LST-03…08).
    fn lists(&mut self, mut run: Vec<Para>, blocks: &mut Vec<Block>) {
        if run.iter().any(|p| p.fake) {
            self.warn(
                "LST-07",
                "a list typed by hand was converted to a real list",
            );
        }
        // A list cannot skip a level: each item is at most one level below the previous one.
        let mut previous = None;
        for list in run.iter_mut().filter_map(|p| p.list.as_mut()) {
            list.level = previous.map_or(0, |p: u32| list.level.min(p + 1));
            previous = Some(list.level);
        }
        let mut position = 0;
        blocks.extend(self.list_level(&mut run, &mut position, 0));
    }

    /// Reads the lists at `level`, until an item of a shallower level.
    ///
    /// A new list starts when the kind changes (LST-08) or, at the top level, when
    /// the numbering instance changes, since each Markdown list has its own.
    fn list_level(&mut self, run: &mut [Para], position: &mut usize, level: u32) -> Vec<Block> {
        let mut lists: Vec<List> = Vec::new();
        let mut current_num = String::new();
        while let Some(list_ref) = run.get(*position).and_then(|p| p.list.clone()) {
            if list_ref.level < level {
                break;
            }
            let content = std::mem::take(&mut run[*position].content);
            *position += 1;
            let same_list = lists.last().is_some_and(|l| {
                std::mem::discriminant(&l.kind) == std::mem::discriminant(&list_ref.kind)
            }) && (level > 0 || current_num == list_ref.num_id);
            if !same_list {
                lists.push(List {
                    kind: list_ref.kind,
                    items: Vec::new(),
                });
            }
            current_num = list_ref.num_id;
            let mut item = ListItem {
                task: list_ref.task,
                content: vec![Block::Paragraph(content)],
            };
            self.item_body(run, position, level, &mut item);
            if let Some(list) = lists.last_mut() {
                list.items.push(item);
            }
        }
        lists.into_iter().map(Block::List).collect()
    }

    /// Adds continuation paragraphs and nested lists to a list item.
    fn item_body(
        &mut self,
        run: &mut [Para],
        position: &mut usize,
        level: u32,
        item: &mut ListItem,
    ) {
        while let Some(next) = run.get(*position) {
            match &next.list {
                Some(list) if list.level > level => {
                    item.content
                        .extend(self.list_level(run, position, level + 1));
                }
                Some(_) => break,
                None => {
                    let start = *position;
                    while run.get(*position).is_some_and(|p| p.list.is_none()) {
                        *position += 1;
                    }
                    let paragraphs = run[start..*position]
                        .iter_mut()
                        .map(|p| (p.role, std::mem::take(&mut p.content)))
                        .collect();
                    item.content.extend(self.continuation(paragraphs));
                }
            }
        }
    }

    /// Continuation paragraphs of a list item: text and code (LST-04).
    fn continuation(&mut self, paragraphs: Vec<(Role, Vec<Inline>)>) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut code: Vec<Vec<Inline>> = Vec::new();
        for (role, content) in paragraphs {
            if role == Role::CodeBlock {
                code.push(content);
                continue;
            }
            if !code.is_empty() {
                blocks.push(self.code_block(&std::mem::take(&mut code)));
            }
            blocks.push(Block::Paragraph(content));
        }
        if !code.is_empty() {
            blocks.push(self.code_block(&code));
        }
        blocks
    }
}

/// True when `next` belongs to the same group as `first` (list, code, quote, alert).
fn continues(first: &Para, next: &Para) -> bool {
    if first.list.is_some() {
        next.list.is_some()
            || (next.indent > 0 && matches!(next.role, Role::Body | Role::CodeBlock))
    } else {
        next.list.is_none() && next.role == first.role
    }
}

/// An alert from callout paragraphs; the first line is the type label (QUO-03).
fn alert(kind: AlertKind, paragraphs: Vec<Para>) -> Block {
    let label = format!("{kind:?}").to_lowercase();
    let mut content: Vec<Vec<Inline>> = paragraphs.into_iter().map(|p| p.content).collect();
    if let Some(first) = content.first_mut() {
        let split = first
            .iter()
            .position(|i| matches!(i, Inline::LineBreak))
            .unwrap_or(first.len());
        let head = flat_text(&first[..split]);
        if head
            .trim()
            .trim_end_matches(':')
            .eq_ignore_ascii_case(&label)
        {
            first.drain(..(split + 1).min(first.len()));
        }
    }
    Block::Alert {
        kind,
        content: content
            .into_iter()
            .filter(|c| !c.is_empty())
            .map(Block::Paragraph)
            .collect(),
    }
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

/// The visible text of a node, with insertions kept and deletions dropped (WRD-01).
fn plain_text(node: &Node) -> String {
    let mut text = String::new();
    for child in node.elements() {
        match child.name.as_str() {
            "w:t" => text.push_str(&child.text()),
            "w:tab" => text.push(' '),
            "w:del" | "w:moveFrom" | "w:pPr" | "w:rPr" => {}
            _ => text.push_str(&plain_text(child)),
        }
    }
    text
}

/// The GitHub slug of a heading text (LNK-02).
fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            c if c.is_whitespace() => Some('-'),
            _ => None,
        })
        .collect()
}
