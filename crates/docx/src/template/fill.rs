//! Fills a template from resolved fields and the front matter: placeholders, content
//! controls, properties, choices, version table and language (SPEC §6.1, §10, TPL-01…TPL-14).

use std::time::SystemTime;

use formwork_core::front_matter::{ResolvedField, field_date_format, read_date, word_to_ldml};
use formwork_core::message::{self, Text};
use formwork_core::profile::Target;
use formwork_core::{Error, FrontMatter, Output, Profile, Warning};

use super::binding::Stores;
use super::checkbox::{holds_boxes, same_text};
use super::inspect::label_above;
use super::read_back::{self, Occurrence, Placed};
use super::xml::{
    ControlKind, Edit, Element, cell_with_text, control_name, is_checkbox, is_container,
    loosen_row_height, paragraph_with_text, paragraphs, parse, run_with_text, set_attr, splice,
};
use super::{checkbox, props, version_table};
use crate::package::{Package, REL_BASE};

/// What filling a template needs.
pub(crate) struct Context<'a> {
    pub profile: &'a Profile,
    /// The front matter, with explicit values applied.
    pub front_matter: &'a FrontMatter,
    /// Authors joined with the profile separator (FMT-06).
    pub authors: &'a str,
    pub fields: &'a [ResolvedField],
    /// The language of month and day names ([`front_matter::date_lang`]).
    pub date_lang: Option<&'a str>,
    /// The variant language, the proofing language of a document without `lang` when
    /// no language was asked for (TPL-14).
    pub lang: &'a str,
    /// The language asked for the conversion (`--lang`, MCP `lang`), the proofing
    /// language of a document without `lang` (TPL-14).
    pub explicit_lang: Option<&'a str>,
    /// The time written into the core properties (TPL-12).
    pub now: SystemTime,
}

/// The main document, then its headers and footers, in relationship order (TPL-04).
/// `text:` occurrences are counted in this order.
pub(crate) fn text_parts(package: &Package) -> Result<Vec<String>, Error> {
    let main = package.main_document()?;
    let header = format!("{REL_BASE}/header");
    let footer = format!("{REL_BASE}/footer");
    let mut parts = vec![main.clone()];
    parts.extend(
        package
            .relationships(&main)?
            .into_iter()
            .filter(|r| !r.external && (r.rel_type == header || r.rel_type == footer))
            .map(|r| r.target),
    );
    Ok(parts)
}

/// Fills the template held by `package`. Returns the `text:` occurrences it filled, for
/// the field record (WRD-11).
///
/// An optional field without a value clears its `cc:` or `text:` placeholder (a `text:`
/// label stays) and leaves `prop:` and `choice:` targets as they are, silently. A required
/// field without a value (`allow_missing`) keeps its template text, with a warning.
pub(crate) fn fill(package: &mut Package, cx: &Context) -> Result<Output<Vec<Occurrence>>, Error> {
    let mut warnings = Vec::new();
    let parts = text_parts(package)?;
    let main = &parts[0];
    // The version table goes first, so its sample rows never count as `text:` occurrences.
    if let Some(table) = &cx.profile.version_table {
        edit_part(package, main, |xml| {
            version_table::fill(
                xml,
                cx.profile,
                table,
                cx.front_matter,
                cx.date_lang,
                &mut warnings,
            )
        })?;
    }
    props::reset_core(package, cx.front_matter, cx.authors, cx.date_lang, cx.now)?;
    // `text:` fields go first: occurrences are counted on the template text (TPL-02).
    // An empty field is cleared when optional; a required one keeps its template text.
    let kept = |f: &ResolvedField| {
        f.text.is_empty() && cx.profile.fields.get(&f.key).is_some_and(|f| f.required)
    };
    let (text, others): (Vec<&ResolvedField>, Vec<&ResolvedField>) = cx
        .fields
        .iter()
        .partition(|f| matches!(f.target, Target::Text { .. }));
    let (found, placed) = fill_text(package, &parts, &text, |f| !kept(f))?;
    // Recorded now: filling content controls next may change their paragraphs.
    let occurrences = read_back::occurrences(package, &text, placed)?;
    let mut missing: Vec<&ResolvedField> = text
        .iter()
        .zip(found)
        .filter(|(f, found)| !found && !f.text.is_empty())
        .map(|(f, _)| *f)
        .collect();
    let clears = |f: &ResolvedField| !kept(f) && matches!(f.target, Target::ContentControl(_));
    for field in others
        .into_iter()
        .filter(|f| !f.text.is_empty() || clears(f))
    {
        let found = match &field.target {
            // Filled above.
            Target::Text { .. } => continue,
            Target::ContentControl(name) => {
                let style = package.find_style_id("Placeholder Text")?;
                let mut stores = Stores::load(package)?;
                let date_format = cx.profile.fields.get(&field.key).and_then(|config| {
                    let source = config.source_or(&field.key);
                    field_date_format(cx.profile, cx.front_matter, config, source)
                });
                let control = ControlValue {
                    key: &field.key,
                    name,
                    value: &field.text,
                    date_format,
                    date_lang: cx.date_lang,
                    lang: cx.lang,
                };
                let mut held = false;
                let found = each_part(package, &parts, |_, xml| {
                    fill_control(
                        xml,
                        &control,
                        style.as_deref(),
                        &mut stores,
                        &mut warnings,
                        &mut held,
                    )
                })?;
                stores.save(package);
                found || held
            }
            Target::Property(name) => {
                props::set_property(package, name, &field.text)?;
                each_part(package, &parts, |_, xml| {
                    props::refresh_fields(xml, name, &field.text)
                })?;
                true
            }
            Target::Choice(label) => {
                let options = cx
                    .profile
                    .fields
                    .get(&field.key)
                    .map_or(&[][..], |f| f.options.as_slice());
                // A label of another language names the option at its position (TPL-22).
                let value = cx.profile.option_for(&field.key, &field.text);
                let mut unknown = false;
                let group = (field.key.as_str(), label.as_str());
                let found = each_part(package, &parts, |_, xml| {
                    fill_choice(xml, group, value, options, &mut unknown)
                })?;
                if unknown {
                    warnings.push(Warning::new(message::tpl_06_not_an_option(
                        format!("{:?}", field.text),
                        &field.target,
                    )));
                }
                found || unknown
            }
        };
        if !found && !field.text.is_empty() {
            missing.push(field);
        }
    }
    for field in missing {
        warnings.push(Warning::new(not_found(field)));
    }
    for field in cx.fields.iter().filter(|f| kept(f)) {
        warnings.push(Warning::new(required_empty(field)));
    }
    props::set_language(
        package,
        cx.profile,
        cx.front_matter.lang.as_deref().or(cx.explicit_lang),
        cx.lang,
        &mut warnings,
    )?;
    Ok(Output {
        value: occurrences,
        warnings,
    })
}

