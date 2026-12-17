//! The template of a variant: its places, the fields it suggests, what it already does
//! for each layout rule, replacing it with a report of the fields found, matched at the
//! same position, lost and new and a check of the new template (SPEC §10, V3 D10, TPL-20,
//! TPL-21, TPL-22, TPL-23), copying it from another language (TPL-36), editing its fixed
//! texts (TPL-31 to TPL-35), and baking the variant's layout rules into it (L5).

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use formwork_core::archive::{MAX_DOCX_PART_BYTES, docx_part_too_large, read_limited};
use formwork_core::family::template_lang;
use formwork_core::layout::{Layout, LayoutReport, PageNumbers};
use formwork_core::profile::{Field, FieldDefault, OptionAliases, ProfileStore, Target};
use formwork_core::template_text::{TemplateText, TextEdit};
use formwork_core::{Error, FamilyPackage, Output, Profile, ProfileFamily, Warning, message};
use formwork_docx::{BakeReport, MatchedTarget, Place, PropertyLink, RenamedPlace};
use indexmap::IndexMap;
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::files::{ensure_absent, read, write};
use crate::marking::{
    has_marks, mark_variant, marks_as_text, original_of, remark_variant, set_original,
};
use crate::profiles::{
    save_with_flush_warning, shown_key, template_path, variant_key, variant_template,
};
use crate::template_check::{TemplateCheck, check_variant, replace_record};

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

/// What [`replace_template`] did: the report on the fields, and the check of the new
/// template (TPL-23).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Replaced {
    /// What became of the fields.
    #[serde(flatten)]
    pub report: TemplateReport,
    /// What checking the new template found; `pending` unless it was a dry run.
    pub check: TemplateCheck,
}

/// A field of a [`TemplateReport`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

/// What a style of a template formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleKind {
    /// A paragraph style.
    Paragraph,
    /// A character style.
    Character,
    /// A table style.
    Table,
}

/// A style of a variant's template, as the styles mapping of a profile can name it
/// (TPL-15). Serializes as `{id, name, kind, built_in}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateStyle {
    /// The style id (`w:styleId`), which identifies it in the template.
    pub id: String,
    /// The name Word shows (`w:name`); the id when the style has none.
    pub name: String,
    /// What the style formats.
    pub kind: StyleKind,
    /// `true` for a style Word ships, `false` for one the template's author made
    /// (`w:customStyle`).
    pub built_in: bool,
}

/// The styles of the template of a variant of the installed profile `id` (`lang`, else the
/// default variant): paragraph, character and table styles in template order (the styles
/// mapping of a profile names them, TPL-15). A template without a styles part has none; a
/// language without a Word template fails with [`Error::Usage`] (PRF-08).
pub fn template_styles(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<Vec<TemplateStyle>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (_, template) = variant_template(&package, &key)?;
    styles_of(&template)
}

/// The paragraph, character and table styles of the DOCX `template`, from its
/// `word/styles.xml`.
fn styles_of(template: &[u8]) -> Result<Vec<TemplateStyle>, Error> {
    const PART: &str = "word/styles.xml";
    let bad = |e: &dyn std::fmt::Display| Error::Docx(format!("{PART}: {e}"));
    let mut zip = ZipArchive::new(Cursor::new(template)).map_err(|e| bad(&e))?;
    let Ok(entry) = zip.by_name(PART) else {
        return Ok(Vec::new());
    };
    let size = entry.size();
    let data = read_limited(entry, size, MAX_DOCX_PART_BYTES)
        .map_err(|e| bad(&e))?
        .ok_or_else(|| docx_part_too_large(PART, MAX_DOCX_PART_BYTES))?;
    let xml = String::from_utf8(data).map_err(|e| bad(&e))?;
    let mut reader = Reader::from_str(&xml);
    let mut styles = Vec::new();
    // The style being read, named by its `w:name` child.
    let mut current: Option<TemplateStyle> = None;
    loop {
        match reader.read_event().map_err(|e| bad(&e))? {
            Event::Start(e) if e.local_name().as_ref() == "style" => {
                current = style_start(&e).map_err(|e| bad(&e))?;
            }
            Event::Empty(e) if e.local_name().as_ref() == "style" => {
                styles.extend(style_start(&e).map_err(|e| bad(&e))?);
            }
            Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "name" => {
                if let (Some(style), Some(name)) = (&mut current, attribute(&e, "val")) {
                    style.name = name.map_err(|e| bad(&e))?;
                }
            }
            Event::End(e) if e.local_name().as_ref() == "style" => {
                styles.extend(current.take());
            }
            Event::Eof => return Ok(styles),
            _ => {}
        }
    }
}

