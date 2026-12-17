//! The language variants of an installed profile: add, remove, choose the default
//! (SPEC §6.1, V3 D5).

use std::path::Path;

use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::profile::ProfileStore;
use formwork_core::{Error, Output, ProfileFamily, Warning, message};
use serde::Serialize;

use crate::files::read;
use crate::marking::{has_marks, mark_variant, original_of, remark_variant, set_original};
use crate::profiles::{
    save_with_flush_warning, shown_key, template_path, variant_key, variant_template,
};
use crate::templates::{TemplateReport, follow_template, template_warnings};
use crate::themes::without_texts;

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
/// styles, options, theme override without its texts and words, and Word template; a copy of a language without a Word
/// template has none either. With `template`, the new variant gets that file instead,
/// with the styles it lacks (TPL-15 warning). The fields of a copied Word variant follow
/// it as when a template is replaced: a field whose place the new template has at the
/// same position takes it (TPL-22 warning), and any other field whose target the new
/// template lacks becomes disabled (TPL-20 warning). A matched checkbox group takes the new
/// options in order; the options of every Word variant then name each other by position
/// when converting ([`FamilyPackage::resolve`](formwork_core::FamilyPackage::resolve)), so
/// a value in any language checks the same box. The version table follows the new
/// template. A copied language without a Word template has no places to follow: it takes
/// the body location `inspect` finds. A template that lacks where the body starts gives a
/// TPL-21 warning; one with styles in another proofing language a TPL-14 warning, and one
/// with a content control bound with an undeclared prefix a TPL-30 warning, as at
/// `profile new`. The file given is kept as the variant's original and its copy is marked
/// (TPL-28) unless it holds marks of its own; a copy of a marked variant keeps its original
/// and marks.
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
    let mut variant = package.family.variants[&from].clone();
    variant.theme = variant.theme.and_then(without_texts);
    let mut warnings = Vec::new();
    let mut report = None;
    // The file the user gave, which becomes the variant's original and is marked.
    let mut given = None;
    let mut copied = None;
    variant.original = None;
    match (template, &variant.template) {
        (Some(file), copied) => {
            let new = read(file)?;
            given = Some(new.clone());
            let proposal = formwork_docx::inspect(&new)?.value;
            let mut source = package
                .family
                .profile(&from)
                .expect("a variant of the family");
            let followed = match copied {
                // The fields follow the new template, as when a template is replaced.
                Some(_) => {
                    let (_, old) = variant_template(&package, &from)?;
                    Some(follow_template(&mut source, &old, &new, &proposal)?)
                }
                // A language with the theme only has no places to follow.
                None => {
                    source.body = proposal.body.clone();
                    None
                }
            };
            let styled = formwork_docx::add_missing_styles(&new, &source)?;
            warnings.extend(styled.warnings);
            warnings.extend(template_warnings(&styled.value, &source, &key)?);
            if let Some(followed) = &followed {
                warnings.extend(followed.warnings());
            }
            warnings.extend(formwork_docx::missing_body_start(
                &new,
                &source,
                &shown_key(&key),
            )?);
            let path = template_path(&key, file);
            package.templates.insert(path.clone(), styled.value);
            variant.template = Some(path);
            variant.body = Some(source.body);
            variant.fields = source.fields;
            variant.version_table = source.version_table;
            variant.option_aliases = source.option_aliases;
            report = followed;
        }
        (None, Some(source)) => {
            let (_, bytes) = variant_template(&package, &from)?;
            let path = template_path(&key, Path::new(source));
            package.templates.insert(path.clone(), bytes);
            // A marked copy comes with its original, which the new variant remarks.
            copied = original_of(&package, &from).map(<[u8]>::to_vec);
            variant.template = Some(path);
        }
        (None, None) => {}
    }
    package.family.variants.insert(key.clone(), variant);
    let path = package.family.variants[&key].template.clone();
    if let (Some(given), Some(path)) = (given, &path) {
        let new_marked = has_marks(&given)?;
        set_original(&mut package, &key, path, given);
        if !new_marked {
            let marked = mark_variant(&mut package, &key)?;
            if let Some(report) = &mut report {
                report.marked = marked.value.keys;
            }
            warnings.extend(marked.warnings);
        }
    } else if let (Some(original), Some(path)) = (copied, &path) {
        set_original(&mut package, &key, path, original);
        warnings.extend(remark_variant(&mut package, &key)?.warnings);
    }
    warnings.extend(package.size_warning());
    let saved = save_with_flush_warning(store, &package)?;
    Ok(Output {
        value: AddedVariant {
            family: saved.value,
            report,
        },
        warnings: [package.warnings, warnings, saved.warnings].concat(),
    })
}

/// Removes the variant for `lang` from the installed profile `id`. The last variant cannot
/// be removed ([`Error::Usage`]). When the default variant goes, the first remaining one
/// becomes the default, with a PRF-04 warning. A replace of its template that is pending
/// goes with it (TPL-23). Returns the saved family and the warnings, PRF-05 for previews
/// that cannot be read included.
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
    let saved = save_with_flush_warning(store, &package)?;
    warnings.extend(saved.warnings);
    store.drop_pending(id, &key)?;
    Ok(Output {
        value: saved.value,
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
    let saved = save_with_flush_warning(store, &package)?;
    Ok(Output {
        value: saved.value,
        warnings: [package.warnings, saved.warnings].concat(),
    })
}
