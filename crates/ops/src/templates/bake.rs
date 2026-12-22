//! The layout rules of a variant baked into its template.

use std::path::PathBuf;

use formwork_core::layout::{Layout, PageNumbers};
use formwork_core::profile::ProfileStore;
use formwork_core::{Error, Output};
use formwork_docx::BakeReport;
use serde::Serialize;

use crate::files::{ensure_absent, write};
use crate::profiles::{save_with_flush_warning, variant_key, variant_template};
use crate::templates::TemplateReport;
use crate::templates::replace::{TemplateChange, install_template};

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
