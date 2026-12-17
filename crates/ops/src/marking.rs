//! Marking in profiles (4.1, STUDY-74, TPL-28, TPL-29): the copy of a template that a
//! profile works with carries its fields as invisible content controls, and the profile
//! keeps the user's file as given next to it (D2). New profiles, new languages and
//! replaced templates are marked by themselves; an existing profile is marked on request
//! ([`mark_template`]), never silently (D3).

use std::path::Path;

use formwork_core::family::original_path;
use formwork_core::profile::{ProfileStore, Target};
use formwork_core::{Error, FamilyPackage, Output, Profile, Warning, message};
use indexmap::IndexMap;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::files::{ensure_absent, write};
use crate::profiles::{save_with_flush_warning, variant_key, variant_template};

/// The prefix of the tag of a mark: `formwork:<key>`.
const MARK_PREFIX: &str = "formwork:";

/// What happened to the previews of a variant when its template was marked (R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewsAfterMark {
    /// The variant has no previews.
    None,
    /// Marks are invisible, so the pages look the same: the previews stay current.
    Kept,
    /// The previews were already out of date before marking, and still are.
    Stale,
}

/// What [`mark_template`] did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MarkReport {
    /// The variant marked, by language.
    pub lang: String,
    /// The keys of the fields now marked in the template, in mapping order.
    pub marked: Vec<String>,
    /// The template changed; `false` when it was marked already.
    pub changed: bool,
    /// The template as it was became the variant's original, as the variant had none.
    pub original_stored: bool,
    /// What became of the variant's previews.
    pub previews: PreviewsAfterMark,
}

/// Marks the fields of a variant of the installed profile `id` (`lang`, else the default
/// variant) in its template: `profile template mark`, MCP `mark_template`. The profile
/// keeps the template as it is as the variant's original unless it has one, so the user's
/// file is never lost. A variant whose fields target marks that its template lost (a
/// Formwork 4.0 replace) takes the template as it is for its original, with a PRF-11
/// warning, and its fields without a mark are disabled (TPL-20). Fields whose place is
/// marked target `cc:formwork:<key>`; a place that cannot be marked stays as it is with a
/// TPL-28 warning. A variant already marked, or whose lost fields are disabled already, changes
/// nothing. Marks are invisible, so the variant's previews stay current (R4).
/// With `dry_run`, nothing is saved and the report tells what would be.
pub fn mark_template(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    dry_run: bool,
) -> Result<Output<MarkReport>, Error> {
    let mut package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    // The template must exist before anything is changed.
    variant_template(&package, &key)?;
    let (word, all) = (package.word_hash()?, package.hash()?);
    let (profile, template) = variant_template(&package, &key)?;
    // A template swapped by Formwork 4.0 has lost the marks its fields still target: its
    // original is stale, and the template as it is takes its place (PRF-11).
    let stale = package.family.variants[&key].original.is_some()
        && profile
            .fields
            .values()
            .any(|field| is_marked(field) && !field.disabled)
        && !has_marks(&template)?;
    let original_stored = package.family.variants[&key].original.is_none() || stale;
    let mut notes = Vec::new();
    if stale {
        notes.push(Warning::new(message::prf_11_template_unmarked(id, &key)));
        notes.extend(disable_lost_marks(&mut package, &key, &template)?);
    }
    if original_stored {
        let path = profile.template.expect("a variant with a template");
        set_original(&mut package, &key, &path, template);
    }
    let Output {
        value: marked,
        mut warnings,
    } = mark_variant(&mut package, &key)?;
    warnings.splice(0..0, notes);
    let previews = keep_previews(&mut package, &key, &word, &all)?;
    warnings.extend(package.size_warning());
    let changed = original_stored || marked.changed;
    let report = MarkReport {
        lang: key,
        marked: marked.keys,
        changed,
        original_stored,
        previews,
    };
    if changed && !dry_run {
        warnings.extend(save_with_flush_warning(store, &package)?.warnings);
    }
    warnings.splice(0..0, std::mem::take(&mut package.warnings));
    Ok(Output {
        value: report,
        warnings,
    })
}

