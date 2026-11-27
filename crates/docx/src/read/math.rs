//! Word equations → LaTeX (MTH-02, MTH-05), or plain text when they cannot be read
//! (MTH-03).
//!
//! An equation left unchanged in Word gives back the LaTeX stored for it at MD → DOCX,
//! found by position and fingerprint. Any other one (edited or added in Word, or from a
//! file without stored formulas) is converted, then checked by converting its LaTeX
//! again: the same fingerprint means nothing was lost; otherwise a warning asks to check
//! it. A formula refused at MD → DOCX was written as code; that code, unchanged, reads
//! back as the formula.
//!
//! For the text fallback, Word keeps some glyphs outside the text of an equation's runs:
//! brackets in `m:d`, the operator of `m:nary`, the radical sign of `m:rad`, the bar of
//! `m:f`, accents, group characters and bars. They are written back here, with the OMML
//! defaults Word leaves out. Matrix cells and equation rows are set apart.

use formwork_core::message;

use super::Reader;
use super::xml::{Child, Node};
use crate::math::{self, Display};
use crate::model::Inline;

/// What one Word equation reads as.
pub(super) enum Equation {
    /// LaTeX, without `$` signs.
    Latex(String),
    /// Plain text, when the equation cannot be read as LaTeX (MTH-03).
    Text(String),
}

/// Tracked changes that add or remove content (WRD-01).
const INSERTIONS: [&str; 2] = ["w:ins", "w:moveTo"];
const DELETIONS: [&str; 2] = ["w:del", "w:moveFrom"];

impl Reader<'_> {
    /// Each equation of an `m:oMath` or `m:oMathPara`, empty ones left out. Word's TOC
    /// copies of heading equations are not content: they read as text, with no warning
    /// and no stored formula used.
    pub(super) fn read_equations(&mut self, node: &Node) -> Vec<Equation> {
        let mut out = Vec::new();
        for equation in equations_of(node) {
            let text = math_text(equation).trim().to_owned();
            if text.is_empty() {
                continue;
            }
            if self.in_toc() {
                out.push(Equation::Text(text));
                continue;
            }
            out.push(match self.equation_latex(equation, &text) {
                Some(latex) => Equation::Latex(latex),
                None => {
                    self.equations += 1;
                    if self.first_equation.is_none() {
                        self.first_equation = Some((text.clone(), self.location.clone()));
                    }
                    Equation::Text(text)
                }
            });
        }
        out
    }

    /// The LaTeX of one `m:oMath`, whose Word text is `text`: the stored formula when the
    /// equation is unchanged, else its conversion, checked (MTH-05). `None` when it cannot
    /// be converted. An equation with tracked changes counts as edited, and reads as it
    /// would once they are accepted.
    fn equation_latex(&mut self, equation: &Node, text: &str) -> Option<String> {
        let omml = shown(equation, self.in_heading).to_xml();
        let fingerprint = math::fingerprint(&omml);
        if !has_revisions(equation)
            && let Some(latex) = self.stored_equation(&fingerprint, equation)
        {
            return Some(latex);
        }
        // Empty LaTeX would write `$$`, which is no formula: the text is kept instead.
        let latex = math::to_latex(&omml).ok().filter(|l| !l.is_empty())?;
        let again = math::to_omml(&latex, Display::Inline).map(|omml| math::fingerprint(&omml));
        if fingerprint.is_empty() || again.as_deref() != Ok(fingerprint.as_str()) {
            self.warn(message::mth_05_unchecked(text, latex.clone()));
        }
        Some(latex)
    }

    /// The stored LaTeX of the next formula with this fingerprint, at or after the
    /// position of the last one used (MTH-02). The fingerprint ignores letter style
    /// (`\mathbf{F}` and `F` share one): among several such formulas, the first whose
    /// letter styles are those of `equation` wins, so that deleting `\mathbf{F}` in Word
    /// does not give its LaTeX to a later `F`.
    fn stored_equation(&mut self, fingerprint: &str, equation: &Node) -> Option<String> {
        let stored = &self.metadata?.equations;
        if fingerprint.is_empty() {
            return None;
        }
        let candidates: Vec<usize> = (self.next_equation..stored.len())
            .filter(|&i| !stored[i].refused && stored[i].fingerprint == fingerprint)
            .collect();
        let chosen = match candidates.as_slice() {
            [] => return None,
            [only] => *only,
            [first, ..] => {
                let styles = letter_styles(equation);
                candidates
                    .iter()
                    .copied()
                    .find(|&i| {
                        math::to_omml(&stored[i].latex, Display::Inline)
                            .ok()
                            .and_then(|omml| super::xml::parse(&omml).ok())
                            .is_some_and(|nodes| letter_styles(&Node::wrapping(&nodes)) == styles)
                    })
                    .unwrap_or(*first)
            }
        };
        self.next_equation = chosen + 1;
        Some(stored[chosen].latex.clone())
    }

    /// Turns the code spans that hold a formula refused at MD → DOCX, unchanged, back
    /// into that formula (MTH-02).
    pub(super) fn refused_inlines(&mut self, inlines: &mut [Inline]) {
        for inline in inlines {
            match inline {
                Inline::Code(code) => {
                    if self.take_refused(code) {
                        *inline = Inline::Math(std::mem::take(code));
                    }
                }
                Inline::Emphasis(content)
                | Inline::Strong(content)
                | Inline::Strikethrough(content)
                | Inline::Underline(content)
                | Inline::Subscript(content)
                | Inline::Superscript(content)
                | Inline::Link { content, .. } => self.refused_inlines(content),
                _ => {}
            }
        }
    }

    /// Whether `code` is a refused formula not read back yet; it counts as read back.
    pub(super) fn take_refused(&mut self, code: &str) -> bool {
        let Some(metadata) = self.metadata else {
            return false;
        };
        let found =
            metadata.equations.iter().enumerate().position(|(i, e)| {
                e.refused && e.latex == code && !self.refused_taken.contains(&i)
            });
        found.is_some_and(|i| self.refused_taken.insert(i))
    }
}

