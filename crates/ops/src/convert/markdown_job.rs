//! A Markdown file read with its profile or theme, ready to convert or to `check`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use formwork_core::family::primary_subtag;
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message;
use formwork_core::profile::ProfileStore;
use formwork_core::theme::ThemeId;
use formwork_core::{
    Error, FamilyPackage, Output, Profile, ProfileFamily, ProfilePackage, Warning,
};
use formwork_docx::PreparedMarkdown;

use crate::convert::plan::{PdfSource, Plan, engine_choice, pdf_source};
use crate::convert::{ConvertRequest, load_chosen};
use crate::document::default_dates;
use crate::files::folder_of;
use crate::naming::docx_name;
use crate::{Cancel, Format, chosen_profile};

/// A conversion of Markdown before it runs: what [`output_paths`](super::output_paths) and [`convert`](super::convert) share.
pub(super) struct MarkdownJob<'m> {
    /// The document parsed for `package`, when naming the outputs needed it.
    prepared: Option<PreparedMarkdown<'m>>,
    /// The variant to convert with, its date defaults settled.
    pub(super) package: ProfilePackage,
    /// The built-in theme used instead of a profile.
    pub(super) theme: Option<ThemeId>,
    /// The front matter with the explicit values applied.
    pub(super) front_matter: FrontMatter,
    /// The explicit values changed the front matter.
    pub(super) changed: bool,
    /// The outputs asked for.
    pub(super) plan: Plan,
    /// Where the PDF comes from, when one is asked for.
    pub(super) pdf: Option<PdfSource>,
    /// The path of the document, which the other outputs are named after.
    pub(super) output: PathBuf,
    /// The document is parsed to be linted too: the check shares the conversion's tree.
    linted: bool,
    pub(super) warnings: Vec<Warning>,
}

impl<'m> MarkdownJob<'m> {
    /// The document parsed for the job's variant, parsed once: the outputs share it.
    pub(super) fn prepared(&mut self, markdown: &'m str) -> Result<PreparedMarkdown<'m>, Error> {
        match self.prepared.take() {
            Some(prepared) => Ok(prepared),
            None => parse_for(markdown, &self.package, self.linted),
        }
    }
}

/// `markdown` parsed for `package`, for the lint as well when `linted`.
fn parse_for<'m>(
    markdown: &'m str,
    package: &ProfilePackage,
    linted: bool,
) -> Result<PreparedMarkdown<'m>, Error> {
    if linted {
        formwork_docx::prepare_markdown_for_check(markdown, package)
    } else {
        formwork_docx::prepare_markdown(markdown, package)
    }
}

/// Picks the profile, or the built-in theme, of `markdown` and its variant, settles its
/// date defaults, applies the explicit values, checks the outputs and names them.
pub(super) fn markdown_job<'m>(
    store: &ProfileStore,
    request: &ConvertRequest,
    markdown: &'m str,
    linted: bool,
) -> Result<MarkdownJob<'m>, Error> {
    // Parse warnings are left out: the conversion parses again and reports them.
    let (mut front_matter, _) = front_matter::parse(markdown)?.value;
    let mut warnings = Vec::new();
    let theme = chosen_theme(request, &front_matter, &mut warnings)?;
    let (chosen, family_keys) = match &theme {
        Some(theme) => {
            let lang = request.lang.as_deref().or(front_matter.lang.as_deref());
            let lang = primary_subtag(lang.unwrap_or_default());
            let family = FamilyPackage::of_built_in_theme(theme.clone(), &lang);
            let chosen = family.resolve(None)?;
            (chosen, field_keys(&family.family))
        }
        None => {
            let loaded = load_chosen(
                store,
                chosen_profile(request.profile.as_deref(), front_matter.profile.as_deref()),
                request.lang.as_deref(),
                front_matter.lang.as_deref(),
            )?;
            let keys = field_keys(&loaded.value.family);
            let chosen = Output {
                value: loaded.value.variant,
                warnings: loaded.warnings,
            };
            (chosen, keys)
        }
    };
    let mut package = chosen.value;
    warnings.extend(chosen.warnings);
    front_matter::settle_date_defaults(&mut package.profile, &default_dates(&request.input));
    let written_title = front_matter.title.is_some();
    let values = keeping_family_keys(
        explicit_values(request),
        &package.profile,
        &family_keys,
        &mut warnings,
    );
    let changed = front_matter.apply_values(&package.profile, &values)?;
    let default = match package.template {
        Some(_) => Format::Docx,
        None => Format::Pdf,
    };
    let plan = Plan::of(request, default)?;
    let engine = engine_choice(request, &front_matter, &package);
    let pdf = pdf_source(&plan, engine, &package, theme.as_ref(), &mut warnings)?;
    let mut prepared = None;
    let output = match &request.output {
        Some(output) => output.clone(),
        None => {
            // A title the leading heading gives (HDG-05).
            let heading_title = match written_title {
                true => None,
                false => prepared
                    .insert(parse_for(markdown, &package, linted)?)
                    .title(),
            };
            // Named with the title and the version the conversion uses (HDG-05, FMT-10).
            let titled = FrontMatter {
                title: front_matter.title.clone().or(heading_title),
                version: formwork_core::version::shown_version(&front_matter).0,
                ..front_matter.clone()
            };
            let name = docx_name(&package.profile, &titled, &request.input, &mut warnings);
            let folder = match &request.output_dir {
                Some(folder) => folder,
                None => folder_of(&request.input),
            };
            folder.join(format!("{name}.docx"))
        }
    };
    Ok(MarkdownJob {
        prepared,
        package,
        theme,
        front_matter,
        changed,
        plan,
        pdf,
        output,
        linted,
        warnings,
    })
}

