//! The language variants of an installed profile: add, remove, choose the default
//! (SPEC §6.1, V3 D5).

use std::path::Path;

use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::profile::ProfileStore;
use formwork_core::{Error, Output, ProfileFamily, Warning, message};

use crate::files::read;
use crate::profiles::{template_path, variant_key, variant_template};

/// Adds the variant `lang` to the installed profile `id`: a copy of the variant
/// `copy_from`, else of the default one, with its fields, body start, version table,
/// styles, options, theme override and Word template; a copy of a language without a Word
/// template has none either. With `template`, the new variant gets that file instead,
/// with the styles it lacks (TPL-15 warning), and the body location `inspect` finds when
/// the copied language had none.
///
/// `lang` is reduced to its primary subtag (`de-AT` → `de`). A language the family has
/// already, or that is not a language code, fails with [`Error::Usage`]. Returns the saved
/// family and the warnings, PRF-05 for previews that cannot be read included.
pub fn add_variant(
    store: &ProfileStore,
    id: &str,
    lang: &str,
    copy_from: Option<&str>,
    template: Option<&Path>,
) -> Result<Output<ProfileFamily>, Error> {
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
    let mut warnings = Vec::new();
    match (template, &variant.template) {
        (Some(file), _) => {
            let source = package
                .family
                .profile(&from)
                .expect("a variant of the family");
            let bytes = read(file)?;
            if variant.body.is_none() {
                variant.body = Some(formwork_docx::inspect(&bytes)?.value.body);
            }
            let styled = formwork_docx::add_missing_styles(&bytes, &source)?;
            warnings = styled.warnings;
            let path = template_path(&key, file);
            package.templates.insert(path.clone(), styled.value);
            variant.template = Some(path);
        }
        (None, Some(source)) => {
            let (_, bytes) = variant_template(&package, &from)?;
            let path = template_path(&key, Path::new(source));
            package.templates.insert(path.clone(), bytes);
            variant.template = Some(path);
        }
        (None, None) => {}
    }
    package.family.variants.insert(key, variant);
    Ok(Output {
        value: store.save(&package)?,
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
