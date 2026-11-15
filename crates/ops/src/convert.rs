//! `convert`: Markdown → DOCX and DOCX → Markdown, from file to file (SPEC §7, §8, §12).

use std::path::{Path, PathBuf};

use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message;
use formwork_core::profile::{Options, PdfEngine, ProfileStore};
use formwork_core::typography::Typography;
use formwork_core::{EmbeddedMetadata, Error, Output, Profile, ProfilePackage, Warning};
use formwork_pdf::Engine;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::files::{ensure_absent, folder_of, format_of, read, read_text, write, write_new};
use crate::{DEFAULT_PROFILE_ID, Format, chosen_profile, chosen_variant};

/// What to convert and how. Only `input` is required.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvertRequest {
    /// The `.md` or `.docx` file to convert.
    pub input: PathBuf,
    /// Output file. By default it sits in `output_dir`, else next to the input; see
    /// [`output_paths`] for its name. It names the document (DOCX or Markdown) when one is
    /// asked for, else the PDF; a PDF next to a document takes its name. With a PDF its
    /// extension must match ([`Error::Usage`]).
    pub output: Option<PathBuf>,
    /// Folder for the outputs when `output` is not set, instead of the input's folder. The
    /// names stay the default ones, with their warnings (PRF-02). The app's Settings folder;
    /// the CLI and the MCP server do not set it.
    pub output_dir: Option<PathBuf>,
    /// Output formats. Empty: the other format than the input's. A format equal to the
    /// input's is an error; [`Format::Pdf`] comes from both input types.
    pub to: Vec<Format>,
    /// Profile id. By default it comes from the document, else [`DEFAULT_PROFILE_ID`].
    pub profile: Option<String>,
    /// Language of the profile variant, e.g. `fr` or `fr-FR`. By default the document's
    /// (front matter `lang`, or the variant recorded in a DOCX), else the profile's default.
    pub lang: Option<String>,
    /// PDF engine. By default the document's `formwork: pdf_engine`, else the profile's,
    /// else [`PdfEngine::Auto`].
    pub pdf_engine: Option<PdfEngine>,
    /// Explicit field values (`--set`, app form, MCP argument). They win over the
    /// front matter (SPEC §6.2). Markdown input only.
    pub values: IndexMap<String, String>,
    /// Convert even when required fields are empty. Markdown input only.
    pub allow_missing: bool,
    /// Overwrite existing output files.
    pub force: bool,
    /// Write `values` into the input front matter after converting (SPEC §6.2).
    /// Markdown input only.
    pub write_back: bool,
    /// Skip every typography rule of the profile variant for this conversion, hyphenation
    /// included (SPEC §7.1). Markdown input only.
    pub skip_typography: bool,
}

/// What a conversion wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Converted {
    /// The converted document: the DOCX or Markdown file, or the PDF when only a PDF was
    /// asked for.
    pub output: PathBuf,
    /// Images written next to the Markdown output (DOCX → MD), in document order.
    /// Images already on disk with the same content are not rewritten and not listed.
    pub images: Vec<PathBuf>,
    /// The review file with the comments and tracked changes of the DOCX (DOCX → MD, SPEC §6.4).
    /// `None` when the DOCX has neither.
    pub review: Option<PathBuf>,
    /// Id of the profile used.
    pub profile: String,
    /// Language of the profile variant used, e.g. `fr`.
    pub lang: String,
    /// The input front matter was rewritten with the explicit values (`write_back`).
    pub input_updated: bool,
    /// The PDF, when one was asked for. Left out of the JSON otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf: Option<PathBuf>,
    /// The engine that exported the PDF: `word` or `libreoffice`. Left out with `pdf`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_engine: Option<String>,
}

