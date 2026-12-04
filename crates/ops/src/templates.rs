//! The template of a variant: its places, the fields it suggests, what it already does
//! for each layout rule, and replacing it with a report of the fields found, matched at
//! the same position, lost and new (SPEC §10, V3 D10, TPL-20, TPL-21, TPL-22).

use std::path::Path;

use formwork_core::layout::LayoutReport;
use formwork_core::profile::{Field, FieldDefault, OptionAliases, ProfileStore, Target};
use formwork_core::{Error, FamilyPackage, Output, Profile, Warning, message};
use formwork_docx::{MatchedTarget, Place};
use indexmap::IndexMap;
use serde::Serialize;

use crate::files::read;
use crate::profiles::{template_path, variant_key, variant_template};

/// A place of a variant's template, with the fields that write there.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfilePlace {
    /// The place.
    #[serde(flatten)]
    pub place: Place,
    /// Keys of the fields whose target reaches this place, in mapping order.
    pub used_by: Vec<String>,
}

/// What [`replace_template`] found when it compared the new template with the old one.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TemplateReport {
    /// Fields whose target the new template has, possibly at another occurrence.
    pub found: Vec<ReplacedField>,
    /// Fields whose target the new template lacks, found at the same position: the new
    /// template is the same document with other texts, such as a translation (TPL-22).
    /// Each takes the new place, its date format and its options; `moved_from` is the
    /// target it had.
    pub matched: Vec<ReplacedField>,
    /// Fields whose target the new template lacks: they become disabled and keep it.
    pub lost: Vec<ReplacedField>,
    /// The fields the new template suggests that no field uses yet, by key.
    pub new: IndexMap<String, Field>,
}

/// A field of a [`TemplateReport`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReplacedField {
    /// The field key.
    pub key: String,
    /// Its target in the new template; for a lost field, the target it keeps.
    pub target: Target,
    /// Its target in the old template, when a `text:…#n` occurrence moved or the field was
    /// matched at the same position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<Target>,
}

/// The places of a template file that a field can target (`template_places` in MCP).
pub fn template_places(path: &Path) -> Result<Vec<Place>, Error> {
    formwork_docx::template_places(&read(path)?)
}

/// The places of the template of a variant of the installed profile `id` (`lang`, else
/// the default variant), each with the fields already using it.
pub fn profile_places(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<Vec<ProfilePlace>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (profile, template) = variant_template(&package, &key)?;
    let places = formwork_docx::template_places(&template)?;
    Ok(places_used_by(places, &profile.fields))
}

/// What the template of a variant of the installed profile `id` (`lang`, else the default
/// variant) already does for each layout rule, as a conversion with that variant sees it
/// (SPEC §10, V4-D3).
pub fn template_layout(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<LayoutReport, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (profile, template) = variant_template(&package, &key)?;
    formwork_docx::template_layout(&template, &profile)
}

/// What the template file at `path` already does for each layout rule of `profile`, such
/// as the profile `inspect` proposes for it (SPEC §10, `formwork inspect`).
pub fn template_file_layout(path: &Path, profile: &Profile) -> Result<LayoutReport, Error> {
    formwork_docx::template_layout(&read(path)?, profile)
}

/// `places` with the keys of the `fields` whose target reaches each one, in mapping order:
/// for the fields of an installed variant, or for fields being edited.
pub fn places_used_by(places: Vec<Place>, fields: &IndexMap<String, Field>) -> Vec<ProfilePlace> {
    places
        .into_iter()
        .map(|place| {
            let used_by = fields
                .iter()
                .filter(|(_, field)| field.target.as_ref().is_some_and(|t| place.is_target_of(t)))
                .map(|(key, _)| key.clone())
                .collect();
            ProfilePlace { place, used_by }
        })
        .collect()
}