/// The style a `w:style` start tag opens, named after its id until a `w:name` follows;
/// `None` for a type that is not a paragraph, character or table style (numbering).
fn style_start(e: &BytesStart<'_>) -> Result<Option<TemplateStyle>, quick_xml::Error> {
    let kind = match attribute(e, "type").transpose()?.as_deref() {
        Some("paragraph") => StyleKind::Paragraph,
        Some("character") => StyleKind::Character,
        Some("table") => StyleKind::Table,
        _ => return Ok(None),
    };
    let Some(id) = attribute(e, "styleId").transpose()? else {
        return Ok(None);
    };
    let custom = attribute(e, "customStyle").transpose()?;
    Ok(Some(TemplateStyle {
        name: id.clone(),
        id,
        kind,
        built_in: !matches!(custom.as_deref(), Some("1" | "true" | "on")),
    }))
}

/// The unescaped value of the attribute `key` (local name) of `e`.
fn attribute(e: &BytesStart<'_>, key: &str) -> Option<Result<String, quick_xml::Error>> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == key)
        .map(|a| {
            unescape(&a.value)
                .map(|value| value.into_owned())
                .map_err(quick_xml::Error::from)
        })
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

/// Gives a variant of the installed profile `id` (`lang`, else the default variant) the
/// template `file`, reports what became of its fields (D10) and checks the new template
/// (TPL-23).
///
/// A field whose target the new template has is found; a `text:…#n` whose occurrence
/// moved gets the new one, found by its surrounding text (WRD-11). A field whose target is
/// gone but whose place is at the same position in the new template takes that place,
/// with a TPL-22 warning ([`follow_template`]). Any other field whose target is gone
/// becomes disabled and keeps its target, with a TPL-20 warning. The fields the new
/// template suggests are listed as new. The template gets the styles it lacks (TPL-15). A
/// new template that lacks where the profile's `body.start` puts the body gives a TPL-21
/// warning, also with `dry_run`, and the profile keeps its body start. The new file becomes
/// the variant's original and its copy is marked, unless it holds marks of its own
/// (TPL-28); the report lists the fields marked. The variant loses
/// its preview images, which show the old template. A language that has the theme only
/// gets its first Word template ([`add_word_template`]).
///
/// The new template is checked as it will be installed ([`check_variant`]) before anything
/// is saved, also with `dry_run`. Unless `dry_run`, the profile as it was is then kept
/// until [`accept_template`] or [`restore_template`]; a second replace before either keeps
/// the first previous state.
/// With `dry_run`, nothing is saved and the report alone tells the matched and lost
/// fields. Returns the report and the check with the warnings of inspecting and
/// installing the new template, and PRF-05 for previews that cannot be read.
///
/// [`accept_template`]: crate::accept_template
/// [`restore_template`]: crate::restore_template
pub fn replace_template(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    file: &Path,
    dry_run: bool,
) -> Result<Output<Replaced>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let new = read(file)?;
    let path = template_path(&key, file);
    let staged = if package.family.variants[&key].template.is_none() {
        add_word_template(package, &key, new, path, dry_run)?
    } else {
        let (profile, old) = variant_template(&package, &key)?;
        let change = TemplateChange {
            key: &key,
            profile,
            old: &old,
            new,
            path,
            given: true,
            followed: None,
        };
        install_template(package, change, dry_run)?
    };
    finish_replace(store, id, &key, staged, dry_run)
}

/// Checks the new template of the variant `key` of `staged` (TPL-23) and, unless
/// `dry_run`, saves it and keeps the profile as it was until it is accepted or restored.
fn finish_replace(
    store: &ProfileStore,
    id: &str,
    key: &str,
    staged: Staged,
    dry_run: bool,
) -> Result<Output<Replaced>, Error> {
    let Staged {
        package,
        report: Output {
            value: report,
            mut warnings,
        },
    } = staged;
    let mut check = check_variant(&package, key, Some(&report))?;
    if !dry_run {
        store.keep_previous(id, key, &replace_record(&package, key, &report)?)?;
        warnings.extend(save_with_flush_warning(store, &package)?.warnings);
        check.pending = true;
    }
    Ok(Output {
        value: Replaced { report, check },
        warnings,
    })
}

