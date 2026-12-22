//! The template of a variant: its places, the fields it suggests, what it already does
//! for each layout rule, replacing it with a report of the fields found, matched at the
//! same position, lost and new and a check of the new template (SPEC §10, V3 D10, TPL-20,
//! TPL-21, TPL-22, TPL-23), copying it from another language (TPL-36), editing its fixed
//! texts (TPL-31 to TPL-35), and baking the variant's layout rules into it (L5).

mod bake;
mod fixed_texts;
mod follow;
mod replace;
mod styles;

pub use bake::{BakeOutcome, BakeRequest, bake_template};
pub use fixed_texts::{EditedTexts, edit_template_texts, template_texts};
pub(crate) use follow::follow_template;
pub use replace::{Replaced, ReplacedField, copy_template, replace_template};
pub use styles::{StyleKind, TemplateStyle, template_styles};

use std::path::Path;

use formwork_core::family::template_lang;
use formwork_core::layout::LayoutReport;
use formwork_core::profile::{Field, ProfileStore, Target};
use formwork_core::{Error, FamilyPackage, Output, Profile, Warning, message};
use formwork_docx::{Place, PropertyLink};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::files::read;
use crate::profiles::{variant_key, variant_template};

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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
    /// The fields of a language that had no Word template that its first one has no place
    /// for: they become disabled and keep their settings. Empty for any other replace.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled: Vec<String>,
    /// The fields whose places Formwork marked in the new copy of the template (4.1,
    /// TPL-28), by key; empty when the new template carries its own marks or nothing was
    /// marked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marked: Vec<String>,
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

/// The fields and linked properties being edited, and the properties to ask about: what
/// [`profile_links`] and [`template_links`] check against a template.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LinkQuery {
    /// The fields of the variant being edited.
    pub fields: IndexMap<String, Field>,
    /// The properties the variant being edited links (`linked_properties`).
    pub linked: Vec<String>,
    /// The properties to report, by name.
    pub names: Vec<String>,
}

/// Whether each property of `query` can be linked to the places that show it in the
/// template of a variant of the installed profile `id` (`lang`, else the default variant),
/// with the fields being edited, and the TPL-40 reason when it cannot (SPEC §6.1).
pub fn profile_links(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    query: LinkQuery,
) -> Result<Vec<PropertyLink>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (profile, template) = variant_template(&package, &key)?;
    links_in(&template, profile, query)
}

/// [`profile_links`] for the template file `path` of a profile not installed yet.
pub fn template_links(path: &Path, query: LinkQuery) -> Result<Vec<PropertyLink>, Error> {
    let template = read(path)?;
    // Only the fields and links count: the proposal stands for the rest.
    let proposal = formwork_docx::inspect(&template)?.value;
    links_in(&template, proposal, query)
}

/// [`formwork_docx::property_links`] of `template` with `profile` given the fields and
/// links of `query`.
fn links_in(
    template: &[u8],
    profile: Profile,
    query: LinkQuery,
) -> Result<Vec<PropertyLink>, Error> {
    let profile = Profile {
        fields: query.fields,
        linked_properties: query.linked,
        ..profile
    };
    formwork_docx::property_links(template, &profile, &query.names)
}

/// What the template of a variant of the installed profile `id` (`lang`, else the default
/// variant) already does for each layout rule, as a conversion with that variant sees it
/// (SPEC §10, V4-D3).
pub fn template_layout(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<LayoutReport, Error> {
    variant_layout(&store.load(id)?, lang)
}

/// [`template_layout`] of a variant of `package`, a profile already loaded.
pub fn variant_layout(package: &FamilyPackage, lang: Option<&str>) -> Result<LayoutReport, Error> {
    let key = variant_key(&package.family, lang)?;
    let (profile, template) = variant_template(package, &key)?;
    formwork_docx::template_layout(&template, &profile)
}

/// What the template file at `path` already does for each layout rule of `profile`, such
/// as the profile `inspect` proposes for it (SPEC §10).
pub fn template_file_layout(path: &Path, profile: &Profile) -> Result<LayoutReport, Error> {
    formwork_docx::template_layout(&read(path)?, profile)
}

/// A template file inspected (`formwork inspect`, MCP `inspect_template`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InspectedTemplate {
    /// The profile `inspect` proposes for it.
    #[serde(flatten)]
    pub profile: Profile,
    /// What the template already does for each layout rule of that profile (SPEC §10).
    pub layout_report: LayoutReport,
}

/// Inspects the template file at `path`, read once: the profile it proposes, with the
/// warnings of inspecting it, those of styles in another proofing language than the
/// template's (TPL-14) and of content controls bound with an undeclared prefix (TPL-30),
/// and what it already does for each layout rule of that profile.
pub fn inspect_template_file(path: &Path) -> Result<Output<InspectedTemplate>, Error> {
    let template = read(path)?;
    let Output {
        value: profile,
        mut warnings,
    } = crate::profiles::proposal(&template)?;
    warnings.extend(template_warnings(
        &template,
        &profile,
        &template_lang(&template),
    )?);
    let layout_report = formwork_docx::template_layout(&template, &profile)?;
    Ok(Output {
        value: InspectedTemplate {
            profile,
            layout_report,
        },
        warnings,
    })
}

/// What every inspection of a template the user gives says about it, for `profile`, a
/// variant in the language `lang`: the styles a conversion leaves in another proofing
/// language (TPL-14) and the content controls bound with an undeclared prefix (TPL-30).
pub(crate) fn template_warnings(
    template: &[u8],
    profile: &Profile,
    lang: &str,
) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::from_iter(formwork_docx::proofing_warning(template, profile, lang)?);
    warnings.extend(formwork_docx::binding_warning(template)?);
    Ok(warnings)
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

/// [`suggested_fields`] of every variant of the installed profile `id`, by language. A
/// language without a Word template suggests none.
pub fn profile_suggestions(
    store: &ProfileStore,
    id: &str,
) -> Result<IndexMap<String, IndexMap<String, Field>>, Error> {
    package_suggestions(&store.load(id)?)
}

/// [`profile_suggestions`] of `package`, a profile already loaded.
pub fn package_suggestions(
    package: &FamilyPackage,
) -> Result<IndexMap<String, IndexMap<String, Field>>, Error> {
    let mut all = IndexMap::new();
    for (key, variant) in &package.family.variants {
        let suggested = match variant.template {
            Some(_) => variant_suggestions(package, key)?,
            None => IndexMap::new(),
        };
        all.insert(key.clone(), suggested);
    }
    Ok(all)
}

impl TemplateReport {
    /// The warnings of the fields matched at the same position (TPL-22) and lost (TPL-20).
    pub(crate) fn warnings(&self) -> Vec<Warning> {
        let matched = self.matched.iter().map(|field| {
            let old = field.moved_from.as_ref().unwrap_or(&field.target);
            message::tpl_22_matched(&field.key, old, &field.target)
        });
        let lost = (self.lost.iter())
            .map(|field| message::tpl_20_lost(&field.key, place_name(&field.target)));
        matched.chain(lost).map(Warning::new).collect()
    }
}

/// A place of a template as the app names it (TPL-20): its text, tag, property or label
/// between « », without the occurrence of a text.
pub(crate) fn place_name(target: &Target) -> String {
    let name = match target {
        Target::ContentControl(name) | Target::Property(name) | Target::Choice(name) => name,
        Target::Text { placeholder, .. } => placeholder,
    };
    format!("« {name} »")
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