/// Whether tracked changes add or remove content inside the equation (WRD-01).
fn has_revisions(node: &Node) -> bool {
    INSERTIONS
        .iter()
        .chain(&DELETIONS)
        .any(|name| !node.descendants(name, &[]).is_empty())
}

/// The equation as it shows: its tracked changes accepted (deletions left out,
/// insertions kept as plain content), and in a heading (`heading`) without the bold
/// style that Word gives every equation of a bold paragraph (MTH-02).
fn shown(node: &Node, heading: bool) -> Node {
    node.with_children(shown_children(node, heading))
}

fn shown_children(node: &Node, heading: bool) -> Vec<Child> {
    let mut out = Vec::new();
    for child in &node.children {
        match child {
            Child::Node(n) if DELETIONS.contains(&n.name.as_str()) || is_deleted_run(n) => {}
            Child::Node(n) if heading && is_bold_style(n) => {}
            Child::Node(n) if INSERTIONS.contains(&n.name.as_str()) => {
                out.extend(shown_children(n, heading));
            }
            Child::Node(n) => out.push(Child::Node(shown(n, heading))),
            Child::Text(text) => out.push(Child::Text(text.clone())),
        }
    }
    out
}

/// A bold run style: `m:sty` `b` or `bi`.
fn is_bold_style(node: &Node) -> bool {
    node.name == "m:sty" && matches!(node.attr("m:val"), Some("b" | "bi"))
}

/// A run marked deleted in its properties.
fn is_deleted_run(node: &Node) -> bool {
    node.name == "m:r"
        && node
            .child("w:rPr")
            .is_some_and(|p| DELETIONS.iter().any(|name| p.child(name).is_some()))
}

/// The style (`m:sty`, or `nor`) of each character of the equation, in order: what tells
/// `\mathbf{F}` from `F` when their fingerprints are equal.
fn letter_styles(node: &Node) -> Vec<String> {
    let mut out = Vec::new();
    for run in node.descendants("m:r", &[]) {
        let properties = run.child("m:rPr");
        let style = properties
            .and_then(|p| p.child("m:sty"))
            .and_then(|sty| sty.attr("m:val"))
            .unwrap_or_else(|| {
                if properties.and_then(|p| p.child("m:nor")).is_some() {
                    "nor"
                } else {
                    ""
                }
            });
        for t in run.descendants("m:t", &[]) {
            let text = t.text();
            out.extend(
                text.chars()
                    .filter(|c| !c.is_whitespace())
                    .map(|_| style.to_owned()),
            );
        }
    }
    out
}

