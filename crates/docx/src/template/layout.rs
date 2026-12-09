//! The style and settings layout rules, written into the output's styles part (V4-D3), or
//! into the template by a bake (`bake.rs`): heading page breaks, keep with next and widow
//! control; the body rules go into a style of their own (`body_style.rs`). The table
//! rules and the TOC depth go into the body and the TOC Formwork writes (`write.rs`,
//! `toc.rs`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use formwork_core::layout::{HEADING_LEVELS, Toggle};
use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile, Warning};

use super::body_style;
use super::headings::heading_name;
use super::learn::{PPR_ORDER, Property, STYLE_ORDER, children, merge};
use super::props::related_part;
use super::xml::{Edit, Element, parse, splice};
use crate::model::Block;
use crate::package::{Package, REL_STYLES};
use crate::read::{Styles, on_off};
use crate::write::{
    HEADINGS, StyleKey, body_style_or_base, default_borders, style_id, table_style_facts,
    visit_blocks,
};

pub(crate) const PAGE_BREAK: &str = "w:pageBreakBefore";
pub(crate) const KEEP_NEXT: &str = "w:keepNext";
pub(crate) const KEEP_LINES: &str = "w:keepLines";
pub(crate) const WIDOW_CONTROL: &str = "w:widowControl";
/// Children of `w:docDefaults`, in schema order.
const DEFAULTS_ORDER: &[&str] = &["w:rPrDefault", "w:pPrDefault"];

/// Writes the heading and widow rules of `profile`'s layout into the styles of `package`,
/// after style learning and the deep headings (TPL-16, HDG-08), so the page break after
/// the TOC sees them (TPL-18), then the body rules into `Formwork Body` (LAY-17). The
/// rules go on styles, never on paragraphs (LAY-01). See [`plan`] for what changes.
pub(crate) fn apply(
    package: &mut Package,
    profile: &Profile,
    blocks: &[Block],
) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::new();
    let changes = plan(package, profile, blocks, &mut warnings)?;
    write(package, &changes)?;
    // After widow control, which stays on the body style that `Formwork Body` inherits.
    body_style::apply(
        package,
        profile,
        &profile.layout.rules().body,
        &mut warnings,
    )?;
    Ok(warnings)
}

/// The changes the heading and widow rules of `profile`'s layout make to the styles of
/// `package`, which a conversion writes into the output and a bake into the template
/// (L5). Nothing changes when they are all as the template.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct StyleChanges {
    /// The paragraph properties each style gets, by style id, with the value each one
    /// asks for: `w:pageBreakBefore`, `w:keepNext`, `w:keepLines` or `w:widowControl`.
    pub styles: BTreeMap<String, Vec<(&'static str, bool)>>,
    /// The widow control the document defaults get.
    pub widow_control: Option<bool>,
}

impl StyleChanges {
    /// Whether the rules change nothing: the template already does what they ask (LAY-05).
    pub fn is_empty(&self) -> bool {
        self.styles.is_empty() && self.widow_control.is_none()
    }
}

/// The changes `profile`'s heading and widow rules make to the styles of `package`:
///
/// - Each heading style gets the value its rule asks for, explicitly, `w:val="0"` for off,
///   unless it already has it, itself or through `w:basedOn` (LAY-05). Base styles come
///   first, so a heading style based on another one that changed keeps the value its own
///   rule asks for (LAY-03). Keep with next on also keeps the heading's lines together.
/// - Widow control goes into the document defaults, and into the body style when it sets
///   the other value, itself or through `w:basedOn`. When the template lacks the body
///   style, the style it will be added on (`Normal`) gets it instead.
/// - The heading styles of the levels `blocks` use are added first when the template lacks
///   them (TPL-15), so the rules reach them; their warnings go to `warnings`.
pub(crate) fn plan(
    package: &mut Package,
    profile: &Profile,
    blocks: &[Block],
    warnings: &mut Vec<Warning>,
) -> Result<StyleChanges, Error> {
    let rules = profile.layout.rules();
    let mut wanted: Vec<(String, &'static str, bool)> = Vec::new();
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
                Some(style_id(package, profile, key, warnings)?)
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
        return Ok(StyleChanges::default());
    }

    let read = Styles::read(package, profile)?;
    let mut pending = Pending::new(&read);
    wanted.sort_by_key(|(id, ..)| read.based_on_chain(id).count());
    for (id, name, on) in wanted {
        if pending.value(Some(&id), name).unwrap_or(false) != on {
            pending.set(&id, name, on);
        }
    }
    let mut widow_control = None;
    if let Some(on) = widows {
        // Word and the specification disagree on a missing value: write it.
        if pending.value(None, WIDOW_CONTROL) != Some(on) {
            widow_control = Some(on);
            pending.defaults.insert(WIDOW_CONTROL, on);
        }
        // A body style the template lacks will be added based on this one.
        if let Some(body) = body_style_or_base(package, profile)?
            && pending.value(Some(&body), WIDOW_CONTROL) != Some(on)
        {
            pending.set(&body, WIDOW_CONTROL, on);
        }
    }
    Ok(StyleChanges {
        styles: pending.changes,
        widow_control,
    })
}

/// Writes `changes` into the styles part of `package`.
pub(crate) fn write(package: &mut Package, changes: &StyleChanges) -> Result<(), Error> {
    if changes.is_empty() {
        return Ok(());
    }
    let styles = changes
        .styles
        .iter()
        .map(|(id, values)| {
            let properties = values.iter().map(|(name, on)| property(name, *on));
            (id.clone(), properties.collect())
        })
        .collect();
    let defaults = changes.widow_control.map(|on| property(WIDOW_CONTROL, on));
    set_paragraph_properties(package, &styles, defaults)
}

