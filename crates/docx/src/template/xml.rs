//! A light tree of element spans over a WordprocessingML part, so template edits
//! splice the original text and leave everything else byte for byte.

mod control;
mod paragraph;
#[cfg(test)]
mod tests;

pub(crate) use self::control::{
    ControlKind, control_alias, control_mark, control_name, is_checkbox, is_container, marked_key,
    show_in_control, shows_placeholder, split_index,
};
pub(crate) use self::paragraph::{Paragraph, paragraphs};
pub(crate) use formwork_core::edit::{Edit, splice};

use std::collections::BTreeSet;
use std::ops::Range;

use formwork_core::Error;
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::events::attributes::Attributes;

use crate::read::xml::check_depth;
use crate::write::xml::esc;

/// Character standing for a checkbox content control in [`Paragraph::text`].
pub(crate) const CONTROL_MARK: char = '\u{FFFC}';

/// What starts the tag of a content control, or the text between `{{` and `}}`, that marks
/// a field for Formwork: `formwork:<key>` (TPL-27).
pub(crate) const MARK_PREFIX: &str = "formwork:";

/// One element of a part: its qualified name, byte spans and child elements.
#[derive(Debug)]
pub(crate) struct Element {
    /// Qualified name, e.g. `w:p`. Empty for the document root.
    pub name: String,
    /// The whole element, tags included.
    pub span: Range<usize>,
    /// The content between the start and end tags; empty for `<x/>`.
    pub inner: Range<usize>,
    /// Child elements, in order.
    pub children: Vec<Element>,
}

/// New text for a byte range of a [`Paragraph::text`].
pub(crate) type Replacement = (Range<usize>, String);

/// Parses a part into its element tree. The root is a synthetic element that spans the text.
pub(crate) fn parse(xml: &str) -> Result<Element, Error> {
    parse_outside(xml, xml.len()..xml.len())
}