/// The warning for a field whose target is missing: TPL-06 for a check box choice, else TPL-01.
fn not_found(field: &ResolvedField) -> Text {
    match field.target {
        Target::Choice(_) => message::tpl_06_not_found(&field.target, &field.key),
        _ => message::tpl_01_not_found(&field.target, &field.key),
    }
}

/// The warning for a required field left empty: TPL-06 for a check box choice, else TPL-01.
fn required_empty(field: &ResolvedField) -> Text {
    match field.target {
        Target::Choice(_) => message::tpl_06_required_empty(&field.key, &field.target),
        _ => message::tpl_01_required_empty(&field.key, &field.target),
    }
}

/// Replaces a part with the result of `edit`, when it gives one.
fn edit_part(
    package: &mut Package,
    name: &str,
    edit: impl FnOnce(&str) -> Result<Option<String>, Error>,
) -> Result<(), Error> {
    let xml = props::text_part(package, name)?;
    if let Some(new) = edit(&xml)? {
        package.set_part(name, new.into_bytes());
    }
    Ok(())
}

/// Applies the edits `edit` finds in each part, given its name and text, and loosens the
/// height of the table rows they touch (TPL-17). Returns whether any part had edits.
fn each_part(
    package: &mut Package,
    parts: &[String],
    mut edit: impl FnMut(&str, &str) -> Result<Vec<Edit>, Error>,
) -> Result<bool, Error> {
    let mut found = false;
    for part in parts {
        let xml = props::text_part(package, part)?;
        let mut edits = edit(part, &xml)?;
        if !edits.is_empty() {
            found = true;
            edits.extend(loosened_rows(&xml, &edits)?);
            package.set_part(part, splice(&xml, edits).into_bytes());
        }
    }
    Ok(found)
}

/// Edits that turn the `exact` height of each table row holding one of `edits` into
/// `atLeast`, so a longer value stays readable (TPL-17).
fn loosened_rows(xml: &str, edits: &[Edit]) -> Result<Vec<Edit>, Error> {
    let root = parse(xml)?;
    let inside = |at: usize| edits.iter().any(|(range, _)| range.contains(&at));
    Ok(root
        .descendants()
        .into_iter()
        .filter(|row| row.name == "w:tr" && edits.iter().any(|(r, _)| row.span.contains(&r.start)))
        .filter_map(|row| loosen_row_height(row, xml))
        .filter(|(range, _)| !inside(range.start))
        .collect())
}

