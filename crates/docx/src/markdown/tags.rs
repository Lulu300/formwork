//! Inline HTML tags: which ones pair, and the formatting they make across the Markdown
//! around them (HTM-01).

use std::collections::HashMap;

use comrak::arena_tree::NodeEdge;
use comrak::nodes::{AstNode, NodeValue};
use formwork_core::message;
use formwork_core::message::Text;

use super::convert::{inline_edges, single_comment};
use super::{MAX_DEPTH, inlines_text, script_scheme};
use crate::model::{Inline, push_inline};

/// Inline HTML tags read as formatting. `strong`, `em` and `del` are the
/// emitter's fallback when delimiters would not parse (INL-04).
pub(super) const PAIRED_TAGS: [&str; 7] = ["strong", "em", "del", "u", "sub", "sup", "kbd"];

/// Inline HTML tags paired into formatting, code or links: the open tags of one inline
/// container, shared by Markdown paragraphs and HTML table cells (HTM-01, INL-09). `L` is
/// where a tag was found, given back with the warnings about it.
///
/// In a Markdown paragraph, Markdown formatting and links open here too, so that a tag
/// may cross them: `*a <u>b* c</u>` underlines `b` and `c`.
pub(crate) struct TagStack<L> {
    /// The tags this container pairs; the caller handles the others.
    paired: &'static [&'static str],
    /// The open tags, outermost first. Those past `MAX_DEPTH` hold no content: theirs
    /// goes to the deepest one that does.
    open: Vec<OpenTag<L>>,
    /// How many HTML tags of each name are open, so that an end tag that matches none is
    /// told apart without scanning them all.
    open_names: HashMap<String, usize>,
    root: Vec<Inline>,
    warnings: Vec<(Text, L)>,
    /// Whether a tag past `MAX_DEPTH` was flattened, which warns once.
    flattened: bool,
}

/// An inline container being filled between a start tag and its end tag.
struct OpenTag<L> {
    name: String,
    attributes: Vec<(String, String)>,
    at: L,
    content: Vec<Inline>,
    /// Markdown formatting or a link, named after its HTML tag: no end tag closes it.
    markdown: bool,
    /// Started again after a crossing end: it gives nothing if it ends empty.
    resumed: bool,
}

