//! Comments and tracked changes of a DOCX, for the review file (SPEC §6.4, WRD-01, WRD-02).

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use formwork_core::Error;

use super::math::equation_lines;
use super::xml::{self, Node};
use super::{plain_text, styles};
use crate::emit::{emit, indent_item};
use crate::model::{Block, Inline};
use crate::package::{Package, REL_BASE};
use crate::template::xml::collapse;

const REL_COMMENTS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";
const REL_COMMENTS_EXTENDED: &str =
    "http://schemas.microsoft.com/office/2011/relationships/commentsExtended";

/// A comment, with the replies under it.
#[derive(Debug, Clone, PartialEq)]
struct Comment {
    author: String,
    date: String,
    /// The text the comment is anchored to, empty when it has no anchor.
    anchor: String,
    /// One entry per paragraph.
    lines: Vec<String>,
    resolved: bool,
    replies: Vec<Comment>,
}

/// A tracked change that carries text.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    kind: &'static str,
    author: String,
    date: String,
    text: String,
}

/// The comments and tracked changes of a document, written to `<name>.review.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    comments: Vec<Comment>,
    changes: Vec<Change>,
}

impl Review {
    /// Renders the review file. `source` is the DOCX file name and `extracted` the local
    /// time of the conversion, to the second, without offset.
    pub fn render(&self, source: &str, extracted: &str) -> String {
        let mut out = format!(
            "---\nsource: {}\nextracted: {extracted}\n---\n",
            yaml_scalar(source)
        );
        if !self.comments.is_empty() {
            out.push_str("## Comments\n");
            for (i, comment) in self.comments.iter().enumerate() {
                comment.render(i + 1, &mut out);
            }
        }
        if !self.changes.is_empty() {
            if !self.comments.is_empty() {
                out.push('\n');
            }
            out.push_str(
                "## Tracked changes (accepted)\n| # | Type | Author | Date | Text |\n|---|---|---|---|---|\n",
            );
            for (i, change) in self.changes.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} |",
                    i + 1,
                    change.kind,
                    cell(&change.author),
                    change.date,
                    if change.text.is_empty() {
                        String::new()
                    } else {
                        cell(&format!("\"{}\"", change.text))
                    }
                );
            }
        }
        out
    }
}

impl Comment {
    fn render(&self, number: usize, out: &mut String) {
        let heading = join_present(&[&format!("C{number}"), &self.author, &self.date]);
        let resolved = if self.resolved { " (resolved)" } else { "" };
        let _ = writeln!(out, "### {heading}{resolved}");
        if !self.anchor.is_empty() {
            // The blank line keeps the comment text out of the blockquote.
            let anchor = paragraphs(std::slice::from_ref(&self.anchor));
            let _ = writeln!(out, "> {}\n", anchor.trim_end());
        }
        out.push_str(&paragraphs(&self.lines));
        for reply in &self.replies {
            let label = join_present(&["Reply", &reply.author]);
            // Later paragraphs stay in the list item.
            let text = paragraphs(&reply.lines);
            let item = indent_item(&format!("- {label}: "), "  ", text.trim_end());
            let _ = writeln!(out, "{item}");
        }
    }
}

/// Plain-text paragraphs as Markdown paragraphs, escaped like body text, apart by a blank line.
fn paragraphs(lines: &[String]) -> String {
    let blocks: Vec<Block> = lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .map(|line| Block::Paragraph(vec![Inline::Text(line.to_owned())]))
        .collect();
    emit(&blocks).value
}

/// Joins the non-empty parts with ` · `.
fn join_present(parts: &[&str]) -> String {
    let present: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    present.join(" · ")
}

/// A table cell: one line, `|` escaped.
fn cell(text: &str) -> String {
    text.replace(['\n', '\r'], " ").replace('|', "\\|")
}

/// A YAML value, quoted only when a bare one would be misread.
fn yaml_scalar(text: &str) -> String {
    let risky = text.trim() != text
        || text.starts_with(['-', '?'])
        || text.contains([
            ':', '#', '\'', '"', '[', ']', '{', '}', '&', '*', '!', '|', '>', '%', '@', '`', ',',
        ]);
    if risky {
        serde_json::Value::from(text).to_string()
    } else {
        text.to_owned()
    }
}