/// Sets paragraph properties in the styles part of `package`: those of `styles` in the
/// style of each id, replacing an element of the same name, and `defaults` in the
/// document defaults.
pub(super) fn set_paragraph_properties(
    package: &mut Package,
    styles: &BTreeMap<String, Vec<Property>>,
    defaults: Option<Property>,
) -> Result<(), Error> {
    let Some((part, xml)) = related_part(package, REL_STYLES)? else {
        return Ok(());
    };
    let root = parse(&xml)?;
    let Some(element) = root.child("w:styles") else {
        return Ok(());
    };
    let mut edits: Vec<Edit> = Vec::new();
    for style in element.children_named("w:style") {
        let id = style.attr(&xml, "w:styleId").unwrap_or_default();
        if let Some(properties) = styles.get(&id) {
            let inner = with_properties(style, &xml, STYLE_ORDER, properties);
            edits.push(set_inner(style, &xml, inner));
        }
    }
    if let Some(property) = defaults {
        edits.push(defaults_edit(element, &xml, property));
    }
    if !edits.is_empty() {
        package.set_part(&part, splice(&xml, edits).into_bytes());
    }
    Ok(())
}

/// Children of `w:tblPr`, in schema order.
const TBL_PR_ORDER: &[&str] = &[
    "w:tblStyle",
    "w:tblpPr",
    "w:tblOverlap",
    "w:bidiVisual",
    "w:tblStyleRowBandSize",
    "w:tblStyleColBandSize",
    "w:tblW",
    "w:jc",
    "w:tblCellSpacing",
    "w:tblInd",
    "w:tblBorders",
    "w:shd",
    "w:tblLayout",
    "w:tblCellMar",
    "w:tblLook",
];

/// Gives the profile's table style the default borders of `profile`'s layout (LAY-16), when
/// the template has that style and it draws none. Returns the style's name as the template
/// stores it when it changed.
pub(crate) fn bake_table_borders(
    package: &mut Package,
    profile: &Profile,
) -> Result<Option<String>, Error> {
    let Some(borders) = profile.layout.rules().table_borders else {
        return Ok(None);
    };
    let Some(id) = package.find_style_id(profile.style(StyleRole::Table))? else {
        return Ok(None);
    };
    if table_style_facts(package, Some(&id))?.borders.is_some() {
        return Ok(None);
    }
    let Some((part, xml)) = related_part(package, REL_STYLES)? else {
        return Ok(None);
    };
    let root = parse(&xml)?;
    let Some(style) = root
        .child("w:styles")
        .into_iter()
        .flat_map(|styles| styles.children_named("w:style"))
        .find(|style| style.attr(&xml, "w:styleId").as_deref() == Some(id.as_str()))
    else {
        return Ok(None);
    };
    let current = style
        .child("w:tblPr")
        .map_or_else(Vec::new, |pr| children(pr, &xml));
    let direct = ("w:tblBorders".to_owned(), default_borders(borders));
    let table_pr = format!(
        "<w:tblPr>{}</w:tblPr>",
        merge(current, &[direct], TBL_PR_ORDER)
    );
    let inner = merge(
        children(style, &xml),
        &[("w:tblPr".to_owned(), table_pr)],
        STYLE_ORDER,
    );
    let name = style.child_val(&xml, "w:name").unwrap_or(id);
    package.set_part(
        &part,
        splice(&xml, vec![set_inner(style, &xml, inner)]).into_bytes(),
    );
    Ok(Some(name))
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

/// The changes the rules make to the styles, on top of the styles part as read: a rule
/// on a base style must reach the styles based on it that are resolved after it (LAY-03),
/// and a new default must reach the body style.
struct Pending<'a> {
    styles: &'a Styles,
    /// Values set on styles, by style id and property.
    values: HashMap<(String, &'static str), bool>,
    /// Values set in the document defaults.
    defaults: HashMap<&'static str, bool>,
    /// The properties to write, by style id, with their values.
    changes: BTreeMap<String, Vec<(&'static str, bool)>>,
}

impl<'a> Pending<'a> {
    fn new(styles: &'a Styles) -> Self {
        Self {
            styles,
            values: HashMap::new(),
            defaults: HashMap::new(),
            changes: BTreeMap::new(),
        }
    }

    /// The value of `name` for paragraphs in the style `id`, changes included: the nearest
    /// style along its `basedOn` chain that sets it, else the document defaults. `None`
    /// for no style: the document defaults alone.
    fn value(&self, id: Option<&str>, name: &'static str) -> Option<bool> {
        let chain = id.into_iter().flat_map(|id| self.styles.based_on_chain(id));
        let from_styles = chain.into_iter().find_map(|link| {
            self.values
                .get(&(link.to_owned(), name))
                .copied()
                .or_else(|| {
                    let element = self.styles.own_paragraph_property(link, name)?;
                    Some(on_off(element.attr("w:val")))
                })
        });
        from_styles.or_else(|| {
            self.defaults.get(name).copied().or_else(|| {
                let (element, _) = self.styles.paragraph_property(None, name)?;
                Some(on_off(element.attr("w:val")))
            })
        })
    }

    /// Sets `name` on the style `id` itself.
    fn set(&mut self, id: &str, name: &'static str, on: bool) {
        self.values.insert((id.to_owned(), name), on);
        self.changes
            .entry(id.to_owned())
            .or_default()
            .push((name, on));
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
pub(super) fn set_inner(element: &Element, xml: &str, inner: String) -> Edit {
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
