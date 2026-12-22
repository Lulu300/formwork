//! Checkbox groups next to a label: legacy `[ ]` / `[X]` text, often the result of an
//! `AUTOTEXTLIST` field, and checkbox content controls (TPL-06). A group may be marked
//! `formwork:<key>`: a container control around its boxes, or each box tagged (TPL-27).

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::xml::{
    CONTROL_MARK, Edit, Element, Paragraph, Replacement, control_mark, is_checkbox, text_element,
};

/// A legacy box, or the mark of a checkbox content control.
pub(super) static BOX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\[[ xX]\]|{CONTROL_MARK}")).expect("valid regex"));

/// Boxes next to one label, in a paragraph or a table row.
#[derive(Debug)]
pub(crate) struct Group<'a> {
    /// The label before the first box, without a trailing colon. A marked group without
    /// one takes its field key.
    pub label: String,
    /// The boxes, in order.
    pub options: Vec<Choice<'a>>,
    /// The field key the group is marked with, and the control that carries the mark.
    pub mark: Option<(String, &'a Element)>,
    /// The indices, among the paragraphs the groups were found in, of the paragraphs of the
    /// table row or the single paragraph that holds the group.
    pub paragraphs: Range<usize>,
}

/// One box of a [`Group`] and the text after it.
#[derive(Debug)]
pub(crate) struct Choice<'a> {
    /// Option text after the box.
    pub label: String,
    /// The box is checked.
    pub checked: bool,
    /// Where the box is.
    pub mark: Mark<'a>,
    /// The `formwork:<key>` mark of the box, or of a control around it.
    field: Option<(String, &'a Element)>,
}

/// Where a box of a [`Choice`] is.
#[derive(Debug)]
pub(crate) enum Mark<'a> {
    /// `[ ]` or `[X]` text at this range of a paragraph's text.
    Text {
        paragraph: usize,
        range: Range<usize>,
    },
    /// A checkbox content control.
    Control(&'a Element),
}

enum Token<'a> {
    Text(String),
    Box(Choice<'a>),
}

impl Group<'_> {
    /// The index, among the `paragraphs` the group was found in, of the paragraph that
    /// holds its first box: where the group is (TPL-22).
    pub(crate) fn first_paragraph(&self, paragraphs: &[Paragraph]) -> Option<usize> {
        match &self.options.first()?.mark {
            Mark::Text { paragraph, .. } => Some(*paragraph),
            Mark::Control(sdt) => paragraphs
                .iter()
                .position(|p| p.controls.iter().any(|(_, c)| c.span == sdt.span)),
        }
    }
}

/// Whether a paragraph text shows a box: legacy `[ ]` / `[X]` text or a checkbox control.
pub(crate) fn has_box(text: &str) -> bool {
    BOX.is_match(text)
}

/// Whether a content control holds checkboxes, legacy text or controls: the mark of a
/// checkbox group (TPL-27), no place for text.
pub(crate) fn holds_boxes(sdt: &Element, xml: &str) -> bool {
    sdt.child("w:sdtContent").is_some_and(|content| {
        content
            .descendants()
            .into_iter()
            .any(|e| e.name == "w:sdt" && is_checkbox(e))
            || has_box(&content.plain_text(xml))
    })
}

/// The groups a `choice:` field fills and reads (TPL-06, TPL-27): those marked with its
/// `key`, else those next to its `label` that no other field marks.
pub(crate) fn find<'a>(groups: Vec<Group<'a>>, key: &str, label: &str) -> Vec<Group<'a>> {
    fn marked<'g>(group: &'g Group) -> Option<&'g str> {
        group.mark.as_ref().map(|(mark, _)| mark.as_str())
    }
    if groups.iter().any(|group| marked(group) == Some(key)) {
        return groups
            .into_iter()
            .filter(|group| marked(group) == Some(key))
            .collect();
    }
    groups
        .into_iter()
        .filter(|group| marked(group).is_none() && same_text(&group.label, label))
        .collect()
}

/// The index of the box of `group` that `value` checks (TPL-06): the one with this text,
/// else the one at the position of the value in the `options` of the field. Of several
/// that differ only by case, it is the exact one, else the first.
pub(crate) fn position(group: &Group, value: &str, options: &[String]) -> Option<usize> {
    let boxes = named(group.options.iter().map(|o| o.label.as_str()), value);
    let options = named(options.iter().map(String::as_str), value);
    let at = boxes.first().or(options.first()).copied();
    at.filter(|&at| at < group.options.len())
}

