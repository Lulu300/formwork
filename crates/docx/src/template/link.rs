//! Document properties linked to the fields that show them (`linked_properties`, TPL-40):
//! the content controls of the fields that read the same front matter key as a property's
//! `prop:` field get a data binding to the property, as Word's Insert > Quick Parts >
//! Document Property makes, so that Word keeps the property and every copy in sync. The
//! fill then writes the value into the property and the controls, as for any bound control
//! (TPL-19). The profile editor asks, before any conversion, whether each link can be made.

use formwork_core::message::{self, Text};
use formwork_core::profile::Target;
use formwork_core::{Error, Profile, Warning};
use serde::Serialize;

use super::binding::path_steps;
use super::bound_copies::holds_plain_text;
use super::fill::{text_parts, warn_once};
use super::props::{self, Standard, text_part};
use super::xml::{Edit, Element, control_alias, control_name, is_checkbox, parse, splice};
use crate::package::Package;

/// The `w:sdtPr` children that come before `w:dataBinding`, in schema order.
const BEFORE_BINDING: [&str; 8] = [
    "w:rPr",
    "w:alias",
    "w:tag",
    "w:id",
    "w:lock",
    "w:placeholder",
    "w:temporary",
    "w:showingPlcHdr",
];

/// One property to link: the binding of its controls and the names of those controls.
struct Link<'p> {
    /// The property as the profile names it.
    name: &'p str,
    standard: Standard,
    /// The front matter key whose value the property and its controls show.
    source: &'p str,
    /// The tags or titles of the controls (`cc:` targets) that show its field's value.
    controls: Vec<&'p str>,
}

/// Whether a document property can be linked to the places that show it (TPL-40), as the
/// profile editor shows it next to the property.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PropertyLink {
    /// The property, as asked.
    pub property: String,
    /// The profile links it (`linked_properties` names it, or another name of it).
    pub linked: bool,
    /// Why a link cannot be made; `None` when it can.
    pub blocked: Option<LinkBlock>,
}

/// Why a document property cannot be linked (TPL-40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum LinkBlock {
    /// A custom property: Word has no store a control can be bound to.
    Custom,
    /// No enabled field writes the property (`prop:`).
    NoField,
    /// No content control in the template shows the property's value.
    NoControl {
        /// The front matter key that supplies the value.
        key: String,
    },
    /// Every control that shows the value is bound to other data or holds no plain text.
    Control {
        /// The tag or title of the first such control.
        control: String,
    },
}

/// What binding the controls of some links would do in a template: the edits of each text
/// part, and for each link whether a control shows it, whether one can be bound and those
/// that cannot take the binding.
struct Scan {
    edits: Vec<(String, String, Vec<Edit>)>,
    /// Per link: one control at least that shows its value is bound to it, or can be.
    bound: Vec<bool>,
    /// Per link: a control shows its value.
    shown: Vec<bool>,
    /// Per link: the names of the controls that cannot take the binding.
    refused: Vec<Vec<String>>,
}

/// Binds the content controls of each linked property of `profile` to the property, in
/// the template held by `package`, and makes sure the property exists, so that Word has a
/// node to show and write. A link Formwork cannot make (a custom property, no enabled
/// field writing it, a value shown in no content control of the template, a control bound
/// to other data or holding no plain text) leaves those places as they are, filled as
/// before, with a TPL-40 warning.
pub(crate) fn bind(package: &mut Package, profile: &Profile) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::new();
    let mut links = Vec::new();
    for name in &profile.linked_properties {
        match link(profile, name) {
            Ok(link) => links.push(link),
            Err(block) => warn_once(&mut warnings, Warning::new(block.text(name))),
        }
    }
    if links.is_empty() {
        return Ok(warnings);
    }
    let scan = scan(package, &links)?;
    for (i, link) in links.iter().enumerate() {
        for control in &scan.refused[i] {
            let text = message::tpl_40_control(link.name, control.as_str());
            warn_once(&mut warnings, Warning::new(text));
        }
        if !scan.shown[i] {
            let text = message::tpl_40_no_control(link.name, link.source);
            warn_once(&mut warnings, Warning::new(text));
        }
        if scan.bound[i] && props::property(package, link.name)?.is_none() {
            props::set_property(package, link.name, "")?;
        }
    }
    for (part, xml, edits) in scan.edits {
        package.set_part(&part, splice(&xml, edits).into_bytes());
    }
    Ok(warnings)
}

/// Whether each property of `names` can be linked with `profile` in `template`, the
/// template of its variant, and whether the profile links it: what [`bind`] would do,
/// without warnings.
pub(crate) fn link_states(
    template: &[u8],
    profile: &Profile,
    names: &[String],
) -> Result<Vec<PropertyLink>, Error> {
    let package = Package::open(template)?;
    let mut states = Vec::new();
    for name in names {
        let standard = Standard::of(name);
        let linked = (profile.linked_properties.iter()).any(|other| {
            other.eq_ignore_ascii_case(name)
                || (standard.is_some() && Standard::of(other) == standard)
        });
        let blocked = match link(profile, name) {
            Err(block) => Some(block),
            Ok(link) => {
                let scan = scan(&package, std::slice::from_ref(&link))?;
                let refused = scan.refused.into_iter().flatten().next();
                match (scan.bound[0], refused) {
                    (true, _) => None,
                    (false, Some(control)) => Some(LinkBlock::Control { control }),
                    (false, None) => Some(LinkBlock::NoControl {
                        key: link.source.to_owned(),
                    }),
                }
            }
        };
        states.push(PropertyLink {
            property: name.clone(),
            linked,
            blocked,
        });
    }
    Ok(states)
}

