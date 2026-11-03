//! A light tree of element spans over a WordprocessingML part, so template edits
//! splice the original text and leave everything else byte for byte.

use std::ops::Range;

use formwork_core::Error;
use quick_xml::Reader;
use quick_xml::escape::{escape, unescape};
use quick_xml::events::Event;

/// Character standing for a checkbox content control in [`Paragraph::text`].
pub(crate) const CONTROL_MARK: char = '\u{FFFC}';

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

/// One edit: replace the bytes of the range with the text.
pub(crate) type Edit = (Range<usize>, String);

/// New text for a byte range of a [`Paragraph::text`].
pub(crate) type Replacement = (Range<usize>, String);

/// Parses a part into its element tree. The root is a synthetic element that spans the text.
pub(crate) fn parse(xml: &str) -> Result<Element, Error> {
    let mut reader = Reader::from_str(xml);
    let mut stack = vec![Element {
        name: String::new(),
        span: 0..xml.len(),
        inner: 0..xml.len(),
        children: Vec::new(),
    }];
    loop {
        let before = position(&reader);
        let event = reader
            .read_event()
            .map_err(|e| Error::Docx(format!("invalid XML: {e}")))?;
        let after = position(&reader);
        match event {
            Event::Start(e) => stack.push(Element {
                name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
                span: before..after,
                inner: after..after,
                children: Vec::new(),
            }),
            Event::Empty(e) => {
                let element = Element {
                    name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
                    span: before..after,
                    inner: after..after,
                    children: Vec::new(),
                };
                last(&mut stack)?.children.push(element);
            }
            Event::End(_) => {
                let mut element = stack
                    .pop()
                    .filter(|_| !stack.is_empty())
                    .ok_or_else(|| Error::Docx("invalid XML: unexpected closing tag".into()))?;
                element.inner.end = before;
                element.span.end = after;
                last(&mut stack)?.children.push(element);
            }
            Event::Eof => break,
            _ => {}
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
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.name == name)
    }

    /// The children with this name.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Every element below this one, in document order.
    pub fn descendants(&self) -> Vec<&Element> {
        let mut out = Vec::new();
        let mut stack: Vec<&Element> = self.children.iter().rev().collect();
        while let Some(element) = stack.pop() {
            out.push(element);
            stack.extend(element.children.iter().rev());
        }
        out
    }

    /// The first element below this one with this name.
    pub fn find(&self, name: &str) -> Option<&Element> {
        self.descendants().into_iter().find(|e| e.name == name)
    }

    /// The deepest element with this name that contains the byte `at`, this one included.
    pub fn enclosing<'a>(&'a self, name: &str, at: usize) -> Option<&'a Element> {
        let inner = self
            .children
            .iter()
            .find(|c| c.span.contains(&at))
            .and_then(|c| c.enclosing(name, at));
        inner.or_else(|| (self.name == name && self.span.contains(&at)).then_some(self))
    }

    /// Unescaped value of the attribute with this qualified name, e.g. `w:val`.
    pub fn attr(&self, xml: &str, key: &str) -> Option<String> {
        let mut reader = Reader::from_str(&xml[self.span.start..self.inner.start]);
        let (Ok(Event::Start(e)) | Ok(Event::Empty(e))) = reader.read_event() else {
            return None;
        };
        e.attributes()
            .flatten()
            .find(|a| a.key.as_ref() == key.as_bytes())
            .and_then(|a| a.unescape_value().ok())
            .map(|v| v.into_owned())
    }

    /// `w:val` of the child with this name, e.g. the tag of `w:sdtPr`.
    pub fn child_val(&self, xml: &str, name: &str) -> Option<String> {
        self.child(name)?.attr(xml, "w:val")
    }

    /// Unescaped text content, for leaf elements such as `w:t` or `w:instrText`.
    pub fn text(&self, xml: &str) -> String {
        let raw = &xml[self.inner.clone()];
        unescape(raw).map_or_else(|_| raw.to_owned(), |t| t.into_owned())
    }

    /// The raw XML of the element.
    pub fn raw<'a>(&self, xml: &'a str) -> &'a str {
        &xml[self.span.clone()]
    }

    /// The text of every `w:t` below this element, joined.
    pub fn plain_text(&self, xml: &str) -> String {
        self.descendants()
            .into_iter()
            .filter(|e| e.name == "w:t")
            .map(|e| e.text(xml))
            .collect()
    }
}

