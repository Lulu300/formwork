//! The edits that make a content control a mark, change its type or take it off.

use formwork_core::Error;

use super::{CHANGE, HIDDEN, INSERT, Kind, Rank, Spec, contains};
use crate::template::xml::{
    ControlKind, Edit, Element, MARK_PREFIX, is_checkbox, parse, set_attr, splice, text_element,
};
use crate::write::xml::esc;

/// The `w:sdtPr` children that give a control its type.
const TYPES: [&str; 5] = [
    "w:text",
    "w:date",
    "w:dropDownList",
    "w:comboBox",
    "w:richText",
];

/// The edits that make the existing control `sdt` the mark of `spec`: its title and
/// tag, the invisible frame when `hidden` and it has no appearance of its own, and the
/// type of the field when `typed`. Only what differs changes, so a second pass changes
/// nothing.
pub(super) fn refresh(
    sdt: &Element,
    xml: &str,
    spec: &Spec,
    typed: bool,
    hidden: bool,
) -> Vec<(Edit, Rank)> {
    let Some(pr) = sdt.child("w:sdtPr") else {
        return Vec::new();
    };
    let mut edits = Vec::new();
    let tag = format!("{MARK_PREFIX}{}", spec.key);
    let alias_at = pr.child("w:rPr").map_or(pr.inner.start, |r| r.span.end);
    let tag_at = pr.child("w:alias").map_or(alias_at, |a| a.span.end);
    for (name, at, value) in [
        ("w:alias", alias_at, spec.label),
        ("w:tag", tag_at, tag.as_str()),
    ] {
        match pr.child(name) {
            Some(element) => {
                edits.extend(set_attr(element, xml, "w:val", Some(value)).map(|e| (e, CHANGE)));
            }
            None => edits.push((
                (at..at, format!(r#"<{name} w:val="{}"/>"#, esc(value))),
                INSERT,
            )),
        }
    }
    if hidden && pr.child("w15:appearance").is_none() {
        let at = pr
            .child("w:id")
            .or_else(|| pr.child("w:tag"))
            .map_or(tag_at, |e| e.span.end);
        edits.push(((at..at, HIDDEN.to_owned()), INSERT));
    }
    if typed {
        edits.extend(
            retype(sdt, pr, xml, &spec.kind)
                .into_iter()
                .map(|e| (e, CHANGE)),
        );
    }
    edits
}

/// The edits that give the mark `sdt` the type of `kind`: the field's date format and
/// language, or its options as list items. Plain text replaces a date or a list only:
/// the field's format and options are authoritative (STUDY-74 §1.5). A plain text mark
/// of a field with values one per line also takes several lines (TPL-41).
fn retype(sdt: &Element, pr: &Element, xml: &str, kind: &Kind) -> Vec<Edit> {
    let current = pr
        .children
        .iter()
        .find(|c| TYPES.contains(&c.name.as_str()));
    let name = current.map(|c| c.name.as_str());
    let new = match kind {
        Kind::Boxes => return Vec::new(),
        Kind::Text { multi_line } => match current {
            Some(text) if text.name == "w:text" => {
                let several = matches!(
                    text.attr(xml, "w:multiLine").as_deref(),
                    Some("1" | "true" | "on")
                );
                if !multi_line || several {
                    return Vec::new();
                }
                return set_attr(text, xml, "w:multiLine", Some("1"))
                    .into_iter()
                    .collect();
            }
            Some(other)
                if ["w:date", "w:dropDownList", "w:comboBox"].contains(&other.name.as_str()) =>
            {
                plain_text_type(*multi_line)
            }
            _ => return Vec::new(),
        },
        Kind::Date { format, lid } => match current.filter(|c| c.name == "w:date") {
            Some(date) => return date_edits(date, xml, format, lid.as_deref()),
            None => date_element(format, lid.as_deref()),
        },
        Kind::List(items) => match name {
            Some(list @ ("w:dropDownList" | "w:comboBox")) => {
                if ControlKind::of(sdt, xml).items() == items.as_slice() {
                    return Vec::new();
                }
                list_element(list, items)
            }
            _ => list_element("w:dropDownList", items),
        },
    };
    match current {
        Some(current) => vec![(current.span.clone(), new)],
        None => vec![(pr.inner.end..pr.inner.end, new)],
    }
}

/// The edits that set the format and language of an existing date picker, keeping its
/// date and other settings.
fn date_edits(date: &Element, xml: &str, format: &str, lid: Option<&str>) -> Vec<Edit> {
    let Some(date_format) = date.child("w:dateFormat") else {
        return vec![(date.span.clone(), date_element(format, lid))];
    };
    let mut edits: Vec<Edit> = set_attr(date_format, xml, "w:val", Some(format))
        .into_iter()
        .collect();
    if let Some(lid) = lid {
        match date.child("w:lid") {
            Some(element) => edits.extend(set_attr(element, xml, "w:val", Some(lid))),
            None => {
                let at = date_format.span.end;
                edits.push((at..at, format!(r#"<w:lid w:val="{}"/>"#, esc(lid))));
            }
        }
    }
    edits
}

/// The type element of a new mark.
pub(super) fn type_element(kind: &Kind) -> String {
    match kind {
        Kind::Text { multi_line } => plain_text_type(*multi_line),
        Kind::Date { format, lid } => date_element(format, lid.as_deref()),
        Kind::List(items) => list_element("w:dropDownList", items),
        Kind::Boxes => String::new(),
    }
}

/// A plain text type, taking several lines when `multi_line`.
fn plain_text_type(multi_line: bool) -> String {
    if multi_line {
        r#"<w:text w:multiLine="1"/>"#.to_owned()
    } else {
        "<w:text/>".to_owned()
    }
}

/// A date picker in the Word format `format` and the language `lid`, as Word writes it.
fn date_element(format: &str, lid: Option<&str>) -> String {
    let lid = lid.map_or(String::new(), |lid| {
        format!(r#"<w:lid w:val="{}"/>"#, esc(lid))
    });
    format!(
        r#"<w:date><w:dateFormat w:val="{}"/>{lid}<w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date>"#,
        esc(format)
    )
}

/// A list `name` (`w:dropDownList` or `w:comboBox`) of these items.
fn list_element(name: &str, items: &[String]) -> String {
    let items: String = items
        .iter()
        .map(|item| {
            let item = esc(item);
            format!(r#"<w:listItem w:displayText="{item}" w:value="{item}"/>"#)
        })
        .collect();
    format!("<{name}>{items}</{name}>")
}

/// The `xml` of a part with the marks that start at `starts` taken off: a tagged
/// checkbox loses its mark, any other control is replaced by what it holds. The last
/// mark goes first, so the starts of the others stay right.
pub(super) fn take_off(mut xml: String, mut starts: Vec<usize>) -> Result<String, Error> {
    starts.sort_unstable();
    starts.dedup();
    for start in starts.into_iter().rev() {
        let root = parse(&xml)?;
        let Some(sdt) = root
            .descendants()
            .into_iter()
            .find(|e| e.name == "w:sdt" && e.span.start == start)
        else {
            continue;
        };
        let edits = if is_checkbox(sdt) {
            unmark_box(sdt)
        } else {
            unwrap(&root, sdt, &xml)
        };
        xml = splice(&xml, edits);
    }
    Ok(xml)
}

/// The edits that take the tag, title and appearance off a tagged checkbox.
fn unmark_box(sdt: &Element) -> Vec<Edit> {
    let Some(pr) = sdt.child("w:sdtPr") else {
        return Vec::new();
    };
    ["w:tag", "w:alias", "w15:appearance"]
        .into_iter()
        .filter_map(|name| pr.child(name))
        .map(|element| (element.span.clone(), String::new()))
        .collect()
}

/// The edit that replaces the control `sdt` with what it holds, joining its first and
/// last runs with the runs next to it when marking split them: same tag and properties,
/// text only.
fn unwrap(root: &Element, sdt: &Element, xml: &str) -> Vec<Edit> {
    let Some(content) = sdt.child("w:sdtContent") else {
        return Vec::new();
    };
    let Some(parent) = parent_of(root, sdt) else {
        return Vec::new();
    };
    let index = parent.children.iter().position(|c| c.span == sdt.span);
    let previous = index
        .and_then(|i| i.checked_sub(1))
        .map(|i| &parent.children[i])
        .filter(|p| p.span.end == sdt.span.start);
    let next = index
        .and_then(|i| parent.children.get(i + 1))
        .filter(|n| n.span.start == sdt.span.end);
    let first = content.children.first();
    let last = content.children.last();
    let left = previous.zip(first).and_then(|(a, b)| joined(&[a, b], xml));
    let right = last.zip(next).and_then(|(a, b)| joined(&[a, b], xml));
    if let (Some(_), Some(_), [only]) = (&left, &right, content.children.as_slice())
        && let Some(run) = joined(&[previous.expect("left"), only, next.expect("right")], xml)
    {
        return vec![(
            previous.expect("left").span.start..next.expect("right").span.end,
            run,
        )];
    }
    let (mut from, mut to) = (sdt.span.clone(), content.inner.clone());
    let mut out = String::new();
    if let (Some(run), Some(previous), Some(first)) = (&left, previous, first) {
        from.start = previous.span.start;
        to.start = first.span.end;
        out.push_str(run);
    }
    let mut tail = String::new();
    if let (Some(run), Some(next), Some(last)) = (&right, next, last)
        && last.span.start >= to.start
    {
        from.end = next.span.end;
        to.end = last.span.start;
        tail.push_str(run);
    }
    out.push_str(&xml[to.start..to.end.max(to.start)]);
    out.push_str(&tail);
    vec![(from, out)]
}

/// The runs `runs` as one run, when each holds only text, with the same tag and
/// properties.
fn joined(runs: &[&Element], xml: &str) -> Option<String> {
    let mut head = None;
    let mut text = String::new();
    for run in runs {
        if run.name != "w:r" {
            return None;
        }
        let content: Vec<&Element> = run.children.iter().filter(|c| c.name != "w:rPr").collect();
        let [t] = content.as_slice() else {
            return None;
        };
        if t.name != "w:t" {
            return None;
        }
        let rpr = run.child("w:rPr").map_or("", |r| r.raw(xml));
        let this = format!("{}{rpr}", &xml[run.span.start..run.inner.start]);
        if head.get_or_insert_with(|| this.clone()) != &this {
            return None;
        }
        text.push_str(&t.text(xml));
    }
    Some(format!("{}{}</w:r>", head?, text_element(&text)))
}

/// The element whose child is `child`.
fn parent_of<'e>(root: &'e Element, child: &Element) -> Option<&'e Element> {
    let mut element = root;
    loop {
        if element.children.iter().any(|c| c.span == child.span) {
            return Some(element);
        }
        element = element
            .children
            .iter()
            .find(|c| contains(&c.span, &child.span))?;
    }
}
