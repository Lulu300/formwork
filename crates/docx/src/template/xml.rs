//! A light tree of element spans over a WordprocessingML part, so template edits
//! splice the original text and leave everything else byte for byte.

use std::collections::BTreeSet;
use std::ops::Range;

use formwork_core::Error;
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::events::attributes::Attributes;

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

/// The deepest nesting of elements a part may have. Word files stay far below: this one
/// keeps the recursive walks of the tree, and its drop, from overflowing the stack.
const MAX_DEPTH: usize = 1000;

pub(crate) use formwork_core::edit::{Edit, splice};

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
                Event::Start(_) if stack.len() > MAX_DEPTH => {
                    return Err(Error::Docx(format!(
                        "invalid XML: elements nested more than {MAX_DEPTH} levels deep"
                    )));
                }
                Event::Start(e) => stack.push(Element {
                    name: e.name().as_ref().to_owned(),
                    span: before..after,
                    inner: after..after,
                    children: Vec::new(),
                }),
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

/// New content of the content control whose `w:sdtContent` is `content`, holding only
/// `value`, at its level: block, cell or inline.
pub(crate) fn control_content(content: &Element, xml: &str, value: &str) -> String {
    if let Some(p) = content.child("w:p") {
        return paragraph_with_text(p, xml, value);
    }
    if let Some(cell) = content.child("w:tc") {
        return cell_with_text(cell, xml, value);
    }
    let rpr = content
        .find("w:r")
        .and_then(|r| r.child("w:rPr"))
        .map_or("", |p| p.raw(xml));
    run_with_text(rpr, value)
}

/// Edits that make the content control `sdt` show `value`, as if typed in Word: its
/// content holds only `value`, without the look of the placeholder style (its id,
/// `placeholder_style`) and out of the placeholder state (`w:showingPlcHdr`). A date
/// control gets `full` as its `w:fullDate`, as Word sets it when a date is picked, and
/// loses it when `full` is `None` (TPL-26).
pub(crate) fn show_in_control(
    sdt: &Element,
    xml: &str,
    value: &str,
    full: Option<&str>,
    placeholder_style: Option<&str>,
) -> Vec<Edit> {
    let (Some(pr), Some(content)) = (sdt.child("w:sdtPr"), sdt.child("w:sdtContent")) else {
        return Vec::new();
    };
    let mut edits: Vec<Edit> = Vec::new();
    if let Some(date) = pr.child("w:date") {
        edits.extend(set_attr(date, xml, "w:fullDate", full));
    }
    if let Some(e) = pr.child("w:showingPlcHdr") {
        edits.push((e.span.clone(), String::new()));
    }
    let new = control_content(content, xml, value);
    let new = match placeholder_style {
        Some(id) => new
            .replace(&format!(r#"<w:rStyle w:val="{id}"/>"#), "")
            .replace("<w:rPr></w:rPr>", ""),
        None => new,
    };
    edits.push((content.inner.clone(), new));
    edits
}

/// Whether a content control shows its placeholder text (`w:showingPlcHdr`): it holds no
/// value.
pub(crate) fn shows_placeholder(sdt: &Element) -> bool {
    sdt.child("w:sdtPr")
        .is_some_and(|pr| pr.child("w:showingPlcHdr").is_some())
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
    /// Where the line breaks (`w:br`, `w:cr`) sit in `text`, which leaves them out.
    pub breaks: Vec<usize>,
    /// Checkbox content controls, with their offset in `text`.
    pub controls: Vec<(usize, &'a Element)>,
    /// The other content controls with a tag or title inside the paragraph, outermost
    /// first, with the byte range of `text` each one holds: a field's mark around its
    /// text, or a container around checkboxes.
    pub marks: Vec<(Range<usize>, &'a Element)>,
    /// The innermost content control with a tag or title around the whole paragraph.
    pub control: Option<&'a Element>,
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

/// The table row and cell around a paragraph.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Scope {
    /// Start of the enclosing `w:tr`.
    pub row: Option<usize>,
    /// Start of the enclosing `w:tc`.
    pub cell: Option<usize>,
}

/// Every paragraph below `root`, in document order.
pub(crate) fn paragraphs<'a>(root: &'a Element, xml: &str) -> Vec<Paragraph<'a>> {
    let mut out = Vec::new();
    collect_paragraphs(root, xml, Scope::default(), None, &mut out);
    out
}

fn collect_paragraphs<'a>(
    element: &'a Element,
    xml: &str,
    scope: Scope,
    control: Option<&'a Element>,
    out: &mut Vec<Paragraph<'a>>,
) {
    for child in &element.children {
        match child.name.as_str() {
            "w:p" => push_paragraph(child, xml, scope, control, out),
            "w:tr" => {
                let row = Scope {
                    row: Some(child.span.start),
                    cell: None,
                };
                collect_paragraphs(child, xml, row, control, out);
            }
            "w:tc" => {
                let cell = Scope {
                    cell: Some(child.span.start),
                    ..scope
                };
                collect_paragraphs(child, xml, cell, control, out);
            }
            "w:sdt" => {
                let tagged = control_name(child, xml).map(|_| child).or(control);
                collect_paragraphs(child, xml, scope, tagged, out);
            }
            _ => collect_paragraphs(child, xml, scope, control, out),
        }
    }
}

fn push_paragraph<'a>(
    p: &'a Element,
    xml: &str,
    scope: Scope,
    control: Option<&'a Element>,
    out: &mut Vec<Paragraph<'a>>,
) {
    let index = out.len();
    out.push(Paragraph {
        element: p,
        text: String::new(),
        runs: Vec::new(),
        breaks: Vec::new(),
        controls: Vec::new(),
        marks: Vec::new(),
        control,
        scope,
    });
    collect_text(p, xml, scope, control, index, out);
}