/// A new template for the variant `key` of a package, with the variant's settings to save
/// with it.
struct TemplateChange<'a> {
    key: &'a str,
    /// The variant's settings: its fields take their places in the new template.
    profile: Profile,
    /// The variant's current template.
    old: &'a [u8],
    /// The new template.
    new: Vec<u8>,
    /// Its file name inside the package.
    path: String,
    /// `new` is a file the user gave, not a template Formwork made: it becomes the
    /// variant's original and its copy is marked (D2, D3). A bake leaves both as they are.
    given: bool,
    /// What became of the fields when `profile` already follows `new` (a template copy);
    /// `None`: they follow it here ([`follow_template`]).
    followed: Option<TemplateReport>,
}

/// A package with a new template, not saved yet, and what became of the fields.
struct Staged {
    package: FamilyPackage,
    report: Output<TemplateReport>,
}

/// The replace-template path shared by [`replace_template`] and [`bake_template`]: what
/// became of the fields, and the package with the new template, its missing styles added
/// (TPL-15), lost fields disabled (TPL-20) and previews dropped (D11). The warnings of
/// installing it come only unless `dry_run`.
fn install_template(
    mut package: FamilyPackage,
    change: TemplateChange,
    dry_run: bool,
) -> Result<Staged, Error> {
    let TemplateChange {
        key,
        mut profile,
        old,
        new,
        path,
        given,
        followed,
    } = change;
    let Output {
        value: proposal,
        warnings: inspected,
    } = formwork_docx::inspect(&new)?;
    let mut report = match followed {
        Some(report) => report,
        None => follow_template(&mut profile, old, &new, &proposal)?,
    };
    let mut warnings = std::mem::take(&mut package.warnings);
    warnings.extend(inspected);
    // The profile keeps its body start: the user decides how to fix it (TPL-21).
    warnings.extend(formwork_docx::missing_body_start(
        &new,
        &profile,
        &shown_key(key),
    )?);
    report.new = suggestions(&new, proposal, &profile)?;
    let styled = formwork_docx::add_missing_styles(&new, &profile)?;
    if !dry_run {
        warnings.extend(report.warnings());
        warnings.extend(styled.warnings);
    }
    let new_marked = has_marks(&new)?;
    package.templates.insert(path.clone(), styled.value);
    // The images show the old template (D11).
    package.previews.remove(key);
    package.family.set_profile(
        key,
        Profile {
            template: Some(path.clone()),
            ..profile
        },
    );
    if given {
        set_original(&mut package, key, &path, new);
        if !new_marked {
            let marked = mark_variant(&mut package, key)?;
            report.marked = marked.value.keys;
            warnings.extend(marked.warnings);
        }
        warnings.extend(package.size_warning());
    }
    Ok(Staged {
        package,
        report: Output {
            value: report,
            warnings,
        },
    })
}

