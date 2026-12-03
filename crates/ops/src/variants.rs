//! The language variants of an installed profile: add, remove, choose the default
//! (SPEC §6.1, V3 D5).

use std::path::Path;

use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::profile::ProfileStore;
use formwork_core::{Error, Output, ProfileFamily, Warning, message};
use serde::Serialize;

use crate::files::read;
use crate::profiles::{template_path, variant_key, variant_template};
use crate::templates::{TemplateReport, follow_template};

/// What [`add_variant`] did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AddedVariant {
    /// The saved family.
    pub family: ProfileFamily,
    /// With a template of its own, what became of the fields copied from the other
    /// variant: found, matched at the same position (TPL-22) or lost (TPL-20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<TemplateReport>,
}

/// Adds the variant `lang` to the installed profile `id`: a copy of the variant
/// `copy_from`, else of the default one, with its fields, body start, version table,
/// styles, options and template. With `template`, the new variant gets that file instead,
/// with the styles it lacks (TPL-15 warning), and its fields follow it as when a template
/// is replaced: a field whose place the new template has at the same position takes it
/// (TPL-22 warning), and any other field whose target the new template lacks becomes
/// disabled (TPL-20 warning). A matched checkbox group takes the new options in order;
/// the options of every variant then name each other by position when converting
/// ([`FamilyPackage::resolve`](formwork_core::FamilyPackage::resolve)), so a value in any
/// language checks the same box. The version table follows the new template.
///
/// `lang` is reduced to its primary subtag (`de-AT` → `de`). A language the family has
/// already, or that is not a language code, fails with [`Error::Usage`]. Returns the saved
/// family with the report of the fields when a template was given, and the warnings, PRF-05
/// for previews that cannot be read included.
pub fn add_variant(
    store: &ProfileStore,
    id: &str,
    lang: &str,
    copy_from: Option<&str>,
    template: Option<&Path>,
) -> Result<Output<AddedVariant>, Error> {
    let key = primary_subtag(lang);
    if key == UNDETERMINED {
        return Err(Error::Usage(message::usage_invalid_lang(lang)));
    }
    let mut package = store.load(id)?;
    if package.family.variant_for(&key).is_some() {
        return Err(Error::Usage(message::usage_variant_exists(id, &key)));
    }
    let from = variant_key(&package.family, copy_from)?;
    let (mut source, bytes) = variant_template(&package, &from)?;
    let mut variant = package.family.variants[&from].clone();
    let mut warnings = Vec::new();
    let mut report = None;
    match template {
        Some(file) => {
            let new = read(file)?;
            let proposal = formwork_docx::inspect(&new)?.value;
            let followed = follow_template(&mut source, &bytes, &new, &proposal)?;
            let styled = formwork_docx::add_missing_styles(&new, &source)?;
            warnings.extend(styled.warnings);
            warnings.extend(followed.warnings());
            variant.template = template_path(&key, file);
            variant.fields = source.fields;
            variant.version_table = source.version_table;
            variant.option_aliases = source.option_aliases;
            package
                .templates
                .insert(variant.template.clone(), styled.value);
            report = Some(followed);
        }
        None => {
            variant.template = template_path(&key, Path::new(&source.template));
            package.templates.insert(variant.template.clone(), bytes);
        }
    }
    package.family.variants.insert(key, variant);
    let family = store.save(&package)?;
    Ok(Output {
        value: AddedVariant { family, report },
        warnings: [package.warnings, warnings].concat(),
    })
}

/// Removes the variant for `lang` from the installed profile `id`. The last variant cannot
/// be removed ([`Error::Usage`]). When the default variant goes, the first remaining one
/// becomes the default, with a PRF-04 warning. Returns the saved family and the warnings,
/// PRF-05 for previews that cannot be read included.
pub fn remove_variant(
    store: &ProfileStore,
    id: &str,
    lang: &str,
) -> Result<Output<ProfileFamily>, Error> {
    let mut package = store.load(id)?;
    let family = &mut package.family;
    let key = variant_key(family, Some(lang))?;
    if family.variants.len() == 1 {
        return Err(Error::Usage(message::usage_last_variant(id, &key)));
    }
    family.variants.shift_remove(&key);
    let mut warnings = std::mem::take(&mut package.warnings);
    if family.default_lang == key {
        let first = family
            .variants
            .keys()
            .next()
            .cloned()
            .expect("another variant remains");
        warnings.push(Warning::new(message::prf_04_default_removed(
            id, &key, &first,
        )));
        family.default_lang = first;
    }
    Ok(Output {
        value: store.save(&package)?,
        warnings,
    })
}

/// Makes the variant for `lang` the default of the installed profile `id`: the one used
/// when no language is asked for. Returns the saved family, with the PRF-05 warnings of
/// previews that cannot be read.
pub fn set_default_lang(
    store: &ProfileStore,
    id: &str,
    lang: &str,
) -> Result<Output<ProfileFamily>, Error> {
    let mut package = store.load(id)?;
    package.family.default_lang = variant_key(&package.family, Some(lang))?;
    Ok(Output {
        value: store.save(&package)?,
        warnings: package.warnings,
    })
}
