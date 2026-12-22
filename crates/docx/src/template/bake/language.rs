//! The proofing language of the template styles (TPL-14).

use std::collections::HashMap;

use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::{Error, Profile, message};

use super::report::{BakeChange, StyleLanguage};
use crate::package::{Package, REL_STYLES};
use crate::read::{Role, Styles, on_off};
use crate::template::layout::set_inner;
use crate::template::learn::{RPR_ORDER, STYLE_ORDER, children, merge};
use crate::template::props::{full_tag, lang_element, proofing_tags, related_part};
use crate::template::xml::{Edit, Element, parse, splice};

/// Which styles in another proofing language [`align_languages`] aligns.
#[derive(Clone, Copy)]
pub(in crate::template) enum Align<'a> {
    /// Those named, by name or id (a bake, V4-D4); a name not listed fails.
    Named(&'a [String]),
    /// Every one (a conversion with `align_proofing`, TPL-14).
    All,
}

/// The styles of `docx` whose own proofing language is not `lang`'s (V4-D4): never a code
/// style of `profile` or a style based on one, nor a style that turns proofing off
/// (`w:noProof`), itself or through `w:basedOn` (LAY-10). Each one `align` asks for takes
/// `lang` with a region, as TPL-14 writes it, and so do the styles that inherit its
/// language through `w:basedOn`; a code or no-proof style among them gets its current
/// language written on itself, so that it keeps it. Returns the list and the changes made.
pub(in crate::template) fn align_languages(
    docx: &mut Package,
    profile: &Profile,
    lang: &str,
    align: Align,
) -> Result<(Vec<StyleLanguage>, Vec<BakeChange>), Error> {
    let mut listed: Vec<(String, StyleLanguage)> = Vec::new();
    let mut changes = Vec::new();
    let primary = primary_subtag(lang);
    if let Some((part, xml)) = related_part(docx, REL_STYLES)?
        && primary != UNDETERMINED
    {
        let root = parse(&xml)?;
        let styles = Styles::read(docx, profile)?;
        let element = root.child("w:styles");
        let to = element.and_then(|styles| full_tag(&primary, &proofing_tags(styles, &xml)));
        let all: Vec<&Element> = element
            .into_iter()
            .flat_map(|styles| styles.children_named("w:style"))
            .collect();
        let own = own_languages(&all, &xml);
        // The style whose own language a style shows: the nearest of its chain with one.
        let source = |id: &str| {
            styles
                .based_on_chain(id)
                .find(|link| own.contains_key(*link))
                .map(str::to_owned)
        };
        let keeps = |id: &str| {
            matches!(styles.role(Some(id)), Role::CodeBlock | Role::CodeChar)
                || no_proof(&styles, id)
        };
        let mut edits: Vec<Edit> = Vec::new();
        for style in &all {
            let (Some(id), Some(to)) = (style.attr(&xml, "w:styleId"), to.as_ref()) else {
                continue;
            };
            let Some((old, from)) = own.get(&id) else {
                continue;
            };
            if primary_subtag(from) == primary || keeps(&id) {
                continue;
            }
            let name = styles.stored_name(&id).unwrap_or(&id).to_owned();
            let aligned = match align {
                Align::Named(names) => names
                    .iter()
                    .any(|asked| asked.eq_ignore_ascii_case(&name) || *asked == id),
                Align::All => true,
            };
            let mut inherited = Vec::new();
            let mut kept = Vec::new();
            for heir in &all {
                let Some(heir_id) = heir.attr(&xml, "w:styleId") else {
                    continue;
                };
                if heir_id == id || source(&heir_id).as_deref() != Some(id.as_str()) {
                    continue;
                }
                let heir_name = styles.stored_name(&heir_id).unwrap_or(&heir_id).to_owned();
                if !keeps(&heir_id) {
                    inherited.push(heir_name);
                    continue;
                }
                if aligned {
                    edits.push(pinned_language(heir, &xml, from));
                    changes.push(BakeChange::LanguageKept {
                        style: heir_name.clone(),
                        lang: from.clone(),
                    });
                }
                kept.push(heir_name);
            }
            if aligned {
                edits.push((old.span.clone(), lang_element(&xml, Some(old), to)));
                changes.push(BakeChange::Language {
                    style: name.clone(),
                    from: from.clone(),
                    to: to.clone(),
                });
            }
            listed.push((
                id,
                StyleLanguage {
                    style: name,
                    lang: from.clone(),
                    to: to.clone(),
                    aligned,
                    inherited,
                    kept,
                },
            ));
        }
        if !edits.is_empty() {
            docx.set_part(&part, splice(&xml, edits).into_bytes());
        }
    }
    if let Align::Named(names) = align {
        check_listed(names, &listed, lang)?;
    }
    Ok((
        listed.into_iter().map(|(_, style)| style).collect(),
        changes,
    ))
}

/// The language element and value each of `styles` has of its own, by style id.
fn own_languages<'e>(styles: &[&'e Element], xml: &str) -> HashMap<String, (&'e Element, String)> {
    let mut own = HashMap::new();
    for style in styles {
        let id = style.attr(xml, "w:styleId");
        let old = style.child("w:rPr").and_then(|rpr| rpr.child("w:lang"));
        if let (Some(id), Some(old)) = (id, old)
            && let Some(value) = old.attr(xml, "w:val")
        {
            own.insert(id, (old, value));
        }
    }
    own
}

/// Fails when one of the `asked` styles, by name or id, is not among the `listed` ones,
/// those in another proofing language than `lang`.
fn check_listed(
    asked: &[String],
    listed: &[(String, StyleLanguage)],
    lang: &str,
) -> Result<(), Error> {
    let unknown: Vec<&str> = asked
        .iter()
        .filter(|asked| {
            !listed
                .iter()
                .any(|(id, style)| asked.eq_ignore_ascii_case(&style.style) || *asked == id)
        })
        .map(String::as_str)
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    let candidates: Vec<&str> = listed.iter().map(|(_, s)| s.style.as_str()).collect();
    let candidates = if candidates.is_empty() {
        "-".to_owned()
    } else {
        candidates.join(", ")
    };
    Err(Error::Usage(message::usage_align_unknown_style(
        unknown.join(", "),
        lang,
        candidates,
    )))
}

/// The edit that writes the language `lang` on the style `style` itself, in its run
/// properties, so that it keeps it when the style it is based on changes language.
fn pinned_language(style: &Element, xml: &str, lang: &str) -> Edit {
    let pin = ("w:lang".to_owned(), lang_element(xml, None, lang));
    let current = style
        .child("w:rPr")
        .map_or_else(Vec::new, |rpr| children(rpr, xml));
    let rpr = format!("<w:rPr>{}</w:rPr>", merge(current, &[pin], RPR_ORDER));
    let inner = merge(
        children(style, xml),
        &[("w:rPr".to_owned(), rpr)],
        STYLE_ORDER,
    );
    set_inner(style, xml, inner)
}

/// Whether text in the style `id` is never proofed (`w:noProof`, the nearest style of its
/// `w:basedOn` chain that says so).
fn no_proof(styles: &Styles, id: &str) -> bool {
    styles
        .run_properties(id)
        .iter()
        .rev()
        .find_map(|rpr| rpr.child("w:noProof"))
        .is_some_and(|element| on_off(element.attr("w:val")))
}
