//! The style and settings layout rules, written into the output's styles part (V4-D3):
//! heading page breaks, keep with next and widow control. The table rules and the TOC
//! depth go into the body and the TOC Formwork writes (`write.rs`, `toc.rs`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use formwork_core::layout::{HEADING_LEVELS, Toggle};
use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile, Warning};

use super::headings::heading_name;
use super::learn::{PPR_ORDER, Property, STYLE_ORDER, children, merge};
use super::props::related_part;
use super::xml::{Edit, Element, parse, splice};
use crate::model::Block;
use crate::package::{Package, REL_STYLES};
use crate::read::on_off;
use crate::write::{HEADINGS, StyleKey, style_id, visit_blocks};

const PAGE_BREAK: &str = "w:pageBreakBefore";
const KEEP_NEXT: &str = "w:keepNext";
const KEEP_LINES: &str = "w:keepLines";
const WIDOW_CONTROL: &str = "w:widowControl";
/// The paragraph properties the rules set.
const RULED: [&str; 4] = [PAGE_BREAK, KEEP_NEXT, KEEP_LINES, WIDOW_CONTROL];
/// Children of `w:docDefaults`, in schema order.
const DEFAULTS_ORDER: &[&str] = &["w:rPrDefault", "w:pPrDefault"];

/// Writes the heading and widow rules of `profile`'s layout into the styles of `package`,
/// after style learning and the deep headings (TPL-16, HDG-08), so the page break after
/// the TOC sees them (TPL-18). The rules go on styles, never on paragraphs (LAY-01).
///
/// - Each heading style gets the value its rule asks for, explicitly, `w:val="0"` for off,
///   unless it already has it, itself or through `w:basedOn` (LAY-05). Base styles come
///   first, so a heading style based on another one that changed keeps the value its own
///   rule asks for (LAY-03). Keep with next on also keeps the heading's lines together.
/// - Widow control goes into the document defaults, and into the default paragraph style
///   and the body style when they set the other value themselves.
/// - The heading styles of the levels `blocks` use are added first when the template lacks
///   them (TPL-15), so the rules reach them.
pub(crate) fn apply(
    package: &mut Package,
    profile: &Profile,
    blocks: &[Block],
) -> Result<Vec<Warning>, Error> {
    let rules = profile.layout.rules();
    let mut warnings = Vec::new();
    let mut wanted: Vec<(String, &str, bool)> = Vec::new();
    if rules
        .page_break_before
        .iter()
        .any(|t| *t != Toggle::Template)
        || rules.keep_with_next != Toggle::Template
    {
        let mut used = BTreeSet::new();
        visit_blocks(blocks, &mut |block| {
            if let Block::Heading { level, .. } = block {
                used.insert(usize::from(*level));
            }
        });
        let mut seen = BTreeSet::new();
        for level in 1..=HEADING_LEVELS {
            let id = if used.contains(&level) {
                let key = StyleKey::Role(HEADINGS[level - 1]);
                Some(style_id(package, profile, key, &mut warnings)?)
            } else {
                package.find_style_id(&heading_name(profile, level))?
            };
            // A style mapped to two levels follows the first.
            let Some(id) = id.filter(|id| seen.insert(id.clone())) else {
                continue;
            };
            if let Some(on) = value(rules.page_break_before[level - 1]) {
                wanted.push((id.clone(), PAGE_BREAK, on));
            }
            match rules.keep_with_next {
                Toggle::On => {
                    wanted.push((id.clone(), KEEP_NEXT, true));
                    wanted.push((id, KEEP_LINES, true));
                }
                Toggle::Off => wanted.push((id, KEEP_NEXT, false)),
                Toggle::Template => {}
            }
        }
    }
    let widows = value(rules.widow_control);
    if wanted.is_empty() && widows.is_none() {
        return Ok(warnings);
    }

    let Some((part, xml)) = related_part(package, REL_STYLES)? else {
        return Ok(warnings);
    };
    let root = parse(&xml)?;
    let Some(styles) = root.child("w:styles") else {
        return Ok(warnings);
    };
    let mut sheet = Sheet::read(styles, &xml);
    wanted.sort_by_key(|(id, ..)| sheet.depth(id));
    for (id, name, on) in wanted {
        if sheet.value(&id, name).unwrap_or(false) != on {
            sheet.set(&id, name, on);
        }
    }
    let mut defaults = None;
    if let Some(on) = widows {
        // Word and the specification disagree on a missing value: write it.
        if sheet.defaults.get(WIDOW_CONTROL) != Some(&on) {
            defaults = Some(property(WIDOW_CONTROL, on));
            sheet.defaults.insert(WIDOW_CONTROL, on);
        }
        let body = package.find_style_id(profile.style(StyleRole::Body))?;
        for id in [sheet.default_style.clone(), body].into_iter().flatten() {
            if sheet.value(&id, WIDOW_CONTROL) != Some(on) {
                sheet.set(&id, WIDOW_CONTROL, on);
            }
        }
    }

    let mut edits: Vec<Edit> = Vec::new();
    for style in styles.children_named("w:style") {
        let id = style.attr(&xml, "w:styleId").unwrap_or_default();
        if let Some(properties) = sheet.changes.get(&id) {
            let inner = with_properties(style, &xml, STYLE_ORDER, properties);
            edits.push(set_inner(style, &xml, inner));
        }
    }
    if let Some(property) = defaults {
        edits.push(defaults_edit(styles, &xml, property));
    }
    if !edits.is_empty() {
        package.set_part(&part, splice(&xml, edits).into_bytes());
    }
    Ok(warnings)
}