/// What binding the controls of `links` would do in the text parts of `package`.
fn scan(package: &Package, links: &[Link]) -> Result<Scan, Error> {
    let mut scan = Scan {
        edits: Vec::new(),
        bound: vec![false; links.len()],
        shown: vec![false; links.len()],
        refused: vec![Vec::new(); links.len()],
    };
    for part in text_parts(package)? {
        let xml = text_part(package, &part)?;
        let root = parse(&xml)?;
        let mut edits = Vec::new();
        for sdt in root.descendants().into_iter().filter(|e| e.name == "w:sdt") {
            let Some(name) = control_name(sdt, &xml).filter(|_| !is_checkbox(sdt)) else {
                continue;
            };
            for (i, link) in links.iter().enumerate() {
                if !link.controls.contains(&name.as_str()) {
                    continue;
                }
                scan.shown[i] = true;
                match binding_edit(sdt, &xml, link.standard) {
                    Ok(edit) => {
                        scan.bound[i] = true;
                        edits.extend(edit);
                    }
                    Err(()) => {
                        let control = control_alias(sdt, &xml).unwrap_or_else(|| name.clone());
                        if !scan.refused[i].contains(&control) {
                            scan.refused[i].push(control);
                        }
                    }
                }
            }
        }
        if !edits.is_empty() {
            scan.edits.push((part, xml, edits));
        }
    }
    Ok(scan)
}

impl LinkBlock {
    /// The TPL-40 warning that a conversion gives for the linked property `name`.
    fn text(&self, name: &str) -> Text {
        match self {
            Self::Custom => message::tpl_40_custom(name),
            Self::NoField => message::tpl_40_no_field(name),
            Self::NoControl { key } => message::tpl_40_no_control(name, key.as_str()),
            Self::Control { control } => message::tpl_40_control(name, control.as_str()),
        }
    }
}

/// What linking the property `name` of `profile` binds, or why it cannot be linked.
fn link<'p>(profile: &'p Profile, name: &'p str) -> Result<Link<'p>, LinkBlock> {
    let standard = Standard::of(name).ok_or(LinkBlock::Custom)?;
    let (key, field) = (profile.fields.iter())
        .find(|(_, field)| {
            !field.disabled
                && matches!(&field.target, Some(Target::Property(p)) if Standard::of(p) == Some(standard))
        })
        .ok_or(LinkBlock::NoField)?;
    let source = field.source_or(key);
    let controls: Vec<&str> = (profile.fields.iter())
        .filter(|(other, field)| !field.disabled && field.source_or(other) == source)
        .filter_map(|(_, field)| match &field.target {
            Some(Target::ContentControl(control)) => Some(control.as_str()),
            _ => None,
        })
        .collect();
    if controls.is_empty() {
        return Err(LinkBlock::NoControl {
            key: source.to_owned(),
        });
    }
    Ok(Link {
        name,
        standard,
        source,
        controls,
    })
}

/// The edit that binds the content control `sdt` to `standard`, `None` when it is bound
/// to that property already, and `Err` when it cannot be: it is bound to other data, or
/// holds no plain text.
fn binding_edit(sdt: &Element, xml: &str, standard: Standard) -> Result<Option<Edit>, ()> {
    let pr = sdt.child("w:sdtPr").ok_or(())?;
    let (store, mappings, xpath) = standard.binding();
    if let Some(bound) = pr.child("w:dataBinding") {
        let same_store = bound
            .attr(xml, "w:storeItemID")
            .is_some_and(|id| id.eq_ignore_ascii_case(store));
        let same_node = (bound.attr(xml, "w:xpath").as_deref())
            .and_then(path_steps)
            .is_some_and(|steps| Some(steps) == path_steps(&xpath));
        return (same_store && same_node).then_some(None).ok_or(());
    }
    if !holds_plain_text(sdt, xml) {
        return Err(());
    }
    // Constants of the property: nothing to escape.
    let element = format!(
        r#"<w:dataBinding w:prefixMappings="{mappings}" w:xpath="{xpath}" w:storeItemID="{store}"/>"#
    );
    if pr.inner.start == pr.span.end {
        return Ok(Some((
            pr.span.clone(),
            format!("<w:sdtPr>{element}</w:sdtPr>"),
        )));
    }
    let at = (pr.children.iter())
        .filter(|child| BEFORE_BINDING.contains(&child.name.as_str()))
        .map(|child| child.span.end)
        .max()
        .unwrap_or(pr.inner.start);
    Ok(Some((at..at, element)))
}
