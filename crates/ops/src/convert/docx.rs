//! DOCX to Markdown, with its images and review file, and to PDF.

use std::path::{Path, PathBuf};

use formwork_core::message;
use formwork_core::profile::{PdfEngine, ProfileStore};
use formwork_core::{EmbeddedMetadata, Error, Output, ProfilePackage, Warning};

use crate::convert::markdown_job::markdown_output;
use crate::convert::pdf::{ExportSource, export_claimed, named, record_pdf};
use crate::convert::plan::{Paths, Plan, document_engine, ensure_not_input};
use crate::convert::{
    ConvertRequest, Converted, embedded_choice, embedded_front_matter, load_chosen, local_time,
};
use crate::files::{Claim, folder_of, read, write_new};
use crate::{DEFAULT_PROFILE_ID, Format};

/// The Markdown files of a DOCX, ready to write.
struct MarkdownFiles {
    files: formwork_docx::MarkdownFiles,
    /// The review file and its text, when the DOCX has comments or tracked changes.
    review: Option<(PathBuf, String)>,
}

/// What a DOCX conversion asks for: Markdown by default. A built-in theme or a web page is
/// [`Error::Usage`]: the theme outputs are made from Markdown only.
pub(super) fn docx_plan(request: &ConvertRequest) -> Result<Plan, Error> {
    let plan = Plan::of(request, Format::Md)?;
    if plan.html || request.theme.is_some() {
        return Err(Error::Usage(message::usage_theme_from_docx(
            request.input.display(),
        )));
    }
    Ok(plan)
}

pub(super) fn docx_to_markdown(
    store: &ProfileStore,
    request: &ConvertRequest,
) -> Result<Output<Converted>, Error> {
    let plan = docx_plan(request)?;
    let docx = read(&request.input)?;
    // A DOCX made into Markdown is unpacked once; for its PDF alone, only its metadata is
    // read.
    let (opened, metadata) = match plan.document {
        true => {
            let opened = formwork_docx::OpenedDocx::open(&docx)?;
            let metadata = opened.metadata()?;
            (Some(opened), metadata)
        }
        false => (None, formwork_docx::read_metadata(&docx)?),
    };
    drop(docx);
    let Output {
        value: package,
        mut warnings,
    } = docx_profile(store, request, metadata.as_ref())?;
    warnings.extend(unused_options(request));
    let policy = request.on_existing();
    let paths = plan.paths(request, &markdown_output(request))?;
    let candidates = paths.preflight(request)?;
    // The names are held first: the Markdown names its image folder after its own.
    let (paths, mut claim) = Paths::claim(candidates, policy)?;

    let mut converted = paths.converted(&package, None, false);
    if let (Some(path), Some(opened)) = (&paths.document, &opened) {
        let review = paths.review.as_deref();
        let markdown = markdown_files(
            &request.input,
            opened,
            &package,
            path,
            review,
            &mut warnings,
        )?;
        if let Some((review, _)) = &markdown.review {
            // Whether there is a review file is only known now: nothing is written yet.
            ensure_not_input(&request.input, review)?;
            claim.hold(review)?;
        }
        write_markdown(&markdown, path, &mut claim, &mut converted)?;
    }
    if let Some(pdf) = &paths.pdf {
        let choice = request
            .pdf_engine
            .or(embedded_engine(metadata.as_ref()))
            .or(package.profile.options.pdf_engine)
            .unwrap_or(PdfEngine::Auto);
        // A DOCX is never made into a theme PDF, nor silently exported with another engine
        // when the request or the document asks for the theme: the export fails.
        let export = match choice {
            PdfEngine::Theme => Err(Error::Usage(message::usage_theme_from_docx(
                request.input.display(),
            ))),
            _ => named(export_claimed(
                ExportSource::File(&request.input),
                pdf,
                choice,
                &mut warnings,
                &mut claim,
                &request.cancel,
            )),
        };
        let document_written = paths.document.is_some();
        record_pdf(
            export,
            choice,
            pdf,
            document_written,
            &mut converted,
            &mut warnings,
        )?;
    }
    warnings.extend(claim.take_warnings());
    Ok(Output {
        value: converted,
        warnings,
    })
}

