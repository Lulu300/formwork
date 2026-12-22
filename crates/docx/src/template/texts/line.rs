//! One paragraph as the editor shows it, with tokens for what is no text, and its runs written
//! again after an edit.

use std::collections::HashMap;

use formwork_core::template_text::{Piece, literal, pieces};
use formwork_core::{Warning, message};

use super::field::{Fields, Splits};
use crate::template::checkbox::holds_boxes;
use crate::template::xml::{Edit, Element, is_checkbox, splice, text_element};

/// The texts between the tokens of a fixed text: one more than its tokens.
pub(super) fn gaps_of(text: &str) -> Vec<String> {
    let mut gaps = vec![String::new()];
    for piece in pieces(text).unwrap_or_default() {
        match piece {
            Piece::Text(text) => gaps.last_mut().expect("one gap").push_str(&text),
            Piece::Token(_) => gaps.push(String::new()),
        }
    }
    gaps
}

/// A paragraph read as a line of text and tokens.
pub(super) struct Line<'a> {
    items: Vec<Item<'a>>,
    /// The name of each token, in order.
    tokens: Vec<String>,
    /// The text between the tokens: one more than the tokens.
    pub(super) gaps: Vec<String>,
    /// The paragraph holds tracked changes (TPL-34).
    tracked: bool,
}

/// One piece of a paragraph's content, in document order.
struct Item<'a> {
    /// The element it comes from: a run child, or an element of the paragraph.
    element: &'a Element,
    /// The run it is a child of.
    run: Option<&'a Element>,
    /// How many tokens come before it: the gap a text item belongs to.
    gap: usize,
    what: What<'a>,
}

/// What an [`Item`] is.
enum What<'a> {
    /// Text: `\t` for a tab, `\n` for a line break.
    Text(String),
    /// A piece of the token with this index, kept as it is.
    Token(usize),
    /// A piece of the token with this index that is text in a run: a `text:` place or a
    /// legacy box.
    TokenText(usize, String),
    /// A bookmark, comment range or proofing mark, which holds no text.
    Marker(Marker),
    /// The start of an element whose content is walked (a link, the control of a
    /// checkbox group), with the element that holds that content.
    Open(&'a Element),
    /// The end of such an element.
    Close(&'a Element),
    /// The start or end of a tracked insertion, whose content stays once it is accepted.
    Unwrap,
    /// What a line does not show: deleted text, a cached page break, an empty run.
    Hidden,
}

/// Where a [`What::Marker`] goes when the text around it is replaced (TPL-31).
#[derive(Clone, Copy)]
enum Marker {
    /// The start of a range: before the new text.
    Start,
    /// A proofing mark: dropped from a paragraph that is rewritten.
    Proof,
    /// Anything else: after the new text.
    Other,
}

impl What<'_> {
    /// The token the item is a piece of.
    fn token(&self) -> Option<usize> {
        match self {
            Self::Token(t) | Self::TokenText(t, _) => Some(*t),
            _ => None,
        }
    }
}

/// Reads a paragraph into a [`Line`].
pub(super) struct Walker<'a, 'f> {
    xml: &'f str,
    fields: &'f Fields<'f>,
    splits: Splits,
    line: Line<'a>,
    /// The run being read.
    run: Option<&'a Element>,
    /// The complex field being read: its token, its nesting depth and its code.
    field: Option<(usize, usize, String)>,
    /// The token of each split ([`splits`](super::field::splits)), by its id.
    split_tokens: HashMap<usize, usize>,
}

impl<'a, 'f> Walker<'a, 'f> {
    pub(super) fn new(xml: &'f str, fields: &'f Fields<'f>, splits: Splits) -> Self {
        Self {
            xml,
            fields,
            splits,
            line: Line {
                items: Vec::new(),
                tokens: Vec::new(),
                gaps: Vec::new(),
                tracked: false,
            },
            run: None,
            field: None,
            split_tokens: HashMap::new(),
        }
    }

