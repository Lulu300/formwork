//! Content controls: their kind, their name and mark, and their content.

use formwork_core::edit::Edit;

use super::{Element, MARK_PREFIX, cell_with_text, paragraph_with_text, run_with_text, set_attr};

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