/// Applies non-overlapping edits to `xml`.
pub(crate) fn splice(xml: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(xml.len());
    let mut at = 0;
    for (range, text) in edits {
        out.push_str(&xml[at..range.start]);
        out.push_str(&text);
        at = range.end;
    }
    out.push_str(&xml[at..]);
    out
}

/// Text with runs of whitespace collapsed to one space, trimmed.
pub(crate) fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A `w:t` element holding `text`, spaces kept.
pub(crate) fn text_element(text: &str) -> String {
    format!(r#"<w:t xml:space="preserve">{}</w:t>"#, escape(text))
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

/// The edit that turns an `exact` height of `row` into `atLeast` with the same value,
/// so text on two lines no longer touches the border (TPL-17).
pub(crate) fn loosen_row_height(row: &Element, xml: &str) -> Option<Edit> {
    let height = row.child("w:trPr")?.child("w:trHeight")?;
    if height.attr(xml, "w:hRule").as_deref() != Some("exact") {
        return None;
    }
    let value = height.attr(xml, "w:val").map_or_else(String::new, |v| {
        format!(r#" w:val="{}""#, escape(v.as_str()))
    });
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

/// A paragraph with its visible text, as needed to find and replace placeholders.
#[derive(Debug)]
pub(crate) struct Paragraph<'a> {
    /// The `w:p` element.
    pub element: &'a Element,
    /// Text of its own runs; nested text box paragraphs are separate.
    /// A checkbox content control shows as [`CONTROL_MARK`].
    pub text: String,
    /// The `w:t` elements and where their text sits in `text`.
    pub runs: Vec<TextRun<'a>>,
    /// Checkbox content controls, with their offset in `text`.
    pub controls: Vec<(usize, &'a Element)>,
    /// Where the paragraph sits.
    pub scope: Scope,
}

/// One `w:t` element of a [`Paragraph`].
#[derive(Debug)]
pub(crate) struct TextRun<'a> {
    pub element: &'a Element,
    /// Byte range of its text in [`Paragraph::text`].
    pub range: Range<usize>,
}

/// The table row, cell and content control around a paragraph.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Scope {
    /// Start of the enclosing `w:tr`.
    pub row: Option<usize>,
    /// Start of the enclosing `w:tc`.
    pub cell: Option<usize>,
    /// Inside a content control with a tag or title.
    pub control: bool,
}

/// Every paragraph below `root`, in document order.
pub(crate) fn paragraphs<'a>(root: &'a Element, xml: &str) -> Vec<Paragraph<'a>> {
    let mut out = Vec::new();
    collect_paragraphs(root, xml, Scope::default(), &mut out);
    out
}

fn collect_paragraphs<'a>(
    element: &'a Element,
    xml: &str,
    scope: Scope,
    out: &mut Vec<Paragraph<'a>>,
) {
    for child in &element.children {
        match child.name.as_str() {
            "w:p" => push_paragraph(child, xml, scope, out),
            "w:tr" => {
                let row = Scope {
                    row: Some(child.span.start),
                    cell: None,
                    ..scope
                };
                collect_paragraphs(child, xml, row, out);
            }
            "w:tc" => {
                let cell = Scope {
                    cell: Some(child.span.start),
                    ..scope
                };
                collect_paragraphs(child, xml, cell, out);
            }
            "w:sdt" => {
                let tagged = Scope {
                    control: scope.control || is_tagged(child, xml),
                    ..scope
                };
                collect_paragraphs(child, xml, tagged, out);
            }
            _ => collect_paragraphs(child, xml, scope, out),
        }
    }
}

fn push_paragraph<'a>(p: &'a Element, xml: &str, scope: Scope, out: &mut Vec<Paragraph<'a>>) {
    let index = out.len();
    out.push(Paragraph {
        element: p,
        text: String::new(),
        runs: Vec::new(),
        controls: Vec::new(),
        scope,
    });
    collect_text(p, xml, scope, index, out);
}