    pub(super) fn walk(mut self, paragraph: &'a Element) -> Line<'a> {
        for child in &paragraph.children {
            if child.name == "w:pPr" {
                let changed = child.child("w:pPrChange").is_some()
                    || child
                        .child("w:rPr")
                        .is_some_and(|rpr| changes(rpr).next().is_some());
                self.line.tracked |= changed;
            } else {
                self.inline(child);
            }
        }
        if let Some((t, _, instr)) = self.field.take() {
            self.line.tokens[t] = self.fields.field(&instr);
        }
        let mut gaps = vec![String::new(); self.line.tokens.len() + 1];
        for item in &self.line.items {
            if let What::Text(text) = &item.what {
                gaps[item.gap].push_str(text);
            }
        }
        self.line.gaps = gaps;
        self.line
    }

    fn push(&mut self, element: &'a Element, what: What<'a>) {
        self.line.items.push(Item {
            element,
            run: self.run,
            gap: self.line.tokens.len(),
            what,
        });
    }

    /// A new token named `name`, with its first piece `element`.
    fn token(&mut self, element: &'a Element, name: impl Into<String>) {
        self.line.tokens.push(name.into());
        let t = self.line.tokens.len() - 1;
        self.push(element, What::Token(t));
    }

    /// An element of the paragraph, or of an element whose content is walked.
    fn inline(&mut self, e: &'a Element) {
        if let Some((t, ..)) = self.field
            && e.name != "w:r"
        {
            self.push(e, What::Token(t));
            return;
        }
        match e.name.as_str() {
            "w:r" => {
                let before = self.line.items.len();
                self.run = Some(e);
                for child in &e.children {
                    self.run_child(child);
                }
                if self.line.items.len() == before {
                    self.push(e, What::Hidden);
                }
                self.run = None;
            }
            "w:ins" | "w:moveTo" => {
                self.line.tracked = true;
                self.push(e, What::Unwrap);
                for child in &e.children {
                    self.inline(child);
                }
                self.push(e, What::Unwrap);
            }
            "w:del" | "w:moveFrom" => {
                self.line.tracked = true;
                self.push(e, What::Hidden);
            }
            "w:sdt" => self.control(e),
            "w:fldSimple" => {
                let instr = e.attr(self.xml, "w:instr").unwrap_or_default();
                let name = self.fields.field(&instr);
                self.token(e, name);
            }
            "m:oMath" | "m:oMathPara" => self.token(e, "equation"),
            "w:bookmarkStart"
            | "w:commentRangeStart"
            | "w:permStart"
            | "w:moveFromRangeStart"
            | "w:moveToRangeStart" => {
                self.push(e, What::Marker(Marker::Start));
            }
            "w:proofErr" => self.push(e, What::Marker(Marker::Proof)),
            _ if e.children.is_empty() => self.push(e, What::Marker(Marker::Other)),
            _ => self.wrap(e, e),
        }
    }

    /// An element whose `content` is walked between its start and end.
    fn wrap(&mut self, e: &'a Element, content: &'a Element) {
        self.push(e, What::Open(content));
        for child in &content.children {
            self.inline(child);
        }
        self.push(e, What::Close(content));
    }

    /// An inline content control: a checkbox and any control holding text are tokens;
    /// the control of a checkbox group shows its boxes and labels (TPL-35).
    fn control(&mut self, sdt: &'a Element) {
        if is_checkbox(sdt) {
            return self.token(sdt, "checkbox");
        }
        match sdt.child("w:sdtContent") {
            Some(content) if holds_boxes(sdt, self.xml) => self.wrap(sdt, content),
            _ => {
                let name = self.fields.control(sdt, self.xml);
                self.token(sdt, name);
            }
        }
    }

    fn run_child(&mut self, c: &'a Element) {
        match c.name.as_str() {
            "w:rPr" => self.line.tracked |= c.child("w:rPrChange").is_some(),
            "w:fldChar" => self.field_char(c),
            _ if self.field.is_some() => {
                let Some((t, depth, instr)) = &mut self.field else {
                    return;
                };
                if c.name == "w:instrText" && *depth == 1 {
                    instr.push_str(&c.text(self.xml));
                }
                let t = *t;
                self.push(c, What::Token(t));
            }
            "w:t" => self.text(c),
            "w:tab" => self.push(c, What::Text("\t".into())),
            "w:cr" => self.push(c, What::Text("\n".into())),
            "w:br" => match c.attr(self.xml, "w:type").as_deref() {
                None | Some("textWrapping") => self.push(c, What::Text("\n".into())),
                Some(_) => self.token(c, "break"),
            },
            "w:lastRenderedPageBreak" | "w:softHyphen" | "w:delText" | "w:delInstrText" => {
                self.push(c, What::Hidden);
            }
            "w:drawing" | "w:pict" | "w:object" | "mc:AlternateContent" => {
                self.token(c, "picture");
            }
            "w:footnoteReference"
            | "w:endnoteReference"
            | "w:commentReference"
            | "w:footnoteRef"
            | "w:endnoteRef"
            | "w:annotationRef" => self.token(c, "note"),
            "w:ptab" => self.token(c, "tab"),
            _ => self.token(c, "symbol"),
        }
    }

    /// A `w:fldChar`: the begin, separator or end of a complex field, one token.
    fn field_char(&mut self, c: &'a Element) {
        let kind = c.attr(self.xml, "w:fldCharType");
        let Some((t, depth, instr)) = &mut self.field else {
            self.token(
                c,
                if kind.as_deref() == Some("begin") {
                    ""
                } else {
                    "field"
                },
            );
            if kind.as_deref() == Some("begin") {
                self.field = Some((self.line.tokens.len() - 1, 1, String::new()));
            }
            return;
        };
        let t = *t;
        match kind.as_deref() {
            Some("begin") => *depth += 1,
            Some("end") => {
                *depth -= 1;
                if *depth == 0 {
                    self.line.tokens[t] = self.fields.field(instr);
                    self.field = None;
                }
            }
            _ => {}
        }
        self.push(c, What::Token(t));
    }

    /// A `w:t`: text, cut where a `text:` place or a legacy box sits in it.
    fn text(&mut self, c: &'a Element) {
        let text = c.text(self.xml);
        let Some(cuts) = self.splits.remove(&c.span.start) else {
            return self.push(c, What::Text(text));
        };
        let mut at = 0;
        for (cut, id, name) in cuts {
            if cut.start > at {
                self.push(c, What::Text(text[at..cut.start].to_owned()));
            }
            let t = match self.split_tokens.get(&id) {
                Some(&t) => t,
                None => {
                    self.line.tokens.push(name);
                    let t = self.line.tokens.len() - 1;
                    self.split_tokens.insert(id, t);
                    t
                }
            };
            self.push(c, What::TokenText(t, text[cut.clone()].to_owned()));
            at = cut.end;
        }
        if at < text.len() {
            self.push(c, What::Text(text[at..].to_owned()));
        }
    }
}

/// The tracked change elements that accepting the changes of a paragraph drops from its
/// properties and from the properties of its runs (TPL-34).
const CHANGES: [&str; 6] = [
    "w:rPrChange",
    "w:pPrChange",
    "w:ins",
    "w:del",
    "w:moveFrom",
    "w:moveTo",
];

/// The tracked change children of a properties element.
fn changes(properties: &Element) -> impl Iterator<Item = &Element> {
    properties
        .children
        .iter()
        .filter(|c| CHANGES.contains(&c.name.as_str()))
}

/// The raw XML of `element` without the `removed` elements inside it.
fn strip<'e>(xml: &str, element: &Element, removed: impl Iterator<Item = &'e Element>) -> String {
    let base = element.span.start;
    let edits = removed
        .map(|e| (e.span.start - base..e.span.end - base, String::new()))
        .collect();
    splice(element.raw(xml), edits)
}