/// Converts a file and writes the result.
///
/// - **Direction.** `.md` gives DOCX and `.docx` gives Markdown, and either gives a PDF.
///   Any other input is [`Error::Unsupported`]; a `to` that holds the input format is
///   [`Error::Usage`].
/// - **Profile.** `profile`, else the front matter `profile` or the profile id embedded
///   in the DOCX, else [`DEFAULT_PROFILE_ID`]. A DOCX whose profile is not installed is
///   read with the default profile and a WRD-09 warning.
/// - **Variant.** `lang`, else the front matter `lang` of a Markdown file, or for a DOCX
///   the variant language it records (else its embedded front matter `lang`), else the
///   profile's default language. The document's language counts only for a profile with
///   several variants; a language the profile lacks gives its default variant and a
///   PRF-03 warning.
/// - **Output.** See [`output_paths`].
/// - **PDF.** Markdown goes through a DOCX in a temporary folder, which is kept as the
///   output only when the DOCX was asked for. The engine is `pdf_engine`, else the
///   document's, else the profile's, else auto (SPEC §11).
/// - **Overwrite.** An existing output file fails with [`Error::OutputExists`] unless
///   `force` is set. An output that is the input file fails with [`Error::Usage`], even
///   with `force`. Images are never replaced (SPEC §9): an image whose name is taken by a
///   different file gets a new name. Every output is checked, and the PDF is exported,
///   before anything is written, so a failed conversion writes nothing.
/// - **Review file.** A DOCX with comments or tracked changes also gives
///   `<markdown stem>.review.md` next to the Markdown (SPEC §6.4). It follows the same
///   overwrite rule. Without comments or changes no review file is made and an older one
///   is left alone.
pub fn convert(store: &ProfileStore, request: &ConvertRequest) -> Result<Output<Converted>, Error> {
    let plan = Plan::of(request)?;
    match plan.from {
        Format::Md => markdown_to_docx(store, request, &plan),
        _ => docx_to_markdown(store, request, &plan),
    }
}

/// The files [`convert`] writes for `request`, the document first, then the PDF, e.g. to
/// show them before converting or to start a save dialog. The review file and images of a
/// DOCX input depend on its content and are not listed.
///
/// `output` names the document when one is asked for, else the PDF. Otherwise the files sit
/// in `output_dir`, else next to the input: a DOCX is named by the profile `output_name`
/// pattern, filled from the front matter and the explicit values, else after the input;
/// Markdown is named after the input. A PDF takes the name the document has, with `.pdf`.
pub fn output_paths(store: &ProfileStore, request: &ConvertRequest) -> Result<Vec<PathBuf>, Error> {
    let plan = Plan::of(request)?;
    let document = match plan.from {
        Format::Md => docx_job(store, request, &read_text(&request.input)?)?.output,
        _ => markdown_output(request),
    };
    let paths = plan.paths(request, &document)?;
    Ok(paths.document.into_iter().chain(paths.pdf).collect())
}

/// The profile `input` names: the front matter `profile` of a Markdown file, or the profile
/// id embedded in a DOCX. `None` when it names none; there is no fallback, and the profile
/// may not be installed.
pub fn document_profile(input: &Path) -> Result<Option<String>, Error> {
    match format_of(input)? {
        Format::Md => {
            let (front_matter, _) = front_matter::parse(&read_text(input)?)?.value;
            Ok(front_matter.profile)
        }
        _ => Ok(embedded_choice(&read(input)?)?.profile),
    }
}

/// What a DOCX records about the profile it was made with.
#[derive(Default)]
struct EmbeddedChoice {
    /// The profile id.
    profile: Option<String>,
    /// The variant language; for a file made by 2.0.0, its front matter `lang`.
    lang: Option<String>,
}

/// The profile and variant language embedded in a DOCX; none in a plain Word file.
fn embedded_choice(docx: &[u8]) -> Result<EmbeddedChoice, Error> {
    let Some(metadata) = formwork_docx::read_metadata(docx)? else {
        return Ok(EmbeddedChoice::default());
    };
    let reference = metadata.profile.clone();
    let lang = reference
        .as_ref()
        .and_then(|reference| reference.lang.clone())
        .or_else(|| embedded_front_matter(&metadata).and_then(|fm| fm.lang));
    Ok(EmbeddedChoice {
        profile: reference.map(|reference| reference.id),
        lang,
    })
}

