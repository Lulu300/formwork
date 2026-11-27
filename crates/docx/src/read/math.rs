//! Word equations → LaTeX (MTH-02, MTH-05), or plain text when they cannot be read
//! (MTH-03).
//!
//! The body is read with a placeholder for each equation. Once it is read, the
//! equations are aligned with the formulas stored at MD → DOCX by longest common
//! subsequence of their fingerprints, letter styles breaking ties: an aligned equation is
//! unchanged in Word and gives back its stored LaTeX, even after a copy and paste, a swap
//! or an edit elsewhere. Any other one (edited or added in Word, or from a file without
//! stored formulas) is converted, then checked by converting its LaTeX again: the same
//! fingerprint means nothing was lost; otherwise a warning asks to check it. A formula
//! refused at MD → DOCX was written as code in a bookmark; that code, unchanged, reads
//! back as the formula.
//!
//! For the text fallback, Word keeps some glyphs outside the text of an equation's runs:
//! brackets in `m:d`, the operator of `m:nary`, the radical sign of `m:rad`, the bar of
//! `m:f`, accents, group characters and bars. They are written back here, with the OMML
//! defaults Word leaves out. Matrix cells and equation rows are set apart.

use formwork_core::metadata::Equation as Stored;
use formwork_core::warning::Location;
use formwork_core::{Warning, message};

use super::Reader;
use super::inline::symbol;
use super::xml::{Child, Node};
use crate::math::{self, Display};
use crate::model::{Block, Inline};

/// What one Word equation reads as while the body is read.
pub(super) enum Equation {
    /// An equation outside the TOC, by its index in the equations found: what it reads
    /// as is settled once the whole body is read.
    Pending(usize),
    /// Plain text: a TOC copy of a heading equation.
    Text(String),
}

/// An equation found in the body, outside the TOC, in document order.
pub(super) struct Found {
    /// The equation as it shows ([`shown`]), as OMML.
    omml: String,
    fingerprint: String,
    /// The style of each character ([`letter_styles`]).
    styles: Vec<String>,
    /// It holds tracked changes: it counts as edited.
    revised: bool,
    /// Its Word text, for the text fallback and the warnings.
    text: String,
    location: Option<Location>,
}

/// What a found equation reads as, once settled.
enum Settled {
    Latex(String),
    Text(String),
}

/// Tracked changes that add or remove content (WRD-01).
const INSERTIONS: [&str; 2] = ["w:ins", "w:moveTo"];
const DELETIONS: [&str; 2] = ["w:del", "w:moveFrom"];

/// The first character of a placeholder, which no LaTeX holds (`omml_to_latex` refuses it).
const PLACEHOLDER: char = '\u{0}';

