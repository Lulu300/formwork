//! `convert`: Markdown → DOCX and DOCX → Markdown, from file to file (SPEC §7, §8, §12).

use std::path::{Path, PathBuf};

use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message::{self, Language, Text};
use formwork_core::profile::{Options, PdfEngine, Profile, ProfileStore};
use formwork_core::typography::Typography;
use formwork_core::{EmbeddedMetadata, Error, Output, ProfilePackage, Warning};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::document::default_dates;
use crate::files::{ensure_absent, folder_of, format_of, read, read_text, write, write_new};
use crate::naming::{docx_name, with_suffix};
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
    /// What to do when an output file already exists (D17).
    pub on_existing: OnExisting,
    /// Replace existing output files: the older spelling of [`OnExisting::Replace`], which
    /// it overrides.
    pub force: bool,
    /// Write `values` into the input front matter after converting (SPEC §6.2).
    /// Markdown input only.
    pub write_back: bool,
    /// Skip every typography rule of the profile variant for this conversion, hyphenation
    /// included (SPEC §7.1). Markdown input only.
    pub skip_typography: bool,
    /// Skip every layout rule of the profile variant for this conversion: the output is
    /// laid out as in Formwork 3.0 (SPEC §6.1). Markdown input only.
    pub skip_layout: bool,
    /// The `formwork` CLI that draws the Mermaid diagrams, through its hidden
    /// [`HELPER_COMMAND`](crate::diagram::HELPER_COMMAND): the CLI and the MCP server set
    /// their own executable. Without one, each diagram stays a code block with a warning
    /// (MER-02). Never read from JSON, so that a front end cannot name a program to run.
    /// Markdown input only.
    #[serde(skip)]
    pub diagram_cli: Option<PathBuf>,
}

/// What a conversion does when an output file already exists (D17).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnExisting {
    /// Fail with [`Error::OutputExists`] before writing anything.
    #[default]
    Fail,
    /// Replace the existing files.
    Replace,
    /// Add the first suffix `_2`, `_3`… that is free for every output of the conversion,
    /// so that they keep one base name.
    KeepBoth,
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
    /// The PDF, when one was written. Left out of the JSON otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf: Option<PathBuf>,
    /// The engine that exported the PDF: `word` or `libreoffice`. Left out with `pdf`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_engine: Option<String>,
    /// Why the PDF asked for next to the document was not written; the document was (D18).
    /// Left out of the JSON when there is no such failure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_error: Option<PdfError>,
}

/// A PDF export that failed after the document was written (D18).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PdfError {
    /// The catalog message, serialized as `key` and `args`, to show it in any language.
    #[serde(flatten)]
    pub text: Text,
    /// The message in English.
    pub message: String,
    /// The technical detail: what the engine or the system reported, else the message.
    pub detail: String,
}

