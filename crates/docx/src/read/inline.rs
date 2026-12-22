//! Paragraphs and runs → inlines: formatting, fields, links, images, notes, equations
//! (INL, TXT, LNK, IMG, WRD, MTH).

use std::ops::Range;

use formwork_core::Warning;
use formwork_core::message;
use formwork_core::warning::Location;

use super::math::{Equation, placeholder_of};
use super::sizes::{Change, cropped_blips};
use super::styles::Role;
use super::xml::Node;
use super::{Item, ListRef, Para, Reader, Scope};
use crate::markdown::MAX_DEPTH;
use crate::model::{Block, Inline, ListKind, push_inline};
use crate::package::sha256_hex;
use crate::write::xml::is_xml_char;
use crate::write::{CODE_BOOKMARK, MATH_BOOKMARK, MAX_LEVEL};

const ITALIC: u8 = 1;
const BOLD: u8 = 2;
const STRIKE: u8 = 4;
const UNDERLINE: u8 = 8;
const SUBSCRIPT: u8 = 16;
const SUPERSCRIPT: u8 = 32;

/// Run formats, outermost first when spans are equally long (bold + italic is `*` around `**`).
type Wrapper = fn(Vec<Inline>) -> Inline;

const FORMATS: [(u8, Wrapper); 6] = [
    (ITALIC, Inline::Emphasis),
    (BOLD, Inline::Strong),
    (STRIKE, Inline::Strikethrough),
    (UNDERLINE, Inline::Underline),
    (SUBSCRIPT, Inline::Subscript),
    (SUPERSCRIPT, Inline::Superscript),
];

/// Font names that mark a run as code when no `Code Char` style is used (INL-08).
const MONOSPACE: [&str; 9] = [
    "mono",
    "courier",
    "consolas",
    "menlo",
    "monaco",
    "lucida console",
    "source code",
    "fira code",
    "cascadia",
];

/// Bullets Word symbol fonts use, by character code without the `F000` offset (TXT-09).
const SYMBOLS: [(u32, char); 6] = [
    (0xB7, '•'),
    (0xA7, '▪'),
    (0xFC, '✓'),
    (0xD8, '➢'),
    (0x76, '❖'),
    (0x6E, '■'),
];

/// One piece of paragraph content with the run formats that apply to it.
#[derive(Clone)]
pub(super) struct Atom {
    fmt: u8,
    leaf: Leaf,
}

#[derive(Clone)]
enum Leaf {
    Text(String),
    Code(String),
    /// Hidden text, not yet told apart from a Formwork comment (WRD-06).
    Hidden(String),
    PageBreak,
    Inline(Inline),
    /// A display equation: its placeholder until the equations are settled (MTH-02).
    DisplayMath(String),
    /// The text of display equations that cannot be read as LaTeX, a line per equation
    /// (MTH-03).
    DisplayText(String),
    /// A picture of a Mermaid diagram unchanged since MD → DOCX (MER-01).
    Diagram(Box<Diagram>),
}

/// A picture of a diagram drawn by MD → DOCX: its fence where a block fits, else its image.
#[derive(Clone)]
struct Diagram {
    /// The diagram source.
    source: String,
    /// The image part, placed only when the picture reads as an image.
    part: String,
    alt: String,
    title: Option<String>,
}

/// Characters of the first equation the MTH-03 warning quotes.
const QUOTED_EQUATION: usize = 40;