/// The fields `inspect` proposes for the template of a variant of the installed profile
/// `id` (`lang`, else the default variant) whose place no field uses yet, by key.
pub fn suggested_fields(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<IndexMap<String, Field>, Error> {
    let package = store.load(id)?;
    variant_suggestions(&package, &variant_key(&package.family, lang)?)
}

/// [`suggested_fields`] of every variant of the installed profile `id`, by language.
pub fn profile_suggestions(
    store: &ProfileStore,
    id: &str,
) -> Result<IndexMap<String, IndexMap<String, Field>>, Error> {
    let package = store.load(id)?;
    let mut all = IndexMap::new();
    for key in package.family.variants.keys() {
        all.insert(key.clone(), variant_suggestions(&package, key)?);
    }
    Ok(all)
}

/// Gives a variant of the installed profile `id` (`lang`, else the default variant) the
/// template `file`, and reports what became of its fields (D10).
///
/// A field whose target the new template has is found; a `text:…#n` whose occurrence
/// moved gets the new one, found by its surrounding text (WRD-11). A field whose target is
/// gone but whose place is at the same position in the new template takes that place,
/// with a TPL-22 warning ([`follow_template`]). Any other field whose target is gone
/// becomes disabled and keeps its target, with a TPL-20 warning. The fields the new
/// template suggests are listed as new. The template gets the styles it lacks (TPL-15). A
/// new template that lacks where the profile's `body.start` puts the body gives a TPL-21
/// warning, also with `dry_run`, and the profile keeps its body start. The variant loses
/// its preview images, which show the old template. With `dry_run`, nothing is saved and
/// the report alone tells the matched and lost fields. Returns the report with the
/// warnings of inspecting and installing the new template, and PRF-05 for previews that
/// cannot be read.
pub fn replace_template(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    file: &Path,
    dry_run: bool,
) -> Result<Output<TemplateReport>, Error> {
    let mut package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (mut profile, old) = variant_template(&package, &key)?;
    let new = read(file)?;
    let Output {
        value: proposal,
        warnings: inspected,
    } = formwork_docx::inspect(&new)?;
    let mut report = follow_template(&mut profile, &old, &new, &proposal)?;
    let mut warnings = std::mem::take(&mut package.warnings);
    warnings.extend(inspected);
    // The profile keeps its body start: the user decides how to fix it (TPL-21).
    warnings.extend(formwork_docx::missing_body_start(&new, &profile, &key)?);
    report.new = suggestions(&new, proposal, &profile)?;
    if !dry_run {
        warnings.extend(report.warnings());
        let styled = formwork_docx::add_missing_styles(&new, &profile)?;
        warnings.extend(styled.warnings);
        let path = template_path(&key, file);
        package.templates.insert(path.clone(), styled.value);
        // The images show the old template (D11).
        package.previews.remove(&key);
        package.family.set_profile(
            &key,
            Profile {
                template: path,
                ..profile
            },
        );
        store.save(&package)?;
    }
    Ok(Output {
        value: report,
        warnings,
    })
}

/// Makes the fields of `profile`, made for the template `old`, follow the template `new`,
/// whose inspection is `proposal`, and reports what became of them; the report lists no
/// new field.
///
/// A field whose target `new` has is found, at its new occurrence for a moved `text:…#n`.
/// A field whose place `new` has at the same position is matched (TPL-22): it takes that
/// place, the date format its new text shows, and the options of a checkbox group in
/// order; the default follows its position, and the old options become aliases of the
/// new ones ([`OptionAliases`]), so a value in either language checks the same box. Any
/// other field with a target is lost: it becomes disabled and keeps its target (TPL-20).
/// The version table follows too ([`follow_version_table`]).
pub(crate) fn follow_template(
    profile: &mut Profile,
    old: &[u8],
    new: &[u8],
    proposal: &Profile,
) -> Result<TemplateReport, Error> {
    follow_version_table(profile, proposal);
    let targeted: Vec<(String, Target)> = profile
        .fields
        .iter()
        .filter_map(|(key, field)| Some((key.clone(), field.target.clone()?)))
        .collect();
    let targets: Vec<Target> = targeted.iter().map(|(_, target)| target.clone()).collect();
    // Only enabled fields are filled, so only their texts take overlapping ones.
    let filled: Vec<Target> = profile
        .fields
        .values()
        .filter(|field| !field.disabled)
        .filter_map(|field| field.target.clone())
        .collect();
    let matched = formwork_docx::match_targets(old, new, &targets, &filled)?;
    let mut report = TemplateReport::default();
    for ((key, target), found) in targeted.into_iter().zip(matched) {
        let Some(found) = found else {
            profile.fields[&key].disabled = true;
            report.lost.push(ReplacedField {
                key,
                target,
                moved_from: None,
            });
            continue;
        };
        let replaced = ReplacedField {
            key: key.clone(),
            target: found.target.clone(),
            moved_from: (found.target != target).then_some(target),
        };
        if found.by_position {
            retarget(profile, &key, found);
            report.matched.push(replaced);
        } else {
            profile.fields[&key].target = Some(found.target);
            report.found.push(replaced);
        }
    }
    Ok(report)
}

/// Makes the version table of `profile` follow a new template whose inspection,
/// `proposal`, finds one with another header, as a translated template has: it takes
/// that header, its columns and, when its sample rows show one, its date format, so that
/// the history is still written (TPL-07). The row order stays.
fn follow_version_table(profile: &mut Profile, proposal: &Profile) {
    let (Some(table), Some(found)) = (&mut profile.version_table, &proposal.version_table) else {
        return;
    };
    let same = |a: &String, b: &String| a.trim().to_lowercase() == b.trim().to_lowercase();
    if table.header.len() == found.header.len()
        && table
            .header
            .iter()
            .zip(&found.header)
            .all(|(a, b)| same(a, b))
    {
        return;
    }
    table.header = found.header.clone();
    table.columns = found.columns.clone();
    if found.date_format.is_some() {
        table.date_format = found.date_format.clone();
    }
}

/// Moves the field `key` of `profile` to the place `found` at the same position in a new
/// template (TPL-22): its target, the date format of the new text, and the options of a
/// checkbox group mapped by position, with its default and its aliases. A date shown as
/// free text (an empty format) stays so.
fn retarget(profile: &mut Profile, key: &str, found: MatchedTarget) {
    let field = &mut profile.fields[key];
    field.target = Some(found.target);
    if found.format.is_some() && field.format.as_deref() != Some("") {
        field.format = found.format;
    }
    if found.options.is_empty() {
        return;
    }
    let old = std::mem::replace(&mut field.options, found.options);
    if old.len() != field.options.len() {
        return;
    }
    if let Some(FieldDefault::Fixed(text)) = &mut field.default
        && let Some(at) = old.iter().position(|option| option == text)
    {
        *text = field.options[at].clone();
    }
    alias_options(
        &mut profile.option_aliases,
        key,
        &old,
        &profile.fields[key].options,
    );
}

/// Records the options `from` of the field `key` as aliases of the options `to` at the
/// same position, and points its aliases of `from` at `to` (TPL-22). A label that is one
/// of the options `to` needs no alias: the option wins. Lists of different lengths have no
/// positions in common.
fn alias_options(aliases: &mut OptionAliases, key: &str, from: &[String], to: &[String]) {
    if from.len() != to.len() {
        return;
    }
    let entry = aliases.entry(key.to_owned()).or_default();
    for option in entry.values_mut() {
        if let Some(at) = from.iter().position(|old| old == option) {
            *option = to[at].clone();
        }
    }
    entry.extend(from.iter().cloned().zip(to.iter().cloned()));
    entry.retain(|alias, _| !to.contains(alias));
    if entry.is_empty() {
        aliases.shift_remove(key);
    }
}

impl TemplateReport {
    /// The warnings of the fields matched at the same position (TPL-22) and lost (TPL-20).
    pub(crate) fn warnings(&self) -> Vec<Warning> {
        let matched = self.matched.iter().map(|field| {
            let old = field.moved_from.as_ref().unwrap_or(&field.target);
            message::tpl_22_matched(&field.key, old, &field.target)
        });
        let lost = (self.lost.iter()).map(|field| message::tpl_20_lost(&field.key, &field.target));
        matched.chain(lost).map(Warning::new).collect()
    }
}

/// [`suggested_fields`] of the variant `key` of `package`.
fn variant_suggestions(
    package: &FamilyPackage,
    key: &str,
) -> Result<IndexMap<String, Field>, Error> {
    let (profile, template) = variant_template(package, key)?;
    let proposal = formwork_docx::inspect(&template)?.value;
    suggestions(&template, proposal, &profile)
}

/// The fields of `proposal`, inspected from `template`, that reach no place a field of
/// `profile` already uses. A suggestion whose key a field of `profile` has takes the next
/// free one (`date-2`, reading `date`), as two fields of one template do (SPEC §10).
fn suggestions(
    template: &[u8],
    proposal: Profile,
    profile: &Profile,
) -> Result<IndexMap<String, Field>, Error> {
    let places = formwork_docx::template_places(template)?;
    let used: Vec<&Target> = profile
        .fields
        .values()
        .filter_map(|field| field.target.as_ref())
        .collect();
    let taken = |target: &Target| {
        places
            .iter()
            .filter(|place| place.is_target_of(target))
            .any(|place| used.iter().any(|t| place.is_target_of(t)))
    };
    let mut keys = profile.clone();
    let mut suggested = IndexMap::new();
    for (key, field) in proposal.fields {
        if field.target.as_ref().is_some_and(|t| !taken(t)) {
            let key = keys.add_field(key, field);
            suggested.insert(key.clone(), keys.fields[&key].clone());
        }
    }
    Ok(suggested)
}