/// Replaces the placeholders of `text:` fields across runs in body, headers and footers
/// (TPL-01…TPL-04), in one pass so occurrences keep their template numbers (TPL-02).
/// Each field takes its `#n` occurrence, or every other match without one; only the
/// fields `fills` accepts replace their text, the others keep it. Returns whether each
/// field found its text, and where each matched occurrence now sits, for read-back.
fn fill_text(
    package: &mut Package,
    parts: &[String],
    fields: &[&ResolvedField],
    fills: impl Fn(&ResolvedField) -> bool,
) -> Result<(Vec<bool>, Vec<Placed>), Error> {
    let target = |field: &ResolvedField| match &field.target {
        Target::Text {
            placeholder,
            occurrence,
        } => (placeholder.clone(), *occurrence),
        _ => (String::new(), None),
    };
    let targets: Vec<(String, Option<usize>)> = fields.iter().map(|f| target(f)).collect();
    let mut placeholders: Vec<&str> = Vec::new();
    for (placeholder, _) in &targets {
        if !placeholders.contains(&placeholder.as_str()) {
            placeholders.push(placeholder);
        }
    }
    let mut seen = vec![0; placeholders.len()];
    let mut found = vec![false; fields.len()];
    let mut placed = Vec::new();
    each_part(package, parts, |part, xml| {
        let root = parse(xml)?;
        let mut edits = Vec::new();
        for (index, paragraph) in paragraphs(&root, xml).iter().enumerate() {
            let mut replacements = Vec::new();
            // Bytes added to the paragraph text by the replacements before the current one.
            let (mut grown, mut shrunk) = (0, 0);
            for (at, k) in find_placeholders(&paragraph.text, &placeholders) {
                seen[k] += 1;
                let placeholder = placeholders[k];
                let mine = |i: &usize| targets[*i].0 == placeholder;
                let field = (0..fields.len())
                    .filter(mine)
                    .find(|&i| targets[i].1 == Some(seen[k]))
                    .or_else(|| {
                        (0..fields.len())
                            .filter(mine)
                            .find(|&i| targets[i].1.is_none())
                    });
                let Some(i) = field else {
                    continue;
                };
                let shown = if fills(fields[i]) {
                    found[i] = true;
                    replacements.push((at..at + placeholder.len(), fields[i].text.clone()));
                    fields[i].text.as_str()
                } else {
                    placeholder
                };
                let start = at + grown - shrunk;
                placed.push(Placed {
                    field: i,
                    part: part.to_owned(),
                    paragraph: index,
                    value: start..start + shown.len(),
                    above: label_above(&root, xml, paragraph, placeholder).is_some(),
                });
                grown += shown.len();
                shrunk += placeholder.len();
            }
            edits.extend(paragraph.replace(&replacements));
        }
        Ok(edits)
    })?;
    Ok((found, placed))
}