/// Gives the language `key` of `package`, which has the theme only, its first Word
/// template `new`, stored under `path`, as [`replace_template`] does (`profile template
/// replace`, MCP `replace_template`). The template's body location, version table and
/// styles are those `profile new` inspects; each field of the language that the template
/// has a place for under its key takes that place and its format (found), and the others
/// become disabled with a TPL-20 warning, keeping their settings (`disabled`, also in a
/// dry run). The template's other fields are new. A template that lacks where the body
/// starts gives a TPL-21 warning. The theme and the theme override stay; once every
/// language has a Word template, the profile is format 2 again.
fn add_word_template(
    mut package: FamilyPackage,
    key: &str,
    new: Vec<u8>,
    path: String,
    dry_run: bool,
) -> Result<Staged, Error> {
    let profile = package
        .family
        .profile(key)
        .ok_or_else(|| Error::Profile(format!("profile has no {key} variant")))?;
    let Output {
        value: proposal,
        warnings: inspected,
    } = formwork_docx::inspect(&new)?;
    let mut warnings = std::mem::take(&mut package.warnings);
    warnings.extend(inspected);
    let mut report = TemplateReport::default();
    let mut fields = profile.fields.clone();
    for (name, field) in &mut fields {
        let proposed = proposal.fields.get(name);
        match proposed.and_then(|f| f.target.clone()) {
            Some(target) => {
                field.target = Some(target.clone());
                // The format the template's place shows, as `profile new` reads it.
                if field.format.is_none() {
                    field.format = proposed.and_then(|f| f.format.clone());
                }
                report.found.push(ReplacedField {
                    key: name.clone(),
                    target,
                    moved_from: None,
                });
            }
            None if !field.disabled => {
                field.disabled = true;
                report.disabled.push(name.clone());
            }
            None => {}
        }
    }
    let placed = Profile {
        template: Some(path.clone()),
        body: proposal.body.clone(),
        version_table: proposal.version_table.clone(),
        styles: proposal.styles.clone(),
        fields,
        ..profile
    };
    warnings.extend(formwork_docx::missing_body_start(
        &new,
        &placed,
        &shown_key(key),
    )?);
    report.new = suggestions(&new, proposal, &placed)?;
    let styled = formwork_docx::add_missing_styles(&new, &placed)?;
    if !dry_run {
        warnings.extend(
            report
                .disabled
                .iter()
                .map(|key| Warning::new(message::tpl_20_no_place(key))),
        );
        warnings.extend(styled.warnings);
    }
    let new_marked = has_marks(&new)?;
    package.templates.insert(path.clone(), styled.value);
    package.previews.remove(key);
    package.family.set_profile(key, placed);
    set_original(&mut package, key, &path, new);
    if !new_marked {
        let marked = mark_variant(&mut package, key)?;
        report.marked = marked.value.keys;
        warnings.extend(marked.warnings);
    }
    warnings.extend(package.size_warning());
    Ok(Staged {
        package,
        report: Output {
            value: report,
            warnings,
        },
    })
}

/// Gives the variant `lang` of the installed profile `id` (else the default one) the Word
/// template of the language `from` (SPEC §10, "Copying a template from another language",
/// TPL-36): `profile template copy`, MCP `copy_template`. It is a replace with the source's
/// marked copy: a field whose key the source marks takes that mark's place, the others are
/// matched at the same position (TPL-22) or lost (TPL-20), and the version table follows
/// the copy. The variant keeps its other settings, gets the source's original as its own
/// (the source's template when it has none), and its marks then take its labels, date
/// formats and list items (TPL-29). The report, the check and the pending state are a
/// replace's ([`replace_template`]); `dry_run` saves nothing. A TPL-36 warning says how
/// many fixed texts are the same as in `from`. A source or a variant without a Word
/// template, or a source that is the variant, fails with [`Error::Usage`].
pub fn copy_template(
    store: &ProfileStore,
    id: &str,
    from: &str,
    lang: Option<&str>,
    dry_run: bool,
) -> Result<Output<Replaced>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let source = variant_key(&package.family, Some(from))?;
    if source == key {
        return Err(Error::Usage(message::usage_copy_same(&key)));
    }
    for lang in [&source, &key] {
        if package.family.variants[lang].template.is_none() {
            return Err(Error::Usage(message::usage_copy_no_template(id, lang)));
        }
    }
    let (mut profile, old) = variant_template(&package, &key)?;
    let (mut source_profile, new) = variant_template(&package, &source)?;
    let original = original_of(&package, &source).unwrap_or(&new).to_vec();
    let source_path = source_profile.template.clone().expect("checked above");
    let path = template_path(&key, Path::new(&source_path));
    // The places are paired in both templates without their marks; a field the source
    // marks under its key starts from the text of that mark, which is then found.
    let (unmarked, source_marks) = marks_as_text(&mut source_profile, &new)?;
    let (old_unmarked, own_marks) = marks_as_text(&mut profile, &old)?;
    for marked in source_marks.keys() {
        if let Some(field) = profile.fields.get_mut(marked) {
            field.target = source_profile.fields[marked].target.clone();
        }
    }
    let proposal = formwork_docx::inspect(&new)?.value;
    let mut report = follow_template(&mut profile, &old_unmarked, &unmarked, &proposal)?;
    // A lost field keeps its own mark (TPL-20).
    for lost in &mut report.lost {
        if let Some(mark) = own_marks.get(&lost.key) {
            lost.target = mark.clone();
            profile.fields[&lost.key].target = Some(mark.clone());
        }
    }
    let marked = !source_marks.is_empty();
    let change = TemplateChange {
        key: &key,
        profile,
        old: &old,
        new,
        path: path.clone(),
        given: false,
        followed: Some(report),
    };
    let mut staged = install_template(package, change, dry_run)?;
    let package = &mut staged.package;
    set_original(package, &key, &path, original);
    let warnings = &mut staged.report.warnings;
    if marked {
        // The marks of the copy take the variant's labels, formats and lists (TPL-29).
        warnings.extend(remark_variant(package, &key)?.warnings);
        let (profile, template) = variant_template(package, &key)?;
        let report = &mut staged.report.value;
        for field in report.found.iter_mut().chain(&mut report.matched) {
            if let Some(target) = &profile.fields[&field.key].target {
                field.target = target.clone();
            }
        }
        // The marks the fields now use are no new places.
        let proposal = formwork_docx::inspect(&template)?.value;
        report.new = suggestions(&template, proposal, &profile)?;
    }
    warnings.extend(package.size_warning());
    let source_texts = variant_texts(package, &source)?;
    let same = variant_texts(package, &key)?
        .into_iter()
        .filter(|text| {
            source_texts
                .iter()
                .any(|s| s.id == text.id && s.text == text.text)
        })
        .count();
    if same > 0 {
        warnings.push(Warning::new(message::tpl_36_untranslated(
            same,
            shown_key(&key),
            shown_key(&source),
        )));
    }
    finish_replace(store, id, &key, staged, dry_run)
}