impl From<&Error> for PdfError {
    fn from(error: &Error) -> Self {
        let text = error.text();
        let message = text.render(Language::En);
        let detail = text
            .render_apart(Language::En)
            .1
            .unwrap_or_else(|| message.clone());
        Self {
            text,
            message,
            detail,
        }
    }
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
///   PRF-03 warning. A template that lacks where the variant's `body.start` puts the body
///   is an [`Error::Usage`] that names the variant's language (TPL-21).
/// - **Values.** A field without a value takes its profile default; a date default is
///   the day of the conversion or the day the input was last modified (D8).
/// - **Output.** See [`output_paths`].
/// - **Existing files.** `on_existing` (`force` means replace) applies to every output,
///   checked before anything is written: fail with [`Error::OutputExists`], replace, or
///   keep both with one `_2`, `_3`… suffix for the document, the PDF and the review
///   file. An output that is the input file fails with [`Error::Usage`], even when
///   replacing. Images are never replaced (SPEC §9): an image whose name is taken by a
///   different file gets a new name.
/// - **PDF.** The document is written first, then the PDF is exported from it with
///   `pdf_engine`, else the document's engine, else the profile's, else auto (SPEC §11).
///   When the export fails, the document stays and the result reports the failure in
///   `pdf_error` (D18). When only a PDF is asked for, a Markdown input goes through a
///   temporary DOCX and a failed export is an error that leaves nothing behind.
/// - **Review file.** A DOCX with comments or tracked changes also gives
///   `<markdown stem>.review.md` next to the Markdown (SPEC §6.4). Without comments or
///   changes no review file is made and an older one is left alone.
pub fn convert(store: &ProfileStore, request: &ConvertRequest) -> Result<Output<Converted>, Error> {
    let plan = Plan::of(request)?;
    match plan.from {
        Format::Md => markdown_to_docx(store, request, &plan),
        _ => docx_to_markdown(store, request, &plan),
    }
}

/// Exports the PDF of an existing DOCX next to it, e.g. to retry the PDF of a partial
/// result (D18): a DOCX → PDF [`convert`]. The engine is `engine`, else the one the DOCX
/// records in its front matter, else its profile's, else auto. `on_existing` applies to
/// the PDF. A failed export is an error, and writes nothing.
pub fn export_pdf(
    store: &ProfileStore,
    docx: &Path,
    engine: Option<PdfEngine>,
    on_existing: OnExisting,
) -> Result<Output<Converted>, Error> {
    if format_of(docx)? != Format::Docx {
        return Err(Error::Unsupported(message::unsupported_extension(
            docx.display(),
        )));
    }
    convert(
        store,
        &ConvertRequest {
            input: docx.to_path_buf(),
            to: vec![Format::Pdf],
            pdf_engine: engine,
            on_existing,
            ..ConvertRequest::default()
        },
    )
}

/// The files [`convert`] writes for `request`, the document first, then the PDF, e.g. to
/// show them before converting or to start a save dialog. With
/// [`OnExisting::KeepBoth`] they carry the suffix the conversion will add. The review file
/// and images of a DOCX input depend on its content and are not listed.
///
/// `output` names the document when one is asked for, else the PDF. Otherwise the files sit
/// in `output_dir`, else next to the input: a DOCX is named by the profile `output_name`
/// pattern, filled from the front matter and the explicit values and cleaned (D16), else
/// after the input; Markdown is named after the input. A PDF takes the name the document
/// has, with `.pdf`.
pub fn output_paths(store: &ProfileStore, request: &ConvertRequest) -> Result<Vec<PathBuf>, Error> {
    let plan = Plan::of(request)?;
    let document = match plan.from {
        Format::Md => docx_job(store, request, &read_text(&request.input)?)?.output,
        _ => markdown_output(request),
    };
    let paths = plan
        .paths(request, &document)?
        .keeping_both(request.on_existing());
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

impl ConvertRequest {
    /// What to do with existing outputs: `force` means [`OnExisting::Replace`].
    fn on_existing(&self) -> OnExisting {
        if self.force {
            OnExisting::Replace
        } else {
            self.on_existing
        }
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
pub(crate) fn embedded_front_matter(metadata: &EmbeddedMetadata) -> Option<FrontMatter> {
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
    /// document's name, and so does the review file of a Markdown document.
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
            review: (self.document && self.from == Format::Docx)
                .then(|| document.with_extension("review.md")),
        })
    }
}

/// The files a conversion may write.
struct Paths {
    document: Option<PathBuf>,
    pdf: Option<PathBuf>,
    /// The review file a DOCX → MD conversion writes when the DOCX has comments or
    /// tracked changes.
    review: Option<PathBuf>,
}

impl Paths {
    /// The first output: the document, else the PDF.
    fn main(&self) -> &Path {
        self.document
            .as_ref()
            .or(self.pdf.as_ref())
            .expect("a conversion has an output")
    }

    /// Every path, the review file included.
    fn all(&self) -> impl Iterator<Item = &PathBuf> {
        self.document.iter().chain(&self.pdf).chain(&self.review)
    }

    /// With [`OnExisting::KeepBoth`], the paths with the first suffix `_2`, `_3`… under
    /// which none of them exists; the same paths otherwise, or when none exists.
    fn keeping_both(self, policy: OnExisting) -> Paths {
        if policy != OnExisting::KeepBoth {
            return self;
        }
        let free = |paths: &Paths| paths.all().all(|path| !path.exists());
        let suffixed = |n| Paths {
            document: self.document.as_deref().map(|path| with_suffix(path, n)),
            pdf: self.pdf.as_deref().map(|path| with_suffix(path, n)),
            review: self.review.as_deref().map(|path| with_suffix(path, n)),
        };
        if free(&self) {
            return self;
        }
        (2..).map(suffixed).find(free).expect("some suffix is free")
    }