/// The front matter embedded in a DOCX's metadata; `None` when it cannot be read.
fn embedded_front_matter(metadata: &EmbeddedMetadata) -> Option<FrontMatter> {
    let markdown = format!("---\n{}\n---\n", metadata.front_matter);
    Some(front_matter::parse(&markdown).ok()?.value.0)
}

/// What a request asks for, given the input type.
struct Plan {
    /// The input format: Markdown or Docx.
    from: Format,
    /// The other document format is an output (DOCX from Markdown, Markdown from DOCX).
    document: bool,
    /// A PDF is an output.
    pdf: bool,
}

impl Plan {
    fn of(request: &ConvertRequest) -> Result<Plan, Error> {
        let from = format_of(&request.input)?;
        if request.to.contains(&from) {
            return Err(Error::Usage(match from {
                Format::Md => message::usage_already_markdown(request.input.display()),
                _ => message::usage_already_docx(request.input.display()),
            }));
        }
        Ok(Plan {
            from,
            document: request.to.is_empty() || request.to.iter().any(|to| *to != Format::Pdf),
            pdf: request.to.contains(&Format::Pdf),
        })
    }

    /// The paths of the outputs, given the path the document has when `output` is not set.
    ///
    /// `output` names the document when one is asked for, and the PDF otherwise; with a PDF,
    /// its extension must match the format it names. The PDF next to a document takes the
    /// document's name.
    fn paths(&self, request: &ConvertRequest, default_document: &Path) -> Result<Paths, Error> {
        let named = request.output.as_deref();
        if let (true, Some(output)) = (self.pdf, named) {
            let accepted: &[&str] = match (self.document, self.from) {
                (false, _) => &["pdf"],
                (true, Format::Md) => &["docx"],
                (true, _) => &["md", "markdown"],
            };
            ensure_extension(output, accepted)?;
        }
        let document = named.unwrap_or(default_document);
        Ok(Paths {
            document: self.document.then(|| document.to_path_buf()),
            pdf: self.pdf.then(|| match named {
                Some(output) if !self.document => output.to_path_buf(),
                _ => document.with_extension("pdf"),
            }),
        })
    }
}

/// The files a conversion writes.
struct Paths {
    document: Option<PathBuf>,
    pdf: Option<PathBuf>,
}

impl Paths {
    /// The first output: the document, else the PDF.
    fn main(&self) -> &Path {
        self.document
            .as_ref()
            .or(self.pdf.as_ref())
            .expect("a conversion has an output")
    }

    /// Checks every output before anything is written (see [`ensure_output`]).
    fn check(&self, input: &Path, force: bool) -> Result<(), Error> {
        for path in self.document.iter().chain(&self.pdf) {
            ensure_output(input, path, force)?;
        }
        Ok(())
    }

    /// The result before the writers fill it in.
    fn converted(&self, package: &ProfilePackage, input_updated: bool) -> Converted {
        Converted {
            output: self.main().to_path_buf(),
            images: Vec::new(),
            review: None,
            profile: package.profile.id.clone(),
            lang: package.lang.clone(),
            input_updated,
            pdf: None,
            pdf_engine: None,
        }
    }
}

/// Fails with [`Error::Usage`] unless `path` ends in one of the `accepted` extensions
/// (the first is the one the message names).
fn ensure_extension(path: &Path, accepted: &[&str]) -> Result<(), Error> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase());
    if extension.is_some_and(|ext| accepted.contains(&ext.as_str())) {
        return Ok(());
    }
    Err(Error::Usage(message::usage_output_extension(
        path.display(),
        accepted[0],
    )))
}

/// The engine to export with: the request, else the document's options, else the
/// profile's, else auto.
fn engine_choice(request: &ConvertRequest, document: &Options, profile: &Options) -> PdfEngine {
    request
        .pdf_engine
        .or(document.pdf_engine)
        .or(profile.pdf_engine)
        .unwrap_or(PdfEngine::Auto)
}

