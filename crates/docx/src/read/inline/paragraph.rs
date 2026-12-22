//! A paragraph and what Word styles make of it: a list item, a rule, a heading, a task or a
//! typed list marker.

use formwork_core::message;
use formwork_core::warning::Location;

use super::nesting::nest;
use super::{Atom, Leaf, is_on, on_off};
use crate::model::{Block, Inline, ListKind};
use crate::read::styles::Role;
use crate::read::xml::Node;
use crate::read::{Item, ListRef, Para, Reader};
use crate::write::{CODE_BOOKMARK, MAX_LEVEL};

impl Reader<'_> {
    /// Reads a paragraph into items. Empty paragraphs give none (TXT-11), except the one
    /// that starts a list item, which `following` tells (LST-04).
    pub(in crate::read) fn paragraph(
        &mut self,
        p: &Node,
        following: Option<Following>,
        out: &mut Vec<Item>,
    ) {
        self.paragraphs_seen += 1;
        if self.note_depth == 0 {
            self.location = Some(Location::Paragraph {
                part: self.part.clone(),
                index: self.paragraphs_seen,
            });
        }
        let ppr = p.child("w:pPr");
        let role = self.styles.role(ppr.and_then(|n| n.child_val("w:pStyle")));
        let separated = std::mem::take(&mut self.separated);
        if ppr.is_some_and(|n| n.child("w:sectPr").is_some()) {
            self.warn(message::brk_03_section_dropped());
        }
        // Paragraphs inside a table of contents field are its entries.
        let inside_toc = self.in_toc();
        let (saved_code, saved_pending) = (self.in_code, std::mem::take(&mut self.pending));
        let saved_heading = self.in_heading;
        self.in_code = role == Role::CodeBlock;
        self.in_heading = matches!(role, Role::Heading(_));
        let indents = self.indents_of(role, ppr);
        let saved_indents = self.sizes.enter_paragraph(indents);
        self.toc_here = false;
        let mut atoms = Vec::new();
        self.walk(p, &mut atoms);
        self.in_code = saved_code;
        self.in_heading = saved_heading;
        self.sizes.enter_paragraph(saved_indents);
        let pending = std::mem::replace(&mut self.pending, saved_pending);
        if inside_toc {
            return;
        }
        let bookmarks: Vec<&Node> = p
            .elements()
            .filter(|n| matches!(n.name.as_str(), "w:bookmarkStart" | "w:bookmarkEnd"))
            .collect();
        let code_start = bookmarks.iter().find_map(|b| {
            let index = b.attr("w:name")?.strip_prefix(CODE_BOOKMARK)?;
            Some((b.attr("w:id")?.to_owned(), index.parse::<usize>().ok()?))
        });
        let starts_code = code_start.is_some();
        if code_start.is_some() {
            self.open_code = code_start;
        }
        // A Code Block paragraph inside the range keeps the block's index, even
        // when a pasted paragraph split the range (COD-02).
        let code = self.open_code.as_ref().map(|(_, index)| *index);
        for bookmark in bookmarks.iter().filter(|b| b.name == "w:bookmarkStart") {
            out.extend(self.quote_bound(bookmark));
        }
        let first = out.len();
        if self.toc_here {
            out.push(Item::Block(Block::Toc));
        } else {
            if ppr
                .and_then(|n| n.child("w:pageBreakBefore"))
                .is_some_and(is_on)
            {
                out.push(Item::Block(Block::PageBreak));
            }
            let mut segments = vec![Vec::new()];
            for atom in atoms {
                match atom.leaf {
                    Leaf::PageBreak => segments.push(Vec::new()),
                    _ => segments
                        .last_mut()
                        .expect("segments start non-empty")
                        .push(atom),
                }
            }
            for (index, segment) in segments.into_iter().enumerate() {
                if index > 0 {
                    out.push(Item::Block(Block::PageBreak));
                }
                self.segment(role, ppr, segment, following, out);
            }
        }
        let first_para = out[first..].iter_mut().find_map(|item| match item {
            Item::Para(para) => Some(para),
            _ => None,
        });
        if let Some(para) = first_para.filter(|p| p.role == Role::CodeBlock) {
            para.code = code;
            para.code_start = starts_code || separated;
        }
        out.extend(pending);
        for bookmark in bookmarks.iter().filter(|b| b.name == "w:bookmarkEnd") {
            if self
                .open_code
                .as_ref()
                .is_some_and(|(id, _)| bookmark.attr("w:id") == Some(id.as_str()))
            {
                self.open_code = None;
            }
            out.extend(self.quote_bound(bookmark));
        }
    }

    /// The inlines of a paragraph that sits inside a table cell.
    pub(in crate::read) fn paragraph_inlines(&mut self, p: &Node) -> Vec<Inline> {
        self.paragraphs_seen += 1;
        let mut atoms = Vec::new();
        let saved_indents = self.sizes.enter_paragraph(vec![0]);
        self.walk(p, &mut atoms);
        self.sizes.enter_paragraph(saved_indents);
        let atoms = self.resolve_hidden(atoms);
        let atoms = self.place_diagrams(atoms);
        let mut content = nest(atoms);
        trim_edges(&mut content);
        content
    }

    /// Turns the atoms of one paragraph (or of the part between page breaks) into an item.
    fn segment(
        &mut self,
        role: Role,
        ppr: Option<&Node>,
        atoms: Vec<Atom>,
        following: Option<Following>,
        out: &mut Vec<Item>,
    ) {
        let atoms = self.resolve_hidden(atoms);
        if role == Role::CodeBlock {
            let line = code_line(&atoms);
            out.push(Item::Para(Para {
                role,
                content: if line.is_empty() {
                    vec![]
                } else {
                    vec![Inline::Text(line)]
                },
                ..plain_para(ppr)
            }));
            return;
        }
        // A paragraph of display equations and diagrams reads as their blocks, except in a
        // heading, which holds inlines only.
        let display: Vec<Block> = if matches!(role, Role::Heading(_)) || !is_display(&atoms) {
            Vec::new()
        } else {
            display_blocks(&atoms)
        };
        let atoms = if display.is_empty() {
            self.place_diagrams(atoms)
        } else {
            atoms
        };
        let mut content = nest(atoms);
        trim_edges(&mut content);
        if content.is_empty() {
            // Formwork writes an item that starts with another block as an empty numbered
            // paragraph, with that block inside the item: it is that item, so the blocks
            // after it stay in or after it (LST-04). Any other one is spacing.
            let para = Para {
                role,
                list: self.list_of(role, ppr),
                ..plain_para(ppr)
            };
            let starts_item = para.list.as_ref().is_some_and(|list| {
                following.is_some_and(|next| next.inside(list.level, para.indent))
            });
            if self.metadata.is_some() && starts_item {
                out.push(Item::Para(para));
                return;
            }
            let bordered = ppr.is_some_and(|n| {
                n.child("w:pBdr")
                    .is_some_and(|b| b.child("w:bottom").is_some())
            });
            if role == Role::Rule || bordered {
                out.push(Item::Block(Block::ThematicBreak));
            }
            // An empty `#` written by Formwork comes back (HDG-06); in another document an
            // empty heading paragraph is only spacing.
            if let (Role::Heading(level), Some(_)) = (role, self.metadata) {
                out.push(Item::Block(Block::Heading {
                    level: level.min(6),
                    content,
                }));
            }
            self.separated = is_separator(ppr);
            return;
        }
        if content.iter().all(|i| matches!(i, Inline::Comment(_))) {
            for inline in content {
                if let Inline::Comment(text) = inline {
                    out.push(Item::Block(Block::Comment(text)));
                }
            }
            return;
        }
        if let Role::Heading(level) = role {
            if level > 6 {
                self.warn(message::hdg_01_level(level));
            }
            out.push(Item::Block(Block::Heading {
                level: level.min(6),
                content,
            }));
            return;
        }
        let mut list = self.list_of(role, ppr);
        let mut fake = false;
        // A Formwork document wrote its lists as lists: typed markers there are text.
        if list.is_none() && role == Role::Body && self.metadata.is_none() {
            list = fake_list(&mut content);
            fake = list.is_some();
        }
        if let Some(list) = &mut list {
            list.task = task_marker(&mut content);
        }
        out.push(Item::Para(Para {
            role,
            list,
            content,
            fake,
            display,
            ..plain_para(ppr)
        }));
    }

    /// The list a paragraph belongs to, from its numbering or its list style (LST-03).
    pub(in crate::read) fn list_of(&self, role: Role, ppr: Option<&Node>) -> Option<ListRef> {
        let direct = ppr.and_then(|n| n.child("w:numPr"));
        // A quote paragraph with its own numbering is a list item of the open quote, also
        // of a quote in a list item (QUO-02).
        let quote_item = role == Role::Quote
            && !(self.open_quotes.is_empty() && self.open_list_quotes.is_empty())
            && direct.is_some_and(|n| n.child("w:numId").is_some());
        if !quote_item && !matches!(role, Role::Body | Role::ListBullet | Role::ListNumber) {
            return None;
        }
        let style = ppr
            .and_then(|n| n.child_val("w:pStyle"))
            .and_then(|id| self.styles.numbering_of(id));
        let num_id = direct
            .and_then(|n| n.child_val("w:numId"))
            .or(style.map(|s| s.0));
        let level = direct
            .and_then(|n| n.child_val("w:ilvl"))
            .and_then(|v| v.parse().ok())
            .or(style.map(|s| s.1))
            .unwrap_or(0)
            .min(u32::from(MAX_LEVEL));
        let by_role = match role {
            Role::ListNumber => Some(ListKind::Ordered { start: 1 }),
            Role::ListBullet => Some(ListKind::Bullet),
            _ => None,
        };
        let (kind, num_id) = match num_id {
            Some("0") => return None,
            Some(id) => (
                self.numbering
                    .kind(id, level)
                    .or(by_role)
                    .unwrap_or(ListKind::Bullet),
                id.to_owned(),
            ),
            None => (by_role?, format!("{role:?}")),
        };
        Some(ListRef {
            kind,
            num_id,
            level,
            task: None,
        })
    }

    /// Hidden text: a Formwork comment when it is an HTML comment, else dropped (WRD-06).
    fn resolve_hidden(&mut self, atoms: Vec<Atom>) -> Vec<Atom> {
        let mut out: Vec<Atom> = Vec::new();
        let mut hidden = String::new();
        let finish = |this: &mut Self, hidden: &mut String, out: &mut Vec<Atom>| {
            if hidden.is_empty() {
                return;
            }
            let text = std::mem::take(hidden);
            match text
                .trim()
                .strip_prefix("<!--")
                .and_then(|t| t.strip_suffix("-->"))
            {
                Some(comment) => out.push(Atom {
                    fmt: 0,
                    leaf: Leaf::Inline(Inline::Comment(comment.trim().to_owned())),
                }),
                None => this.warn(message::wrd_06_hidden()),
            }
        };
        for atom in atoms {
            if let Leaf::Hidden(text) = &atom.leaf {
                hidden.push_str(text);
            } else {
                finish(self, &mut hidden, &mut out);
                out.push(atom);
            }
        }
        finish(self, &mut hidden, &mut out);
        out
    }
}