/// Appends the text below `element` to paragraph `index`; nested paragraphs get their own
/// entry, inside the same `control`.
fn collect_text<'a>(
    element: &'a Element,
    xml: &str,
    scope: Scope,
    control: Option<&'a Element>,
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
            _ if is_line_break(child, xml) => {
                let paragraph = &mut out[index];
                paragraph.breaks.push(paragraph.text.len());
            }
            "w:sdt" if is_checkbox(child) => {
                let paragraph = &mut out[index];
                paragraph.controls.push((paragraph.text.len(), child));
                paragraph.text.push(CONTROL_MARK);
            }
            "w:sdt" if control_name(child, xml).is_some() => {
                let start = out[index].text.len();
                let at = out[index].marks.len();
                collect_text(child, xml, scope, control, index, out);
                let paragraph = &mut out[index];
                let end = paragraph.text.len();
                paragraph.marks.insert(at, (start..end, child));
            }
            "w:p" => push_paragraph(child, xml, scope, control, out),
            _ => collect_text(child, xml, scope, control, index, out),
        }
    }
}

impl<'a> Paragraph<'a> {
    /// The content control with a tag or title around byte `at` of [`Paragraph::text`]:
    /// the innermost one inside the paragraph, else the one around the paragraph.
    pub(crate) fn control_at(&self, at: usize) -> Option<&'a Element> {
        self.marks
            .iter()
            .rev()
            .find(|(range, _)| range.contains(&at))
            .map(|(_, sdt)| *sdt)
            .or(self.control)
    }

    /// The text at `range` of [`Paragraph::text`] with its line breaks as `\n`: what a
    /// field shows there, one value per line (TPL-41). A break at either end is left out.
    pub(crate) fn text_with_breaks(&self, range: Range<usize>) -> String {
        let mut out = String::new();
        let mut at = range.start;
        for &line_end in self
            .breaks
            .iter()
            .filter(|&&b| range.start < b && b < range.end)
        {
            out.push_str(&self.text[at..line_end]);
            out.push('\n');
            at = line_end;
        }
        out.push_str(&self.text[at..range.end]);
        out
    }

    /// Edits that replace byte ranges of [`Paragraph::text`] with new text, across runs.
    ///
    /// The new text goes into the run where its range starts, so that run's formatting
    /// carries it; later runs only lose the replaced characters (TPL-01, TPL-03). A line
    /// break in the new text is a `w:br` (TPL-41).
    pub(crate) fn replace(&self, replacements: &[Replacement]) -> Vec<Edit> {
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
                edits.push((run.element.span.clone(), text_lines(&new)));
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

/// The title (`w:alias`) of a content control, when it has one.
pub(crate) fn control_alias(sdt: &Element, xml: &str) -> Option<String> {
    sdt.child("w:sdtPr")?
        .child_val(xml, "w:alias")
        .filter(|alias| !alias.trim().is_empty())
}

/// The tag `name` of a mark and the 1-based `#n` of the control it addresses among those
/// with that tag, in document order (TPL-29): `formwork:signature#2` is the second control
/// tagged `formwork:signature`. Any other name, or a tag without `#n`, has no index.
pub(crate) fn split_index(name: &str) -> (&str, Option<usize>) {
    if name.starts_with(MARK_PREFIX)
        && let Some((tag, n)) = name.rsplit_once('#')
        && let Ok(n) = n.parse::<usize>()
        && n >= 1
    {
        return (tag, Some(n));
    }
    (name, None)
}

/// The field key a `formwork:<key>` mark names (a control's tag, or the text between
/// `{{` and `}}`), else `None` (TPL-27). A key written as profile keys are (lower case,
/// digits and `-`) is kept as it is, so that a mark gives back the key it was made for;
/// any other text gives its slug.
pub(crate) fn marked_key(name: &str) -> Option<String> {
    let key = name.strip_prefix(MARK_PREFIX)?.trim();
    let plain = key
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let key = if plain {
        key.to_owned()
    } else {
        formwork_core::slug::slug(key)
    };
    (!key.is_empty()).then_some(key)
}

/// The field key a content control is marked with (`formwork:<key>` tag), else `None`.
pub(crate) fn control_mark(sdt: &Element, xml: &str) -> Option<String> {
    marked_key(&control_name(sdt, xml)?)
}

/// What a content control is, from its `w:sdtPr` (STUDY-74 §1.1). The order of the
/// children does not count: Word writes `w15:appearance` after `w:id`, LibreOffice first.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ControlKind {
    /// Plain or rich text, or a control without a type.
    Text,
    /// A date picker: its Word format (`w:dateFormat`) and language (`w:lid`).
    Date {
        format: Option<String>,
        lid: Option<String>,
    },
    /// A drop-down list: the text of each item, in order.
    DropDown(Vec<String>),
    /// A combo box, which also takes other text: the text of each item, in order.
    ComboBox(Vec<String>),
    /// A checkbox (`w14:checkbox`).
    Checkbox,
    /// A repeating section or one of its items (`w15:repeatingSection…`).
    Repeating,
}