/// The value a rule asks for; `None` leaves the template as it is.
fn value(toggle: Toggle) -> Option<bool> {
    match toggle {
        Toggle::Template => None,
        Toggle::On => Some(true),
        Toggle::Off => Some(false),
    }
}

/// A paragraph property element set `on`, explicitly.
fn property(name: &str, on: bool) -> Property {
    let xml = if on {
        format!("<{name}/>")
    } else {
        format!(r#"<{name} w:val="0"/>"#)
    };
    (name.to_owned(), xml)
}

/// The paragraph properties the rules set, as the styles part has them and as the rules
/// change them.
#[derive(Default)]
struct Sheet {
    /// By paragraph style id: the style it is based on, and the values it sets itself.
    styles: HashMap<String, (Option<String>, HashMap<&'static str, bool>)>,
    /// The values of the document defaults (`w:pPrDefault`).
    defaults: HashMap<&'static str, bool>,
    /// The paragraph style with `w:default="1"`.
    default_style: Option<String>,
    /// The properties to write, by style id.
    changes: BTreeMap<String, Vec<Property>>,
}

impl Sheet {
    fn read(styles: &Element, xml: &str) -> Self {
        let values = |ppr: Option<&Element>| -> HashMap<&'static str, bool> {
            RULED
                .into_iter()
                .filter_map(|name| {
                    let element = ppr?.child(name)?;
                    Some((name, on_off(element.attr(xml, "w:val").as_deref())))
                })
                .collect()
        };
        let mut sheet = Self {
            defaults: values(
                styles
                    .child("w:docDefaults")
                    .and_then(|d| d.child("w:pPrDefault"))
                    .and_then(|d| d.child("w:pPr")),
            ),
            ..Self::default()
        };
        for style in styles.children_named("w:style") {
            let (Some(id), Some("paragraph")) = (
                style.attr(xml, "w:styleId"),
                style.attr(xml, "w:type").as_deref(),
            ) else {
                continue;
            };
            if matches!(
                style.attr(xml, "w:default").as_deref(),
                Some("1" | "true" | "on")
            ) {
                sheet.default_style.get_or_insert(id.clone());
            }
            let based_on = style.child_val(xml, "w:basedOn");
            sheet
                .styles
                .insert(id, (based_on, values(style.child("w:pPr"))));
        }
        sheet
    }

    /// The style `id` and the styles it is based on, nearest first.
    fn chain<'a>(&'a self, id: &str) -> impl Iterator<Item = &'a HashMap<&'static str, bool>> {
        let mut current = self.styles.get(id);
        std::iter::from_fn(move || {
            let (based_on, values) = current?;
            current = based_on.as_deref().and_then(|base| self.styles.get(base));
            Some(values)
        })
        .take(12)
    }

    /// How many styles the style `id` is based on, so base styles sort first.
    fn depth(&self, id: &str) -> usize {
        self.chain(id).count()
    }

    /// The value of `name` for paragraphs in style `id`: the nearest style that sets it,
    /// else the document defaults.
    fn value(&self, id: &str, name: &str) -> Option<bool> {
        self.chain(id)
            .find_map(|values| values.get(name).copied())
            .or_else(|| self.defaults.get(name).copied())
    }

    /// Sets `name` on the style `id` itself.
    fn set(&mut self, id: &str, name: &'static str, on: bool) {
        if let Some((_, values)) = self.styles.get_mut(id) {
            values.insert(name, on);
            self.changes
                .entry(id.to_owned())
                .or_default()
                .push(property(name, on));
        }
    }
}