/// The warning that the Markdown options `request` gives have no effect on a DOCX input,
/// which converts as it is (PDF-10): `math`, `mermaid`, layout off and typography off.
pub(super) fn unused_options(request: &ConvertRequest) -> Option<Warning> {
    let given = [
        ("math", request.math.is_some()),
        ("mermaid", request.mermaid.is_some()),
        ("layout", request.skip_layout),
        ("typography", request.skip_typography),
    ];
    let names: Vec<&str> = given
        .into_iter()
        .filter_map(|(name, given)| given.then_some(name))
        .collect();
    (!names.is_empty()).then(|| Warning::new(message::pdf_10_options_unused(names.join(", "))))
}

/// Converts the DOCX `input` to Markdown, with its review file to write at `review_path`.
fn markdown_files(
    input: &Path,
    docx: &formwork_docx::OpenedDocx,
    package: &ProfilePackage,
    output: &Path,
    review_path: Option<&Path>,
    warnings: &mut Vec<Warning>,
) -> Result<MarkdownFiles, Error> {
    let files = formwork_docx::docx_to_markdown_opened(docx, &package.profile, output)?;
    warnings.extend(files.warnings);
    let review = match (&files.value.review, review_path) {
        (Some(review), Some(path)) => {
            let source = input
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            Some((path.to_path_buf(), review.render(&source, &local_time())))
        }
        _ => None,
    };
    Ok(MarkdownFiles {
        files: files.value,
        review,
    })
}

/// Writes the Markdown, its images and its review file, and tells them in `converted`.
fn write_markdown(
    markdown: &MarkdownFiles,
    output: &Path,
    claim: &mut Claim,
    converted: &mut Converted,
) -> Result<(), Error> {
    let folder = folder_of(output);
    // The placer already reused identical files and renamed taken names (SPEC §9).
    for image in &markdown.files.images {
        let path = folder.join(&image.path);
        match write_new(&path, &image.data) {
            // Another conversion wrote the same image meanwhile: it is reused.
            Err(Error::OutputExists(_)) if read(&path)? == image.data => {}
            written => {
                written?;
                converted.images.push(path);
            }
        }
    }
    claim.write(output, markdown.files.markdown.as_bytes())?;
    if let Some((path, text)) = &markdown.review {
        claim.write(path, text.as_bytes())?;
        converted.review = Some(path.clone());
    }
    Ok(())
}

/// The PDF engine the front matter in the `metadata` embedded in a DOCX asks for
/// ([`document_engine`]); none when it has no readable front matter.
fn embedded_engine(metadata: Option<&EmbeddedMetadata>) -> Option<PdfEngine> {
    metadata
        .and_then(embedded_front_matter)
        .and_then(|front_matter| document_engine(&front_matter))
}

/// The profile variant to read a DOCX with, which embeds `metadata`. The profile is the
/// request's, else the embedded profile id, else the default; an embedded id that is not
/// installed falls back to the default (WRD-09), whose variant then ignores the embedded
/// language. The variant is chosen as [`convert`](super::convert) says.
fn docx_profile(
    store: &ProfileStore,
    request: &ConvertRequest,
    metadata: Option<&EmbeddedMetadata>,
) -> Result<Output<ProfilePackage>, Error> {
    let embedded = embedded_choice(metadata);
    let mut warnings = Vec::new();
    let explicit = request.lang.as_deref();
    let embedded_lang = embedded.lang.as_deref();
    let variant = match (request.profile.as_deref(), embedded.profile.as_deref()) {
        (Some(id), _) => load_chosen(store, id, explicit, embedded_lang)?,
        (None, Some(id)) => match load_chosen(store, id, explicit, embedded_lang) {
            Err(Error::ProfileNotFound(_)) => {
                warnings.push(Warning::new(message::wrd_09_profile_missing(
                    id,
                    DEFAULT_PROFILE_ID,
                )));
                load_chosen(store, DEFAULT_PROFILE_ID, explicit, None)?
            }
            loaded => loaded?,
        },
        (None, None) => load_chosen(store, DEFAULT_PROFILE_ID, explicit, None)?,
    };
    warnings.extend(variant.warnings);
    Ok(Output {
        value: variant.value.variant,
        warnings,
    })
}