    /// Checks the document and the PDF before anything is written (see [`ensure_output`]).
    /// The review file is checked once the DOCX is read, as only then is it known.
    fn check(&self, input: &Path, policy: OnExisting) -> Result<(), Error> {
        for path in self.document.iter().chain(&self.pdf) {
            ensure_output(input, path, policy)?;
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
            pdf_error: None,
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

/// Exports `docx` to the PDF `pdf`. The engine writes into a temporary folder, so `pdf` is
/// only written once the export succeeded. Returns the engine id.
fn export_to(docx: &Path, pdf: &Path, choice: PdfEngine) -> Result<Output<&'static str>, Error> {
    let work = temp_folder()?;
    let exported = work.path().join("export.pdf");
    let engine = formwork_pdf::export(docx, &exported, choice)?;
    write(pdf, &read(&exported)?)?;
    Ok(Output {
        value: engine.value.id(),
        warnings: engine.warnings,
    })
}

/// Records the outcome of the PDF export in `converted`. A failure next to a written
/// document becomes `pdf_error` (D18); without a document it is the conversion's error.
fn record_pdf(
    export: Result<Output<&'static str>, Error>,
    pdf: &Path,
    document_written: bool,
    converted: &mut Converted,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    match export {
        Ok(engine) => {
            warnings.extend(engine.warnings);
            converted.pdf = Some(pdf.to_path_buf());
            converted.pdf_engine = Some(engine.value.to_owned());
        }
        Err(error) if document_written => converted.pdf_error = Some(PdfError::from(&error)),
        Err(error) => return Err(error),
    }
    Ok(())
}

/// A temporary folder that is removed when dropped.
fn temp_folder() -> Result<tempfile::TempDir, Error> {
    Ok(tempfile::Builder::new().prefix("formwork-").tempdir()?)
}

/// An MD → DOCX conversion before it runs: what [`output_paths`] and [`convert`] share.
struct DocxJob {
    /// The variant to convert with, its date defaults settled.
    package: ProfilePackage,
    /// The front matter with the explicit values applied.
    front_matter: FrontMatter,
    /// The explicit values of the request that apply ([`explicit_values`]).
    values: Vec<(String, String)>,
    /// The explicit values changed the front matter.
    changed: bool,
    output: PathBuf,
    warnings: Vec<Warning>,
}

/// Picks the profile of `markdown`, settles its date defaults, applies the explicit values
/// and names the output.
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
        value: mut package,
        mut warnings,
    } = chosen_variant(
        &family,
        request.lang.as_deref(),
        front_matter.lang.as_deref(),
    )?;
    front_matter::settle_date_defaults(&mut package.profile, &default_dates(&request.input));
    // A title the leading heading gives (HDG-05).
    let heading_title = match front_matter.title {
        Some(_) => None,
        None => formwork_docx::document_title(markdown, &package.profile.options)?,
    };
    let shown_version = formwork_core::version::shown_version(&front_matter).0;
    let values = explicit_values(
        request,
        &package.profile,
        heading_title.as_deref(),
        shown_version.as_deref(),
    );
    let changed = front_matter.apply_values(&package.profile, &values)?;
    let output = match &request.output {
        Some(output) => output.clone(),
        None => {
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
    Ok(DocxJob {
        package,
        front_matter,
        values,
        changed,
        output,
        warnings,
    })
}

/// The explicit values of `request`, in order. What the app's form shows without the
/// front matter writing it, and sends back, is left out: a title equal to
/// `heading_title`, the one the leading heading gives, so that it stays in the heading
/// (HDG-05), and a version equal to `shown_version`, the one the cover shows (FMT-10).
fn explicit_values(
    request: &ConvertRequest,
    profile: &Profile,
    heading_title: Option<&str>,
    shown_version: Option<&str>,
) -> Vec<(String, String)> {
    let source = |key: &str| {
        let field = profile.fields.get(key);
        field
            .and_then(|field| field.source.clone())
            .unwrap_or_else(|| key.to_owned())
    };
    let shown = |key: &str, value: &str| match source(key).as_str() {
        "title" => Some(value) == heading_title,
        "version" => Some(value) == shown_version,
        _ => false,
    };
    request
        .values
        .iter()
        .filter(|(key, value)| !shown(key, value.trim()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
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

/// Turns off, in the `profile` used for one conversion, the rules `request` skips.
fn skip_rules(request: &ConvertRequest, profile: &mut Profile) {
    if request.skip_typography {
        profile.typography = Typography::off();
    }
    if request.skip_layout {
        profile.layout.enabled = false;
    }
}

fn markdown_to_docx(
    store: &ProfileStore,
    request: &ConvertRequest,
    plan: &Plan,
) -> Result<Output<Converted>, Error> {
    let markdown = read_text(&request.input)?;
    let mut job = docx_job(store, request, &markdown)?;
    skip_rules(request, &mut job.package.profile);
    let policy = request.on_existing();
    let paths = plan.paths(request, &job.output)?.keeping_both(policy);
    paths.check(&request.input, policy)?;

    let docx = formwork_docx::markdown_to_docx(
        &markdown,
        folder_of(&request.input),
        &job.package,
        &job.values,
        request.allow_missing,
        request.lang.as_deref(),
        crate::diagram::renderer(request.diagram_cli.as_deref()).as_ref(),
    )
    .map_err(|error| {
        let package = &job.package;
        formwork_docx::with_body_start_lang(error, package.profile.body.start, &package.lang)
    })?;
    let mut warnings = docx.warnings;
    warnings.extend(job.warnings);
    let mut converted = paths.converted(&job.package, false);
    if let Some(path) = &paths.document {
        write(path, &docx.value)?;
    }
    if let Some(pdf) = &paths.pdf {
        let choice = engine_choice(
            request,
            &job.front_matter.formwork,
            &job.package.profile.options,
        );
        let export = match &paths.document {
            Some(document) => export_to(document, pdf, choice),
            None => {
                let work = temp_folder()?;
                let source = work.path().join("document.docx");
                write(&source, &docx.value)?;
                export_to(&source, pdf, choice)
            }
        };
        let document_written = paths.document.is_some();
        record_pdf(export, pdf, document_written, &mut converted, &mut warnings)?;
    }

    converted.input_updated = request.write_back && job.changed;
    if converted.input_updated {
        let rewritten = front_matter::update(&markdown, &job.front_matter)?;
        warnings.extend(rewritten.warnings);
        write(&request.input, rewritten.value.as_bytes())?;
    }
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
    let policy = request.on_existing();
    let paths = plan
        .paths(request, &markdown_output(request))?
        .keeping_both(policy);
    paths.check(&request.input, policy)?;

    let mut converted = paths.converted(&package, false);
    if let Some(path) = &paths.document {
        let markdown = markdown_files(request, &docx, &package, path, &paths, &mut warnings)?;
        write_markdown(&markdown, path, &mut converted)?;
    }
    if let Some(pdf) = &paths.pdf {
        let choice = engine_choice(request, &embedded_options(&docx), &package.profile.options);
        let export = export_to(&request.input, pdf, choice);
        let document_written = paths.document.is_some();
        record_pdf(export, pdf, document_written, &mut converted, &mut warnings)?;
    }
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
    paths: &Paths,
    warnings: &mut Vec<Warning>,
) -> Result<MarkdownFiles, Error> {
    let files = formwork_docx::docx_to_markdown(docx, &package.profile, output)?;
    warnings.extend(files.warnings);
    let review = match (&files.value.review, &paths.review) {
        (Some(review), Some(path)) => {
            let source = request
                .input
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            ensure_absent(path, request.on_existing() != OnExisting::Fail)?;
            Some((path.clone(), review.render(&source, &local_time())))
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

/// The local time to the second, without offset, as the review file and the preview
/// records state it.
pub(crate) fn local_time() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Checks that `output` may be written: never the input file, whatever the policy
/// ([`Error::Usage`]), and not an existing file when the policy is to fail.
fn ensure_output(input: &Path, output: &Path, policy: OnExisting) -> Result<(), Error> {
    // Fails when either file is missing, and then they cannot be the same file.
    if same_file::is_same_file(input, output).unwrap_or(false) {
        return Err(Error::Usage(message::usage_output_is_input(
            output.display(),
        )));
    }
    ensure_absent(output, policy != OnExisting::Fail)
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

#[cfg(test)]
mod tests {
    use formwork_core::family::built_in_default;
    use formwork_core::layout::{Layout, LayoutRules, TableWidth};

    use super::*;

    #[test]
    fn skip_layout_turns_the_layout_off_for_one_conversion() {
        let mut profile = built_in_default()
            .unwrap()
            .family
            .default_profile()
            .unwrap();
        profile.layout = Layout {
            widow_control: Some(true),
            ..Layout::default()
        };
        let installed = profile.clone();

        skip_rules(&ConvertRequest::default(), &mut profile);
        assert_eq!(profile, installed);
        assert_eq!(profile.layout.rules().table_width, TableWidth::Content);

        let request = ConvertRequest {
            skip_layout: true,
            ..ConvertRequest::default()
        };
        skip_rules(&request, &mut profile);
        assert_eq!(profile.layout.rules(), LayoutRules::OFF);
        // The rules stay in the record; the typography is untouched.
        assert_eq!(profile.layout.widow_control, Some(true));
        assert_eq!(profile.typography, installed.typography);
    }
}