/// The fixed texts of the Word template of a variant of the installed profile `id`
/// (`lang`, else the default one): its cover, TOC title, version table header, headers
/// and footers, each with its text in the variant's original (SPEC §10, "Template
/// texts"): `profile template texts`, MCP `template_texts`.
pub fn template_texts(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<Vec<TemplateText>, Error> {
    let package = store.load(id)?;
    variant_texts(&package, &variant_key(&package.family, lang)?)
}

/// The fixed texts of the template of the variant `key` of `package`.
fn variant_texts(package: &FamilyPackage, key: &str) -> Result<Vec<TemplateText>, Error> {
    let (profile, template) = variant_template(package, key)?;
    formwork_docx::template_texts(&template, original_of(package, key), &profile)
}

/// What [`edit_template_texts`] did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EditedTexts {
    /// The ids of the texts written.
    pub changed: Vec<String>,
    /// Every fixed text, as it is after the edit.
    pub texts: Vec<TemplateText>,
    /// The family, which a version table header or a checkbox label changes (TPL-35).
    pub profile: ProfileFamily,
}

/// Writes the fixed texts `edits` gives by id into the Word template of a variant of the
/// installed profile `id` (`lang`, else the default one): `profile template texts
/// --apply`, MCP `edit_template_texts` (SPEC §10, TPL-31 to TPL-35). Every edit is checked
/// first: an unknown id, a text that loses a token, or one that would add a place to a
/// field fails with [`Error::Usage`] and saves nothing. A text that names a place of the
/// profile changes it in the same save: the version table header, a checkbox group's
/// label or an option, whose old label becomes an alias. The first edit of a variant
/// without an original keeps its template as it is as the original. The edit is not
/// pending, and the previews become stale. With `dry_run`, nothing is saved and the texts
/// and the family are as they would be.
pub fn edit_template_texts(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    edits: &[TextEdit],
    dry_run: bool,
) -> Result<Output<EditedTexts>, Error> {
    let mut package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (mut profile, template) = variant_template(&package, &key)?;
    let Output {
        value: edited,
        mut warnings,
    } = formwork_docx::edit_template_texts(&template, &profile, edits)?;
    warnings.splice(0..0, std::mem::take(&mut package.warnings));
    let changed = !edited.changed.is_empty();
    if changed {
        follow_renamed(&mut profile, &edited.renamed);
        let path = profile.template.clone().expect("a variant with a template");
        if original_of(&package, &key).is_none() {
            set_original(&mut package, &key, &path, template);
        }
        package.templates.insert(path, edited.template);
        package.family.set_profile(&key, profile);
    }
    let texts = variant_texts(&package, &key)?;
    let family = match changed && !dry_run {
        true => {
            let saved = save_with_flush_warning(store, &package)?;
            warnings.extend(saved.warnings);
            saved.value
        }
        false => package.family,
    };
    Ok(Output {
        value: EditedTexts {
            changed: edited.changed,
            texts,
            profile: family,
        },
        warnings,
    })
}

