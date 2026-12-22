//! Paragraphs and runs → inlines: formatting, fields, links, images, notes, equations
//! (INL, TXT, LNK, IMG, WRD, MTH).

mod drawing;
mod field;
mod nesting;
mod paragraph;
#[cfg(test)]
mod tests;

pub(super) use self::field::Field;
pub(crate) use self::nesting::canonical;
pub(crate) use self::paragraph::TASK_GLYPHS;
pub(super) use self::paragraph::{Following, own_indent};

use formwork_core::message;

use self::drawing::Diagram;
use self::paragraph::{checkbox_state, display_text};
use super::math::{Equation, placeholder_of};
use super::styles::Role;
use super::xml::Node;
use super::{Reader, Scope};
use crate::model::{Block, Inline};
use crate::write::MATH_BOOKMARK;
use crate::write::xml::is_xml_char;

const ITALIC: u8 = 1;

const BOLD: u8 = 2;

const STRIKE: u8 = 4;

const UNDERLINE: u8 = 8;

const SUBSCRIPT: u8 = 16;

const SUPERSCRIPT: u8 = 32;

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