impl ControlKind {
    /// The kind of the content control `sdt`.
    pub(crate) fn of(sdt: &Element, xml: &str) -> Self {
        let Some(pr) = sdt.child("w:sdtPr") else {
            return Self::Text;
        };
        let items = |list: &Element| {
            list.children_named("w:listItem")
                .filter_map(|item| {
                    item.attr(xml, "w:displayText")
                        .filter(|text| !text.trim().is_empty())
                        .or_else(|| item.attr(xml, "w:value"))
                })
                .collect()
        };
        if pr.child("w14:checkbox").is_some() {
            Self::Checkbox
        } else if pr.child("w15:repeatingSection").is_some()
            || pr.child("w15:repeatingSectionItem").is_some()
        {
            Self::Repeating
        } else if let Some(date) = pr.child("w:date") {
            Self::Date {
                format: date.child_val(xml, "w:dateFormat"),
                lid: date.child_val(xml, "w:lid"),
            }
        } else if let Some(list) = pr.child("w:dropDownList") {
            Self::DropDown(items(list))
        } else if let Some(list) = pr.child("w:comboBox") {
            Self::ComboBox(items(list))
        } else {
            Self::Text
        }
    }

    /// The items of a drop-down list or combo box; none for the other kinds.
    pub(crate) fn items(&self) -> &[String] {
        match self {
            Self::DropDown(items) | Self::ComboBox(items) => items,
            _ => &[],
        }
    }
}

