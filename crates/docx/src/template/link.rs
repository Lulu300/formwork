//! Document properties linked to the fields that show them (`linked_properties`, TPL-40):
//! the content controls of the fields that read the same front matter key as a property's
//! `prop:` field get a data binding to the property, as Word's Insert > Quick Parts >
//! Document Property makes, so that Word keeps the property and every copy in sync. The
//! fill then writes the value into the property and the controls, as for any bound control
//! (TPL-19).

use formwork_core::message::{self, Text};
use formwork_core::profile::Target;
use formwork_core::{Error, Profile, Warning};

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
    /// The tags or titles of the controls (`cc:` targets) that show its field's value.
    controls: Vec<&'p str>,
}

/// Binds the content controls of each linked property of `profile` to the property, in
/// the template held by `package`, and makes sure the property exists, so that Word has a
/// node to show and write. A link Formwork cannot make (a custom property, a value shown
/// in no content control, a control bound to other data or holding no plain text) leaves
/// those places as they are, filled as before, with a TPL-40 warning.
pub(crate) fn bind(package: &mut Package, profile: &Profile) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::new();
    let mut links = Vec::new();
    for name in &profile.linked_properties {
        match link(profile, name) {
            Ok(link) => links.push(link),
            Err(text) => warn_once(&mut warnings, Warning::new(text)),
        }
    }
    if links.is_empty() {
        return Ok(warnings);
    }
    for link in &links {
        if props::property(package, link.name)?.is_none() {
            props::set_property(package, link.name, "")?;
        }
    }
    for part in text_parts(package)? {
        let xml = text_part(package, &part)?;
        let root = parse(&xml)?;
        let mut edits = Vec::new();
        for sdt in root.descendants().into_iter().filter(|e| e.name == "w:sdt") {
            let Some(name) = control_name(sdt, &xml).filter(|_| !is_checkbox(sdt)) else {
                continue;
            };
            for link in links.iter().filter(|l| l.controls.contains(&name.as_str())) {
                match binding_edit(sdt, &xml, link.standard) {
                    Ok(edit) => edits.extend(edit),
                    Err(()) => {
                        let control = control_alias(sdt, &xml).unwrap_or_else(|| name.clone());
                        let text = message::tpl_40_control(link.name, control);
                        warn_once(&mut warnings, Warning::new(text));
                    }
                }
            }
        }
        if !edits.is_empty() {
            package.set_part(&part, splice(&xml, edits).into_bytes());
        }
    }
    Ok(warnings)
}

/// What linking the property `name` of `profile` binds, or the TPL-40 warning that says
/// why it cannot be linked.
fn link<'p>(profile: &'p Profile, name: &'p str) -> Result<Link<'p>, Text> {
    let standard = Standard::of(name).ok_or_else(|| message::tpl_40_custom(name))?;
    let (key, field) = (profile.fields.iter())
        .find(|(_, field)| {
            !field.disabled
                && matches!(&field.target, Some(Target::Property(p)) if Standard::of(p) == Some(standard))
        })
        .ok_or_else(|| message::tpl_40_no_field(name))?;
    let source = field.source_or(key);
    let controls: Vec<&str> = (profile.fields.iter())
        .filter(|(other, field)| !field.disabled && field.source_or(other) == source)
        .filter_map(|(_, field)| match &field.target {
            Some(Target::ContentControl(control)) => Some(control.as_str()),
            _ => None,
        })
        .collect();
    if controls.is_empty() {
        return Err(message::tpl_40_no_control(name, source));
    }
    Ok(Link {
        name,
        standard,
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