/// The most cells of the alignment table; longer lists are paired in one forward walk.
const MAX_ALIGNMENT_CELLS: usize = 4_000_000;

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
            let shown = shown(equation, self.in_heading);
            let omml = shown.to_xml();
            self.found.push(Found {
                fingerprint: math::fingerprint(&omml),
                styles: letter_styles(&shown),
                revised: has_revisions(equation),
                omml,
                text,
                location: self.location.clone(),
            });
            out.push(Equation::Pending(self.found.len() - 1));
        }
        out
    }

    /// Settles the equations of the body read (MTH-02, MTH-03, MTH-05): each placeholder
    /// becomes the stored LaTeX of its aligned formula, or its checked conversion, or its
    /// text. Then the code of refused formulas from files without code marks reads back
    /// as math, in document order.
    pub(super) fn settle_equations(&mut self, blocks: &mut [Block]) {
        let stored = self.metadata.map_or(&[][..], |m| m.equations.as_slice());
        let pairs = align(&self.found, stored);
        let settled: Vec<Settled> = std::mem::take(&mut self.found)
            .into_iter()
            .zip(pairs)
            .map(|(found, pair)| match pair {
                Some(index) => Settled::Latex(stored[index].latex.clone()),
                None => self.convert(found),
            })
            .collect();
        // Files written before code marks: refused formulas found again by their text.
        let unmarked = stored.iter().any(|e| e.refused && e.code.is_none());
        let mut next = 0;
        let mut take_legacy = |code: &str| -> bool {
            let found = stored
                .iter()
                .enumerate()
                .skip(next)
                .find(|(_, e)| e.refused && e.code.is_none() && e.latex == code);
            found.is_some_and(|(i, _)| {
                next = i + 1;
                true
            })
        };
        each_spot(blocks, &mut |spot| match spot {
            Spot::Block(block) => match block {
                Block::Math(latex) => {
                    if let Some(settled) = placeholder(latex).map(|k| &settled[k]) {
                        *block = match settled {
                            Settled::Latex(latex) => Block::Math(latex.clone()),
                            Settled::Text(text) => Block::CodeBlock {
                                language: Some("math".to_owned()),
                                code: text.clone(),
                            },
                        };
                    }
                }
                Block::CodeBlock { language, code }
                    if unmarked && language.as_deref() == Some("latex") && take_legacy(code) =>
                {
                    *block = Block::Math(std::mem::take(code));
                }
                _ => {}
            },
            Spot::Inline(inline) => match inline {
                Inline::Math(latex) => {
                    if let Some(settled) = placeholder(latex).map(|k| &settled[k]) {
                        *inline = match settled {
                            Settled::Latex(latex) => Inline::Math(latex.clone()),
                            Settled::Text(text) => Inline::Code(text.clone()),
                        };
                    }
                }
                Inline::Code(code) if unmarked && take_legacy(code) => {
                    *inline = Inline::Math(std::mem::take(code));
                }
                _ => {}
            },
        });
        self.warn_equations();
    }

    /// An equation with no stored formula: its checked LaTeX (MTH-05), or its text when
    /// it cannot be converted (MTH-03). Empty LaTeX would write `$$`, which is no formula:
    /// the text is kept instead.
    fn convert(&mut self, found: Found) -> Settled {
        let Some(latex) = math::to_latex(&found.omml).ok().filter(|l| !l.is_empty()) else {
            self.equations += 1;
            if self.first_equation.is_none() {
                self.first_equation = Some((found.text.clone(), found.location));
            }
            return Settled::Text(found.text);
        };
        let again = math::to_omml(&latex, Display::Inline).map(|omml| math::fingerprint(&omml));
        if found.fingerprint.is_empty() || again.as_deref() != Ok(found.fingerprint.as_str()) {
            let mut warning = Warning::new(message::mth_05_unchecked(found.text, latex.clone()));
            if let Some(location) = found.location {
                warning = warning.at(location);
            }
            self.warnings.push(warning);
        }
        Settled::Latex(latex)
    }

    /// The stored formula a refused formula's code reads back as: the entry whose code
    /// mark is `mark` (a bookmark name), when the code is still its LaTeX (MTH-02).
    pub(super) fn refused_formula(&self, mark: &str, code: &str) -> Option<String> {
        self.metadata?
            .equations
            .iter()
            .find(|e| e.refused && e.code.as_deref() == Some(mark) && e.latex == code)
            .map(|e| e.latex.clone())
    }
}

/// The placeholder of the found equation `index`, as the body holds it until it is
/// settled.
pub(super) fn placeholder_of(index: usize) -> String {
    format!("{PLACEHOLDER}{index}")
}

/// The index of the found equation a placeholder stands for.
fn placeholder(latex: &str) -> Option<usize> {
    latex.strip_prefix(PLACEHOLDER)?.parse().ok()
}

