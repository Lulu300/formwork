//! Fields and links: their instruction, their result, and the table of contents.

use formwork_core::{Warning, message};

use super::nesting::nest;
use super::{Atom, Leaf};
use crate::markdown::MAX_DEPTH;
use crate::model::Inline;
use crate::read::Reader;
use crate::read::xml::Node;

/// Characters of the first equation the MTH-03 warning quotes.
const QUOTED_EQUATION: usize = 40;

/// A field being read: its instruction and, after the separator, its displayed result.
#[derive(Default)]
pub(in crate::read) struct Field {
    pub(super) instr: String,
    pub(super) in_result: bool,
    pub(super) result: Vec<Atom>,
    /// Fields open in this one, nested too deep to be read: their results are its own.
    pub(super) too_deep: usize,
}

enum FieldKind {
    Hyperlink {
        url: Option<String>,
        anchor: Option<String>,
    },
    Reference(String),
    Toc,
    Other,
}

impl Field {
    /// Whether the instruction starts with `keyword`, told without reading all of it: this
    /// is asked for each run and paragraph in the field.
    fn is(&self, keyword: &str) -> bool {
        let first = self.instr.split_whitespace().next();
        first.is_some_and(|word| word.eq_ignore_ascii_case(keyword))
    }

    fn kind(&self) -> FieldKind {
        let words = split_instruction(&self.instr);
        match words.first().map(|w| w.to_uppercase()).as_deref() {
            Some("HYPERLINK") => {
                let mut url = None;
                let mut anchor = None;
                let mut args = words.iter().skip(1);
                while let Some(word) = args.next() {
                    if word == "\\l" {
                        anchor = args.next().cloned();
                    } else if !word.starts_with('\\') {
                        url = Some(word.clone());
                    }
                }
                FieldKind::Hyperlink { url, anchor }
            }
            Some("REF") => words
                .get(1)
                .map_or(FieldKind::Other, |name| FieldKind::Reference(name.clone())),
            Some("TOC") => FieldKind::Toc,
            _ => FieldKind::Other,
        }
    }
}