/// Where the paragraph or table after an empty list paragraph starts: its left indent
/// and, for a list item, its level (LST-04).
#[derive(Clone, Copy)]
pub(in crate::read) struct Following {
    indent: i32,
    level: Option<u32>,
}

impl Following {
    /// The first paragraph or table of `nodes`, past bookmarks; `None` for anything else.
    pub(in crate::read) fn of<'n>(mut nodes: impl Iterator<Item = &'n Node>) -> Option<Self> {
        let node =
            nodes.find(|n| !matches!(n.name.as_str(), "w:bookmarkStart" | "w:bookmarkEnd"))?;
        match node.name.as_str() {
            "w:p" => {
                let ppr = node.child("w:pPr");
                Some(Self {
                    indent: plain_para(ppr).indent,
                    level: ppr
                        .and_then(|n| n.child("w:numPr"))
                        .and_then(|n| n.child_val("w:ilvl"))
                        .and_then(|v| v.parse().ok()),
                })
            }
            "w:tbl" => Some(Self {
                indent: node
                    .child("w:tblPr")
                    .and_then(|n| n.child("w:tblInd"))
                    .and_then(|n| n.attr("w:w"))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
                level: None,
            }),
            _ => None,
        }
    }

    /// Whether the block starts inside a list item at `level` whose paragraph has
    /// `indent`: a deeper item, or a block indented as far as the item's text.
    fn inside(self, level: u32, indent: i32) -> bool {
        let text = indent.max(
            crate::read::STEP
                * (i32::try_from(level).expect("list levels are capped at MAX_LEVEL") + 1),
        );
        self.level.map_or(self.indent >= text, |next| next > level)
    }
}