/// The run properties `rpr` without their tracked changes; empty without any.
fn clean_rpr(xml: &str, rpr: Option<&Element>) -> String {
    rpr.map_or_else(String::new, |rpr| strip(xml, rpr, changes(rpr)))
}

/// A run with the look `rpr` showing `text`, `\t` and `\n` as a tab and a line break.
fn run_xml(rpr: &str, text: &str) -> String {
    let mut content = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            content.push_str("<w:br/>");
        }
        for (j, piece) in line.split('\t').enumerate() {
            if j > 0 {
                content.push_str("<w:tab/>");
            }
            if !piece.is_empty() {
                content.push_str(&text_element(piece));
            }
        }
    }
    format!("<w:r>{rpr}{content}</w:r>")
}

impl Line<'_> {
    /// The line as listed: its text with `{…}` tokens, braces of the text doubled.
    pub(super) fn text(&self) -> String {
        let mut out = literal(&self.gaps[0]);
        for (token, gap) in self.tokens.iter().zip(&self.gaps[1..]) {
            out.push_str(&format!("{{{token}}}{}", literal(gap)));
        }
        out
    }

    /// Whether the line holds text other than spaces: only such lines are listed.
    pub(super) fn has_text(&self) -> bool {
        self.gaps.iter().any(|gap| !gap.trim().is_empty())
    }

    /// The edits of `xml` that write the texts `gaps` between the tokens of `paragraph`,
    /// this line: the runs of each changed text are replaced by one run in the look of the
    /// first, else of the nearest text before it, else of the paragraph mark (TPL-31), and
    /// the paragraph's tracked changes are accepted (TPL-34). Warnings name `id`.
    pub(super) fn rewrite(
        &self,
        xml: &str,
        paragraph: &Element,
        gaps: &[String],
        id: &str,
        warnings: &mut Vec<Warning>,
    ) -> Vec<Edit> {
        let changed: Vec<bool> = gaps.iter().zip(&self.gaps).map(|(a, b)| a != b).collect();
        let mark = paragraph.child("w:pPr").and_then(|pr| pr.child("w:rPr"));
        let mut plan = Plan {
            gaps,
            changed: &changed,
            emit_at: vec![None; self.items.len()],
            at_end: Vec::new(),
            skipped: vec![false; self.items.len()],
            before: vec![Vec::new(); gaps.len()],
            after: vec![Vec::new(); gaps.len()],
            looks: vec![String::new(); gaps.len()],
        };
        let mut mixed = false;
        for g in (0..gaps.len()).filter(|&g| changed[g]) {
            let texts: Vec<usize> = (0..self.items.len())
                .filter(|&k| self.items[k].gap == g && matches!(self.items[k].what, What::Text(_)))
                .collect();
            let look = |k: usize| clean_rpr(xml, self.items[k].run.and_then(|r| r.child("w:rPr")));
            if let (Some(&first), Some(&last)) = (texts.first(), texts.last()) {
                plan.emit_at[first] = Some(g);
                plan.looks[g] = look(first);
                mixed |= texts.iter().any(|&k| look(k) != plan.looks[g]);
                for k in first..=last {
                    match self.items[k].what {
                        What::Marker(Marker::Start) => plan.before[g].push(k),
                        What::Marker(Marker::Other) => plan.after[g].push(k),
                        _ => continue,
                    }
                    plan.skipped[k] = true;
                }
                continue;
            }
            // A text where there was none goes just before the token that ends it.
            let at = self
                .items
                .iter()
                .position(|item| item.what.token() == Some(g));
            match at {
                Some(k) => plan.emit_at[k] = Some(g),
                None => plan.at_end.push(g),
            }
            let end = at.unwrap_or(self.items.len());
            let nearest = (0..end)
                .rev()
                .find(|&k| matches!(self.items[k].what, What::Text(_)));
            plan.looks[g] = match nearest {
                Some(k) => look(k),
                None => clean_rpr(xml, mark),
            };
        }
        if mixed {
            warnings.push(Warning::new(message::tpl_31_look(id)));
        }
        if self.tracked {
            warnings.push(Warning::new(message::tpl_34_accepted(id)));
        }
        let mut out = String::new();
        let mut k = 0;
        while k < self.items.len() {
            let Some(run) = self.items[k].run else {
                self.piece(xml, &plan, k, &mut out);
                k += 1;
                continue;
            };
            let end = k + self.items[k..]
                .iter()
                .take_while(|item| item.run.is_some_and(|r| std::ptr::eq(r, run)))
                .count();
            let touched = (k..end).any(|i| {
                plan.emit_at[i].is_some()
                    || matches!(self.items[i].what, What::Text(_) if changed[self.items[i].gap])
            });
            if touched {
                for i in k..end {
                    self.piece(xml, &plan, i, &mut out);
                }
            } else {
                let rpr = run.child("w:rPr").into_iter();
                out.push_str(&strip(xml, run, rpr.flat_map(changes)));
            }
            k = end;
        }
        for &g in &plan.at_end {
            self.emit(xml, &plan, g, &mut out);
        }
        let properties = paragraph.child("w:pPr");
        let start = properties.map_or(paragraph.inner.start, |pr| pr.span.end);
        let mut edits = vec![(start..paragraph.inner.end, out)];
        if let (true, Some(pr)) = (self.tracked, properties) {
            let inner = pr.child("w:rPr").into_iter().flat_map(changes);
            edits.push((pr.span.clone(), strip(xml, pr, changes(pr).chain(inner))));
        }
        edits
    }

    /// Writes the item `k` of a paragraph being rewritten as `plan` says.
    fn piece(&self, xml: &str, plan: &Plan, k: usize, out: &mut String) {
        if let Some(g) = plan.emit_at[k] {
            self.emit(xml, plan, g, out);
        }
        let item = &self.items[k];
        let look = || clean_rpr(xml, item.run.and_then(|r| r.child("w:rPr")));
        match &item.what {
            What::Text(_) if plan.changed[item.gap] => {}
            What::Text(text) | What::TokenText(_, text) => out.push_str(&run_xml(&look(), text)),
            What::Token(_) => match item.run {
                Some(_) => out.push_str(&format!("<w:r>{}{}</w:r>", look(), item.element.raw(xml))),
                None => out.push_str(item.element.raw(xml)),
            },
            // Proofing marks name errors in the old text; Word finds them again.
            What::Marker(Marker::Proof) => {}
            What::Marker(_) if plan.skipped[k] => {}
            What::Marker(_) => out.push_str(item.element.raw(xml)),
            What::Open(content) => out.push_str(&xml[item.element.span.start..content.inner.start]),
            What::Close(content) => out.push_str(&xml[content.inner.end..item.element.span.end]),
            What::Unwrap | What::Hidden => {}
        }
    }

    /// Writes the new text of gap `g`, with the markers that were inside the old one.
    fn emit(&self, xml: &str, plan: &Plan, g: usize, out: &mut String) {
        for &k in &plan.before[g] {
            out.push_str(self.items[k].element.raw(xml));
        }
        if !plan.gaps[g].is_empty() {
            out.push_str(&run_xml(&plan.looks[g], &plan.gaps[g]));
        }
        for &k in &plan.after[g] {
            out.push_str(self.items[k].element.raw(xml));
        }
    }
}

/// How [`Line::rewrite`] writes a paragraph.
struct Plan<'g> {
    /// The new text of each gap.
    gaps: &'g [String],
    /// Whether each gap changes.
    changed: &'g [bool],
    /// The gap whose new text is written just before each item.
    emit_at: Vec<Option<usize>>,
    /// The gaps whose new text ends the paragraph.
    at_end: Vec<usize>,
    /// The markers written with the new text instead of where they are.
    skipped: Vec<bool>,
    /// The markers written before the new text of each gap.
    before: Vec<Vec<usize>>,
    /// The markers written after it.
    after: Vec<Vec<usize>>,
    /// The run properties of the new text of each gap.
    looks: Vec<String>,
}