/// A PDF exported but not yet written.
struct Exported {
    path: PathBuf,
    bytes: Vec<u8>,
    engine: Engine,
}

/// Exports `docx` to a PDF in a temporary folder and reads it back, so that nothing is
/// written at the final path until every output of the conversion succeeded.
fn export_pdf(
    docx: &Path,
    path: PathBuf,
    choice: PdfEngine,
    warnings: &mut Vec<Warning>,
) -> Result<Exported, Error> {
    let work = temp_folder()?;
    let pdf = work.path().join("export.pdf");
    let engine = formwork_pdf::export(docx, &pdf, choice)?;
    warnings.extend(engine.warnings);
    Ok(Exported {
        path,
        bytes: read(&pdf)?,
        engine: engine.value,
    })
}

/// A temporary folder that is removed when dropped.
fn temp_folder() -> Result<tempfile::TempDir, Error> {
    Ok(tempfile::Builder::new().prefix("formwork-").tempdir()?)
}

/// Writes the exported PDF, if any, and tells it in `converted`.
fn write_pdf(exported: Option<&Exported>, converted: &mut Converted) -> Result<(), Error> {
    if let Some(pdf) = exported {
        write(&pdf.path, &pdf.bytes)?;
        converted.pdf = Some(pdf.path.clone());
        converted.pdf_engine = Some(pdf.engine.id().to_string());
    }
    Ok(())
}

/// An MD → DOCX conversion before it runs: what [`output_paths`] and [`convert`] share.
struct DocxJob {
    package: ProfilePackage,
    /// The front matter with the explicit values applied.
    front_matter: FrontMatter,
    /// The explicit values changed the front matter.
    changed: bool,
    output: PathBuf,
    warnings: Vec<Warning>,
}

/// Picks the profile of `markdown`, applies the explicit values and names the output.
fn docx_job(
    store: &ProfileStore,
    request: &ConvertRequest,
    markdown: &str,
) -> Result<DocxJob, Error> {
    // Parse warnings are left out: the conversion parses again and reports them.
    let (mut front_matter, _) = front_matter::parse(markdown)?.value;
    let family = store.load(chosen_profile(
        request.profile.as_deref(),
        front_matter.profile.as_deref(),
    ))?;
    let Output {
        value: package,
        mut warnings,
    } = chosen_variant(
        &family,
        request.lang.as_deref(),
        front_matter.lang.as_deref(),
    )?;
    let changed = front_matter.apply_values(&package.profile, &explicit_values(request))?;
    let output = match &request.output {
        Some(output) => output.clone(),
        None => {
            let name = docx_name(
                &package.profile,
                &front_matter,
                &request.input,
                &mut warnings,
            );
            let folder = match &request.output_dir {
                Some(folder) => folder,
                None => folder_of(&request.input),
            };
            folder.join(format!("{name}.docx"))
        }
    };
    Ok(DocxJob {
        package,
        front_matter,
        changed,
        output,
        warnings,
    })
}

/// The explicit values of `request`, in order.
fn explicit_values(request: &ConvertRequest) -> Vec<(String, String)> {
    request.values.clone().into_iter().collect()
}

/// The Markdown output of a DOCX → MD conversion: `output`, else the input renamed `.md`,
/// moved into `output_dir` when it is set.
fn markdown_output(request: &ConvertRequest) -> PathBuf {
    if let Some(output) = &request.output {
        return output.clone();
    }
    let renamed = request.input.with_extension("md");
    match &request.output_dir {
        Some(folder) => folder.join(renamed.file_name().unwrap_or_default()),
        None => renamed,
    }
}