/// The LaTeX of each equation of an `m:oMath` or `m:oMathPara`, or its text when it
/// cannot be read, joined by spaces: a heading's text for its slug (LNK-01), or the
/// anchor text of a comment. No stored formula is used, so no state changes; bold is
/// left out, as in a heading.
pub(super) fn latex_text(node: &Node) -> String {
    equations_of(node)
        .into_iter()
        .filter_map(|equation| {
            let latex = math::to_latex(&shown(equation, true).to_xml()).ok();
            let text = latex.unwrap_or_else(|| math_text(equation).trim().to_owned());
            (!text.is_empty()).then_some(text)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The `m:oMath` elements of an `m:oMath` or `m:oMathPara`.
fn equations_of(node: &Node) -> Vec<&Node> {
    if node.name == "m:oMathPara" {
        node.descendants("m:oMath", &[])
    } else {
        vec![node]
    }
}

/// The text of math content, tracked deletions left out (WRD-01).
fn math_text(node: &Node) -> String {
    let mut text = String::new();
    for child in node.elements() {
        match child.name.as_str() {
            "m:t" | "w:t" => text.push_str(&child.text()),
            "w:del" | "w:moveFrom" => {}
            "m:d" => text.push_str(&delimited(child)),
            "m:nary" => {
                let operator = property(child, "m:naryPr", "m:chr").unwrap_or("∫");
                text.push_str(operator);
                text.push_str(&parts(child, &["m:sub", "m:sup", "m:e"]));
            }
            "m:rad" => {
                text.push_str(&parts(child, &["m:deg"]));
                text.push('√');
                text.push_str(&parts(child, &["m:e"]));
            }
            "m:f" => {
                let numerator = parts(child, &["m:num"]);
                let denominator = parts(child, &["m:den"]);
                // A fraction without a bar is a stack, such as a binomial coefficient.
                let bar = property(child, "m:fPr", "m:type") != Some("noBar");
                let between = if bar { "/" } else { " " };
                text.push_str(&format!("{numerator}{between}{denominator}"));
            }
            // A combining accent (default circumflex) lands on the last character of its base.
            "m:acc" => {
                text.push_str(&parts(child, &["m:e"]));
                text.push_str(property(child, "m:accPr", "m:chr").unwrap_or("\u{302}"));
            }
            "m:groupChr" => {
                text.push_str(&parts(child, &["m:e"]));
                text.push_str(property(child, "m:groupChrPr", "m:chr").unwrap_or("⏟"));
            }
            // An overline or an underline (the default), as a combining character.
            "m:bar" => {
                text.push_str(&parts(child, &["m:e"]));
                let top = property(child, "m:barPr", "m:pos") == Some("top");
                text.push(if top { '\u{305}' } else { '\u{332}' });
            }
            "m:m" => {
                let rows: Vec<String> = child
                    .elements()
                    .filter(|n| n.name == "m:mr")
                    .map(|row| joined(row, " "))
                    .collect();
                text.push_str(&rows.join(ROW_BREAK));
            }
            "m:eqArr" => text.push_str(&joined(child, ROW_BREAK)),
            _ => text.push_str(&math_text(child)),
        }
    }
    text
}

/// What stands between the rows of a matrix or an equation array.
const ROW_BREAK: &str = "; ";

/// The text of the `m:e` children of a node, apart by `separator`.
fn joined(node: &Node, separator: &str) -> String {
    let parts: Vec<String> = node
        .elements()
        .filter(|n| n.name == "m:e")
        .map(math_text)
        .collect();
    parts.join(separator)
}

/// A bracketed group: the opening character, the parts apart by the separator, the
/// closing character.
fn delimited(node: &Node) -> String {
    let char_of = |name, default| property(node, "m:dPr", name).unwrap_or(default);
    format!(
        "{}{}{}",
        char_of("m:begChr", "("),
        joined(node, char_of("m:sepChr", "|")),
        char_of("m:endChr", ")")
    )
}

/// The text of the named children of a structure, in that order.
fn parts(node: &Node, names: &[&str]) -> String {
    names
        .iter()
        .filter_map(|name| node.child(name))
        .map(math_text)
        .collect()
}

/// The `m:val` of a property of a structure; an empty value means no character.
fn property<'a>(node: &'a Node, container: &str, name: &str) -> Option<&'a str> {
    node.child(container)?.child(name)?.attr("m:val")
}
