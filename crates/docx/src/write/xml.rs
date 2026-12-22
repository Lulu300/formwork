//! Small XML helpers: escaping, run and paragraph properties in ECMA-376 order,
//! and lookups in template parts.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt::Write as _;

use formwork_core::{Warning, message};
use quick_xml::Reader;
use quick_xml::escape::escape;
use quick_xml::events::{BytesStart, Event};

use crate::package::attr_value;

/// Twips of indentation per list or quote level.
pub(crate) const INDENT_STEP: u32 = 720;
/// Hanging indent of a numbered paragraph, the room for its number.
pub(crate) const HANGING: u32 = 360;

thread_local! {
    /// The characters [`esc`] replaced on this thread since [`take_replaced`] last ran.
    static REPLACED: RefCell<BTreeSet<char>> = const { RefCell::new(BTreeSet::new()) };
}

/// Escapes text for element content or attribute values, for every part Formwork writes.
/// Characters XML 1.0 forbids (control characters) become U+FFFD so the part stays
/// well-formed, and are recorded for the warning of [`take_replaced`] (TXT-12).
pub(crate) fn esc(text: &str) -> String {
    let mut out = String::new();
    push_esc(&mut out, text);
    out
}

/// Appends [`esc`] of `text` to `out`.
pub(crate) fn push_esc(out: &mut String, text: &str) {
    if text.chars().all(is_xml_char) {
        out.push_str(&escape(text));
        return;
    }
    let cleaned: String = text
        .chars()
        .map(|c| {
            if is_xml_char(c) {
                return c;
            }
            REPLACED.with_borrow_mut(|replaced| replaced.insert(c));
            '\u{FFFD}'
        })
        .collect();
    out.push_str(&escape(&cleaned));
}

/// Appends `<tag>`, the content `write` appends, and `</tag>` to `out`; nothing when
/// `write` appends nothing.
fn push_wrapped(out: &mut String, tag: &str, write: impl FnOnce(&mut String)) {
    let start = out.len();
    out.push('<');
    out.push_str(tag);
    out.push('>');
    let open = out.len();
    write(out);
    if out.len() == open {
        out.truncate(start);
    } else {
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
    }
}

/// One warning for the characters [`esc`] replaced by U+FFFD on this thread since the
/// last call, each listed once (TXT-12); `None` when there are none.
pub(crate) fn take_replaced() -> Option<Warning> {
    let chars = REPLACED.take();
    let listed: Vec<String> = chars
        .iter()
        .map(|&c| format!("U+{:04X}", u32::from(c)))
        .collect();
    (!listed.is_empty()).then(|| Warning::new(message::txt_12_replaced(listed.join(", "))))
}

/// Whether XML 1.0, and so a Word document, can hold `c` (TXT-12).
pub(crate) fn is_xml_char(c: char) -> bool {
    (c >= ' ' || matches!(c, '\t' | '\n' | '\r')) && !matches!(c, '\u{FFFE}' | '\u{FFFF}')
}

/// Left indent of a paragraph, with an optional hanging indent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Indent {
    /// Left indent in twips.
    pub left: u32,
    /// Hanging indent in twips; 0 for none.
    pub hanging: u32,
}

/// The hidden paragraph mark, last in the `w:pPr` of a hidden paragraph (HTM-02).
pub(super) const HIDDEN_MARK: &str = "<w:rPr><w:vanish/></w:rPr>";

/// Paragraph properties (`w:pPr`) Formwork sets.
#[derive(Debug, Clone, Default)]
pub(super) struct ParaProps {
    /// Paragraph style id.
    pub style: Option<String>,
    /// Keep with the next paragraph (COD-09).
    pub keep_next: bool,
    /// Keep the paragraph's lines on one page (LAY-21).
    pub keep_lines: bool,
    /// Numbering: level and `numId`.
    pub num: Option<(u8, u32)>,
    /// Right tab stop with a dot leader at this position, for TOC entries.
    pub right_tab: Option<u32>,
    /// Left tab stop at this position, after the heading number of a TOC entry (TPL-16).
    pub number_tab: Option<u32>,
    /// No spacing and a 1 pt line, for an empty paragraph that only keeps its
    /// neighbours apart (COD-12).
    pub collapsed: bool,
    /// Direct indentation.
    pub indent: Option<Indent>,
    /// Alignment (`left`, `center`, `right`).
    pub align: Option<&'static str>,
    /// Hide the paragraph mark (HTM-02).
    pub hidden: bool,
}