fn markdown_to_docx(
    store: &ProfileStore,
    request: &ConvertRequest,
    plan: &Plan,
) -> Result<Output<Converted>, Error> {
    let markdown = read_text(&request.input)?;
    let mut job = docx_job(store, request, &markdown)?;
    if request.skip_typography {
        job.package.profile.typography = Typography::off();
    }
    let paths = plan.paths(request, &job.output)?;
    paths.check(&request.input, request.force)?;

    let docx = formwork_docx::markdown_to_docx(
        &markdown,
        folder_of(&request.input),
        &job.package,
        &explicit_values(request),
        request.allow_missing,
    )?;
    let mut warnings = docx.warnings;
    warnings.extend(job.warnings);
    let exported = match &paths.pdf {
        Some(path) => {
            let work = temp_folder()?;
            let source = work.path().join("document.docx");
            write(&source, &docx.value)?;
            let choice = engine_choice(
                request,
                &job.front_matter.formwork,
                &job.package.profile.options,
            );
            Some(export_pdf(&source, path.clone(), choice, &mut warnings)?)
        }
        None => None,
    };
    if let Some(path) = &paths.document {
        write(path, &docx.value)?;
    }

    let input_updated = request.write_back && job.changed;
    if input_updated {
        let rewritten = front_matter::update(&markdown, &job.front_matter)?;
        warnings.extend(rewritten.warnings);
        write(&request.input, rewritten.value.as_bytes())?;
    }
    let mut converted = paths.converted(&job.package, input_updated);
    write_pdf(exported.as_ref(), &mut converted)?;
    Ok(Output {
        value: converted,
        warnings,
    })
}

/// The Markdown files of a DOCX, ready to write.
struct MarkdownFiles {
    files: formwork_docx::MarkdownFiles,
    /// The review file and its text, when the DOCX has comments or tracked changes.
    review: Option<(PathBuf, String)>,
}

fn docx_to_markdown(
    store: &ProfileStore,
    request: &ConvertRequest,
    plan: &Plan,
) -> Result<Output<Converted>, Error> {
    let docx = read(&request.input)?;
    let Output {
        value: package,
        mut warnings,
    } = docx_profile(store, request, &docx)?;
    let output = markdown_output(request);
    let paths = plan.paths(request, &output)?;
    paths.check(&request.input, request.force)?;

    let markdown = paths
        .document
        .as_deref()
        .map(|path| markdown_files(request, &docx, &package, path, &mut warnings))
        .transpose()?;
    let exported = match &paths.pdf {
        Some(path) => {
            let choice = engine_choice(request, &embedded_options(&docx), &package.profile.options);
            Some(export_pdf(
                &request.input,
                path.clone(),
                choice,
                &mut warnings,
            )?)
        }
        None => None,
    };

    let mut converted = paths.converted(&package, false);
    if let (Some(markdown), Some(path)) = (&markdown, &paths.document) {
        write_markdown(markdown, path, &mut converted)?;
    }
    write_pdf(exported.as_ref(), &mut converted)?;
    Ok(Output {
        value: converted,
        warnings,
    })
}

/// Converts the DOCX to Markdown and checks that the review file may be written.
fn markdown_files(
    request: &ConvertRequest,
    docx: &[u8],
    package: &ProfilePackage,
    output: &Path,
    warnings: &mut Vec<Warning>,
) -> Result<MarkdownFiles, Error> {
    let files = formwork_docx::docx_to_markdown(docx, &package.profile, output)?;
    warnings.extend(files.warnings);
    let review = files.value.review.as_ref().map(|review| {
        let source = request
            .input
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        (
            output.with_extension("review.md"),
            review.render(&source, &local_time()),
        )
    });
    if let Some((path, _)) = &review {
        ensure_absent(path, request.force)?;
    }
    Ok(MarkdownFiles {
        files: files.value,
        review,
    })
}

/// Writes the Markdown, its images and its review file, and tells them in `converted`.
fn write_markdown(
    markdown: &MarkdownFiles,
    output: &Path,
    converted: &mut Converted,
) -> Result<(), Error> {
    let folder = folder_of(output);
    // The placer already reused identical files and renamed taken names (SPEC §9).
    for image in &markdown.files.images {
        let path = folder.join(&image.path);
        write_new(&path, &image.data)?;
        converted.images.push(path);
    }
    write(output, markdown.files.markdown.as_bytes())?;
    if let Some((path, text)) = &markdown.review {
        write(path, text.as_bytes())?;
        converted.review = Some(path.clone());
    }
    Ok(())
}