/// The positions of the `items` that `text` names: only the first with this very text, else
/// all those in another case.
pub(crate) fn named<'i>(items: impl Iterator<Item = &'i str> + Clone, text: &str) -> Vec<usize> {
    match items.clone().position(|item| item.trim() == text.trim()) {
        Some(exact) => vec![exact],
        None => (items.enumerate())
            .filter(|(_, item)| same_text(item, text))
            .map(|(at, _)| at)
            .collect(),
    }
}

/// Equal once trimmed, ignoring case.
pub(crate) fn same_text(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The checkbox groups of a part. A group is a table row, or a paragraph outside tables.
pub(crate) fn groups<'a>(paragraphs: &[Paragraph<'a>], xml: &str) -> Vec<Group<'a>> {
    let mut groups = Vec::new();
    let mut tokens = Vec::new();
    let mut row = None;
    let mut start = 0;
    for (index, paragraph) in paragraphs.iter().enumerate() {
        if paragraph.scope.row.is_none() || paragraph.scope.row != row {
            groups.extend(group_of(std::mem::take(&mut tokens), start..index));
            start = index;
        }
        row = paragraph.scope.row;
        tokenize(index, paragraph, xml, &mut tokens);
        tokens.push(Token::Text("\n".into()));
    }
    groups.extend(group_of(tokens, start..paragraphs.len()));
    groups
}

fn tokenize<'a>(index: usize, paragraph: &Paragraph<'a>, xml: &str, tokens: &mut Vec<Token<'a>>) {
    let mut at = 0;
    let mut controls = paragraph.controls.iter();
    let marked = |sdt: &'a Element| Some((control_mark(sdt, xml)?, sdt));
    for found in BOX.find_iter(&paragraph.text) {
        tokens.push(Token::Text(paragraph.text[at..found.start()].to_owned()));
        at = found.end();
        let around = paragraph.control_at(found.start()).and_then(marked);
        let choice = if found.as_str().starts_with(CONTROL_MARK) {
            let Some((_, sdt)) = controls.next() else {
                continue;
            };
            Choice {
                label: String::new(),
                checked: control_checked(sdt, xml),
                mark: Mark::Control(sdt),
                field: marked(sdt).or(around),
            }
        } else {
            Choice {
                label: String::new(),
                checked: found.as_str() != "[ ]",
                mark: Mark::Text {
                    paragraph: index,
                    range: found.range(),
                },
                field: around,
            }
        };
        tokens.push(Token::Box(choice));
    }
    tokens.push(Token::Text(paragraph.text[at..].to_owned()));
}

/// Builds a group from a row's tokens: the label is the last line before the first box,
/// each option label the first line after its box.
fn group_of(tokens: Vec<Token<'_>>, paragraphs: Range<usize>) -> Option<Group<'_>> {
    let mut label = String::new();
    let mut options: Vec<Choice> = Vec::new();
    let mut after = String::new();
    for token in tokens {
        match token {
            Token::Text(text) if options.is_empty() => label.push_str(&text),
            Token::Text(text) => after.push_str(&text),
            Token::Box(choice) => {
                if let Some(last) = options.last_mut() {
                    last.label = first_line(&std::mem::take(&mut after));
                }
                options.push(choice);
            }
        }
    }
    let last = options.last_mut()?;
    last.label = first_line(&after);
    let mark = options.iter().find_map(|o| o.field.clone());
    let label = label
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(|line| line.trim_end_matches([':', ' ', '\u{a0}']).to_owned())
        .or_else(|| mark.as_ref().map(|(key, _)| key.clone()))?;
    Some(Group {
        label,
        options,
        mark,
        paragraphs,
    })
}

fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned()
}

fn control_checked(sdt: &Element, xml: &str) -> bool {
    sdt.find("w14:checked")
        .and_then(|e| e.attr(xml, "w14:val"))
        .is_some_and(|v| v == "1" || v == "true")
}