/// A paragraph with no list, to be filled in.
fn plain_para(ppr: Option<&Node>) -> Para {
    Para {
        role: Role::Body,
        list: None,
        indent: own_indent(ppr),
        content: Vec::new(),
        fake: false,
        code: None,
        code_start: false,
        display: Vec::new(),
    }
}

/// The left indent a paragraph with the properties `ppr` sets itself, in twips; 0 without
/// one.
pub(in crate::read) fn own_indent(ppr: Option<&Node>) -> i32 {
    ppr.and_then(|n| n.child("w:ind"))
        .and_then(|i| i.attr("w:left").or(i.attr("w:start")))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
        // A negative indent reaches into the margin: for reading, it is no indent.
        .max(0)
}

/// The display equations kept as text so far, as one leaf, emptied.
pub(super) fn display_text(lines: &mut Vec<String>) -> Option<Leaf> {
    (!lines.is_empty()).then(|| Leaf::DisplayText(std::mem::take(lines).join("\n")))
}

/// The text of a code paragraph.
fn code_line(atoms: &[Atom]) -> String {
    atoms.iter().fold(String::new(), |mut line, atom| {
        match &atom.leaf {
            Leaf::Text(t) | Leaf::Code(t) | Leaf::DisplayMath(t) | Leaf::DisplayText(t) => {
                line.push_str(t);
            }
            _ => {}
        }
        line
    })
}

