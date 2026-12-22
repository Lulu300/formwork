//! The fixed texts of a variant's template, listed and edited (TPL-31 to TPL-35).

use formwork_core::profile::ProfileStore;
use formwork_core::template_text::{TemplateText, TextEdit};
use formwork_core::{Error, FamilyPackage, Output, ProfileFamily};
use serde::Serialize;

use crate::marking::{original_of, set_original};
use crate::profiles::{save_with_flush_warning, variant_key, variant_template};
use crate::templates::follow::follow_renamed;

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
pub(super) fn variant_texts(
    package: &FamilyPackage,
    key: &str,
) -> Result<Vec<TemplateText>, Error> {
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