/// Lints Markdown, the text of the file `input`, as `formwork check` does: the warnings of
/// [`formwork_docx::check`], with the options of the variant the document converts with,
/// then those of the conversion, run without writing anything, that it did not give. The
/// conversion makes the DOCX when the variant has a Word template, else the theme job,
/// fields allowed to be missing; it reads its images next to `input`. Text with no file
/// (`input` is `None`) has no folder: the warnings about its local images are left out. A
/// document whose profile or theme cannot be chosen gets the first warnings only: the
/// conversion reports why. `cancel` stops the drawing of the diagrams, and the check fails.
pub(crate) fn check(
    store: &ProfileStore,
    markdown: &str,
    input: Option<&Path>,
    diagram_cli: Option<&Path>,
    cancel: &Cancel,
) -> Result<Vec<Warning>, Error> {
    let helper = crate::diagram::renderer(diagram_cli, cancel);
    // A diagram the check and the conversion draw in the same font is drawn once (MER-01).
    let renderer = crate::diagram::Shared::new(helper.as_ref());
    let request = ConvertRequest {
        input: input.unwrap_or(Path::new("document.md")).to_owned(),
        allow_missing: true,
        ..ConvertRequest::default()
    };
    // A document whose profile or theme cannot be chosen is linted with default options.
    let Some(mut job) = markdown_job(store, &request, markdown, true).ok() else {
        let options = formwork_core::profile::Options::default();
        let warnings = formwork_docx::check(markdown, &options, &renderer)?;
        renderer.finished(cancel)?;
        return Ok(warnings);
    };
    let prepared = job.prepared(markdown)?;
    let mut warnings = prepared.check(&renderer)?;
    let base_dir = folder_of(&request.input);
    let package = &job.package;
    // The conversion's output is thrown away: only its warnings are made.
    let converted = match package.template {
        Some(_) => formwork_docx::markdown_to_docx_warnings(
            &prepared,
            base_dir,
            package,
            &[],
            true,
            None,
            &renderer,
        )?,
        None => {
            formwork_typst_writer::write_prepared(
                &prepared,
                base_dir,
                package,
                &[],
                true,
                &renderer,
            )?
            .warnings
        }
    };
    renderer.finished(cancel)?;
    let linted = warnings.len();
    for warning in converted {
        // The check gave it already, with its line.
        let given = warnings[..linted]
            .iter()
            .any(|given| given.text == warning.text);
        if !given && (input.is_some() || !names_local_image(&warning)) {
            warnings.push(warning);
        }
    }
    Ok(warnings)
}

/// Whether `warning` is about a local image file: one not found, found with another case,
/// or not readable as an image (IMG-01, IMG-10, IMG-04). Remote images (IMG-08) and data
/// URIs are not local.
fn names_local_image(warning: &Warning) -> bool {
    matches!(warning.id, "IMG-01" | "IMG-04" | "IMG-10")
        && warning
            .text
            .arg("src")
            .is_some_and(|src| !src.starts_with("data:") && !formwork_docx::theme::is_remote(src))
}

/// The built-in theme a Markdown conversion uses instead of a profile: the request's,
/// else the front matter `formwork: theme` when the request names no profile. A request
/// with both a theme and a profile is [`Error::Usage`]; a front matter `profile` that the
/// theme overrides gives an SMP-05 warning.
pub(super) fn chosen_theme(
    request: &ConvertRequest,
    front_matter: &FrontMatter,
    warnings: &mut Vec<Warning>,
) -> Result<Option<ThemeId>, Error> {
    let theme = match (&request.theme, &request.profile, &front_matter.theme) {
        (Some(_), Some(_), _) => return Err(Error::Usage(message::usage_theme_and_profile())),
        (Some(theme), None, _) => theme.clone(),
        (None, None, Some(theme)) => theme.parse()?,
        _ => return Ok(None),
    };
    if let Some(profile) = &front_matter.profile {
        warnings.push(Warning::new(message::smp_05_profile_ignored(
            profile, &theme,
        )));
    }
    Ok(Some(theme))
}

/// The front matter keys read by a field of any variant of `family`.
fn field_keys(family: &ProfileFamily) -> HashSet<String> {
    family
        .variants
        .values()
        .flat_map(|variant| variant.fields.iter())
        .map(|(key, field)| field.source_or(key).to_owned())
        .collect()
}

/// `values` without the empty ones that would remove a key `keys` says a field of the
/// family reads: a key only another variant's field reads is kept, with an FMT-06 warning
/// in `warnings` for each. An empty value of a field of the chosen variant is skipped
/// later anyway, and one of a key no field reads removes it.
fn keeping_family_keys(
    values: Vec<(String, String)>,
    profile: &Profile,
    keys: &HashSet<String>,
    warnings: &mut Vec<Warning>,
) -> Vec<(String, String)> {
    values
        .into_iter()
        .filter(|(field, value)| {
            let kept = value.trim().is_empty()
                && !profile.fields.contains_key(field)
                && keys.contains(field.as_str());
            if kept {
                warnings.push(Warning::new(message::fmt_06_other_variant_key(field)));
            }
            !kept
        })
        .collect()
}

/// The explicit values of `request`, in order.
pub(super) fn explicit_values(request: &ConvertRequest) -> Vec<(String, String)> {
    request.values.clone().into_iter().collect()
}

/// The Markdown output of a DOCX → MD conversion: `output`, else the input renamed `.md`,
/// moved into `output_dir` when it is set.
pub(super) fn markdown_output(request: &ConvertRequest) -> PathBuf {
    if let Some(output) = &request.output {
        return output.clone();
    }
    let renamed = request.input.with_extension("md");
    match &request.output_dir {
        Some(folder) => folder.join(renamed.file_name().unwrap_or_default()),
        None => renamed,
    }
}