/// Parses a part into its element tree, leaving out the elements in `skip`: whole sibling
/// elements, such as the body a conversion wrote, that the caller does not need to look
/// into. The tree keeps the spans of the text, so edits splice `xml` as usual.
pub(crate) fn parse_outside(xml: &str, skip: Range<usize>) -> Result<Element, Error> {
    let mut stack = vec![Element {
        name: String::new(),
        span: 0..xml.len(),
        inner: 0..xml.len(),
        children: Vec::new(),
    }];
    for (from, to) in [(0, skip.start), (skip.end, xml.len())] {
        let mut reader = Reader::from_str(&xml[from..to]);
        // The second piece closes elements the first one opened; the names are checked below.
        reader.config_mut().allow_unmatched_ends = from > 0;
        loop {
            let before = from + position(&reader);
            let event = reader
                .read_event()
                .map_err(|e| Error::Docx(format!("invalid XML: {e}")))?;
            let after = from + position(&reader);
            match event {
                Event::Start(e) => {
                    stack.push(Element {
                        name: e.name().as_ref().to_owned(),
                        span: before..after,
                        inner: after..after,
                        children: Vec::new(),
                    });
                    // The root of the tree is no element of the part.
                    check_depth(stack.len() - 1)?;
                }
                Event::Empty(e) => {
                    let element = Element {
                        name: e.name().as_ref().to_owned(),
                        span: before..after,
                        inner: after..after,
                        children: Vec::new(),
                    };
                    last(&mut stack)?.children.push(element);
                }
                Event::End(e) => {
                    let mut element = stack
                        .pop()
                        .filter(|open| !stack.is_empty() && open.name == e.name().as_ref())
                        .ok_or_else(|| Error::Docx("invalid XML: unexpected closing tag".into()))?;
                    element.inner.end = before;
                    element.span.end = after;
                    last(&mut stack)?.children.push(element);
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    match (stack.pop(), stack.is_empty()) {
        (Some(root), true) => Ok(root),
        _ => Err(Error::Docx("invalid XML: unclosed element".into())),
    }
}

fn position(reader: &Reader<&[u8]>) -> usize {
    usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX)
}

fn last(stack: &mut [Element]) -> Result<&mut Element, Error> {
    stack
        .last_mut()
        .ok_or_else(|| Error::Docx("invalid XML: unbalanced tags".into()))
}

impl Element {
    /// The first child with this name.
    pub(crate) fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.name == name)
    }

    /// The children with this name.
    pub(crate) fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Every element below this one, in document order.
    pub(crate) fn descendants(&self) -> Vec<&Element> {
        let mut out = Vec::new();
        let mut stack: Vec<&Element> = self.children.iter().rev().collect();
        while let Some(element) = stack.pop() {
            out.push(element);
            stack.extend(element.children.iter().rev());
        }
        out
    }

    /// The first element below this one with this name.
    pub(crate) fn find(&self, name: &str) -> Option<&Element> {
        self.descendants().into_iter().find(|e| e.name == name)
    }

    /// The deepest element with this name that contains the byte `at`, this one included.
    pub(crate) fn enclosing<'a>(&'a self, name: &str, at: usize) -> Option<&'a Element> {
        let inner = self
            .children
            .iter()
            .find(|c| c.span.contains(&at))
            .and_then(|c| c.enclosing(name, at));
        inner.or_else(|| (self.name == name && self.span.contains(&at)).then_some(self))
    }

    /// Unescaped value of the attribute with this qualified name, e.g. `w:val`.
    pub(crate) fn attr(&self, xml: &str, key: &str) -> Option<String> {
        self.attributes(xml)
            .flatten()
            .find(|a| a.key.as_ref() == key)
            .and_then(|a| unescape(&a.value).ok().map(|v| v.into_owned()))
    }

    /// The attributes of the start tag, read where they are.
    fn attributes<'x>(&self, xml: &'x str) -> Attributes<'x> {
        let tag = &xml[self.span.start..self.inner.start];
        let tag = tag.strip_prefix('<').unwrap_or(tag);
        let tag = tag.strip_suffix('>').unwrap_or(tag);
        let tag = tag.strip_suffix('/').unwrap_or(tag);
        Attributes::new(tag, self.name.len())
    }

    /// `w:val` of the child with this name, e.g. the tag of `w:sdtPr`.
    pub(crate) fn child_val(&self, xml: &str, name: &str) -> Option<String> {
        self.child(name)?.attr(xml, "w:val")
    }

    /// Unescaped text content, for leaf elements such as `w:t` or `w:instrText`.
    pub(crate) fn text(&self, xml: &str) -> String {
        let raw = &xml[self.inner.clone()];
        unescape(raw).map_or_else(|_| raw.to_owned(), |t| t.into_owned())
    }

    /// The raw XML of the element.
    pub(crate) fn raw<'a>(&self, xml: &'a str) -> &'a str {
        &xml[self.span.clone()]
    }

    /// The text of every `w:t` below this element, joined.
    pub(crate) fn plain_text(&self, xml: &str) -> String {
        self.descendants()
            .into_iter()
            .filter(|e| e.name == "w:t")
            .map(|e| e.text(xml))
            .collect()
    }

    /// [`plain_text`](Self::plain_text) with each line break a `\n` (TPL-41).
    pub(crate) fn text_with_breaks(&self, xml: &str) -> String {
        self.descendants()
            .into_iter()
            .filter_map(|e| match e.name.as_str() {
                "w:t" => Some(e.text(xml)),
                _ if is_line_break(e, xml) => Some("\n".to_owned()),
                _ => None,
            })
            .collect()
    }
}

/// Whether `element` breaks the line (`w:br`, `w:cr`): a page or column break is no line
/// of the text.
fn is_line_break(element: &Element, xml: &str) -> bool {
    matches!(element.name.as_str(), "w:br" | "w:cr")
        && element
            .attr(xml, "w:type")
            .is_none_or(|t| t == "textWrapping")
}

/// Text with runs of whitespace collapsed to one space, trimmed.
pub(crate) fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A `w:t` element holding `text`, spaces kept.
pub(crate) fn text_element(text: &str) -> String {
    format!(r#"<w:t xml:space="preserve">{}</w:t>"#, esc(text))
}

/// The run content of a field value: `w:t` elements holding `text`, each line break `\n`
/// a `w:br` between two of them, as Word writes a line typed with Shift+Enter (TPL-41).
pub(crate) fn text_lines(text: &str) -> String {
    text.split('\n')
        .map(text_element)
        .collect::<Vec<_>>()
        .join("<w:br/>")
}

/// A run with optional raw `w:rPr` and the text.
pub(crate) fn run_with_text(rpr: &str, text: &str) -> String {
    format!("<w:r>{rpr}{}</w:r>", text_element(text))
}

/// Raw `w:rPr` for new text in this paragraph: the first run's, else the paragraph mark's.
pub(crate) fn first_run_properties<'a>(paragraph: &Element, xml: &'a str) -> &'a str {
    let run = paragraph
        .descendants()
        .into_iter()
        .find(|e| e.name == "w:r" && e.find("w:t").is_some());
    run.and_then(|r| r.child("w:rPr"))
        .or_else(|| paragraph.child("w:pPr")?.child("w:rPr"))
        .map_or("", |rpr| rpr.raw(xml))
}