/// The content of `parent` with `properties` set in its `w:pPr`, which goes at its place
/// in the schema `order` of `parent`'s children when it has none.
fn with_properties(parent: &Element, xml: &str, order: &[&str], properties: &[Property]) -> String {
    let current = parent
        .child("w:pPr")
        .map_or_else(Vec::new, |ppr| children(ppr, xml));
    let ppr = format!("<w:pPr>{}</w:pPr>", merge(current, properties, PPR_ORDER));
    merge(children(parent, xml), &[("w:pPr".to_owned(), ppr)], order)
}

/// The edit that sets `property` in the document defaults, creating them as needed.
fn defaults_edit(styles: &Element, xml: &str, property: Property) -> Edit {
    let Some(defaults) = styles.child("w:docDefaults") else {
        let at = styles.inner.start;
        let content = format!(
            "<w:docDefaults><w:pPrDefault><w:pPr>{}</w:pPr></w:pPrDefault></w:docDefaults>",
            property.1
        );
        return (at..at, content);
    };
    let ppr_default = match defaults.child("w:pPrDefault") {
        Some(element) => with_properties(element, xml, &["w:pPr"], &[property]),
        None => format!("<w:pPr>{}</w:pPr>", property.1),
    };
    let ppr_default = (
        "w:pPrDefault".to_owned(),
        format!("<w:pPrDefault>{ppr_default}</w:pPrDefault>"),
    );
    let inner = merge(children(defaults, xml), &[ppr_default], DEFAULTS_ORDER);
    set_inner(defaults, xml, inner)
}

/// The edit that gives `element` the content `inner`, an empty element `<x/>` included.
fn set_inner(element: &Element, xml: &str, inner: String) -> Edit {
    let raw = element.raw(xml);
    match raw.strip_suffix("/>") {
        Some(open) if element.inner.start == element.span.end => (
            element.span.clone(),
            format!("{}>{inner}</{}>", open.trim_end(), element.name),
        ),
        _ => (element.inner.clone(), inner),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lay_properties_are_explicit_and_empty_elements_open() {
        assert_eq!(property(KEEP_NEXT, true).1, "<w:keepNext/>");
        assert_eq!(property(KEEP_NEXT, false).1, r#"<w:keepNext w:val="0"/>"#);
        let xml = r#"<w:styles><w:docDefaults/></w:styles>"#;
        let root = parse(xml).unwrap();
        let styles = root.child("w:styles").unwrap();
        let edit = defaults_edit(styles, xml, property(WIDOW_CONTROL, false));
        assert_eq!(
            splice(xml, vec![edit]),
            r#"<w:styles><w:docDefaults><w:pPrDefault><w:pPr><w:widowControl w:val="0"/></w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        );
        // The paragraph defaults come after the run defaults.
        let xml = r#"<w:styles><w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults><w:style/></w:styles>"#;
        let root = parse(xml).unwrap();
        let edit = defaults_edit(
            root.child("w:styles").unwrap(),
            xml,
            property(WIDOW_CONTROL, true),
        );
        assert_eq!(
            splice(xml, vec![edit]),
            r#"<w:styles><w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault><w:pPrDefault><w:pPr><w:widowControl/></w:pPr></w:pPrDefault></w:docDefaults><w:style/></w:styles>"#
        );
    }
}