/// Reads the comments and tracked changes of every part that can hold them: the main
/// document, headers, footers, footnotes and endnotes. `None` when there are none.
pub(crate) fn read(package: &Package) -> Result<Option<Review>, Error> {
    let mut walker = Walker::default();
    for root in story_parts(package)? {
        walker.walk(&root, &mut Vec::new());
        walker.close_ranges();
    }
    let comments = comments(package, &walker.anchors, &walker.order)?;
    if comments.is_empty() && walker.changes.is_empty() {
        return Ok(None);
    }
    Ok(Some(Review {
        comments,
        changes: walker.changes,
    }))
}

/// The roots of the parts that hold document text, in reading order.
fn story_parts(package: &Package) -> Result<Vec<Node>, Error> {
    let main = package.main_document()?;
    let mut names = vec![main.clone()];
    for kind in ["header", "footer", "footnotes", "endnotes"] {
        for rel in package.relationships_of_type(&main, &format!("{REL_BASE}/{kind}"))? {
            names.push(rel.target);
        }
    }
    let mut seen = HashSet::new();
    let mut roots = Vec::new();
    for name in names.into_iter().filter(|n| seen.insert(n.clone())) {
        // A relationship to a part the package lacks is the same as no part.
        if let Some(xml) = package.part_str(&name)
            && let Some(root) = xml::parse(xml)?.into_iter().next()
        {
            roots.push(root);
        }
    }
    Ok(roots)
}

/// The comments, anchored ones first in anchor order. `order` lists the comment ids by
/// the position of their range start. Replies sit under their parent.
fn comments(
    package: &Package,
    anchors: &HashMap<String, String>,
    order: &[String],
) -> Result<Vec<Comment>, Error> {
    let Some(root) = styles::related_part(package, REL_COMMENTS)? else {
        return Ok(Vec::new());
    };
    let extended = styles::related_part(package, REL_COMMENTS_EXTENDED)?;
    // `paraId` -> (`paraIdParent`, done)
    let threads: HashMap<&str, (Option<&str>, bool)> = extended
        .iter()
        .flat_map(|e| e.elements())
        .filter_map(|e| {
            let done = matches!(e.attr("w15:done"), Some("1" | "true"));
            Some((e.attr("w15:paraId")?, (e.attr("w15:paraIdParent"), done)))
        })
        .collect();

    // Each comment is known by the `paraId` of its last paragraph.
    let found: Vec<(&Node, Option<&str>)> = root
        .elements()
        .filter(|c| c.name == "w:comment")
        .map(|c| {
            let para_id = c
                .elements()
                .filter(|p| p.name == "w:p")
                .last()
                .and_then(|p| p.attr("w14:paraId"));
            (c, para_id)
        })
        .collect();
    let known: HashSet<&str> = found.iter().filter_map(|(_, id)| *id).collect();
    let parent_of = |para_id: &str| {
        threads
            .get(para_id)
            .and_then(|(parent, _)| *parent)
            .filter(|parent| known.contains(parent))
    };
    // The root of a reply chain: a reply to a reply goes under the first comment of its
    // thread. A comment that is a root, or sits in a loop of replies, is listed itself.
    let root_of = |para_id: Option<&str>| {
        let mut current = para_id?;
        for _ in 0..known.len() {
            match parent_of(current) {
                Some(parent) => current = parent,
                None => return (Some(current) != para_id).then(|| current.to_owned()),
            }
        }
        None
    };
    let build = |node: &Node, para_id: Option<&str>| Comment {
        author: node.attr("w:author").unwrap_or_default().to_owned(),
        date: day(node.attr("w:date")),
        anchor: node
            .attr("w:id")
            .and_then(|id| anchors.get(id))
            .cloned()
            .unwrap_or_default(),
        lines: node
            .elements()
            .filter(|p| p.name == "w:p")
            .map(plain_text)
            .collect(),
        resolved: para_id.is_some_and(|id| threads.get(id).is_some_and(|t| t.1)),
        replies: Vec::new(),
    };

    let mut tops: Vec<(Option<&str>, &Node, Comment)> = found
        .iter()
        .filter(|(_, para_id)| root_of(*para_id).is_none())
        .map(|(node, para_id)| (*para_id, *node, build(node, *para_id)))
        .collect();
    for (node, para_id) in &found {
        if let Some(root) = root_of(*para_id)
            && let Some((.., top)) = tops.iter_mut().find(|(id, ..)| *id == Some(root.as_str()))
        {
            top.replies.push(build(node, *para_id));
        }
    }
    let rank = |node: &Node| {
        node.attr("w:id")
            .and_then(|id| order.iter().position(|o| o == id))
            .unwrap_or(usize::MAX)
    };
    tops.sort_by_key(|(_, node, _)| rank(node));
    Ok(tops.into_iter().map(|(.., comment)| comment).collect())
}