/// Which template [`export_template_as`] writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateVersion {
    /// The copy the profile works with, as it is: marked once the profile is.
    Marked,
    /// The file as the user gave it.
    Original,
}

/// Writes the template of a variant of the installed profile `id` (`lang`, else the
/// default variant) to `out`, as [`TemplateVersion`] says (`profile template export`, MCP
/// `export_template`). An existing file fails with [`Error::OutputExists`] unless `force`.
///
/// A variant without an original, which a profile never marked has, gives its template as
/// it is. One whose original is lost (PRF-11: a file Formwork 4.0 left out, or a variant
/// it copied) gives the template with its marks taken off, with a PRF-11 warning: it
/// reads as the user's file but may differ in its run boundaries.
pub fn export_template_as(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    version: TemplateVersion,
    out: &Path,
    force: bool,
) -> Result<Output<()>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (_, template) = variant_template(&package, &key)?;
    let mut warnings = package.warnings.clone();
    let bytes = match version {
        TemplateVersion::Marked => template,
        TemplateVersion::Original => match original_of(&package, &key) {
            Some(original) => original.to_vec(),
            None => {
                let clean = formwork_docx::unmark(&template)?;
                if clean != template {
                    warnings.push(Warning::new(message::prf_11_original_missing(id, &key)));
                }
                clean
            }
        },
    };
    ensure_absent(out, force)?;
    write(out, &bytes)?;
    Ok(Output {
        value: (),
        warnings,
    })
}

/// The original template of the variant `key` of `package`, as the user gave it.
pub(crate) fn original_of<'a>(package: &'a FamilyPackage, key: &str) -> Option<&'a [u8]> {
    let path = package.family.variants.get(key)?.original.as_ref()?;
    package.unknown_files.get(path).map(Vec::as_slice)
}

/// Makes `bytes`, the template as the user gave it, the original of the variant `key` of
/// `package`, whose marked copy is at `template`, replacing the one it had.
pub(crate) fn set_original(package: &mut FamilyPackage, key: &str, template: &str, bytes: Vec<u8>) {
    let path = original_path(key, template);
    package.unknown_files.insert(path.clone(), bytes);
    if let Some(variant) = package.family.variants.get_mut(key)
        && let Some(old) = variant.original.replace(path.clone())
        && old != path
    {
        package.unknown_files.remove(&old);
    }
}

/// What [`mark_variant`] found.
pub(crate) struct Marks {
    /// The keys of the fields whose places are all marked, in mapping order.
    pub keys: Vec<String>,
    /// The template changed.
    pub changed: bool,
}

/// Marks the places of the fields of the variant `key` in its template in `package`, and
/// gives each field whose places are all marked the target `cc:formwork:<key>` (`choice:`
/// groups keep theirs, D1). Marks the template has already come in step with the profile.
pub(crate) fn mark_variant(package: &mut FamilyPackage, key: &str) -> Result<Output<Marks>, Error> {
    rewrite(package, key, formwork_docx::mark)
}

/// Brings the marks of the variant `key` in step with its fields after an edit (TPL-29):
/// only when the variant is marked, so that a profile is never marked by an edit. Returns
/// whether the template changed.
pub(crate) fn remark_variant(
    package: &mut FamilyPackage,
    key: &str,
) -> Result<Output<bool>, Error> {
    let variant = &package.family.variants[key];
    if variant.template.is_none() || !is_marked_variant(variant) {
        return Ok(Output {
            value: false,
            warnings: Vec::new(),
        });
    }
    let done = rewrite(package, key, formwork_docx::remark)?;
    Ok(Output {
        value: done.value.changed,
        warnings: done.warnings,
    })
}