/// Where the placeholders occur in `text`, as (offset, placeholder index), scanning left
/// to right and taking the longest placeholder at each offset. Inspection numbers `#n`
/// occurrences with the same scan, so a placeholder inside a longer one never counts.
pub(super) fn find_placeholders(text: &str, placeholders: &[&str]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let longest = (0..placeholders.len())
            .filter(|&k| !placeholders[k].is_empty() && text[at..].starts_with(placeholders[k]))
            .max_by_key(|&k| placeholders[k].len());
        match longest {
            Some(k) => {
                found.push((at, k));
                at += placeholders[k].len();
            }
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

/// Whether filling leaves a content control as it is (TPL-24): a repeating section, a
/// control holding other controls, or one around checkboxes, which marks their group.
pub(super) fn holds_no_text(sdt: &Element, xml: &str) -> bool {
    is_container(sdt, xml) || holds_boxes(sdt, xml)
}

/// A `cc:` field value, as [`fill_control`] writes it.
struct ControlValue<'a> {
    /// The field's key, which warnings name.
    key: &'a str,
    /// The tag or title of the controls.
    name: &'a str,
    /// The text to show.
    value: &'a str,
    /// The field's date format, which the value of a date control is written in.
    date_format: Option<&'a str>,
    /// The language of month and day names.
    date_lang: Option<&'a str>,
    /// The variant language, which a date control should pick dates in (TPL-26).
    lang: &'a str,
}

/// Adds `warning` unless it was given already, e.g. for the same control in another part.
pub(super) fn warn_once(warnings: &mut Vec<Warning>, warning: Warning) {
    if !warnings.contains(&warning) {
        warnings.push(warning);
    }
}

/// Edits that set the text of every content control tagged or titled `control.name`.
/// The placeholder look is dropped, so Word shows the value. A data binding stays, and
/// the value goes into its node of `stores` too (TPL-19); a binding that cannot be
/// written would show the old value again in Word, so it is dropped with a warning.
/// A date control gets the date as `w:fullDate`, as Word sets it when a date is picked;
/// it is removed when the value reads as no date. A value outside a drop-down list is
/// written with a warning (TPL-25), and a date control set to another language than the
/// variant's warns (TPL-26). A control that holds other controls or checkboxes, or a
/// repeating section, is left as it is with a warning (TPL-24), and sets `held`.
fn fill_control(
    xml: &str,
    control: &ControlValue,
    placeholder_style: Option<&str>,
    stores: &mut Stores,
    warnings: &mut Vec<Warning>,
    held: &mut bool,
) -> Result<Vec<Edit>, Error> {
    let (name, value) = (control.name, control.value);
    let root = parse(xml)?;
    let mut edits: Vec<Edit> = Vec::new();
    for sdt in root.descendants() {
        let inside_edited = edits.iter().any(|(r, _)| r.contains(&sdt.span.start));
        if sdt.name != "w:sdt"
            || inside_edited
            || is_checkbox(sdt)
            || control_name(sdt, xml).as_deref() != Some(name)
        {
            continue;
        }
        let (Some(pr), Some(content)) = (sdt.child("w:sdtPr"), sdt.child("w:sdtContent")) else {
            continue;
        };
        if holds_no_text(sdt, xml) {
            *held = true;
            warn_once(
                warnings,
                Warning::new(message::tpl_24_not_filled(control.key)),
            );
            continue;
        }
        match ControlKind::of(sdt, xml) {
            ControlKind::Date { format, lid } => {
                let control_format = format.map(|format| {
                    let ldml = word_to_ldml(&format);
                    for warning in ldml.warnings {
                        warn_once(warnings, warning);
                    }
                    ldml.value
                });
                let iso = [control.date_format, control_format.as_deref()]
                    .into_iter()
                    .flatten()
                    .find_map(|format| read_date(value, format, control.date_lang));
                let full = iso.map(|iso| format!("{iso}T00:00:00Z"));
                if let Some(date) = pr.child("w:date") {
                    edits.extend(set_attr(date, xml, "w:fullDate", full.as_deref()));
                }
                let primary = |tag: &str| tag.split(['-', '_']).next().unwrap_or("").to_lowercase();
                if let Some(lid) = lid.filter(|lid| {
                    !matches!(control.lang, "" | "und") && primary(lid) != primary(control.lang)
                }) {
                    let warning = message::tpl_26_date_language(control.key, lid, control.lang);
                    warn_once(warnings, Warning::new(warning));
                }
            }
            ControlKind::DropDown(items)
                if !value.is_empty() && !items.iter().any(|item| same_text(item, value)) =>
            {
                let warning = message::tpl_25_not_in_list(format!("{value:?}"), control.key);
                warn_once(warnings, Warning::new(warning));
            }
            _ => {}
        }
        let new = control_content(content, xml, value);
        let new = match placeholder_style {
            Some(id) => new
                .replace(&format!(r#"<w:rStyle w:val="{id}"/>"#), "")
                .replace("<w:rPr></w:rPr>", ""),
            None => new,
        };
        if let Some(binding) = pr.child("w:dataBinding") {
            let written = match (
                binding.attr(xml, "w:storeItemID"),
                binding.attr(xml, "w:xpath"),
            ) {
                (Some(store), Some(xpath)) => stores.set(&store, &xpath, value),
                _ => false,
            };
            if !written {
                warnings.push(Warning::new(message::tpl_19_binding_dropped(name)));
                edits.push((binding.span.clone(), String::new()));
            }
        }
        if let Some(e) = pr.child("w:showingPlcHdr") {
            edits.push((e.span.clone(), String::new()));
        }
        edits.push((content.inner.clone(), new));
    }
    Ok(edits)
}

/// New content of a content control holding `value`, at its level: block, cell or inline.
fn control_content(content: &Element, xml: &str, value: &str) -> String {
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

/// Edits that check the option matching `value` of the groups of a `choice:` field, by
/// its key and label (`group`, [`checkbox::find`]): TPL-06, TPL-27. The template option
/// text matches first, then the position of `value` in `options`. Sets `unknown` when a
/// group exists but no option matches.
fn fill_choice(
    xml: &str,
    (key, label): (&str, &str),
    value: &str,
    options: &[String],
    unknown: &mut bool,
) -> Result<Vec<Edit>, Error> {
    let root = parse(xml)?;
    let paragraphs = paragraphs(&root, xml);
    let mut edits = Vec::new();
    for group in checkbox::find(checkbox::groups(&paragraphs, xml), key, label) {
        let chosen = group
            .options
            .iter()
            .position(|o| same_text(&o.label, value))
            .or_else(|| options.iter().position(|o| same_text(o, value)))
            .filter(|&i| i < group.options.len());
        match chosen {
            Some(chosen) => edits.extend(checkbox::check(&group, chosen, &paragraphs, xml)),
            None => *unknown = true,
        }
    }
    Ok(edits)
}
