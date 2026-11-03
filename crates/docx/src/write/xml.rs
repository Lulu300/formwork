//! Small XML helpers: escaping, run and paragraph properties in ECMA-376 order,
//! and lookups in template parts.

use quick_xml::Reader;
use quick_xml::escape::escape;
use quick_xml::events::Event;

use crate::package::attr_value;

/// Twips of indentation per list or quote level.
pub(super) const INDENT_STEP: u32 = 720;
/// Hanging indent of a numbered paragraph, the room for its number.
pub(super) const HANGING: u32 = 360;

/// Escapes text for element content or attribute values. Characters XML 1.0
/// forbids (control characters) become U+FFFD so the part stays well-formed.
pub(super) fn esc(text: &str) -> String {
    let allowed = |c: char| {
        (c >= ' ' || matches!(c, '\t' | '\n' | '\r')) && !matches!(c, '\u{FFFE}' | '\u{FFFF}')
    };
    if text.chars().all(allowed) {
        return escape(text).into_owned();
    }
    let cleaned: String = text
        .chars()
        .map(|c| if allowed(c) { c } else { '\u{FFFD}' })
        .collect();
    escape(&cleaned).into_owned()
}

/// Left indent of a paragraph, with an optional hanging indent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Indent {
    /// Left indent in twips.
    pub left: u32,
    /// Hanging indent in twips; 0 for none.
    pub hanging: u32,
}

/// Paragraph properties (`w:pPr`) Formwork sets.
#[derive(Debug, Clone, Default)]
pub(super) struct ParaProps {
    /// Paragraph style id.
    pub style: Option<String>,
    /// Keep with the next paragraph (COD-09).
    pub keep_next: bool,
    /// Numbering: level and `numId`.
    pub num: Option<(u8, u32)>,
    /// Right tab stop with a dot leader at this position, for TOC entries.
    pub right_tab: Option<u32>,
    /// Direct indentation.
    pub indent: Option<Indent>,
    /// Alignment (`left`, `center`, `right`).
    pub align: Option<&'static str>,
    /// Hide the paragraph mark (HTM-02).
    pub hidden: bool,
}

impl ParaProps {
    /// A paragraph in the given style.
    pub fn styled(style: &str) -> Self {
        Self {
            style: Some(style.to_owned()),
            ..Self::default()
        }
    }

    /// The `w:pPr` element; empty when no property is set.
    pub fn xml(&self) -> String {
        let mut x = String::new();
        if let Some(style) = &self.style {
            x += &format!(r#"<w:pStyle w:val="{}"/>"#, esc(style));
        }
        if self.keep_next {
            x += "<w:keepNext/>";
        }
        if let Some((ilvl, num_id)) = self.num {
            x += &format!(
                r#"<w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="{num_id}"/></w:numPr>"#
            );
        }
        if let Some(pos) = self.right_tab {
            x +=
                &format!(r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="{pos}"/></w:tabs>"#);
        }
        if let Some(indent) = self.indent {
            x += &format!(r#"<w:ind w:left="{}""#, indent.left);
            if indent.hanging > 0 {
                x += &format!(r#" w:hanging="{}""#, indent.hanging);
            }
            x += "/>";
        }
        if let Some(align) = self.align {
            x += &format!(r#"<w:jc w:val="{align}"/>"#);
        }
        if self.hidden {
            x += "<w:rPr><w:vanish/></w:rPr>";
        }
        if x.is_empty() {
            x
        } else {
            format!("<w:pPr>{x}</w:pPr>")
        }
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
    pub fn xml(&self) -> String {
        let mut x = String::new();
        if let Some(style) = &self.style {
            x += &format!(r#"<w:rStyle w:val="{}"/>"#, esc(style));
        }
        for (on, tag) in [
            (self.bold, "<w:b/>"),
            (self.italic, "<w:i/>"),
            (self.strike, "<w:strike/>"),
            (self.hidden, "<w:vanish/>"),
        ] {
            if on {
                x += tag;
            }
        }
        if let Some(color) = &self.color {
            x += &format!(r#"<w:color w:val="{color}"/>"#);
        }
        if self.underline {
            x += r#"<w:u w:val="single"/>"#;
        }
        if let Some(align) = self.vert_align {
            x += &format!(r#"<w:vertAlign w:val="{align}"/>"#);
        }
        if x.is_empty() {
            x
        } else {
            format!("<w:rPr>{x}</w:rPr>")
        }
    }
}

/// A run of text. Tabs become `w:tab` and newlines `w:br`; spaces are kept
/// (COD-01, TXT-06). Empty text gives no run.
pub(super) fn text_run(props: &RunProps, text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut content = String::new();
    let mut piece = String::new();
    let flush = |piece: &mut String, content: &mut String| {
        if !piece.is_empty() {
            *content += &format!(r#"<w:t xml:space="preserve">{}</w:t>"#, esc(piece));
            piece.clear();
        }
    };
    for c in text.chars() {
        match c {
            '\t' => {
                flush(&mut piece, &mut content);
                content += "<w:tab/>";
            }
            '\n' => {
                flush(&mut piece, &mut content);
                content += "<w:br/>";
            }
            '\r' => {}
            c => piece.push(c),
        }
    }
    flush(&mut piece, &mut content);
    run(props, &content)
}

/// A run holding `content` (text, break, drawing...) with these properties.
pub(super) fn run(props: &RunProps, content: &str) -> String {
    format!("<w:r>{}{content}</w:r>", props.xml())
}

/// The first element named `name` (local name) whose attribute `attr` equals
/// `value`, as a slice of `xml`. Malformed or truncated XML gives `None`.
pub(super) fn element<'x>(xml: &'x str, name: &str, attr: &str, value: &str) -> Option<&'x str> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event().ok()? {
            Event::Start(e) if matches(&e, name, attr, value) => {
                reader.read_to_end(e.name()).ok()?;
                return Some(&xml[before..reader.buffer_position() as usize]);
            }
            Event::Empty(e) if matches(&e, name, attr, value) => {
                return Some(&xml[before..reader.buffer_position() as usize]);
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

fn matches(e: &quick_xml::events::BytesStart<'_>, name: &str, attr: &str, value: &str) -> bool {
    e.local_name().as_ref() == name.as_bytes()
        && attr_value(e, attr).ok().flatten().as_deref() == Some(value)
}

/// Value of attribute `attr` on the first element named `name` (local names).
pub(super) fn first_attr(xml: &str, name: &str, attr: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == name.as_bytes() => {
                return attr_value(&e, attr).ok().flatten();
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// Largest number in attribute `attr` (e.g. `w:id="`) of the tags that start
/// with `tag` (e.g. `<w:bookmarkStart `), or 0.
pub(super) fn max_id(xml: &str, tag: &str, attr: &str) -> u32 {
    xml.match_indices(tag)
        .filter_map(|(i, _)| {
            let rest = &xml[i..];
            let tag_text = &rest[..rest.find('>')?];
            let value = &tag_text[tag_text.find(attr)? + attr.len()..];
            value[..value.find('"')?].parse().ok()
        })
        .max()
        .unwrap_or(0)
}