/// The `YYYY-MM-DD` part of a Word date, empty when absent.
fn day(date: Option<&str>) -> String {
    date.map(|d| d.chars().take(10).collect())
        .unwrap_or_default()
}

/// Walks the parts in document order, collecting anchor texts and tracked changes.
#[derive(Default)]
struct Walker {
    /// Comment ranges that are open, with the text seen so far.
    open: HashMap<String, String>,
    /// Anchor text by comment id.
    anchors: HashMap<String, String>,
    /// Comment ids by the position of their range start.
    order: Vec<String>,
    /// Depth inside deleted content, which an accepted anchor leaves out.
    deleted: usize,
    /// Depth inside an equation, whose anchor text is added whole.
    math: usize,
    changes: Vec<Change>,
    /// Row of each move in `changes`, with the side that gave its text.
    moves: HashMap<String, (usize, &'static str)>,
    /// Names of the move ranges that are open, by side.
    open_moves: HashMap<&'static str, Vec<String>>,
    /// Moves without a range name, by side, to pair by position.
    unnamed: HashMap<&'static str, usize>,
}

impl Walker {
    fn walk<'a>(&mut self, node: &'a Node, path: &mut Vec<&'a Node>) {
        for child in node.elements() {
            // The reader skips the fallback of an alternate content too (WRD-03).
            if child.name == "mc:Fallback" {
                continue;
            }
            self.enter(child, path);
            let hides = usize::from(matches!(child.name.as_str(), "w:del" | "w:moveFrom"));
            let math = usize::from(matches!(child.name.as_str(), "m:oMath" | "m:oMathPara"));
            self.deleted += hides;
            self.math += math;
            path.push(child);
            self.walk(child, path);
            path.pop();
            self.deleted -= hides;
            self.math -= math;
            if child.name == "w:p" {
                self.add_text(" ");
            }
        }
    }

    fn enter(&mut self, node: &Node, path: &[&Node]) {
        let id = node.attr("w:id").unwrap_or_default();
        match node.name.as_str() {
            "w:commentRangeStart" => {
                self.open.insert(id.to_owned(), String::new());
                self.order.push(id.to_owned());
            }
            "w:commentRangeEnd" => {
                if let Some(text) = self.open.remove(id) {
                    self.anchors.insert(id.to_owned(), text);
                }
            }
            // An equation's anchor text is what the body reads (MTH-03).
            "m:oMath" | "m:oMathPara" if self.deleted == 0 && self.math == 0 => {
                self.add_text(&equation_lines(node).join(" "));
            }
            "w:t" if self.deleted == 0 && self.math == 0 => self.add_text(&node.text()),
            "w:tab" | "w:br" => self.add_text(" "),
            "w:moveFromRangeStart" | "w:moveToRangeStart" => {
                let name = node.attr("w:name").unwrap_or_default().to_owned();
                self.open_moves
                    .entry(side_of(&node.name))
                    .or_default()
                    .push(name);
            }
            "w:moveFromRangeEnd" | "w:moveToRangeEnd" => {
                if let Some(names) = self.open_moves.get_mut(side_of(&node.name)) {
                    names.pop();
                }
            }
            "w:ins" => self.record("insert", node, plain_text(node)),
            "w:del" => self.record("delete", node, deleted_text(node)),
            "w:moveFrom" => self.record_move("from", node, deleted_text(node)),
            "w:moveTo" => self.record_move("to", node, plain_text(node)),
            "w:rPrChange" => self.record_format(node, path, "w:r"),
            "w:pPrChange" => self.record_format(node, path, "w:p"),
            "w:tcPrChange" => self.record_format(node, path, "w:tc"),
            "w:trPrChange" => self.record_format(node, path, "w:tr"),
            "w:tblPrChange" => self.record_format(node, path, "w:tbl"),
            // A section has no text to show.
            "w:sectPrChange" => self.push("format", node, String::new()),
            _ => {}
        }
    }