/// A copy of `paragraph` holding only `text`, with its paragraph and first-run properties.
pub(crate) fn paragraph_with_text(paragraph: &Element, xml: &str, text: &str) -> String {
    let ppr = paragraph.child("w:pPr").map_or("", |p| p.raw(xml));
    let rpr = first_run_properties(paragraph, xml);
    format!("<w:p>{ppr}{}</w:p>", run_with_text(rpr, text))
}

/// A copy of the table cell `cell` holding only `text`, with its cell properties.
pub(crate) fn cell_with_text(cell: &Element, xml: &str, text: &str) -> String {
    let tcpr = cell.child("w:tcPr").map_or("", |p| p.raw(xml));
    let paragraph = match cell.child("w:p") {
        Some(p) => paragraph_with_text(p, xml, text),
        None => format!("<w:p>{}</w:p>", run_with_text("", text)),
    };
    format!("<w:tc>{tcpr}{paragraph}</w:tc>")
}

/// The cells of a table row, in order: each `w:tc`, or the content control around it when
/// the control holds the whole cell, as Word writes a date picker put in an empty cell.
pub(crate) fn row_cells(row: &Element) -> impl Iterator<Item = &Element> {
    row.children
        .iter()
        .filter(|c| c.name == "w:tc" || (c.name == "w:sdt" && c.find("w:tc").is_some()))
}

/// The text an element shows: the text of every `w:t` below it, joined, without the
/// placeholder text of the content controls that show it, itself included, which holds
/// no value.
pub(crate) fn shown_text(element: &Element, xml: &str) -> String {
    fn collect(element: &Element, xml: &str, out: &mut String) {
        match element.name.as_str() {
            "w:t" => out.push_str(&element.text(xml)),
            "w:sdt" if shows_placeholder(element) => {}
            _ => {
                for child in &element.children {
                    collect(child, xml, out);
                }
            }
        }
    }
    let mut out = String::new();
    collect(element, xml, &mut out);
    out
}

/// The raw XML of `element` with `edits`, given in the offsets of the whole part and all
/// inside the element, applied.
pub(crate) fn splice_in(element: &Element, xml: &str, edits: Vec<Edit>) -> String {
    let start = element.span.start;
    let edits = edits
        .into_iter()
        .map(|(range, text)| (range.start - start..range.end - start, text))
        .collect();
    splice(element.raw(xml), edits)
}

/// Fresh content control ids (`w:id`), unused in the parts they were made from.
pub(crate) struct Ids {
    used: BTreeSet<i64>,
    next: i64,
}

impl Ids {
    /// The ids the parts, given as their tree and text, leave free.
    pub(crate) fn new<'a>(parts: impl IntoIterator<Item = (&'a Element, &'a str)>) -> Self {
        let used: BTreeSet<i64> = parts
            .into_iter()
            .flat_map(|(root, xml)| {
                root.descendants()
                    .into_iter()
                    .filter(|e| e.name == "w:sdtPr")
                    .filter_map(|pr| pr.child_val(xml, "w:id")?.parse().ok())
            })
            .collect();
        let next = used.last().map_or(1, |last| last + 1);
        Self { used, next }
    }

    /// An id used nowhere yet, which is then used.
    pub(crate) fn take(&mut self) -> i64 {
        loop {
            if self.next > i64::from(i32::MAX) {
                self.next = 1;
            }
            let id = self.next;
            self.next += 1;
            if self.used.insert(id) {
                return id;
            }
        }
    }

    /// The edit that gives the content control `sdt` a fresh `w:id`, when it has one.
    pub(crate) fn renew_one(&mut self, sdt: &Element) -> Option<Edit> {
        let id = sdt
            .child("w:sdtPr")
            .filter(|_| sdt.name == "w:sdt")?
            .child("w:id")?;
        Some((
            id.span.clone(),
            format!(r#"<w:id w:val="{}"/>"#, self.take()),
        ))
    }
}