/// Whether a content control is no place for text (TPL-24): a repeating section, or a
/// control that holds other controls. Text written there breaks the document, or the
/// controls inside it.
pub(crate) fn is_container(sdt: &Element, xml: &str) -> bool {
    ControlKind::of(sdt, xml) == ControlKind::Repeating
        || sdt
            .child("w:sdtContent")
            .is_some_and(|content| content.find("w:sdt").is_some())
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
    fn elements_nested_too_deep_are_refused() {
        let nested = |depth: usize| "<a>".repeat(depth) + &"</a>".repeat(depth);
        assert_eq!(
            parse(&nested(MAX_DEPTH)).unwrap().descendants().len(),
            MAX_DEPTH
        );
        for depth in [MAX_DEPTH + 1, 100_000] {
            let error = parse(&nested(depth)).unwrap_err().to_string();
            assert!(error.contains("nested more than 1000 levels"), "{error}");
        }
    }

    #[test]
    fn parsing_outside_a_run_of_elements_keeps_the_others_where_they_are() {
        let xml =
            r#"<w:body><w:p>a</w:p><w:tbl><w:p>b</w:p></w:tbl><w:p>c</w:p><w:sectPr/></w:body>"#;
        let skip = xml.find("<w:tbl>").unwrap()..xml.find("<w:p>c").unwrap() + "<w:p>c</w:p>".len();
        let whole = parse(xml).unwrap();
        let outside = parse_outside(xml, skip.clone()).unwrap();
        let spans = |root: &Element| -> Vec<_> {
            root.find("w:body")
                .unwrap()
                .children
                .iter()
                .map(|c| c.span.clone())
                .collect()
        };
        let kept: Vec<_> = spans(&whole)
            .into_iter()
            .filter(|span| span.end <= skip.start || span.start >= skip.end)
            .collect();
        assert_eq!(spans(&outside), kept);
        assert_eq!(outside.find("w:sectPr").unwrap().raw(xml), "<w:sectPr/>");
        assert!(parse_outside("<a><b>x</b></c>", 3..11).is_err());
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
    fn tpl_26_set_attr_adds_replaces_and_removes() {
        let xml = r#"<w:sdtPr><w:date w:fullDate="2026-01-15T00:00:00Z"><w:lid w:val="fr-FR"/></w:date><w:x a="1"/></w:sdtPr>"#;
        let root = parse(xml).unwrap();
        let date = root.find("w:date").unwrap();
        let set = set_attr(date, xml, "w:fullDate", Some("2026-03-04T00:00:00Z"));
        assert_eq!(
            splice(xml, set.into_iter().collect()),
            xml.replace("2026-01-15", "2026-03-04")
        );
        let removed = set_attr(date, xml, "w:fullDate", None).unwrap();
        assert_eq!(removed.1, "<w:date>");
        let empty = root.find("w:x").unwrap();
        let added = set_attr(empty, xml, "b", Some("<2>")).unwrap();
        assert_eq!(added.1, r#"<w:x a="1" b="&lt;2&gt;"/>"#);
        assert_eq!(set_attr(empty, xml, "a", Some("1")), None);
    }

    #[test]
    fn tpl_27_marks_give_their_key() {
        assert_eq!(marked_key("formwork:date-2").as_deref(), Some("date-2"));
        assert_eq!(
            marked_key("formwork:Date d'application").as_deref(),
            Some("date-application")
        );
        assert_eq!(marked_key("formwork:"), None);
        assert_eq!(marked_key("title"), None);
        // Text inside a tagged control is found with its control, nested ones first.
        let xml = r#"<w:p><w:r><w:t>Date : </w:t></w:r><w:sdt><w:sdtPr><w:tag w:val="formwork:box"/></w:sdtPr><w:sdtContent><w:sdt><w:sdtPr><w:tag w:val="formwork:date"/></w:sdtPr><w:sdtContent><w:r><w:t>JJ/MM/AAAA</w:t></w:r></w:sdtContent></w:sdt></w:sdtContent></w:sdt></w:p>"#;
        let root = parse(xml).unwrap();
        let paragraph = &paragraphs(&root, xml)[0];
        let name = |at| control_name(paragraph.control_at(at)?, xml);
        assert_eq!(name(0), None);
        assert_eq!(name(8).as_deref(), Some("formwork:date"));
        assert_eq!(paragraph.marks.len(), 2);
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