/// A field being read: its instruction and, after the separator, its displayed result.
#[derive(Default)]
pub(super) struct Field {
    instr: String,
    in_result: bool,
    result: Vec<Atom>,
    /// Fields open in this one, nested too deep to be read: their results are its own.
    too_deep: usize,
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

/// True unless a toggle property such as `<w:b w:val="0"/>` turns it off.
fn is_on(node: &Node) -> bool {
    on_off(node.attr("w:val"))
}

/// An `ST_OnOff` value; no value means on.
pub(crate) fn on_off(value: Option<&str>) -> bool {
    !matches!(value, Some("0" | "false" | "off"))
}

fn is_monospace(rpr: &Node) -> bool {
    rpr.child("w:rFonts").is_some_and(|fonts| {
        ["w:ascii", "w:hAnsi", "w:cs"]
            .iter()
            .filter_map(|key| fonts.attr(key))
            .any(|font| {
                let font = font.to_lowercase();
                MONOSPACE.iter().any(|m| font.contains(m))
            })
    })
}

/// Adds the formats a run property set switches on or off.
fn apply_format(fmt: &mut u8, rpr: &Node) {
    let mut set = |bit: u8, on: bool| {
        if on {
            *fmt |= bit;
        } else {
            *fmt &= !bit;
        }
    };
    for property in rpr.elements() {
        match property.name.as_str() {
            "w:b" => set(BOLD, is_on(property)),
            "w:i" => set(ITALIC, is_on(property)),
            "w:strike" | "w:dstrike" => set(STRIKE, is_on(property)),
            "w:u" => set(UNDERLINE, property.attr("w:val") != Some("none")),
            "w:vertAlign" => {
                set(SUPERSCRIPT, property.attr("w:val") == Some("superscript"));
                set(SUBSCRIPT, property.attr("w:val") == Some("subscript"));
            }
            _ => {}
        }
    }
}

impl Reader<'_> {
    /// Reads a paragraph into items. Empty paragraphs give none (TXT-11), except the one
    /// that starts a list item, which `following` tells (LST-04).
    pub(super) fn paragraph(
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
    pub(super) fn paragraph_inlines(&mut self, p: &Node) -> Vec<Inline> {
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
    pub(super) fn list_of(&self, role: Role, ppr: Option<&Node>) -> Option<ListRef> {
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

    // ---- Walking inline content ----

    fn in_link(&self) -> bool {
        self.link_depth > 0 || self.fields.iter().any(|f| f.is("HYPERLINK"))
    }

    /// Adds an atom to the innermost open field result, else to `out`. An instruction is not content.
    fn push(&mut self, out: &mut Vec<Atom>, atom: Atom) {
        match self.fields.last_mut() {
            Some(field) if field.in_result => field.result.push(atom),
            Some(_) => {}
            None => out.push(atom),
        }
    }

    /// Reads the inline children of a paragraph, link or content control.
    pub(super) fn walk(&mut self, node: &Node, out: &mut Vec<Atom>) {
        for child in node.elements() {
            match child.name.as_str() {
                "w:r" => self.run(child, out),
                "w:hyperlink" => self.hyperlink(child, out),
                "w:fldSimple" => {
                    self.open_field(Field {
                        instr: child.attr("w:instr").unwrap_or_default().to_owned(),
                        in_result: true,
                        ..Field::default()
                    });
                    self.mark_toc();
                    self.walk(child, out);
                    self.end_field(out);
                }
                "w:ins" | "w:moveTo" | "w:smartTag" | "w:customXml" | "w:dir" | "w:bdo" => {
                    self.walk(child, out);
                }
                "w:sdt" => {
                    // A checkbox reads from its state, not from the glyph it shows (LST-06).
                    if let Some(checked) = checkbox_state(child) {
                        let glyph = if checked { "☑" } else { "☐" };
                        self.push(
                            out,
                            Atom {
                                fmt: 0,
                                leaf: Leaf::Text(glyph.to_owned()),
                            },
                        );
                        continue;
                    }
                    let placeholder = child
                        .child("w:sdtPr")
                        .is_some_and(|p| p.child("w:showingPlcHdr").is_some());
                    if let Some(content) = child.child("w:sdtContent").filter(|_| !placeholder) {
                        self.walk(content, out);
                    }
                }
                "mc:AlternateContent" => self.drawing_like(child, out),
                "m:oMath" | "m:oMathPara" => self.equation(child, out),
                "w:bookmarkStart" => {
                    if let (Some(id), Some(name)) = (child.attr("w:id"), child.attr("w:name"))
                        && name.starts_with(MATH_BOOKMARK)
                    {
                        let mark = (id.to_owned(), name.to_owned(), out.len(), list_id(out));
                        self.math_marks.push(mark);
                    }
                }
                "w:bookmarkEnd" => self.end_math_mark(child.attr("w:id"), out),
                _ => {}
            }
        }
    }

    /// The end of a refused formula's code mark: the code spans it holds, still the
    /// formula's LaTeX, read back as the formula (MTH-02). A mark that does not close
    /// where it opened, or whose code changed, leaves the code as it reads.
    fn end_math_mark(&mut self, id: Option<&str>, out: &mut Vec<Atom>) {
        let Some(at) = self
            .math_marks
            .iter()
            .position(|m| Some(m.0.as_str()) == id)
        else {
            return;
        };
        let (_, name, start, list) = self.math_marks.remove(at);
        let Some(atoms) = out
            .get(start..)
            .filter(|atoms| list == list_id(out) && !atoms.is_empty())
        else {
            return;
        };
        let mut code = String::new();
        for atom in atoms {
            match &atom.leaf {
                Leaf::Code(text) => code.push_str(text),
                _ => return,
            }
        }
        if let Some(latex) = self.refused_formula(&name, &code) {
            let fmt = atoms[0].fmt;
            out.truncate(start);
            out.push(Atom {
                fmt,
                leaf: Leaf::Inline(Inline::Math(latex)),
            });
        }
    }

    /// A Word equation (`m:oMath`) as math, or a display equation (`m:oMathPara`) as a
    /// math block per equation it holds (MTH-02). Equations that cannot be read as LaTeX
    /// keep their text: inline code, or a `math` code block with a line per equation
    /// (MTH-03).
    fn equation(&mut self, node: &Node, out: &mut Vec<Atom>) {
        let display = node.name == "m:oMathPara";
        let mut lines: Vec<String> = Vec::new();
        let mut leaves = Vec::new();
        for equation in self.read_equations(node) {
            match (equation, display) {
                (Equation::Pending(index), false) => {
                    leaves.push(Leaf::Inline(Inline::Math(placeholder_of(index))));
                }
                (Equation::Text(text), false) => leaves.push(Leaf::Code(text)),
                (Equation::Text(text), true) => lines.push(text),
                (Equation::Pending(index), true) => {
                    leaves.extend(display_text(&mut lines));
                    leaves.push(Leaf::DisplayMath(placeholder_of(index)));
                }
            }
        }
        leaves.extend(display_text(&mut lines));
        for leaf in leaves {
            self.push(out, Atom { fmt: 0, leaf });
        }
    }

    /// The one MTH-03 warning of a document: how many equations were kept as text, and
    /// the first one.
    pub(super) fn warn_equations(&mut self) {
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

    fn hyperlink(&mut self, link: &Node, out: &mut Vec<Atom>) {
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
    pub(super) fn in_toc(&self) -> bool {
        self.fields.iter().any(|f| f.in_result && f.is("TOC"))
    }

    fn mark_toc(&mut self) {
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
    fn open_field(&mut self, field: Field) {
        if self.fields.len() < MAX_DEPTH {
            self.fields.push(field);
        } else if let Some(deepest) = self.fields.last_mut() {
            deepest.too_deep += 1;
            self.warn_once(message::htm_01_too_deep(MAX_DEPTH));
        }
    }

    /// The innermost open field, when it is read.
    fn field(&mut self) -> Option<&mut Field> {
        self.fields.last_mut().filter(|field| field.too_deep == 0)
    }

    fn field_char(&mut self, kind: &str, out: &mut Vec<Atom>) {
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
    fn end_field(&mut self, out: &mut Vec<Atom>) {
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

    // ---- Runs ----

    fn run(&mut self, run: &Node, out: &mut Vec<Atom>) {
        let rpr = run.child("w:rPr");
        let style_id = rpr.and_then(|n| n.child_val("w:rStyle"));
        let hidden = rpr.and_then(|n| n.child("w:vanish")).is_some_and(is_on);
        let code = !self.in_code
            && !hidden
            && (self.styles.role(style_id) == Role::CodeChar || rpr.is_some_and(is_monospace));
        let mut fmt = 0;
        if !self.in_code && !code && !hidden {
            fmt = self.run_format(rpr, style_id);
            // Word formats marks without text too (comment and note references): nothing is lost there.
            if run
                .elements()
                .any(|c| c.name == "w:sym" || (c.name == "w:t" && !c.text().trim().is_empty()))
            {
                self.warn_dropped(rpr);
            }
        }
        let leaf = |text: String| match (hidden, code) {
            (true, _) => Leaf::Hidden(text),
            (false, true) => Leaf::Code(text),
            (false, false) => Leaf::Text(text),
        };
        let mut text = String::new();
        for child in run.elements() {
            let mut flush = |this: &mut Self, text: &mut String| {
                if !text.is_empty() {
                    let atom = Atom {
                        fmt,
                        leaf: leaf(std::mem::take(text)),
                    };
                    this.push(out, atom);
                }
            };
            match child.name.as_str() {
                "w:t" => text.push_str(&child.text()),
                "w:tab" | "w:ptab" => text.push(if self.in_code { '\t' } else { ' ' }),
                "w:noBreakHyphen" => text.push('-'),
                "w:sym" => match symbol(child) {
                    Some(c) => text.push(c),
                    None => self.warn(message::txt_09_symbol()),
                },
                "w:br" | "w:cr" => {
                    if child.attr("w:type") == Some("page") {
                        flush(self, &mut text);
                        self.push(
                            out,
                            Atom {
                                fmt: 0,
                                leaf: Leaf::PageBreak,
                            },
                        );
                    } else if self.in_code || hidden {
                        // A comment over several lines is one hidden run (HTM-02).
                        text.push('\n');
                    } else {
                        flush(self, &mut text);
                        self.push(
                            out,
                            Atom {
                                fmt,
                                leaf: Leaf::Inline(Inline::LineBreak),
                            },
                        );
                    }
                }
                "w:instrText" => {
                    if let Some(field) = self.field().filter(|f| !f.in_result) {
                        field.instr.push_str(&child.text());
                    }
                }
                "w:fldChar" => {
                    flush(self, &mut text);
                    self.field_char(child.attr("w:fldCharType").unwrap_or_default(), out);
                }
                "w:footnoteReference" | "w:endnoteReference" => {
                    flush(self, &mut text);
                    self.note_reference(child, out);
                }
                "w:drawing" | "w:pict" | "w:object" | "mc:AlternateContent" => {
                    flush(self, &mut text);
                    self.drawing_like(child, out);
                }
                _ => {}
            }
        }
        if !text.is_empty() {
            self.push(
                out,
                Atom {
                    fmt,
                    leaf: leaf(text),
                },
            );
        }
    }

    /// A reference to a footnote or an endnote, as the note it holds (FTN).
    fn note_reference(&mut self, reference: &Node, out: &mut Vec<Atom>) {
        let prefix = if reference.name == "w:footnoteReference" {
            "f"
        } else {
            "e"
        };
        if let Some(blocks) = reference.attr("w:id").and_then(|id| self.note(prefix, id)) {
            self.push(
                out,
                Atom {
                    fmt: 0,
                    leaf: Leaf::Inline(Inline::Footnote(blocks)),
                },
            );
        }
    }

    /// Formats of a run: its character style, then direct formatting (INL-11).
    fn run_format(&self, rpr: Option<&Node>, style_id: Option<&str>) -> u8 {
        let mut fmt = 0;
        if let Some(id) = style_id {
            for properties in self.styles.run_properties(id) {
                apply_format(&mut fmt, properties);
            }
            match self.styles.name(id) {
                Some("strong") => fmt |= BOLD,
                Some("emphasis") => fmt |= ITALIC,
                _ => {}
            }
        }
        if let Some(rpr) = rpr {
            apply_format(&mut fmt, rpr);
        }
        if self.in_link() {
            fmt &= !UNDERLINE;
        }
        fmt
    }

    /// One warning per document and kind for formatting Markdown cannot hold (INL-11).
    fn warn_dropped(&mut self, rpr: Option<&Node>) {
        let Some(rpr) = rpr else { return };
        let link = self.in_link();
        let kinds = [
            (
                message::inl_11_colors as fn() -> _,
                !link && rpr.child_val("w:color").is_some_and(|c| c != "auto"),
            ),
            (
                message::inl_11_highlighting,
                rpr.child_val("w:highlight").is_some_and(|h| h != "none"),
            ),
            (message::inl_11_fonts, rpr.child("w:rFonts").is_some()),
            (message::inl_11_font_sizes, rpr.child("w:sz").is_some()),
        ];
        for (text, present) in kinds {
            if present {
                self.warn_once(text());
            }
        }
    }

    // ---- Images, text boxes, notes ----

    /// A picture, text box, chart or other drawing inside a run (IMG-03, IMG-09, WRD-03, WRD-08).
    fn drawing_like(&mut self, node: &Node, out: &mut Vec<Atom>) {
        let drawn = if node.name == "mc:AlternateContent" {
            // The choice is the modern form; the fallback only stands in for what it cannot show.
            match node
                .child("mc:Choice")
                .map(|c| self.drawing_content(c, out))
            {
                Some(false) | None => node
                    .child("mc:Fallback")
                    .is_some_and(|f| self.drawing_content(f, out)),
                Some(true) => true,
            }
        } else {
            self.drawing_content(node, out)
        };
        if !drawn {
            if node.name == "w:object" {
                self.warn(message::wrd_08_object());
            } else {
                self.warn(message::img_09_drawing());
            }
        }
    }

    /// Reads what a drawing holds. False when there is nothing Markdown can keep.
    fn drawing_content(&mut self, node: &Node, out: &mut Vec<Atom>) -> bool {
        // A text box in another one is read with it.
        let boxes = node.descendants("w:txbxContent", &["mc:Fallback", "w:txbxContent"]);
        if !boxes.is_empty() {
            self.warn(message::wrd_03_text_box());
            let (saved_code, saved_toc, saved_pending) = (
                self.in_code,
                self.toc_here,
                std::mem::take(&mut self.pending),
            );
            let mut items = Vec::new();
            for content in boxes {
                self.blocks_of(content.elements(), &mut items);
            }
            (self.in_code, self.toc_here, self.pending) = (saved_code, saved_toc, saved_pending);
            self.pending.extend(items);
            return true;
        }
        let properties = node.descendants("wp:docPr", &[]).into_iter().next();
        let alt = properties.and_then(|p| p.attr("descr")).unwrap_or_default();
        let title = properties
            .and_then(|p| p.attr("title"))
            .filter(|t| !t.is_empty());
        // Each picture's parts, best first: the SVG source before its PNG fallback,
        // so the image matches its manifest entry (IMG-04). And whether it is cropped.
        let crops = cropped_blips(node);
        let mut pictures: Vec<(Vec<&str>, bool)> = node
            .descendants("a:blip", &[])
            .into_iter()
            .map(|blip| {
                let ids = blip
                    .descendants("asvg:svgBlip", &[])
                    .into_iter()
                    .chain([blip])
                    .filter_map(|b| b.attr("r:embed"))
                    .collect();
                (ids, crops.contains(&std::ptr::from_ref(blip)))
            })
            .collect();
        pictures.extend(
            node.descendants("v:imagedata", &[])
                .into_iter()
                .filter_map(|d| d.attr("r:id").or(d.attr("o:relid")))
                .map(|id| (vec![id], false)),
        );
        let package = self.package;
        let mut found = false;
        // A size shared by several pictures, as in a group, is that of none of them.
        let alone = pictures.len() == 1;
        for (ids, cropped) in pictures {
            let Some((target, data)) = ids.into_iter().find_map(|id| {
                let rel = self.rels.get(id).filter(|r| !r.external)?;
                Some((rel.target.clone(), package.part(&rel.target)?))
            }) else {
                continue;
            };
            found = true;
            // A crop changes the size too: one warning says that both are lost.
            let change = if cropped {
                Some(Change::Cropped)
            } else if alone && self.is_resized(node, &target, data) {
                Some(Change::Resized)
            } else {
                None
            };
            if let Some(source) = self.matched_diagram(data, change) {
                let diagram = Diagram {
                    source,
                    part: target,
                    alt: alt.to_owned(),
                    title: title.map(str::to_owned),
                };
                let leaf = Leaf::Diagram(Box::new(diagram));
                self.push(out, Atom { fmt: 0, leaf });
                continue;
            }
            if let Some(change) = change {
                self.count_changed_picture(change);
            }
            let src = self.images.place(&target, data);
            let image = Inline::Image {
                src,
                alt: alt.to_owned(),
                title: title.map(str::to_owned),
            };
            self.push(
                out,
                Atom {
                    fmt: 0,
                    leaf: Leaf::Inline(image),
                },
            );
        }
        found
    }

    /// The source of the diagram whose SVG part is `data`: the first entry of the
    /// metadata with its hash that no picture has matched yet, so that duplicates match in
    /// order (MER-01). A cropped or resized picture still matches, with a warning that the
    /// `change` is lost.
    fn matched_diagram(&mut self, data: &[u8], change: Option<Change>) -> Option<String> {
        let entries = &self.metadata?.mermaid;
        let hash = sha256_hex(data);
        let index = entries
            .iter()
            .zip(&self.diagrams_matched)
            .position(|(entry, matched)| !matched && entry.hash == hash)?;
        self.diagrams_matched[index] = true;
        let source = entries[index].source.clone();
        match change {
            Some(Change::Cropped) => self.warn(crate::diagram::cropped(&source)),
            Some(Change::Resized) => self.warn(crate::diagram::resized(&source)),
            None => {}
        }
        Some(source)
    }

    /// The atoms with each diagram turned into its image, where its fence cannot stand:
    /// a paragraph with other content, a heading or a table cell (MER-01).
    fn place_diagrams(&mut self, atoms: Vec<Atom>) -> Vec<Atom> {
        atoms
            .into_iter()
            .map(|atom| match atom.leaf {
                Leaf::Diagram(diagram) => {
                    self.warn(crate::diagram::placed(&diagram.source));
                    let data = self.package.part(&diagram.part).unwrap_or_default();
                    let image = Inline::Image {
                        src: self.images.place(&diagram.part, data),
                        alt: diagram.alt,
                        title: diagram.title,
                    };
                    Atom {
                        fmt: atom.fmt,
                        leaf: Leaf::Inline(image),
                    }
                }
                leaf => Atom { leaf, ..atom },
            })
            .collect()
    }

    /// The content of a footnote or endnote, read with the body rules (FTN). Word refers to
    /// each note once: what a crafted file repeats is bounded (FTN-01).
    fn note(&mut self, prefix: &str, id: &str) -> Option<Vec<Block>> {
        if self.note_depth > 0 {
            return None;
        }
        let key = format!("{prefix}{id}");
        let note = self.notes.get(&key)?;
        if let Some(size) = self.note_sizes.get(&key) {
            let Some(left) = self.note_budget.checked_sub(*size) else {
                self.warn_once(message::ftn_01_cut(id));
                return None;
            };
            self.note_budget = left;
        } else {
            self.note_sizes.insert(key, note.size());
        }
        let note = note.clone();
        self.note_depth += 1;
        // Links and images of a note use the relationships of its own part.
        let own_rels = self.note_rels.remove(prefix).unwrap_or_default();
        let body_rels = std::mem::replace(&mut self.rels, own_rels);
        let saved = (
            std::mem::take(&mut self.fields),
            self.location.take(),
            std::mem::take(&mut self.pending),
            self.in_code,
            self.toc_here,
            self.open_code.take(),
        );
        let mut items = Vec::new();
        self.blocks_of(note.elements(), &mut items);
        let blocks = self.group(items, Scope::Body);
        (
            self.fields,
            self.location,
            self.pending,
            self.in_code,
            self.toc_here,
            self.open_code,
        ) = saved;
        let own_rels = std::mem::replace(&mut self.rels, body_rels);
        self.note_rels.insert(prefix.to_owned(), own_rels);
        self.note_depth -= 1;
        Some(blocks).filter(|b| !b.is_empty())
    }
}

/// Where the paragraph or table after an empty list paragraph starts: its left indent
/// and, for a list item, its level (LST-04).
#[derive(Clone, Copy)]
pub(super) struct Following {
    indent: i32,
    level: Option<u32>,
}

impl Following {
    /// The first paragraph or table of `nodes`, past bookmarks; `None` for anything else.
    pub(super) fn of<'n>(mut nodes: impl Iterator<Item = &'n Node>) -> Option<Self> {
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
            super::STEP * (i32::try_from(level).expect("list levels are capped at MAX_LEVEL") + 1),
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
pub(super) fn own_indent(ppr: Option<&Node>) -> i32 {
    ppr.and_then(|n| n.child("w:ind"))
        .and_then(|i| i.attr("w:left").or(i.attr("w:start")))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
        // A negative indent reaches into the margin: for reading, it is no indent.
        .max(0)
}

pub(super) fn symbol(sym: &Node) -> Option<char> {
    let code = u32::from_str_radix(sym.attr("w:char")?, 16).ok()?;
    if code >= 0xF000 {
        SYMBOLS
            .iter()
            .find(|(c, _)| *c == code - 0xF000)
            .map(|(_, ch)| *ch)
    } else {
        char::from_u32(code).filter(|c| is_xml_char(*c))
    }
}

/// Which list of atoms `out` is, to tell the lists of a paragraph, a link and a field
/// apart.
fn list_id(out: &Vec<Atom>) -> usize {
    std::ptr::from_ref(out) as usize
}

/// The display equations kept as text so far, as one leaf, emptied.
fn display_text(lines: &mut Vec<String>) -> Option<Leaf> {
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
fn checkbox_state(sdt: &Node) -> Option<bool> {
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
pub(super) fn trim_edges(content: &mut Vec<Inline>) {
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

// ---- Building nested inlines from flat runs ----

/// Inlines in the form this reader gives back for the runs Formwork writes from them:
/// formats nested by [`nest`], edge spaces outside formats, the content trimmed. The cells
/// of an HTML table are stored in this form, so that a table reads back equal (TBL-09).
pub(crate) fn canonical(inlines: &[Inline]) -> Vec<Inline> {
    let mut atoms = Vec::new();
    flatten(inlines, 0, &mut atoms);
    let mut content = nest(atoms);
    trim_edges(&mut content);
    content
}

/// Turns inlines into atoms with the formats that apply to them, as runs give them.
/// Code, links, pictures, comments and notes carry no format, as the reader reads them.
fn flatten(inlines: &[Inline], fmt: u8, out: &mut Vec<Atom>) {
    for inline in inlines {
        let atom = |fmt, leaf| Atom { fmt, leaf };
        match inline {
            Inline::Emphasis(content) => flatten(content, fmt | ITALIC, out),
            Inline::Strong(content) => flatten(content, fmt | BOLD, out),
            Inline::Strikethrough(content) => flatten(content, fmt | STRIKE, out),
            Inline::Underline(content) => flatten(content, fmt | UNDERLINE, out),
            Inline::Subscript(content) => flatten(content, fmt | SUBSCRIPT, out),
            Inline::Superscript(content) => flatten(content, fmt | SUPERSCRIPT, out),
            Inline::Text(text) => out.push(atom(fmt, Leaf::Text(text.clone()))),
            Inline::Code(code) => out.push(atom(0, Leaf::Code(code.clone()))),
            Inline::LineBreak => out.push(atom(fmt, Leaf::Inline(Inline::LineBreak))),
            Inline::Link {
                url,
                title,
                content,
            } => {
                let mut inner = Vec::new();
                flatten(content, fmt, &mut inner);
                let link = Inline::Link {
                    url: url.clone(),
                    title: title.clone(),
                    content: nest(inner),
                };
                out.push(atom(0, Leaf::Inline(link)));
            }
            Inline::Image { .. } | Inline::Comment(_) | Inline::Footnote(_) | Inline::Math(_) => {
                out.push(atom(0, Leaf::Inline(inline.clone())));
            }
        }
    }
}

/// Rebuilds nesting from flat formatted atoms: the longest span of one format
/// becomes the outer element, then the rest is nested inside and around it (INL-01).
fn nest(mut atoms: Vec<Atom>) -> Vec<Inline> {
    let runs = FormatRuns::new(&atoms);
    let mut out = Vec::new();
    let all = 0..atoms.len();
    runs.nest(&mut atoms, all, 0, &mut out);
    out
}

/// The runs of consecutive atoms that have each format, indexed so that the first longest
/// run within any range is found without scanning the range.
struct FormatRuns {
    /// For each of `FORMATS`: its runs, in order, and their sparse table.
    formats: Vec<(Vec<Range<usize>>, SparseTable)>,
}

/// Level `k` holds, for each run, the index of the first longest of the `2^k` runs from it.
type SparseTable = Vec<Vec<usize>>;

impl FormatRuns {
    fn new(atoms: &[Atom]) -> Self {
        let formats = FORMATS
            .iter()
            .map(|(bit, _)| {
                let mut runs: Vec<Range<usize>> = Vec::new();
                for (index, atom) in atoms.iter().enumerate() {
                    if atom.fmt & bit == 0 {
                        continue;
                    }
                    match runs.last_mut() {
                        Some(run) if run.end == index => run.end += 1,
                        _ => runs.push(index..index + 1),
                    }
                }
                let mut levels = vec![(0..runs.len()).collect::<Vec<_>>()];
                while let Some(last) = levels.last()
                    && 2 << (levels.len() - 1) <= runs.len()
                {
                    let half = 1 << (levels.len() - 1);
                    let level = (0..=runs.len() - 2 * half)
                        .map(|i| longer(&runs, last[i], last[i + half]))
                        .collect();
                    levels.push(level);
                }
                (runs, levels)
            })
            .collect();
        Self { formats }
    }

    /// The first longest run of the format `FORMATS[format]` within `range`.
    fn first_longest(&self, format: usize, range: &Range<usize>) -> Option<Range<usize>> {
        let (runs, levels) = &self.formats[format];
        let first = runs.partition_point(|run| run.end <= range.start);
        let end = runs.partition_point(|run| run.start < range.end);
        if first >= end {
            return None;
        }
        let clip = |run: &Range<usize>| run.start.max(range.start)..run.end.min(range.end);
        let mut best = clip(&runs[first]);
        // The runs between the first and the last lie wholly in `range`.
        if first + 1 < end - 1 {
            let (from, to) = (first + 1, end - 1);
            let level = (to - from).ilog2() as usize;
            let middle = longer(runs, levels[level][from], levels[level][to - (1 << level)]);
            if runs[middle].len() > best.len() {
                best = runs[middle].clone();
            }
        }
        if end - 1 > first && clip(&runs[end - 1]).len() > best.len() {
            best = clip(&runs[end - 1]);
        }
        Some(best)
    }

    /// Pushes the inlines of `atoms[range]` to `out`, the formats of `done` taken out by
    /// the spans around it. The range after each outer span is read in the same loop.
    fn nest(&self, atoms: &mut [Atom], mut range: Range<usize>, done: u8, out: &mut Vec<Inline>) {
        while !range.is_empty() {
            let mut best: Option<(Range<usize>, usize)> = None;
            for (index, (bit, _)) in FORMATS.iter().enumerate() {
                if done & bit != 0 {
                    continue;
                }
                if let Some(span) = self.first_longest(index, &range)
                    && best
                        .as_ref()
                        .is_none_or(|(best, _)| span.len() > best.len())
                {
                    best = Some((span, index));
                }
            }
            let Some((span, index)) = best else {
                let mut leaves = Vec::new();
                for atom in &mut atoms[range] {
                    push_leaf(
                        &mut leaves,
                        std::mem::replace(&mut atom.leaf, Leaf::PageBreak),
                    );
                }
                for inline in leaves {
                    push_inline(out, inline);
                }
                return;
            };
            let (bit, make) = FORMATS[index];
            self.nest(atoms, range.start..span.start, done, out);
            let mut inner = Vec::new();
            self.nest(atoms, span.clone(), done | bit, &mut inner);
            for inline in wrap(make, inner) {
                push_inline(out, inline);
            }
            range.start = span.end;
        }
    }
}

/// Of the runs at `a` and `b`, `a` first, the longer one; `a` when they are as long.
fn longer(runs: &[Range<usize>], a: usize, b: usize) -> usize {
    if runs[b].len() > runs[a].len() { b } else { a }
}

fn push_leaf(out: &mut Vec<Inline>, leaf: Leaf) {
    match leaf {
        Leaf::Text(text) => push_inline(out, Inline::Text(text)),
        Leaf::Code(code) => match out.last_mut() {
            Some(Inline::Code(previous)) => previous.push_str(&code),
            _ => out.push(Inline::Code(code)),
        },
        Leaf::Inline(Inline::Math(latex)) | Leaf::DisplayMath(latex) => {
            // `$a$$b$` would read as other Markdown: equations side by side are apart.
            if matches!(out.last(), Some(Inline::Math(_))) {
                push_inline(out, Inline::Text(" ".to_owned()));
            }
            push_inline(out, Inline::Math(latex));
        }
        Leaf::Inline(inline) => push_inline(out, inline),
        // Inline content cannot hold a block: a display equation is inline math there,
        // or its text inline code on one line.
        Leaf::DisplayText(lines) => push_leaf(out, Leaf::Code(lines.replace('\n', " "))),
        // Diagrams are placed as images before inlines are built; the source stands in for
        // one that is not, so that nothing is lost.
        Leaf::Diagram(diagram) => push_leaf(out, Leaf::Code(diagram.source.replace('\n', " "))),
        Leaf::Hidden(_) | Leaf::PageBreak => {}
    }
}

/// Wraps inlines in a format, moving the spaces at the edges outside it (INL-02).
fn wrap(make: Wrapper, mut inner: Vec<Inline>) -> Vec<Inline> {
    let leading = take_edge_space(&mut inner, true);
    let trailing = take_edge_space(&mut inner, false);
    let mut out = Vec::new();
    push_inline(&mut out, Inline::Text(leading));
    if !inner.is_empty() {
        out.push(make(inner));
    }
    push_inline(&mut out, Inline::Text(trailing));
    out
}

/// Removes and returns the whitespace at the start or end of the inlines.
fn take_edge_space(inlines: &mut Vec<Inline>, start: bool) -> String {
    let mut taken = String::new();
    loop {
        let element = if start {
            inlines.first_mut()
        } else {
            inlines.last_mut()
        };
        let Some(Inline::Text(text)) = element else {
            break;
        };
        let kept = if start {
            text.trim_start()
        } else {
            text.trim_end()
        }
        .to_owned();
        let removed = if start {
            text[..text.len() - text.trim_start().len()].to_owned()
        } else {
            text[text.trim_end().len()..].to_owned()
        };
        taken = if start {
            taken + &removed
        } else {
            removed + &taken
        };
        if kept.is_empty() {
            inlines.remove(if start { 0 } else { inlines.len() - 1 });
        } else {
            *text = kept;
            break;
        }
    }
    taken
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

#[cfg(test)]
mod tests {
    use super::*;

    /// [`nest`] as it was: the atoms split around each outer span and nested again.
    fn nest_by_splits(mut atoms: Vec<Atom>) -> Vec<Inline> {
        let mut best: Option<(usize, usize, usize)> = None;
        for (index, (bit, _)) in FORMATS.iter().enumerate() {
            if let Some((start, len)) = longest_span(&atoms, *bit)
                && best.is_none_or(|(_, best_len, _)| len > best_len)
            {
                best = Some((start, len, index));
            }
        }
        let Some((start, len, index)) = best else {
            let mut out = Vec::new();
            for atom in atoms {
                push_leaf(&mut out, atom.leaf);
            }
            return out;
        };
        let (bit, make) = FORMATS[index];
        let after = atoms.split_off(start + len);
        let mut span = atoms.split_off(start);
        for atom in &mut span {
            atom.fmt &= !bit;
        }
        let mut out = nest_by_splits(atoms);
        for inline in wrap(make, nest_by_splits(span))
            .into_iter()
            .chain(nest_by_splits(after))
        {
            push_inline(&mut out, inline);
        }
        out
    }

    /// The first longest run of consecutive atoms that have the format.
    fn longest_span(atoms: &[Atom], bit: u8) -> Option<(usize, usize)> {
        let mut best: Option<(usize, usize)> = None;
        let mut start = None;
        for (index, atom) in atoms.iter().enumerate().chain([(
            atoms.len(),
            &Atom {
                fmt: 0,
                leaf: Leaf::PageBreak,
            },
        )]) {
            match (atom.fmt & bit != 0, start) {
                (true, None) => start = Some(index),
                (false, Some(from)) => {
                    if best.is_none_or(|(_, len)| index - from > len) {
                        best = Some((from, index - from));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        best
    }

    #[test]
    fn inl_01_nesting_from_indexed_runs_is_nesting_by_splits() {
        let mut seed: u64 = 5;
        let mut next = |below: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        for _ in 0..3000 {
            let atoms: Vec<Atom> = (0..next(14))
                .map(|_| {
                    let leaf = match next(6) {
                        0 => Leaf::Code("c".into()),
                        1 => Leaf::Inline(Inline::Math("m".into())),
                        2 => Leaf::Text(" ".into()),
                        3 => Leaf::Inline(Inline::LineBreak),
                        _ => Leaf::Text(["a", "b ", " c"][next(3)].into()),
                    };
                    // Mostly two formats, so that runs meet and cross.
                    let fmt = match next(4) {
                        0 => next(64) as u8,
                        _ => [0, ITALIC, BOLD, ITALIC | BOLD][next(4)],
                    };
                    Atom { fmt, leaf }
                })
                .collect();
            assert_eq!(nest(atoms.clone()), nest_by_splits(atoms));
        }
    }

    #[test]
    fn inl_01_many_formatted_runs_nest_in_linear_time() {
        crate::linear_time::assert_linear(20_000, |count| {
            let atoms: Vec<Atom> = (0..count)
                .map(|i| Atom {
                    fmt: [BOLD, 0, ITALIC, 0, BOLD | ITALIC, 0][i % 6],
                    leaf: Leaf::Text(format!("w{i} ")),
                })
                .collect();
            nest(atoms);
        });
    }
}