/// The `formwork:` options embedded in a DOCX; none when it has no readable front matter.
fn embedded_options(docx: &[u8]) -> Options {
    formwork_docx::read_metadata(docx)
        .ok()
        .flatten()
        .and_then(|metadata| embedded_front_matter(&metadata))
        .map(|front_matter| front_matter.formwork)
        .unwrap_or_default()
}

/// The local time to the second, without offset, as the review file states it.
fn local_time() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Checks that `output` may be written: never the input file, whatever `force` says
/// ([`Error::Usage`]), and not an existing file unless `force` is set.
fn ensure_output(input: &Path, output: &Path, force: bool) -> Result<(), Error> {
    // Fails when either file is missing, and then they cannot be the same file.
    if same_file::is_same_file(input, output).unwrap_or(false) {
        return Err(Error::Usage(message::usage_output_is_input(
            output.display(),
        )));
    }
    ensure_absent(output, force)
}

/// The profile variant to read a DOCX with. The profile is the request's, else the
/// embedded profile id, else the default; an embedded id that is not installed falls back
/// to the default (WRD-09), whose variant then ignores the embedded language. The variant
/// is chosen as [`convert`] says.
fn docx_profile(
    store: &ProfileStore,
    request: &ConvertRequest,
    docx: &[u8],
) -> Result<Output<ProfilePackage>, Error> {
    let embedded = embedded_choice(docx)?;
    let mut warnings = Vec::new();
    let (family, document_lang) = match (request.profile.as_deref(), embedded.profile) {
        (Some(id), _) => (store.load(id)?, embedded.lang),
        (None, Some(id)) => match store.load(&id) {
            Err(Error::ProfileNotFound(_)) => {
                warnings.push(Warning::new(message::wrd_09_profile_missing(
                    &id,
                    DEFAULT_PROFILE_ID,
                )));
                (store.load(DEFAULT_PROFILE_ID)?, None)
            }
            loaded => (loaded?, embedded.lang),
        },
        (None, None) => (store.load(DEFAULT_PROFILE_ID)?, None),
    };
    let variant = chosen_variant(&family, request.lang.as_deref(), document_lang.as_deref())?;
    warnings.extend(variant.warnings);
    Ok(Output {
        value: variant.value,
        warnings,
    })
}

/// The DOCX file name, without extension: the profile `output_name` pattern with each
/// `{key}` filled from the front matter, else the input name. A pattern key without a
/// value falls back to the input name with a PRF-02 warning.
fn docx_name(
    profile: &Profile,
    front_matter: &FrontMatter,
    input: &Path,
    warnings: &mut Vec<Warning>,
) -> String {
    let input_name = input.file_stem().map_or_else(
        || "output".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let Some(pattern) = &profile.output_name else {
        return input_name;
    };
    let mut name = String::new();
    let mut rest = pattern.as_str();
    while let Some((before, after)) = rest.split_once('{') {
        let Some((key, after)) = after.split_once('}') else {
            break;
        };
        let Some(value) = front_matter.text(key, profile) else {
            warnings.push(Warning::new(message::prf_02_missing_key(
                format!("{pattern:?}"),
                key,
            )));
            return input_name;
        };
        name.push_str(before);
        name.push_str(&value);
        rest = after;
    }
    name.push_str(rest);
    let name = file_name_safe(&name);
    if name.is_empty() { input_name } else { name }
}

/// Replaces the characters that Windows, macOS or Linux refuse in a file name with `_`,
/// and trims the spaces and dots Windows drops at the ends.
fn file_name_safe(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    replaced.trim().trim_end_matches(['.', ' ']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_file_name_characters_are_replaced() {
        assert_eq!(file_name_safe("A/B: C?*"), "A_B_ C__");
        assert_eq!(file_name_safe(" Report v1. "), "Report v1");
        assert_eq!(file_name_safe("tab\there"), "tab_here");
    }
}