/// Splits a field instruction into words, keeping quoted text together.
fn split_instruction(instr: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in instr.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

impl Reader<'_> {
    // ---- Walking inline content ----

    pub(super) fn in_link(&self) -> bool {
        self.link_depth > 0 || self.fields.iter().any(|f| f.is("HYPERLINK"))
    }

    /// The one MTH-03 warning of a document: how many equations were kept as text, and
    /// the first one.
    pub(in crate::read) fn warn_equations(&mut self) {
        let Some((first, location)) = self.first_equation.take() else {
            return;
        };
        let mut quoted: String = first.chars().take(QUOTED_EQUATION).collect();
        if quoted.len() < first.len() {
            quoted.push('…');
        }
        let mut warning = Warning::new(message::mth_03_as_text(self.equations, quoted));
        if let Some(location) = location {
            warning = warning.at(location);
        }
        self.warnings.push(warning);
    }

    pub(super) fn hyperlink(&mut self, link: &Node, out: &mut Vec<Atom>) {
        let url = link
            .attr("r:id")
            .and_then(|id| self.rels.get(id))
            .filter(|rel| rel.external)
            .map(|rel| rel.target.clone());
        self.link_depth += 1;
        let mut inner = Vec::new();
        self.walk(link, &mut inner);
        self.link_depth -= 1;
        let anchor = link.attr("w:anchor").map(str::to_owned);
        // A tooltip is one line of text: line breaks would end the Markdown title.
        let title = link
            .attr("w:tooltip")
            .map(|tip| tip.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|tip| !tip.is_empty());
        self.push_link(url, anchor, title, inner, out);
    }

    /// Wraps atoms in a link, with its title from the tooltip. An anchor that is not a
    /// heading gives plain text (LNK-01).
    fn push_link(
        &mut self,
        url: Option<String>,
        anchor: Option<String>,
        title: Option<String>,
        inner: Vec<Atom>,
        out: &mut Vec<Atom>,
    ) {
        let target = match (url, anchor) {
            (Some(url), Some(anchor)) => Some(format!("{url}#{anchor}")),
            (Some(url), None) => Some(url),
            (None, Some(anchor)) => {
                let slug = self.anchor_slug(&anchor);
                if slug.is_none() {
                    self.warn(message::lnk_01_bookmark(anchor));
                }
                slug.map(|s| format!("#{s}"))
            }
            (None, None) => None,
        };
        match target {
            Some(_) if self.link_depth + self.fields.len() >= MAX_DEPTH => {
                self.warn_once(message::htm_01_too_deep(MAX_DEPTH));
                inner.into_iter().for_each(|a| self.push(out, a));
            }
            Some(url) if !inner.is_empty() => {
                let content = nest(inner);
                let link = Inline::Link {
                    url,
                    title,
                    content,
                };
                self.push(
                    out,
                    Atom {
                        fmt: 0,
                        leaf: Leaf::Inline(link),
                    },
                );
            }
            _ => inner.into_iter().for_each(|a| self.push(out, a)),
        }
    }

    // ---- Fields ----

    /// True while reading the entries of a TOC field. Word regenerates them, so
    /// nothing found there is content and nothing there is worth a warning.
    pub(in crate::read) fn in_toc(&self) -> bool {
        self.fields.iter().any(|f| f.in_result && f.is("TOC"))
    }

    pub(super) fn mark_toc(&mut self) {
        if self
            .fields
            .last()
            .is_some_and(|f| f.in_result && f.is("TOC"))
        {
            self.toc_here = true;
        }
    }

    /// Opens a field. One past the [`MAX_DEPTH`]th open is not read, only its result: links
    /// nested in links would make the content too deep to walk.
    pub(super) fn open_field(&mut self, field: Field) {
        if self.fields.len() < MAX_DEPTH {
            self.fields.push(field);
        } else if let Some(deepest) = self.fields.last_mut() {
            deepest.too_deep += 1;
            self.warn_once(message::htm_01_too_deep(MAX_DEPTH));
        }
    }

    /// The innermost open field, when it is read.
    pub(super) fn field(&mut self) -> Option<&mut Field> {
        self.fields.last_mut().filter(|field| field.too_deep == 0)
    }

    pub(super) fn field_char(&mut self, kind: &str, out: &mut Vec<Atom>) {
        match kind {
            "begin" => self.open_field(Field::default()),
            "separate" => {
                if let Some(field) = self.field() {
                    field.in_result = true;
                }
                self.mark_toc();
            }
            "end" => self.end_field(out),
            _ => {}
        }
    }

    /// Closes a field: links and references become links, others keep their result (WRD-05).
    pub(super) fn end_field(&mut self, out: &mut Vec<Atom>) {
        if let Some(deepest) = self.fields.last_mut().filter(|field| field.too_deep > 0) {
            deepest.too_deep -= 1;
            return;
        }
        let Some(field) = self.fields.pop() else {
            return;
        };
        match field.kind() {
            FieldKind::Hyperlink { url, anchor } => {
                self.push_link(url, anchor, None, field.result, out)
            }
            FieldKind::Reference(name) => match self.anchor_slug(&name) {
                Some(slug) if !field.result.is_empty() => {
                    let link = Inline::Link {
                        url: format!("#{slug}"),
                        title: None,
                        content: nest(field.result),
                    };
                    self.push(
                        out,
                        Atom {
                            fmt: 0,
                            leaf: Leaf::Inline(link),
                        },
                    );
                }
                _ => field.result.into_iter().for_each(|a| self.push(out, a)),
            },
            FieldKind::Toc => self.toc_here = true,
            FieldKind::Other => field.result.into_iter().for_each(|a| self.push(out, a)),
        }
    }
}