/// Whether a variant is marked: it keeps an original, or a field targets a mark.
pub(crate) fn is_marked_variant(variant: &formwork_core::family::Variant) -> bool {
    variant.original.is_some() || variant.fields.values().any(is_marked)
}

/// The key of the first field of `fields` that targets one control of a mark by its
/// number, `cc:formwork:<key>#n`: only a marked template has such controls (TPL-29).
pub(crate) fn numbered_mark(
    fields: &IndexMap<String, formwork_core::profile::Field>,
) -> Option<&str> {
    fields.iter().find_map(|(key, field)| match &field.target {
        Some(target @ Target::ContentControl(tag))
            if is_mark_target(target) && mark_base(tag) != tag =>
        {
            Some(key.as_str())
        }
        _ => None,
    })
}

/// A marking function of the docx crate: [`formwork_docx::mark`] or [`formwork_docx::remark`].
type Engine = fn(&[u8], &Profile, &str) -> Result<Output<formwork_docx::Marked>, Error>;

/// Runs `engine` ([`formwork_docx::mark`] or [`formwork_docx::remark`]) on the template of
/// the variant `key` and stores the marked template and the targets it gives.
fn rewrite(package: &mut FamilyPackage, key: &str, engine: Engine) -> Result<Output<Marks>, Error> {
    let (mut profile, template) = variant_template(package, key)?;
    let Output {
        value: marked,
        warnings,
    } = engine(&template, &profile, key)?;
    let path = profile.template.clone().expect("a variant with a template");
    let changed = marked.template != template;
    for (field, target) in &marked.targets {
        if let Some(entry) = profile.fields.get_mut(field) {
            entry.target = Some(target.clone());
        }
    }
    // The fields marked now by a control, in mapping order: a checkbox group keeps its
    // `choice:` target, and a lost field its old mark.
    let keys = (profile.fields.keys())
        .filter(|field| marked.targets.get(*field).is_some_and(is_mark_target))
        .cloned()
        .collect();
    package.templates.insert(path, marked.template);
    package.family.set_profile(key, profile);
    Ok(Output {
        value: Marks { keys, changed },
        warnings,
    })
}

/// Disables the fields of the variant `key` whose mark `template` lacks, so that the user
/// places them again, with a TPL-20 warning for each.
fn disable_lost_marks(
    package: &mut FamilyPackage,
    key: &str,
    template: &[u8],
) -> Result<Vec<Warning>, Error> {
    let present: Vec<String> = formwork_docx::template_places(template)?
        .into_iter()
        .filter_map(|place| match place.target {
            Target::ContentControl(tag) => Some(mark_base(&tag).to_owned()),
            _ => None,
        })
        .collect();
    let mut warnings = Vec::new();
    for (field, entry) in &mut package.family.variants[key].fields {
        match &entry.target {
            Some(target @ Target::ContentControl(tag))
                if is_mark_target(target) && !present.iter().any(|p| p == mark_base(tag)) =>
            {
                entry.disabled = true;
                warnings.push(Warning::new(message::tpl_20_lost(
                    field,
                    target.to_string(),
                )));
            }
            _ => {}
        }
    }
    Ok(warnings)
}

/// Whether `target` is a mark: `cc:formwork:<key>`.
fn is_mark_target(target: &Target) -> bool {
    matches!(target, Target::ContentControl(name) if name.starts_with(MARK_PREFIX))
}

/// Whether the field targets a mark.
fn is_marked(field: &formwork_core::profile::Field) -> bool {
    field.target.as_ref().is_some_and(is_mark_target)
}

/// Whether a template carries marks of its own: a content control tagged
/// `formwork:<key>`, as a user or another Formwork made it.
pub(crate) fn has_marks(template: &[u8]) -> Result<bool, Error> {
    Ok(formwork_docx::template_places(template)?
        .iter()
        .any(|place| is_mark_target(&place.target)))
}