/// The edit that turns an `exact` height of `row` into `atLeast` with the same value,
/// so text on two lines no longer touches the border (TPL-17).
pub(crate) fn loosen_row_height(row: &Element, xml: &str) -> Option<Edit> {
    let height = row.child("w:trPr")?.child("w:trHeight")?;
    if height.attr(xml, "w:hRule").as_deref() != Some("exact") {
        return None;
    }
    let value = height
        .attr(xml, "w:val")
        .map_or_else(String::new, |v| format!(r#" w:val="{}""#, esc(v.as_str())));
    Some((
        height.span.clone(),
        format!(r#"<w:trHeight{value} w:hRule="atLeast"/>"#),
    ))
}

/// The numbering instance (`w:num`) with this `numId` in a numbering part.
pub(crate) fn numbering_instance<'a>(
    root: &'a Element,
    xml: &str,
    num_id: &str,
) -> Option<&'a Element> {
    root.child("w:numbering")?
        .children_named("w:num")
        .find(|n| n.attr(xml, "w:numId").as_deref() == Some(num_id))
}

/// The edit that sets the attribute `key` of `element` to `value`, or removes it when
/// `value` is `None`; `None` when it already is so.
pub(crate) fn set_attr(
    element: &Element,
    xml: &str,
    key: &str,
    value: Option<&str>,
) -> Option<Edit> {
    if element.attr(xml, key).as_deref() == value {
        return None;
    }
    let tag = &xml[element.span.start..element.inner.start];
    let mut out = format!("<{}", element.name);
    for attr in element
        .attributes(xml)
        .flatten()
        .filter(|a| a.key.as_ref() != key)
    {
        out.push_str(&format!(r#" {}="{}""#, attr.key.as_ref(), attr.value));
    }
    if let Some(value) = value {
        out.push_str(&format!(r#" {key}="{}""#, esc(value)));
    }
    out.push_str(if tag.trim_end().ends_with("/>") {
        "/>"
    } else {
        ">"
    });
    Some((element.span.start..element.inner.start, out))
}

/// A complex field (`w:fldChar` begin … end) found in a part.
#[derive(Debug)]
pub(crate) struct Field<'a> {
    /// Field code, e.g. ` TOC \o "1-3" \h `.
    pub instr: String,
    /// The run with the `begin` field character.
    pub begin: &'a Element,
    /// The run with the `separate` field character, when the field has a result.
    pub separate: Option<&'a Element>,
    /// The run with the `end` field character.
    pub end: &'a Element,
    /// Text runs of the displayed result, outside nested fields.
    pub result: Vec<&'a Element>,
}

/// Every complex field below `root`, ordered by their `begin`.
pub(crate) fn fields<'a>(root: &'a Element, xml: &str) -> Vec<Field<'a>> {
    struct Open<'a> {
        instr: String,
        begin: &'a Element,
        separate: Option<&'a Element>,
        result: Vec<&'a Element>,
    }
    let mut open: Vec<Open<'a>> = Vec::new();
    let mut done = Vec::new();
    for run in root.descendants().into_iter().filter(|e| e.name == "w:r") {
        let mut has_char = false;
        for child in &run.children {
            match child.name.as_str() {
                "w:fldChar" => {
                    has_char = true;
                    match child.attr(xml, "w:fldCharType").as_deref() {
                        Some("begin") => open.push(Open {
                            instr: String::new(),
                            begin: run,
                            separate: None,
                            result: Vec::new(),
                        }),
                        Some("separate") => {
                            if let Some(field) = open.last_mut() {
                                field.separate = Some(run);
                            }
                        }
                        Some("end") => {
                            if let Some(field) = open.pop() {
                                done.push(Field {
                                    instr: field.instr,
                                    begin: field.begin,
                                    separate: field.separate,
                                    end: run,
                                    result: field.result,
                                });
                            }
                        }
                        _ => {}
                    }
                }
                "w:instrText" => {
                    if let Some(field) = open.last_mut() {
                        field.instr.push_str(&child.text(xml));
                    }
                }
                _ => {}
            }
        }
        if !has_char
            && run.child("w:t").is_some()
            && let Some(field) = open.last_mut().filter(|f| f.separate.is_some())
        {
            field.result.push(run);
        }
    }
    done.sort_by_key(|f| f.begin.span.start);
    done
}

/// The field type, upper case, and its first argument without quotes.
pub(crate) fn field_kind(instr: &str) -> (String, String) {
    let instr = instr.trim();
    let (kind, rest) = instr.split_once(char::is_whitespace).unwrap_or((instr, ""));
    let rest = rest.trim_start();
    let argument = match rest.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next().unwrap_or_default(),
        None => rest.split_whitespace().next().unwrap_or_default(),
    };
    (kind.to_uppercase(), argument.to_owned())
}