impl ParaProps {
    /// A paragraph in the given style.
    pub(super) fn styled(style: &str) -> Self {
        Self {
            style: Some(style.to_owned()),
            ..Self::default()
        }
    }

    /// The `w:pPr` element; empty when no property is set.
    pub(super) fn xml(&self) -> String {
        let mut x = String::new();
        self.push(&mut x);
        x
    }

    /// Appends [`Self::xml`] to `out`.
    pub(super) fn push(&self, out: &mut String) {
        push_wrapped(out, "w:pPr", |x| {
            if let Some(style) = &self.style {
                x.push_str(r#"<w:pStyle w:val=""#);
                push_esc(x, style);
                x.push_str(r#""/>"#);
            }
            if self.keep_next {
                x.push_str("<w:keepNext/>");
            }
            if self.keep_lines {
                x.push_str("<w:keepLines/>");
            }
            if let Some((ilvl, num_id)) = self.num {
                let _ = write!(
                    x,
                    r#"<w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="{num_id}"/></w:numPr>"#
                );
            }
            if self.number_tab.is_some() || self.right_tab.is_some() {
                x.push_str("<w:tabs>");
                if let Some(pos) = self.number_tab {
                    let _ = write!(x, r#"<w:tab w:val="left" w:pos="{pos}"/>"#);
                }
                if let Some(pos) = self.right_tab {
                    let _ = write!(x, r#"<w:tab w:val="right" w:leader="dot" w:pos="{pos}"/>"#);
                }
                x.push_str("</w:tabs>");
            }
            if self.collapsed {
                x.push_str(
                    r#"<w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>"#,
                );
            }
            if let Some(indent) = self.indent {
                let _ = write!(x, r#"<w:ind w:left="{}""#, indent.left);
                if indent.hanging > 0 {
                    let _ = write!(x, r#" w:hanging="{}""#, indent.hanging);
                }
                x.push_str("/>");
            }
            if let Some(align) = self.align {
                let _ = write!(x, r#"<w:jc w:val="{align}"/>"#);
            }
            if self.hidden {
                x.push_str(HIDDEN_MARK);
            }
        });
    }
}

/// Run properties (`w:rPr`) Formwork sets. Nested Markdown formatting is
/// flattened into one set per run (INL-01).
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct RunProps {
    /// Character style id.
    pub style: Option<String>,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Strikethrough.
    pub strike: bool,
    /// Hidden text (HTM-02).
    pub hidden: bool,
    /// Text color as `RRGGBB`.
    pub color: Option<String>,
    /// Single underline (INL-11).
    pub underline: bool,
    /// `subscript` or `superscript` (INL-11).
    pub vert_align: Option<&'static str>,
}

impl RunProps {
    /// The `w:rPr` element; empty when no property is set.
    pub(super) fn xml(&self) -> String {
        let mut x = String::new();
        self.push(&mut x);
        x
    }

    /// Appends [`Self::xml`] to `out`.
    pub(super) fn push(&self, out: &mut String) {
        push_wrapped(out, "w:rPr", |x| {
            if let Some(style) = &self.style {
                x.push_str(r#"<w:rStyle w:val=""#);
                push_esc(x, style);
                x.push_str(r#""/>"#);
            }
            for (on, tag) in [
                (self.bold, "<w:b/>"),
                (self.italic, "<w:i/>"),
                (self.strike, "<w:strike/>"),
                (self.hidden, "<w:vanish/>"),
            ] {
                if on {
                    x.push_str(tag);
                }
            }
            if let Some(color) = &self.color {
                let _ = write!(x, r#"<w:color w:val="{color}"/>"#);
            }
            if self.underline {
                x.push_str(r#"<w:u w:val="single"/>"#);
            }
            if let Some(align) = self.vert_align {
                let _ = write!(x, r#"<w:vertAlign w:val="{align}"/>"#);
            }
        });
    }
}

/// A run of text. Tabs become `w:tab` and newlines `w:br`; spaces are kept
/// (COD-01, TXT-06). Empty text gives no run.
pub(super) fn text_run(props: &RunProps, text: &str) -> String {
    let mut out = String::new();
    push_text_run(&mut out, props, text);
    out
}

/// Appends [`text_run`] of `text` to `out`.
pub(super) fn push_text_run(out: &mut String, props: &RunProps, text: &str) {
    if text.is_empty() {
        return;
    }
    // A piece of text between tabs and line breaks, carriage returns left out.
    let piece = |out: &mut String, piece: &str| {
        let piece = match piece.contains('\r') {
            true => Cow::Owned(piece.replace('\r', "")),
            false => Cow::Borrowed(piece),
        };
        if !piece.is_empty() {
            out.push_str(r#"<w:t xml:space="preserve">"#);
            push_esc(out, &piece);
            out.push_str("</w:t>");
        }
    };
    out.push_str("<w:r>");
    props.push(out);
    let mut start = 0;
    for (at, separator) in text.match_indices(['\t', '\n']) {
        piece(out, &text[start..at]);
        out.push_str(if separator == "\t" {
            "<w:tab/>"
        } else {
            "<w:br/>"
        });
        start = at + 1;
    }
    piece(out, &text[start..]);
    out.push_str("</w:r>");
}

/// A run holding `content` (text, break, drawing...) with these properties.
pub(super) fn run(props: &RunProps, content: &str) -> String {
    let mut out = String::from("<w:r>");
    props.push(&mut out);
    out.push_str(content);
    out.push_str("</w:r>");
    out
}

/// The first element named `name` (local name) whose attribute `attr` equals
/// `value`, as a slice of `xml`. Malformed or truncated XML gives `None`.
pub(super) fn element<'x>(xml: &'x str, name: &str, attr: &str, value: &str) -> Option<&'x str> {
    find(xml, |e| {
        e.local_name().as_ref() == name
            && attr_value(e, attr).ok().flatten().as_deref() == Some(value)
    })
}

/// The first element named `name` (local name), as a slice of `xml`.
pub(super) fn first_element<'x>(xml: &'x str, name: &str) -> Option<&'x str> {
    find(xml, |e| e.local_name().as_ref() == name)
}

/// The first element `wanted` accepts, as a slice of `xml`.
fn find(xml: &str, wanted: impl Fn(&BytesStart<'_>) -> bool) -> Option<&str> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event().ok()? {
            Event::Start(e) if wanted(&e) => {
                reader.read_to_end(e.name()).ok()?;
                return Some(&xml[before..reader.buffer_position() as usize]);
            }
            Event::Empty(e) if wanted(&e) => {
                return Some(&xml[before..reader.buffer_position() as usize]);
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

const W14_NS: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
const W15_NS: &str = "http://schemas.microsoft.com/office/word/2012/wordml";
const IGNORABLE: &str = "mc:Ignorable=\"";

/// A Word checkbox content control, checked or not, that the user can click (LST-06).
pub(super) fn checkbox(checked: bool) -> String {
    let glyph = if checked { '\u{2612}' } else { '\u{2610}' };
    format!(
        concat!(
            r#"<w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="{}"/>"#,
            r#"<w14:checkedState w14:val="2612" w14:font="MS Gothic"/>"#,
            r#"<w14:uncheckedState w14:val="2610" w14:font="MS Gothic"/></w14:checkbox></w:sdtPr>"#,
            r#"<w:sdtContent><w:r><w:rPr><w:rFonts w:ascii="MS Gothic" w:eastAsia="MS Gothic" w:hAnsi="MS Gothic" w:hint="eastAsia"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r></w:sdtContent></w:sdt>"#,
        ),
        u8::from(checked),
        glyph
    )
}

/// The part's XML with the `w14` namespace declared on its root and listed in
/// `mc:Ignorable`, so Word versions that do not know it skip the checkbox (LST-06).
pub(super) fn declare_w14(xml: &str) -> String {
    declare_ignorable(xml, "w14", W14_NS)
}

/// The part's XML with the `w15` namespace declared on its root and listed in
/// `mc:Ignorable`, so Word 2010 skips the `w15:appearance` of a field's mark (TPL-28).
pub(crate) fn declare_w15(xml: &str) -> String {
    declare_ignorable(xml, "w15", W15_NS)
}

/// The part's XML with the namespace `ns` declared as `prefix` on its root and the prefix
/// listed in `mc:Ignorable`, the markup-compatibility namespace declared as needed.
fn declare_ignorable(xml: &str, prefix: &str, ns: &str) -> String {
    let Some(root) = root_tag(xml) else {
        return xml.to_owned();
    };
    let mut tag = xml[root.clone()].to_owned();
    let mut declarations = String::new();
    if !tag.contains(&format!("xmlns:{prefix}=")) {
        declarations += &format!(r#" xmlns:{prefix}="{ns}""#);
    }
    match tag.find(IGNORABLE) {
        Some(at) => {
            let value_at = at + IGNORABLE.len();
            let end = value_at + tag[value_at..].find('"').unwrap_or(0);
            if !tag[value_at..end].split_whitespace().any(|n| n == prefix) {
                tag.insert_str(end, &format!(" {prefix}"));
            }
        }
        None => {
            if !tag.contains("xmlns:mc=") {
                declarations +=
                    r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
            }
            declarations += &format!(r#" mc:Ignorable="{prefix}""#);
        }
    }
    let name_end = tag.find(|c: char| c.is_whitespace() || c == '>' || c == '/');
    tag.insert_str(name_end.unwrap_or(tag.len()), &declarations);
    format!("{}{tag}{}", &xml[..root.start], &xml[root.end..])
}

/// The part's XML with the OMML namespace declared as `m` on its root, as Word declares
/// it, so that the equations inside need no declaration of their own (MTH-02).
pub(super) fn declare_math(xml: &str) -> String {
    let Some(root) = root_tag(xml) else {
        return xml.to_owned();
    };
    let tag = &xml[root.clone()];
    if tag.contains("xmlns:m=") {
        return xml.to_owned();
    }
    let name_end = root.start
        + tag
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap_or(tag.len());
    format!(
        r#"{} xmlns:m="{}"{}"#,
        &xml[..name_end],
        crate::math::NAMESPACE,
        &xml[name_end..]
    )
}

/// Byte range of the root element's start tag.
fn root_tag(xml: &str) -> Option<std::ops::Range<usize>> {
    let mut reader = Reader::from_str(xml);
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event().ok()? {
            Event::Start(_) | Event::Empty(_) => {
                return Some(before..reader.buffer_position() as usize);
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// Value of attribute `attr` on the first element named `name` (local names).
pub(super) fn first_attr(xml: &str, name: &str, attr: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == name => {
                return attr_value(&e, attr).ok().flatten();
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_12_characters_xml_cannot_hold_become_u_fffd_with_one_warning() {
        let text = "a\u{7}b\u{FFFE}c\u{7}\t\u{85}";
        assert_eq!(esc(text), "a\u{FFFD}b\u{FFFD}c\u{FFFD}\t\u{85}");
        let warning = take_replaced().expect("a warning");
        assert_eq!(warning.id, "TXT-12");
        assert!(
            warning.message.ends_with("U+0007, U+FFFE"),
            "{}",
            warning.message
        );
        esc("plain\ttext\r\n");
        assert!(take_replaced().is_none());
    }
}