/// Makes `profile` follow the places of its template that new fixed texts renamed
/// (TPL-35): the version table header, a group label, an option and its aliases.
fn follow_renamed(profile: &mut Profile, renamed: &[RenamedPlace]) {
    for place in renamed {
        match place {
            RenamedPlace::VersionHeader(cells) => {
                if let Some(table) = &mut profile.version_table {
                    table.header = cells.clone();
                }
            }
            RenamedPlace::GroupLabel { key, label } => {
                profile.fields[key].target = Some(Target::Choice(label.clone()));
            }
            RenamedPlace::Option { key, old, new } => {
                let mut options = profile.fields[key].options.clone();
                if let Some(at) = options.iter().position(|option| option == old) {
                    options[at] = new.clone();
                    rename_options(profile, key, options);
                }
            }
        }
    }
}

/// What [`bake_template`] does.
#[derive(Debug, Clone, Default)]
pub struct BakeRequest {
    /// The variant's language; `None`: the default variant.
    pub lang: Option<String>,
    /// Report the changes, change nothing.
    pub dry_run: bool,
    /// Write the baked template to this file and install nothing: a fixed template for
    /// its owner.
    pub output: Option<PathBuf>,
    /// Overwrite an existing `output`.
    pub force: bool,
    /// The styles in another proofing language to align with the variant's (V4-D4), by
    /// name or id.
    pub align_language: Vec<String>,
    /// The variant's layout rules as edited, baked instead of the installed ones, so the
    /// app bakes what its editor shows; `None`: as installed.
    pub layout: Option<Layout>,
    /// The variant's page numbers as edited; `None`: as installed.
    pub page_numbers: Option<PageNumbers>,
}

/// What [`bake_template`] did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BakeOutcome {
    /// The changes to the template and to the variant's rules.
    #[serde(flatten)]
    pub bake: BakeReport,
    /// What became of the fields once the baked template is installed; `None` for a dry
    /// run, an `output` file, or a bake that changes nothing. A bake leaves the fields' places as they are, so every
    /// field is found.
    pub fields: Option<TemplateReport>,
    /// The file written for `output`.
    pub output: Option<PathBuf>,
}