/// Appends the text below `element` to paragraph `index`; nested paragraphs get their own entry.
fn collect_text<'a>(
    element: &'a Element,
    xml: &str,
    scope: Scope,
    index: usize,
    out: &mut Vec<Paragraph<'a>>,
) {
    for child in &element.children {
        match child.name.as_str() {
            "w:t" => {
                let text = child.text(xml);
                let paragraph = &mut out[index];
                let start = paragraph.text.len();
                paragraph.text.push_str(&text);
                paragraph.runs.push(TextRun {
                    element: child,
                    range: start..paragraph.text.len(),
                });
            }
            "w:sdt" if is_checkbox(child) => {
                let paragraph = &mut out[index];
                paragraph.controls.push((paragraph.text.len(), child));
                paragraph.text.push(CONTROL_MARK);
            }
            "w:p" => push_paragraph(child, xml, scope, out),
            _ => collect_text(child, xml, scope, index, out),
        }
    }
}

impl Paragraph<'_> {
    /// Edits that replace byte ranges of [`Paragraph::text`] with new text, across runs.
    ///
    /// The new text goes into the run where its range starts, so that run's formatting
    /// carries it; later runs only lose the replaced characters (TPL-01, TPL-03).
    pub fn replace(&self, replacements: &[Replacement]) -> Vec<Edit> {
        let mut edits = Vec::new();
        for run in &self.runs {
            let text = &self.text[run.range.clone()];
            let mut new = String::new();
            let mut at = 0;
            let mut touched = false;
            for (range, value) in replacements {
                if range.end <= run.range.start || range.start >= run.range.end {
                    continue;
                }
                touched = true;
                let start = range.start.saturating_sub(run.range.start);
                new.push_str(&text[at..start]);
                if range.start >= run.range.start {
                    new.push_str(value);
                }
                at = (range.end - run.range.start).min(text.len());
            }
            if touched {
                new.push_str(&text[at..]);
                edits.push((run.element.span.clone(), text_element(&new)));
            }
        }
        edits
    }
}

/// Whether a content control is a checkbox (`w14:checkbox`).
pub(crate) fn is_checkbox(sdt: &Element) -> bool {
    sdt.child("w:sdtPr")
        .is_some_and(|pr| pr.child("w14:checkbox").is_some())
}

/// The tag, else the title, of a content control.
pub(crate) fn control_name(sdt: &Element, xml: &str) -> Option<String> {
    let pr = sdt.child("w:sdtPr")?;
    pr.child_val(xml, "w:tag")
        .or_else(|| pr.child_val(xml, "w:alias"))
        .filter(|name| !name.trim().is_empty())
}

fn is_tagged(sdt: &Element, xml: &str) -> bool {
    control_name(sdt, xml).is_some()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_cover_tags_and_content() {
        let xml = r#"<w:p a="1"><w:r><w:t>x &amp; y</w:t></w:r><w:br/></w:p>"#;
        let root = parse(xml).unwrap();
        let p = root.child("w:p").unwrap();
        assert_eq!(p.raw(xml), xml);
        assert_eq!(p.attr(xml, "a").as_deref(), Some("1"));
        assert_eq!(p.find("w:t").unwrap().text(xml), "x & y");
        assert_eq!(p.child("w:br").unwrap().raw(xml), "<w:br/>");
        assert!(parse("<a><b></a>").is_err());
    }

    #[test]
    fn replacement_across_runs_keeps_the_first_run() {
        let xml = r#"<w:p><w:r><w:t>Version : x.</w:t></w:r><w:r><w:t>yz end</w:t></w:r></w:p>"#;
        let root = parse(xml).unwrap();
        let paragraphs = paragraphs(&root, xml);
        let p = &paragraphs[0];
        assert_eq!(p.text, "Version : x.yz end");
        let at = p.text.find("x.yz").unwrap();
        let edits = p.replace(&[(at..at + 4, "1.2".into())]);
        assert_eq!(
            splice(xml, edits),
            r#"<w:p><w:r><w:t xml:space="preserve">Version : 1.2</w:t></w:r><w:r><w:t xml:space="preserve"> end</w:t></w:r></w:p>"#
        );
    }

    #[test]
    fn fields_collect_code_and_result() {
        let xml = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> DOCPROPERTY "Client name" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>ACME</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
        let root = parse(xml).unwrap();
        let fields = fields(&root, xml);
        assert_eq!(fields.len(), 1);
        assert_eq!(
            field_kind(&fields[0].instr),
            ("DOCPROPERTY".into(), "Client name".into())
        );
        assert_eq!(fields[0].result.len(), 1);
    }
}