    /// Appends text to every open comment range.
    fn add_text(&mut self, text: &str) {
        for anchor in self.open.values_mut() {
            anchor.push_str(text);
        }
    }

    /// Ends the ranges left open at the end of a part, and puts the anchors on one line.
    fn close_ranges(&mut self) {
        self.anchors.extend(self.open.drain());
        for anchor in self.anchors.values_mut() {
            *anchor = collapse(anchor);
        }
    }

    /// Lists a change that carries text; markers without text (paragraph marks, rows,
    /// cells) are not listed.
    fn record(&mut self, kind: &'static str, node: &Node, text: String) {
        let text = text.trim().to_owned();
        if !text.is_empty() {
            self.push(kind, node, text);
        }
    }

    fn push(&mut self, kind: &'static str, node: &Node, text: String) {
        self.changes.push(Change {
            kind,
            author: node.attr("w:author").unwrap_or_default().to_owned(),
            date: day(node.attr("w:date")),
            text,
        });
    }

    /// A move is one row: its two sides share a range name, else their position.
    fn record_move(&mut self, side: &'static str, node: &Node, text: String) {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let key = match self.open_moves.get(side).and_then(|names| names.last()) {
            Some(name) => name.clone(),
            None => {
                let count = self.unnamed.entry(side).or_default();
                *count += 1;
                format!("#{count}")
            }
        };
        match self.moves.get(&key) {
            // Another fragment of the side that gave the text.
            Some(&(row, first)) if first == side => {
                let row = &mut self.changes[row];
                row.text = format!("{} {text}", row.text);
            }
            Some(_) => {}
            None => {
                self.moves.insert(key, (self.changes.len(), side));
                self.record("move", node, text);
            }
        }
    }

    /// A property change, with the text of the nearest `target` ancestor.
    fn record_format(&mut self, node: &Node, path: &[&Node], target: &str) {
        let owner = path
            .iter()
            .rev()
            // A run property change in a paragraph mark applies to no run.
            .take_while(|n| target == "w:p" || n.name != "w:p")
            .find(|n| n.name == target);
        if let Some(owner) = owner {
            self.record("format", node, owner_text(owner));
        }
    }
}

/// The text of a run, paragraph, cell, row or table, its paragraphs apart by a space.
fn owner_text(owner: &Node) -> String {
    let paragraphs = owner.descendants("w:p", &["mc:Fallback"]);
    if paragraphs.is_empty() {
        return collapse(&plain_text(owner));
    }
    let texts: Vec<String> = paragraphs.into_iter().map(plain_text).collect();
    collapse(&texts.join(" "))
}

fn side_of(name: &str) -> &'static str {
    if name.starts_with("w:moveFrom") {
        "from"
    } else {
        "to"
    }
}

/// The text of deleted content: `w:delText`, and the text of moved-away runs and of
/// equation runs, whose deletions keep `m:t` (MTH-03).
fn deleted_text(node: &Node) -> String {
    let mut text = String::new();
    for child in node.elements() {
        match child.name.as_str() {
            "w:delText" | "w:t" | "m:t" => text.push_str(&child.text()),
            "w:tab" => text.push(' '),
            "w:pPr" | "w:rPr" => {}
            _ => text.push_str(&deleted_text(child)),
        }
    }
    text
}