/// Edits that check the options `chosen` of the group, by index, and uncheck the others:
/// one for a field with one value, one per value of a `multiple` field (TPL-41).
/// Legacy fields keep their code; only the displayed box changes (TPL-06).
pub(crate) fn check(
    group: &Group,
    chosen: &[usize],
    paragraphs: &[Paragraph],
    xml: &str,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut texts: Vec<(usize, Vec<Replacement>)> = Vec::new();
    for (i, option) in group.options.iter().enumerate() {
        let checked = chosen.contains(&i);
        match &option.mark {
            Mark::Text { paragraph, range } => {
                let value = if checked { "[X]" } else { "[ ]" };
                match texts.iter_mut().find(|(p, _)| p == paragraph) {
                    Some((_, list)) => list.push((range.clone(), value.into())),
                    None => texts.push((*paragraph, vec![(range.clone(), value.into())])),
                }
            }
            Mark::Control(sdt) => edits.extend(check_control(sdt, xml, checked)),
        }
    }
    for (paragraph, replacements) in texts {
        edits.extend(paragraphs[paragraph].replace(&replacements));
    }
    edits
}

/// Edits that set a checkbox content control and the glyph it shows.
fn check_control(sdt: &Element, xml: &str, checked: bool) -> Vec<Edit> {
    let mut edits = Vec::new();
    let Some(state) = sdt.find("w14:checked") else {
        return edits;
    };
    edits.push((
        state.span.clone(),
        format!(r#"<w14:checked w14:val="{}"/>"#, u8::from(checked)),
    ));
    let glyph = glyph(sdt, xml, checked);
    if let Some(t) = sdt.child("w:sdtContent").and_then(|c| c.find("w:t")) {
        edits.push((t.span.clone(), text_element(&glyph.to_string())));
    }
    edits
}

/// The glyph a checkbox content control shows when `checked` or not: the one its
/// `w14:checkedState` or `w14:uncheckedState` names, else Word's ☒ or ☐.
pub(super) fn glyph(sdt: &Element, xml: &str, checked: bool) -> char {
    let (glyph_element, default) = if checked {
        ("w14:checkedState", '\u{2612}')
    } else {
        ("w14:uncheckedState", '\u{2610}')
    };
    sdt.find(glyph_element)
        .and_then(|e| e.attr(xml, "w14:val"))
        .and_then(|hex| char::from_u32(u32::from_str_radix(&hex, 16).ok()?))
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::xml::{paragraphs, parse, splice};

    #[test]
    fn a_row_is_one_group_with_its_label_in_the_left_cell() {
        let xml = r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Access :</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>[X] Open</w:t></w:r></w:p><w:p><w:r><w:t>[</w:t></w:r><w:r><w:t> ] Limited</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
        let root = parse(xml).unwrap();
        let paragraphs = paragraphs(&root, xml);
        let groups = groups(&paragraphs, xml);
        assert_eq!(groups.len(), 1);
        let group = &groups[0];
        assert_eq!(group.label, "Access");
        let labels: Vec<_> = group
            .options
            .iter()
            .map(|o| (o.label.as_str(), o.checked))
            .collect();
        assert_eq!(labels, [("Open", true), ("Limited", false)]);
        let out = splice(xml, check(group, &[1], &paragraphs, xml));
        let root = parse(&out).unwrap();
        let text: Vec<String> = paragraphs_text(&root, &out);
        assert_eq!(text, ["Access :", "[ ] Open", "[X] Limited"]);
    }

    #[test]
    fn checkbox_controls_switch_state_and_glyph() {
        let xml = r#"<w:p><w:r><w:t>Status </w:t></w:r><w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="1"/><w14:checkedState w14:val="2612"/><w14:uncheckedState w14:val="2610"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>☒</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t> Draft </w:t></w:r><w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="0"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>☐</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t> Final</w:t></w:r></w:p>"#;
        let root = parse(xml).unwrap();
        let paragraphs = paragraphs(&root, xml);
        let groups = groups(&paragraphs, xml);
        assert_eq!(groups[0].label, "Status");
        assert_eq!(groups[0].options[1].label, "Final");
        let out = splice(xml, check(&groups[0], &[1], &paragraphs, xml));
        assert!(out.contains(r#"<w14:checked w14:val="0"/><w14:checkedState"#));
        assert!(out.contains(r#"<w14:checked w14:val="1"/></w14:checkbox>"#));
        assert!(out.contains(">☐</w:t>") && out.contains(">☒</w:t>"));
    }

    fn paragraphs_text(root: &Element, xml: &str) -> Vec<String> {
        paragraphs(root, xml).into_iter().map(|p| p.text).collect()
    }
}