impl<L: Clone> TagStack<L> {
    /// An empty container that pairs the tags in `paired`.
    pub(crate) fn new(paired: &'static [&'static str]) -> Self {
        Self {
            paired,
            open: Vec::new(),
            open_names: HashMap::new(),
            root: Vec::new(),
            warnings: Vec::new(),
            flattened: false,
        }
    }

    /// Whether `name` is a tag this container pairs.
    pub(crate) fn pairs(&self, name: &str) -> bool {
        self.paired.contains(&name)
    }

    /// The inline list being filled: the innermost open tag within `MAX_DEPTH`, else
    /// the root.
    pub(crate) fn sink(&mut self) -> &mut Vec<Inline> {
        let depth = self.open.len().min(MAX_DEPTH);
        match depth.checked_sub(1) {
            Some(innermost) => &mut self.open[innermost].content,
            None => &mut self.root,
        }
    }

    /// Adds an inline where content goes now.
    pub(crate) fn push(&mut self, inline: Inline) {
        push_inline(self.sink(), inline);
    }

    /// Opens the paired tag `name`, found at `at`.
    pub(crate) fn open(&mut self, name: &str, attributes: Vec<(String, String)>, at: L) {
        self.start(name, attributes, at, false);
    }

    /// Opens Markdown formatting or a link as the tag `name` with `attributes` (`em`,
    /// `strong`, `del`, `a`): [`Self::close_markdown`] closes it.
    pub(crate) fn open_markdown(&mut self, name: &str, attributes: Vec<(String, String)>, at: L) {
        self.start(name, attributes, at, true);
    }

    fn start(&mut self, name: &str, attributes: Vec<(String, String)>, at: L, markdown: bool) {
        if self.open.len() >= MAX_DEPTH && !self.flattened {
            self.flattened = true;
            self.warnings
                .push((message::htm_01_too_deep(MAX_DEPTH), at.clone()));
        }
        self.push_open(OpenTag {
            name: name.to_owned(),
            attributes,
            at,
            content: Vec::new(),
            markdown,
            resumed: false,
        });
    }

    fn push_open(&mut self, tag: OpenTag<L>) {
        if !tag.markdown {
            *self.open_names.entry(tag.name.clone()).or_default() += 1;
        }
        self.open.push(tag);
    }

    fn pop_open(&mut self) -> Option<OpenTag<L>> {
        let tag = self.open.pop()?;
        if !tag.markdown
            && let Some(count) = self.open_names.get_mut(&tag.name)
        {
            *count -= 1;
        }
        Some(tag)
    }

    /// Closes the innermost open tag `name`. False when none is open.
    pub(crate) fn close(&mut self, name: &str) -> bool {
        if self.open_names.get(name).is_none_or(|&count| count == 0) {
            return false;
        }
        match self
            .open
            .iter()
            .rposition(|tag| !tag.markdown && tag.name == name)
        {
            Some(index) => {
                self.end(index);
                true
            }
            None => false,
        }
    }

    /// Closes the innermost Markdown formatting or link.
    pub(crate) fn close_markdown(&mut self) {
        if let Some(index) = self.open.iter().rposition(|tag| tag.markdown) {
            self.end(index);
        }
    }

    /// Ends the open tag at `index`. A tag of the other kind, Markdown or HTML, opened
    /// inside it crosses its end: it ends there too, and starts again after it. An HTML
    /// tag opened inside an HTML tag has no end tag: its content is kept.
    ///
    /// Each end costs the number of tags it crosses, those past `MAX_DEPTH` included: `<u>`
    /// n times, `*a ` n times, then `</u>` n times take n² steps. Accepted: only crafted
    /// text crosses that many tags (seconds at n = 8,000 in a debug build).
    fn end(&mut self, index: usize) {
        let markdown = self.open[index].markdown;
        let mut crossing = Vec::new();
        while self.open.len() > index + 1 {
            let Some(tag) = self.pop_open() else { break };
            if tag.markdown == markdown {
                self.unpaired(tag);
                continue;
            }
            crossing.push(OpenTag {
                name: tag.name.clone(),
                attributes: tag.attributes.clone(),
                at: tag.at.clone(),
                content: Vec::new(),
                markdown: tag.markdown,
                resumed: true,
            });
            self.wrap_into_sink(tag);
        }
        if let Some(tag) = self.pop_open() {
            self.wrap_into_sink(tag);
        }
        for tag in crossing.into_iter().rev() {
            self.push_open(tag);
        }
    }

    /// The warnings raised since the last call, each with where its tag was found.
    pub(crate) fn take_warnings(&mut self) -> Vec<(Text, L)> {
        std::mem::take(&mut self.warnings)
    }

    /// The content and the last warnings. Start tags without an end tag keep their
    /// content, with a warning each.
    pub(crate) fn finish(mut self) -> (Vec<Inline>, Vec<(Text, L)>) {
        while let Some(tag) = self.open.pop() {
            if tag.markdown {
                self.wrap_into_sink(tag);
            } else {
                self.unpaired(tag);
            }
        }
        (self.root, self.warnings)
    }

    /// Keeps the content of a tag that has no end tag, with a warning. A flattened tag
    /// holds nothing and was warned about already.
    fn unpaired(&mut self, tag: OpenTag<L>) {
        if self.open.len() >= MAX_DEPTH {
            return;
        }
        self.warnings
            .push((message::htm_01_unclosed(&tag.name), tag.at));
        for inline in tag.content {
            self.push(inline);
        }
    }

    /// Adds what a closed tag gives where content goes now. A flattened tag, or one
    /// started again that stayed empty, gives nothing.
    fn wrap_into_sink(&mut self, tag: OpenTag<L>) {
        if self.open.len() >= MAX_DEPTH || (tag.resumed && tag.content.is_empty()) {
            return;
        }
        for inline in self.wrap(tag) {
            self.push(inline);
        }
    }

    /// The inlines a closed tag gives. `kbd` and `code` become code, keeping their text
    /// only, with a warning when that drops formatting or content (INL-09). An `a` without
    /// `href` gives its content, and so does one whose `href` runs code, with a warning
    /// (LNK-10).
    fn wrap(&mut self, tag: OpenTag<L>) -> Vec<Inline> {
        let content = tag.content;
        let inline = match tag.name.as_str() {
            "strong" | "b" => Inline::Strong(content),
            "em" | "i" => Inline::Emphasis(content),
            "del" | "s" | "strike" => Inline::Strikethrough(content),
            "u" => Inline::Underline(content),
            "sub" => Inline::Subscript(content),
            "sup" => Inline::Superscript(content),
            "kbd" | "code" => {
                let (formatting, dropped) = code_losses(&content);
                if formatting {
                    let text = if tag.name == "kbd" {
                        message::inl_09_kbd()
                    } else {
                        message::inl_09_code()
                    };
                    self.warnings.push((text, tag.at.clone()));
                }
                if dropped {
                    let text = message::inl_09_dropped(&tag.name);
                    self.warnings.push((text, tag.at));
                }
                Inline::Code(inlines_text(&content))
            }
            _ => match attribute(&tag.attributes, "href") {
                Some(url) => match script_scheme(url) {
                    Some(scheme) => {
                        let text = message::lnk_10_script_link(&scheme);
                        self.warnings.push((text, tag.at));
                        return content;
                    }
                    None => Inline::Link {
                        url: url.to_owned(),
                        title: attribute(&tag.attributes, "title").map(str::to_owned),
                        content,
                    },
                },
                None => return content,
            },
        };
        vec![inline]
    }
}