/// The blocks of the display equations and diagrams among `atoms`.
fn display_blocks(atoms: &[Atom]) -> Vec<Block> {
    atoms
        .iter()
        .filter_map(|atom| match &atom.leaf {
            Leaf::DisplayMath(latex) => Some(Block::Math(latex.clone())),
            Leaf::DisplayText(code) => Some(Block::CodeBlock {
                language: Some("math".to_owned()),
                code: code.clone(),
            }),
            Leaf::Diagram(diagram) => Some(Block::CodeBlock {
                language: Some(crate::diagram::LANGUAGE.to_owned()),
                code: diagram.source.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Whether atoms hold display equations or diagrams and nothing else but spaces: a
/// paragraph Word gives to its equations, or Formwork to a diagram, read as their blocks
/// (MTH-02, MTH-03, MER-01).
fn is_display(atoms: &[Atom]) -> bool {
    atoms.iter().any(|a| {
        matches!(
            a.leaf,
            Leaf::DisplayMath(_) | Leaf::DisplayText(_) | Leaf::Diagram(_)
        )
    }) && atoms.iter().all(|a| match &a.leaf {
        Leaf::DisplayMath(_) | Leaf::DisplayText(_) | Leaf::Diagram(_) => true,
        Leaf::Text(text) => text.trim().is_empty(),
        _ => false,
    })
}

/// The state of a checkbox content control; `None` when `sdt` is another control.
pub(super) fn checkbox_state(sdt: &Node) -> Option<bool> {
    let checkbox = sdt.child("w:sdtPr")?.child("w14:checkbox")?;
    Some(
        checkbox
            .child("w14:checked")
            .is_some_and(|c| on_off(c.attr("w14:val"))),
    )
}

/// The glyphs that mark a task at the start of a list item: ☐ open, the others done
/// (LST-06).
pub(crate) const TASK_GLYPHS: [char; 3] = ['☐', '☑', '☒'];

/// A ☐ / ☑ at the start of a list item becomes a task marker, whether it comes from a
/// checkbox control or from a plain glyph (LST-06).
fn task_marker(content: &mut Vec<Inline>) -> Option<bool> {
    let Some(Inline::Text(text)) = content.first_mut() else {
        return None;
    };
    let glyph = text.chars().next().filter(|c| TASK_GLYPHS.contains(c))?;
    let done = glyph != '☐';
    let rest = text.trim_start_matches(TASK_GLYPHS).trim_start().to_owned();
    if rest.is_empty() {
        content.remove(0);
    } else {
        *text = rest;
    }
    Some(done)
}

/// A paragraph that starts with a typed bullet or number is a list item (LST-07).
fn fake_list(content: &mut [Inline]) -> Option<ListRef> {
    let Some(Inline::Text(text)) = content.first_mut() else {
        return None;
    };
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let (kind, marker_len) = if (1..=3).contains(&digits)
        && text[digits..].starts_with(['.', ')'])
        && text[digits + 1..].starts_with(char::is_whitespace)
    {
        (
            ListKind::Ordered {
                start: text[..digits].parse().ok()?,
            },
            digits + 1,
        )
    } else {
        let bullet = text.chars().next().filter(|c| "-•*·▪◦".contains(*c))?;
        if !text[bullet.len_utf8()..].starts_with(char::is_whitespace) {
            return None;
        }
        (ListKind::Bullet, bullet.len_utf8())
    };
    let rest = text[marker_len..].trim_start().to_owned();
    if rest.is_empty() {
        return None;
    }
    *text = rest;
    Some(ListRef {
        kind,
        num_id: format!("typed {}", matches!(kind, ListKind::Bullet)),
        level: 0,
        task: None,
    })
}

/// Removes the whitespace around a paragraph's content.
pub(in crate::read) fn trim_edges(content: &mut Vec<Inline>) {
    while let Some(Inline::Text(text)) = content.first_mut() {
        *text = text.trim_start().to_owned();
        if !text.is_empty() {
            break;
        }
        content.remove(0);
    }
    while let Some(Inline::Text(text)) = content.last_mut() {
        *text = text.trim_end().to_owned();
        if !text.is_empty() {
            break;
        }
        content.pop();
    }
}

/// Whether an empty paragraph is the collapsed one Formwork writes between two code
/// blocks: no spacing and a 1 pt line (COD-12).
fn is_separator(ppr: Option<&Node>) -> bool {
    ppr.and_then(|n| n.child("w:spacing")).is_some_and(|s| {
        s.attr("w:line") == Some("20")
            && s.attr("w:lineRule") == Some("exact")
            && s.attr("w:before") == Some("0")
            && s.attr("w:after") == Some("0")
    })
}