/// Bakes the layout rules of a variant of the installed profile `id` into its template
/// (L5, SPEC §10): the style and settings rules, the TOC depth and the page numbers, and
/// the styles in another language that `align_language` names. The table width, split
/// rows, cell padding and borders go into the profile's table style (LAY-09). With
/// `dry_run`, only reports. With `output`, writes the baked
/// template there and installs nothing. Otherwise the baked template replaces the
/// variant's through the replace-template path, and the rules it now follows leave the
/// variant's `layout` and `page_numbers`, since detection sees them in the template. A bake
/// that changes neither the template nor the variant installs nothing.
pub fn bake_template(
    store: &ProfileStore,
    id: &str,
    request: &BakeRequest,
) -> Result<Output<BakeOutcome>, Error> {
    let mut package = store.load(id)?;
    let key = variant_key(&package.family, request.lang.as_deref())?;
    let (mut profile, old) = variant_template(&package, &key)?;
    if let Some(layout) = &request.layout {
        profile.layout = layout.clone();
    }
    if let Some(numbers) = &request.page_numbers {
        profile.page_numbers = numbers.clone();
    }
    let Output {
        value: baked,
        mut warnings,
    } = formwork_docx::bake_template(&old, &profile, &key, &request.align_language)?;
    let mut outcome = BakeOutcome {
        bake: baked.report,
        fields: None,
        output: None,
    };
    let unchanged = outcome.bake.changes.is_empty() && outcome.bake.removed.is_empty();
    if request.dry_run || request.output.is_some() || unchanged {
        warnings.splice(0..0, std::mem::take(&mut package.warnings));
        if let (Some(out), false) = (&request.output, request.dry_run) {
            ensure_absent(out, request.force)?;
            write(out, &baked.template)?;
            outcome.output = Some(out.clone());
        }
        return Ok(Output {
            value: outcome,
            warnings,
        });
    }
    let path = profile.template.clone().expect("a variant with a template");
    profile.layout = outcome.bake.layout.clone();
    profile.page_numbers = outcome.bake.page_numbers.clone();
    let change = TemplateChange {
        key: &key,
        profile,
        old: &old,
        new: baked.template,
        path,
        given: false,
        followed: None,
    };
    let installed = install_template(package, change, false)?;
    let saved = save_with_flush_warning(store, &installed.package)?;
    outcome.fields = Some(installed.report.value);
    warnings.splice(0..0, installed.report.warnings);
    warnings.extend(saved.warnings);
    Ok(Output {
        value: outcome,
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
///
/// When `old` is marked and `new` has no marks of its own, the marks of `old` count as the
/// sample texts they show, which are paired with `new` as above; a `new` with marks is
/// paired by tag.
pub(crate) fn follow_template(
    profile: &mut Profile,
    old: &[u8],
    new: &[u8],
    proposal: &Profile,
) -> Result<TemplateReport, Error> {
    follow_version_table(profile, proposal);
    // A new template with no marks of its own is paired with the old one without its
    // marks, whose places are sample texts (STUDY-74 §1.4); a marked one is found by tag.
    let (unmarked, marks) = if has_marks(new)? {
        (old.to_vec(), BTreeMap::new())
    } else {
        marks_as_text(profile, old)?
    };
    let old = unmarked.as_slice();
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
            // A lost field keeps the target it had, a mark included (TPL-20).
            let target = marks.get(&key).cloned().unwrap_or(target);
            profile.fields[&key].disabled = true;
            profile.fields[&key].target = Some(target.clone());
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
    if !found.options.is_empty() {
        rename_options(profile, key, found.options);
    }
}

/// Gives the field `key` of `profile` the options `options`, which name the same boxes in
/// the same order (TPL-22, TPL-35): its default follows its position, and the old options
/// become aliases of the new ones.
fn rename_options(profile: &mut Profile, key: &str, options: Vec<String>) {
    let field = &mut profile.fields[key];
    let old = std::mem::replace(&mut field.options, options);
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

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A DOCX with only a styles part holding `styles`.
    fn docx_with_styles(styles: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("word/styles.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        write!(
            zip,
            r#"<w:styles xmlns:w="w"><w:docDefaults/><w:latentStyles><w:lsdException w:name="Ghost"/></w:latentStyles>{styles}</w:styles>"#
        )
        .unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn styles_are_listed_with_their_kind_name_and_origin() {
        let docx = docx_with_styles(
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
               <w:style w:type="paragraph" w:customStyle="1" w:styleId="Callout1"><w:name w:val="Mon &amp; Callout"/></w:style>
               <w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/></w:style>
               <w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/></w:style>
               <w:style w:type="numbering" w:styleId="NoList"><w:name w:val="No List"/></w:style>
               <w:style w:type="paragraph" w:styleId="Nameless"/>"#,
        );
        let styles = styles_of(&docx).unwrap();
        let listed: Vec<_> = styles
            .iter()
            .map(|s| (s.id.as_str(), s.name.as_str(), s.kind, s.built_in))
            .collect();
        assert_eq!(
            listed,
            [
                ("Normal", "Normal", StyleKind::Paragraph, true),
                ("Callout1", "Mon & Callout", StyleKind::Paragraph, false),
                ("Strong", "Strong", StyleKind::Character, true),
                ("TableGrid", "Table Grid", StyleKind::Table, true),
                ("Nameless", "Nameless", StyleKind::Paragraph, true),
            ]
        );
    }

    #[test]
    fn a_template_without_styles_has_none_and_a_broken_one_fails() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        assert!(
            styles_of(&zip.finish().unwrap().into_inner())
                .unwrap()
                .is_empty()
        );
        assert!(styles_of(b"not a zip").is_err());
        let broken = docx_with_styles("<w:style w:type=\"paragraph\"><w:name></w:style>");
        assert!(styles_of(&broken).is_err());
    }
}