/// Gives the fields of `profile` that target a mark of `old` a `text:` target for the
/// sample text of that mark, and returns `old` without its marks: the frame in which
/// [`formwork_docx::match_targets`] pairs the places with a new template that has no
/// marks (STUDY-74 §1.4). A text shown in several places takes `#n` in the order of the
/// marks, as filling counts them. An `old` without marks comes back as it is. Also returns
/// the marks the fields had, by key, for those that are lost to give back.
pub(crate) fn marks_as_text(
    profile: &mut Profile,
    old: &[u8],
) -> Result<(Vec<u8>, BTreeMap<String, Target>), Error> {
    let marked: Vec<String> = profile
        .fields
        .iter()
        .filter(|(_, field)| is_marked(field))
        .map(|(key, _)| key.clone())
        .collect();
    if marked.is_empty() {
        return Ok((old.to_vec(), BTreeMap::new()));
    }
    let samples: Vec<(String, String)> = formwork_docx::template_places(old)?
        .into_iter()
        .filter_map(|place| match place.target {
            Target::ContentControl(tag) => Some((tag, place.text)),
            _ => None,
        })
        .collect();
    let clean = formwork_docx::unmark(old)?;
    let mut was = BTreeMap::new();
    for key in &marked {
        let Some(Target::ContentControl(tag)) = profile.fields[key].target.clone() else {
            continue;
        };
        // A field marked in several places has `formwork:<key>#n` places: it becomes one
        // text target when they all show the same text, else it stays lost.
        let shown: Vec<&String> = (samples.iter())
            .filter(|(name, _)| mark_base(name) == tag)
            .map(|(_, text)| text)
            .collect();
        let Some(&sample) = shown.first() else {
            continue;
        };
        if shown.iter().any(|text| *text != sample) {
            continue;
        }
        // The other fields whose mark shows the same text share its occurrences, in
        // the order of their marks.
        let same: Vec<&str> = samples
            .iter()
            .filter(|(name, text)| text == sample && is_field_tag(profile, mark_base(name)))
            .map(|(name, _)| name.as_str())
            .collect();
        let rank = same.iter().position(|name| mark_base(name) == tag);
        let occurrence = (same.len() > 1 && shown.len() == 1).then(|| rank.unwrap_or(0) + 1);
        let text = Target::Text {
            placeholder: sample.clone(),
            occurrence,
        };
        let mark = profile.fields[key].target.replace(text);
        was.extend(mark.map(|mark| (key.clone(), mark)));
    }
    Ok((clean, was))
}

/// The tag of a place name: `formwork:signature#2` is a place of the mark
/// `formwork:signature`.
fn mark_base(name: &str) -> &str {
    match name.rsplit_once('#') {
        Some((tag, n)) if n.parse::<usize>().is_ok() => tag,
        _ => name,
    }
}

/// Whether a field of `profile` targets the mark `tag`.
fn is_field_tag(profile: &Profile, tag: &str) -> bool {
    profile
        .fields
        .values()
        .any(|field| matches!(&field.target, Some(Target::ContentControl(name)) if name == tag))
}

/// Re-stamps the previews of `package` rendered from the hashes `word` and `all` of the
/// package before marking, since marks do not change what a page looks like (R4): they
/// stay current. Previews that were out of date stay so.
fn keep_previews(
    package: &mut FamilyPackage,
    key: &str,
    word: &str,
    all: &str,
) -> Result<PreviewsAfterMark, Error> {
    let (new_word, new_all) = (package.word_hash()?, package.hash()?);
    let mut state = PreviewsAfterMark::None;
    for (lang, previews) in &mut package.previews {
        let current = match previews.record.hash.as_deref() {
            Some(hash) if hash == word => Some(new_word.clone()),
            Some(hash) if hash == all => Some(new_all.clone()),
            _ => None,
        };
        if lang == key {
            state = match current {
                Some(_) => PreviewsAfterMark::Kept,
                None => PreviewsAfterMark::Stale,
            };
        }
        if current.is_some() {
            previews.record.hash = current;
        }
    }
    Ok(state)
}