/// Pairs each found equation with a stored formula (MTH-02): the longest common
/// subsequence of their fingerprints, with the most equal letter styles among the
/// longest ones. An equation with tracked changes or an empty fingerprint, and a refused
/// formula, take no part. Very long lists are paired in one forward walk instead.
fn align(found: &[Found], stored: &[Stored]) -> Vec<Option<usize>> {
    let mut pairs = vec![None; found.len()];
    let a: Vec<usize> = (0..found.len())
        .filter(|&i| !found[i].revised && !found[i].fingerprint.is_empty())
        .collect();
    let b: Vec<usize> = (0..stored.len())
        .filter(|&j| !stored[j].refused && !stored[j].fingerprint.is_empty())
        .collect();
    let same = |i: usize, j: usize| found[a[i]].fingerprint == stored[b[j]].fingerprint;
    if (a.len() + 1).saturating_mul(b.len() + 1) > MAX_ALIGNMENT_CELLS {
        let mut j = 0;
        for i in 0..a.len() {
            if let Some(k) = (j..b.len()).find(|&k| same(i, k)) {
                pairs[a[i]] = Some(b[k]);
                j = k + 1;
            }
        }
        return pairs;
    }
    // The letter styles of a stored formula, worked out only when needed.
    let mut styles: Vec<Option<Vec<String>>> = vec![None; b.len()];
    let mut style_of = |j: usize| -> Vec<String> {
        styles[j]
            .get_or_insert_with(|| stored_styles(&stored[b[j]].latex))
            .clone()
    };
    // best[i][j]: (pairs, pairs with equal styles) for a[i..] and b[j..].
    let width = b.len() + 1;
    let mut best = vec![(0_u32, 0_u32); (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            let mut score = best[(i + 1) * width + j].max(best[i * width + j + 1]);
            if same(i, j) {
                let (count, styled) = best[(i + 1) * width + j + 1];
                let equal = u32::from(found[a[i]].styles == style_of(j));
                score = score.max((count + 1, styled + equal));
            }
            best[i * width + j] = score;
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let here = best[i * width + j];
        if same(i, j) {
            let (count, styled) = best[(i + 1) * width + j + 1];
            let equal = u32::from(found[a[i]].styles == style_of(j));
            if (count + 1, styled + equal) == here {
                pairs[a[i]] = Some(b[j]);
                i += 1;
                j += 1;
                continue;
            }
        }
        if best[(i + 1) * width + j] == here {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

/// The letter styles of the equation Formwork writes for a stored formula.
fn stored_styles(latex: &str) -> Vec<String> {
    math::to_omml(latex, Display::Inline)
        .ok()
        .and_then(|omml| super::xml::parse(&omml).ok())
        .map(|nodes| letter_styles(&Node::wrapping(&nodes)))
        .unwrap_or_default()
}

/// A block or an inline of the body, for [`each_spot`].
enum Spot<'a> {
    Block(&'a mut Block),
    Inline(&'a mut Inline),
}

/// Calls `f` on every block and inline of `blocks`, in document order, a block or an
/// inline before what it holds (footnotes at their reference).
fn each_spot(blocks: &mut [Block], f: &mut dyn FnMut(Spot<'_>)) {
    for block in blocks {
        f(Spot::Block(block));
        match block {
            Block::Heading { content, .. } | Block::Paragraph(content) => each_inline(content, f),
            Block::Quote(content) | Block::Alert { content, .. } => each_spot(content, f),
            Block::List(list) => {
                for item in &mut list.items {
                    each_spot(&mut item.content, f);
                }
            }
            Block::Table(table) => {
                for cell in table
                    .header
                    .iter_mut()
                    .chain(table.rows.iter_mut().flatten())
                {
                    each_inline(cell, f);
                }
            }
            _ => {}
        }
    }
}

fn each_inline(inlines: &mut [Inline], f: &mut dyn FnMut(Spot<'_>)) {
    for inline in inlines {
        f(Spot::Inline(inline));
        match inline {
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => each_inline(content, f),
            Inline::Footnote(blocks) => each_spot(blocks, f),
            _ => {}
        }
    }
}

/// Whether tracked changes add or remove content inside the equation (WRD-01).
fn has_revisions(node: &Node) -> bool {
    INSERTIONS
        .iter()
        .chain(&DELETIONS)
        .any(|name| !node.descendants(name, &[]).is_empty())
}

/// The equation as it shows: its tracked changes accepted (deletions left out, a
/// structure Word marks deleted included, insertions kept as plain content), and in a
/// heading (`heading`) without the bold style that Word gives every equation of a bold
/// paragraph (MTH-02).
fn shown(node: &Node, heading: bool) -> Node {
    node.with_children(shown_children(node, heading))
}

fn shown_children(node: &Node, heading: bool) -> Vec<Child> {
    let mut out = Vec::new();
    for child in &node.children {
        match child {
            Child::Node(n) if is_deleted(n) => {}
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

/// Whether Word tracks the element as deleted: a deletion mark (`w:del`, `w:moveFrom`),
/// a run marked deleted in its properties, or a structure whose control properties are
/// (`m:accPr/m:ctrlPr/w:del`).
fn is_deleted(node: &Node) -> bool {
    let marked = |properties: Option<&Node>| {
        properties.is_some_and(|p| DELETIONS.iter().any(|name| p.child(name).is_some()))
    };
    DELETIONS.contains(&node.name.as_str())
        || (node.name == "m:r" && marked(node.child("w:rPr")))
        || (node.name.starts_with("m:")
            && marked(
                node.child(&format!("{}Pr", node.name))
                    .and_then(|pr| pr.child("m:ctrlPr")),
            ))
}

/// A bold run style: `m:sty` `b` or `bi`.
fn is_bold_style(node: &Node) -> bool {
    node.name == "m:sty" && matches!(node.attr("m:val"), Some("b" | "bi"))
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
            // A symbol-font character with no Unicode form still shows it was there.
            "w:sym" => text.push(symbol(child).unwrap_or(char::REPLACEMENT_CHARACTER)),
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