/// What code drops of inlines that become its text (INL-09): whether they hold
/// formatting, a link or a formula, and whether they hold a line break, an image, a
/// footnote or a comment, which code cannot hold.
fn code_losses(inlines: &[Inline]) -> (bool, bool) {
    let (mut formatting, mut dropped) = (false, false);
    for inline in inlines {
        match inline {
            Inline::Text(_) | Inline::Code(_) => {}
            Inline::Math(_) => formatting = true,
            Inline::LineBreak | Inline::Image { .. } | Inline::Footnote(_) | Inline::Comment(_) => {
                dropped = true
            }
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => {
                let (_, inner) = code_losses(content);
                formatting = true;
                dropped |= inner;
            }
        }
    }
    (formatting, dropped)
}

/// The value of an HTML attribute.
pub(crate) fn attribute<'a>(attributes: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// For each paired HTML tag of an inline container, in source order, whether it has a
/// partner: a start tag that its end tag closes, as [`TagStack`] pairs HTML tags, across
/// Markdown formatting and links. A start tag without one keeps its text, as an end tag
/// without one does (HTM-01).
pub(super) fn paired_tags<'a>(parent: &'a AstNode<'a>) -> Vec<bool> {
    let tags: Vec<Tag> = inline_edges(parent)
        .filter_map(|edge| match edge {
            NodeEdge::Start(node) => match &node.data.borrow().value {
                NodeValue::HtmlInline(html) => paired_tag(html),
                _ => None,
            },
            NodeEdge::End(_) => None,
        })
        .collect();
    let mut paired = vec![false; tags.len()];
    // The open start tags, by index, and how many of each name are open.
    let mut open: Vec<usize> = Vec::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (index, tag) in tags.iter().enumerate() {
        if !tag.closing {
            open.push(index);
            *counts.entry(&tag.name).or_default() += 1;
            continue;
        }
        if counts
            .get(tag.name.as_str())
            .is_none_or(|&count| count == 0)
        {
            continue;
        }
        // Start tags opened after the partner have no end tag.
        while let Some(start) = open.pop() {
            let start_tag = &tags[start];
            if let Some(count) = counts.get_mut(start_tag.name.as_str()) {
                *count -= 1;
            }
            if start_tag.name == tag.name {
                paired[start] = true;
                paired[index] = true;
                break;
            }
        }
    }
    paired
}

/// The tag `html` holds when it is one of `PAIRED_TAGS`, not empty as `<u/>`.
fn paired_tag(html: &str) -> Option<Tag> {
    let html = html.trim();
    let tag = tag_name(html);
    (single_comment(html).is_none() && !tag.empty && PAIRED_TAGS.contains(&tag.name.as_str()))
        .then_some(tag)
}

/// An inline HTML tag.
pub(super) struct Tag {
    /// An end tag, `</u>`.
    pub(super) closing: bool,
    /// The lowercase name.
    pub(super) name: String,
    /// A start tag closed in itself, `<u/>`: it holds nothing.
    pub(super) empty: bool,
}

/// The kind and name of an inline HTML tag.
pub(super) fn tag_name(tag: &str) -> Tag {
    let inner = tag.trim_start_matches('<');
    let (closing, inner) = inner
        .strip_prefix('/')
        .map_or((false, inner), |t| (true, t));
    let name = inner
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let empty = !closing && tag.trim_end_matches('>').trim_end().ends_with('/');
    Tag {
        closing,
        name,
        empty,
    }
}

/// The text of an HTML fragment, tags and comments removed.
pub(super) fn strip_tags(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map(|i| i + 3)
        } else {
            rest.find('>').map(|i| i + 1)
        };
        match end {
            Some(end) => rest = &rest[end..],
            None => break,
        }
    }
    text.push_str(rest);
    text
}
