//! `convert`: Markdown → DOCX, PDF and web page, and DOCX → Markdown and PDF, from file to
//! file (SPEC §7, §8, §11, §12).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use formwork_core::diagram::DiagramRenderer;
use formwork_core::family::{VariantPackage, primary_subtag};
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message::{self, Language, Text};
use formwork_core::profile::{PdfEngine, ProfileStore};
use formwork_core::theme::{Part, ThemeId};
use formwork_core::typography::Typography;
use formwork_core::{
    EmbeddedMetadata, Error, FamilyPackage, Output, Profile, ProfileFamily, ProfilePackage, Warning,
};
use formwork_docx::PreparedMarkdown;
use formwork_pdf::Engine;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::document::default_dates;
use crate::files::{
    Claim, Replaced, Source, ensure_absent, folder_of, format_of, read, read_text, remove_stale,
    replaced_warnings, write, write_new,
};
use crate::naming::{docx_name, with_suffix};
use crate::{DEFAULT_PROFILE_ID, Format, choose_variant, chosen_profile};

/// What to convert and how. Only `input` is required.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvertRequest {
    /// The `.md` or `.docx` file to convert.
    pub input: PathBuf,
    /// Output file. By default it sits in `output_dir`, else next to the input; see
    /// [`output_paths`] for its name. It names the document (DOCX or Markdown) when one is
    /// asked for, else the PDF, else the web page; the other outputs take its name. With a
    /// PDF or a web page its extension must match ([`Error::Usage`]).
    pub output: Option<PathBuf>,
    /// Folder for the outputs when `output` is not set, instead of the input's folder. The
    /// names stay the default ones, with their warnings (PRF-02). The app's Settings folder;
    /// the CLI and the MCP server do not set it.
    pub output_dir: Option<PathBuf>,
    /// Output formats. Empty: for Markdown, DOCX when the variant has a Word template, else
    /// PDF; for DOCX, Markdown. A format equal to the input's is an error; [`Format::Pdf`]
    /// comes from both input types, [`Format::Html`] from Markdown only.
    pub to: Vec<Format>,
    /// Profile id. By default it comes from the document, else [`DEFAULT_PROFILE_ID`].
    /// Cannot be given with `theme`.
    pub profile: Option<String>,
    /// A built-in theme to convert with instead of a profile (V4-D12): it makes a PDF and
    /// a web page, with the field values of the front matter only. By default the front
    /// matter `formwork: theme`, unless `profile` is given. Markdown input only.
    pub theme: Option<ThemeId>,
    /// Language of the profile variant, e.g. `fr` or `fr-FR`. By default the document's
    /// (front matter `lang`, or the variant recorded in a DOCX), else the profile's default.
    pub lang: Option<String>,
    /// PDF engine. By default the document's `formwork: pdf_engine`, else the variant's
    /// theme default (`theme: { pdf: default }`), else the profile's, else
    /// [`PdfEngine::Auto`]. [`PdfEngine::Theme`] makes the PDF from the theme.
    pub pdf_engine: Option<PdfEngine>,
    /// Explicit field values (`--set`, app form, MCP argument). They win over the
    /// front matter (SPEC §6.2). The value of a `multiple` field holds one value per
    /// line, and `write_back` writes it as a YAML list (TPL-41). Markdown input only.
    pub values: IndexMap<String, String>,
    /// Convert even when required fields are empty. Markdown input only.
    pub allow_missing: bool,
    /// What to do when an output file already exists (D17).
    pub on_existing: OnExisting,
    /// Replace existing output files: the older spelling of [`OnExisting::Replace`], which
    /// it overrides.
    pub force: bool,
    /// Write `values` into the input front matter after converting (SPEC §6.2), unless
    /// the file changed or is gone by then (ENC-06). Markdown input only.
    pub write_back: bool,
    /// Skip every typography rule of the profile variant for this conversion, hyphenation
    /// included (SPEC §7.1). Markdown input only: a DOCX input warns PDF-10.
    pub skip_typography: bool,
    /// Skip every layout rule of the profile variant for this conversion: the output is
    /// laid out as in Formwork 3.0 (SPEC §6.1). Markdown input only: a DOCX input warns
    /// PDF-10.
    pub skip_layout: bool,
    /// Read `$…$`, `$$…$$` and ```` ```math ```` as formulas (`true`) or keep `$` as text
    /// (`false`) for this conversion (MTH-01). By default the document's `formwork: math`,
    /// else the profile variant's, else on. The DOCX records the choice in its embedded
    /// front matter, so DOCX → MD reads it the same way and shows that `formwork:` key.
    /// Markdown input only: a DOCX input warns PDF-10.
    pub math: Option<bool>,
    /// Draw ```` ```mermaid ```` fences as pictures (`true`) or keep them as code blocks
    /// (`false`) for this conversion (MER-01), with the same defaults and record as
    /// `math`. Markdown input only: a DOCX input warns PDF-10.
    pub mermaid: Option<bool>,
    /// The `formwork` CLI that draws the Mermaid diagrams, through its hidden
    /// [`HELPER_COMMAND`](crate::diagram::HELPER_COMMAND), and compiles the theme PDF,
    /// through [`crate::theme_pdf::HELPER_COMMAND`]: the CLI and the MCP server set their
    /// own executable, the app the CLI installed with it. Without one, each diagram stays
    /// a code block with a warning (MER-02) and a theme PDF fails. Never read from JSON, so
    /// that a front end cannot name a program to run: only the app's `app-job` helper takes
    /// it, as its own field of the job, from the app that runs it. Markdown input only.
    #[serde(skip)]
    pub diagram_cli: Option<PathBuf>,
    /// Gives up the helper runs of the theme PDF and the web page, and a Word, LibreOffice
    /// or ONLYOFFICE PDF export, when cancelled, e.g. a preview that a newer edit
    /// supersedes or a cancelled MCP call: the conversion then ends with the failure
    /// [`Cancel::caused`](crate::Cancel::caused) tells apart. Never read from JSON.
    #[serde(skip)]
    pub cancel: crate::Cancel,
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

/// What a conversion wrote. It reads back from its JSON, as the app reads the conversions
/// its CLI runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Converted {
    /// The converted document: the DOCX or Markdown file, else the PDF, else the web page.
    pub output: PathBuf,
    /// Images written next to the Markdown output (DOCX → MD), in document order.
    /// Images already on disk with the same content are not rewritten and not listed.
    pub images: Vec<PathBuf>,
    /// The review file with the comments and tracked changes of the DOCX (DOCX → MD, SPEC §6.4).
    /// `None` when the DOCX has neither.
    pub review: Option<PathBuf>,
    /// Id of the profile used; empty with a built-in theme (`theme`).
    pub profile: String,
    /// Language of the profile variant used, e.g. `fr`.
    pub lang: String,
    /// The input front matter was rewritten with the explicit values (`write_back`).
    pub input_updated: bool,
    /// The PDF, when one was written. Left out of the JSON otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf: Option<PathBuf>,
    /// The engine that made the PDF, `word`, `libreoffice` or `theme`; or, beside
    /// `pdf_error`, the one the PDF was asked of: `word`, `libreoffice`, `auto` (Word, else
    /// LibreOffice) or `theme`, so that a retry keeps the same source (D18). Left out when
    /// no PDF was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_engine: Option<String>,
    /// Why the PDF asked for next to the document was not written; the document was (D18).
    /// Left out of the JSON when there is no such failure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_error: Option<PdfError>,
    /// The web page, when one was written (V4-D12). Left out of the JSON otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<PathBuf>,
    /// The built-in theme used instead of a profile. Left out of the JSON otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

/// A PDF export that failed after the document was written (D18).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
/// - **Direction.** `.md` gives DOCX, PDF and a web page; `.docx` gives Markdown and PDF.
///   Any other input is [`Error::Unsupported`]; a `to` that holds the input format is
///   [`Error::Usage`].
/// - **Profile.** `profile`, else the front matter `profile` or the profile id embedded
///   in the DOCX, else [`DEFAULT_PROFILE_ID`]. A DOCX whose profile is not installed is
///   read with the default profile and a WRD-09 warning. A Markdown file may use a
///   built-in theme instead (`theme`, else `formwork: theme`): see [`ConvertRequest::theme`].
/// - **Variant.** `lang`, else the front matter `lang` of a Markdown file, or for a DOCX
///   the variant language it records (else its embedded front matter `lang`), else the
///   profile's default language. The document's language counts only for a profile with
///   several variants; a language the profile lacks gives its default variant and a
///   PRF-03 warning. A Word template that lacks where the variant's `body.start` puts the
///   body is an [`Error::Usage`] that names the variant's language (TPL-21).
/// - **Outputs of a Markdown file** (SPEC §12), checked before anything is written. By
///   default DOCX when the variant has a Word template, else PDF. DOCX needs a Word
///   template; the web page needs a theme. One PDF: from the Word template (exported with
///   the engine chain), or from the theme with [`PdfEngine::Theme`] or when the variant
///   has no Word template (PRF-08 when a Word engine was asked for).
/// - **Math and Mermaid.** `math` and `mermaid`, else the front matter `formwork:`
///   options, else the variant's; the DOCX metadata records the choice (MTH-01, MER-01).
/// - **Values.** A field without a value takes its profile default; a date default is
///   the day of the conversion or the day the input was last modified (D8).
/// - **Output.** See [`output_paths`].
/// - **Existing files.** `on_existing` (`force` means replace) applies to every output,
///   checked before anything is written: fail with [`Error::OutputExists`], replace, or
///   keep both with one `_2`, `_3`… suffix for the document, the PDF, the web page and the
///   review file. An output that is the input file fails with [`Error::Usage`], even when
///   replacing. Unless replacing, the names are held with empty files before anything is
///   written, so that another conversion cannot take them. Only an unchanged reservation
///   can be filled or removed. Images are never replaced (SPEC §9): an image whose name
///   is taken gets a new name; a name taken while this conversion runs fails it,
///   unless the file is the same image.
/// - **PDF.** The document is written first, then the PDF is exported from it with
///   `pdf_engine`, else the document's engine, else the profile's, else auto (SPEC §11),
///   or rendered from the theme. When the PDF fails, the document stays and the result
///   reports the failure in `pdf_error` (D18). When only a PDF is asked for, a Markdown
///   input goes through a temporary DOCX (none for a theme PDF) and a failure is an error
///   that leaves nothing behind. A DOCX never gives a theme PDF: asking for one, or a DOCX
///   whose front matter asks for one (`formwork: pdf: theme`), is a PDF failure. A DOCX
///   whose SharePoint properties part lost its root, or whose bound fields disagree, is
///   exported through a repaired copy (TPL-38, TPL-39); the input is never changed.
/// - **Web page.** One self-contained file from the theme (`formwork_html_writer`), with
///   the shipped fonts it uses inside, embedded by the `formwork` CLI at `diagram_cli`
///   ([`crate::web_page`]); without one, the page names its fonts (SMP-07). It is rendered in memory before anything is written,
///   so a failure writes nothing, and it is written before the PDF: a PDF that fails
///   beside it is `pdf_error`, and `output` then names the page (D18). A DOCX input
///   refuses it ([`Error::Usage`]).
/// - **Theme PDF.** Rendered by the `formwork` CLI at `diagram_cli` ([`crate::theme_pdf`]),
///   after the document is written: its failure next to a written document is
///   `pdf_error` (D18). Without a CLI, it fails with [`Error::Pdf`].
/// - **Review file.** A DOCX with comments or tracked changes also gives
///   `<markdown stem>.review.md` next to the Markdown (SPEC §6.4). Without comments or
///   changes no review file is made and an older one is left alone.
pub fn convert(store: &ProfileStore, request: &ConvertRequest) -> Result<Output<Converted>, Error> {
    match format_of(&request.input)? {
        Format::Md => from_markdown(store, request),
        _ => docx_to_markdown(store, request),
    }
}

/// Warns, in the result of [`convert`] for `request`, that the PDF engine it names has no
/// effect when the conversion made no PDF (PDF-10). For the CLI and the MCP server, where
/// the engine is given for this conversion; the app sends an engine only with a PDF, so it
/// leaves this out.
pub fn warn_unused_pdf_engine(request: &ConvertRequest, converted: &mut Output<Converted>) {
    // A PDF asked for records its engine, also when it failed.
    if let (Some(engine), None) = (request.pdf_engine, &converted.value.pdf_engine) {
        converted
            .warnings
            .push(Warning::new(message::pdf_10_engine_unused(engine_id(
                engine,
            ))));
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

/// The files [`convert`] writes for `request`, the document first, then the PDF, then the
/// web page, e.g. to show them before converting or to start a save dialog. With
/// [`OnExisting::KeepBoth`] they carry the suffix the conversion will add. The review file
/// and images of a DOCX input depend on its content and are not listed. A request that
/// [`convert`] refuses before writing, such as a DOCX from a language without a Word
/// template, fails the same way.
///
/// `output` names the document when one is asked for, else the PDF, else the web page.
/// Otherwise the files sit in `output_dir`, else next to the input: a document made from
/// Markdown is named by the profile `output_name` pattern, filled from the front matter
/// and the explicit values and cleaned (D16), else after the input; Markdown is named
/// after the input. A PDF and a web page take the name the document has, with `.pdf` and
/// `.html`.
pub fn output_paths(store: &ProfileStore, request: &ConvertRequest) -> Result<Vec<PathBuf>, Error> {
    let paths = match format_of(&request.input)? {
        Format::Md => {
            let markdown = read_text(&request.input)?;
            let job = markdown_job(store, request, &markdown, false)?;
            job.plan.paths(request, &job.output)?
        }
        _ => docx_plan(request)?.paths(request, &markdown_output(request))?,
    };
    let paths = paths
        .candidates(request)
        .next()
        .expect("some suffix is free");
    Ok(paths
        .document
        .into_iter()
        .chain(paths.pdf)
        .chain(paths.html)
        .collect())
}

/// The profile `input` names: the front matter `profile` of a Markdown file, or the profile
/// id embedded in a DOCX. `None` when it names none; there is no fallback, and the profile
/// may not be installed.
pub fn document_profile(input: &Path) -> Result<Option<String>, Error> {
    Ok(document_choice(input)?.profile)
}

/// What a document asks of its conversion, before any profile is chosen: what the app
/// preselects and shows on its work screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DocumentChoice {
    /// The profile it names (see [`document_profile`]).
    pub profile: Option<String>,
    /// The built-in theme its front matter names (`formwork: theme`), which converts
    /// instead of its profile; as written, so it may not be one Formwork ships. Markdown
    /// only.
    pub theme: Option<String>,
    /// Where its front matter asks the PDF to come from, as the conversion reads it:
    /// `theme` with `formwork: pdf: theme`, `word` with `formwork: pdf: word` or a
    /// `pdf_engine`. Markdown only.
    pub pdf: Option<Part>,
    /// The Word engine its front matter names (`formwork: pdf_engine`: `auto`, `word` or
    /// `libreoffice`), which a PDF from Word uses. Markdown only.
    pub pdf_engine: Option<PdfEngine>,
    /// Whether its front matter turns formulas on or off (`formwork: math`), which wins
    /// over the profile's choice (MTH-01). Markdown only. Left out of the JSON when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub math: Option<bool>,
    /// Whether its front matter turns Mermaid diagrams on or off (`formwork: mermaid`),
    /// as `math` (MER-01). Markdown only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mermaid: Option<bool>,
}

/// What `input` asks of its conversion: the profile it names, and for Markdown the
/// built-in theme and the PDF source its front matter asks for.
pub fn document_choice(input: &Path) -> Result<DocumentChoice, Error> {
    match format_of(input)? {
        Format::Md => {
            let (front_matter, _) = front_matter::parse(&read_text(input)?)?.value;
            let pdf = match document_engine(&front_matter) {
                Some(PdfEngine::Theme) => Some(Part::Theme),
                Some(_) => Some(Part::Word),
                None => front_matter.pdf,
            };
            Ok(DocumentChoice {
                pdf_engine: front_matter
                    .formwork
                    .pdf_engine
                    .filter(|engine| *engine != PdfEngine::Theme),
                math: front_matter.formwork.math,
                mermaid: front_matter.formwork.mermaid,
                profile: front_matter.profile,
                theme: front_matter.theme,
                pdf,
            })
        }
        _ => Ok(DocumentChoice {
            profile: embedded_choice(formwork_docx::read_metadata(&read(input)?)?.as_ref()).profile,
            ..DocumentChoice::default()
        }),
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

/// The profile and variant language of the `metadata` embedded in a DOCX; none in a plain
/// Word file.
fn embedded_choice(metadata: Option<&EmbeddedMetadata>) -> EmbeddedChoice {
    let Some(metadata) = metadata else {
        return EmbeddedChoice::default();
    };
    let reference = metadata.profile.clone();
    let lang = reference
        .as_ref()
        .and_then(|reference| reference.lang.clone())
        .or_else(|| embedded_front_matter(metadata).and_then(|fm| fm.lang));
    EmbeddedChoice {
        profile: reference.map(|reference| reference.id),
        lang,
    }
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
    /// A web page is an output.
    html: bool,
}

impl Plan {
    /// What `request` asks for; `default` when its `to` is empty.
    fn of(request: &ConvertRequest, default: Format) -> Result<Plan, Error> {
        let from = format_of(&request.input)?;
        if request.to.contains(&from) {
            return Err(Error::Usage(match from {
                Format::Md => message::usage_already_markdown(request.input.display()),
                _ => message::usage_already_docx(request.input.display()),
            }));
        }
        let to = match request.to.as_slice() {
            [] => std::slice::from_ref(&default),
            to => to,
        };
        Ok(Plan {
            from,
            document: to.iter().any(|to| matches!(to, Format::Docx | Format::Md)),
            pdf: to.contains(&Format::Pdf),
            html: to.contains(&Format::Html),
        })
    }

    /// The paths of the outputs, given the path the document has when `output` is not set.
    ///
    /// `output` names the document when one is asked for, else the PDF, else the web page;
    /// with a PDF or a web page, its extension must match the format it names. The other
    /// outputs take the name of the first, and so does the review file of a Markdown
    /// document.
    fn paths(&self, request: &ConvertRequest, default_document: &Path) -> Result<Paths, Error> {
        let named = request.output.as_deref();
        if let (true, Some(output)) = (self.pdf || self.html, named) {
            let accepted: &[&str] = match (self.document, self.from, self.pdf) {
                (true, Format::Md, _) => &["docx"],
                (true, _, _) => &["md", "markdown"],
                (false, _, true) => &["pdf"],
                (false, _, false) => &["html", "htm"],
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
            html: self.html.then(|| match named {
                Some(output) if !self.document && !self.pdf => output.to_path_buf(),
                _ => document.with_extension("html"),
            }),
            review: (self.document && self.from == Format::Docx)
                .then(|| document.with_extension("review.md")),
        })
    }
}

/// The files a conversion may write.
#[derive(Clone)]
struct Paths {
    document: Option<PathBuf>,
    pdf: Option<PathBuf>,
    html: Option<PathBuf>,
    /// The review file a DOCX → MD conversion writes when the DOCX has comments or
    /// tracked changes.
    review: Option<PathBuf>,
}

impl Paths {
    /// The first output: the document, else the PDF, else the web page.
    fn main(&self) -> &Path {
        self.document
            .as_ref()
            .or(self.pdf.as_ref())
            .or(self.html.as_ref())
            .expect("a conversion has an output")
    }

    /// Every path, the review file included.
    fn all(&self) -> impl Iterator<Item = &PathBuf> {
        self.outputs().chain(&self.review)
    }

    /// The document, the PDF and the web page.
    fn outputs(&self) -> impl Iterator<Item = &PathBuf> {
        self.document.iter().chain(&self.pdf).chain(&self.html)
    }

    /// Under keep-both every output moves together, including the review file.
    /// Even a dangling link takes its name, and a vanished input keeps its own. An empty
    /// reservation a killed job left is removed first: its name is free (ENC-06).
    fn candidates<'a>(&'a self, request: &'a ConvertRequest) -> impl Iterator<Item = Paths> + 'a {
        let keep_both = request.on_existing() == OnExisting::KeepBoth;
        let last = if keep_both { usize::MAX } else { 1 };
        (1..=last)
            .map(move |n| {
                if n == 1 {
                    return self.clone();
                }
                let with =
                    |path: &Option<PathBuf>| path.as_deref().map(|path| with_suffix(path, n));
                Paths {
                    document: with(&self.document),
                    pdf: with(&self.pdf),
                    html: with(&self.html),
                    review: with(&self.review),
                }
            })
            .filter(move |paths| {
                !keep_both
                    || paths.all().all(|path| {
                        remove_stale(path);
                        path != &request.input && path.symlink_metadata().is_err()
                    })
            })
    }

    /// Check the first candidate before rendering. Keep it and the remaining suffixes
    /// so that a file disappearing during rendering never frees an earlier name.
    fn preflight<'a>(
        &'a self,
        request: &'a ConvertRequest,
    ) -> Result<impl Iterator<Item = Paths> + 'a, Error> {
        let mut candidates = self.candidates(request).peekable();
        let paths = candidates.peek().expect("some suffix is free");
        for path in paths.outputs() {
            ensure_output(&request.input, path, request.on_existing())?;
        }
        Ok(candidates)
    }

    /// Hold the preflight names. If another job got there first, only keep-both
    /// can advance to the next suffix.
    fn claim(
        candidates: impl Iterator<Item = Paths>,
        policy: OnExisting,
    ) -> Result<(Paths, Claim), Error> {
        let keep_both = policy == OnExisting::KeepBoth;
        for paths in candidates {
            let mut claim = Claim::new(policy != OnExisting::Replace);
            let held = paths
                .outputs()
                .chain(paths.review.iter().filter(|_| keep_both))
                .try_for_each(|path| claim.hold(path));
            match held {
                Err(Error::OutputExists(_)) if keep_both => continue,
                held => return held.map(|()| (paths, claim)),
            }
        }
        unreachable!("some suffix is free")
    }

    /// The result before the writers fill it in; `theme` is the built-in theme used
    /// instead of a profile.
    fn converted(
        &self,
        package: &ProfilePackage,
        theme: Option<&ThemeId>,
        input_updated: bool,
    ) -> Converted {
        Converted {
            output: self.main().to_path_buf(),
            images: Vec::new(),
            review: None,
            profile: match theme {
                Some(_) => String::new(),
                None => package.profile.id.clone(),
            },
            lang: package.lang.clone(),
            input_updated,
            pdf: None,
            pdf_engine: None,
            pdf_error: None,
            html: None,
            theme: theme.map(ToString::to_string),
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

/// The PDF engine of a Markdown conversion: the request, else the document's options,
/// else the variant's theme default, else the profile's, else auto. `formwork: pdf: word`
/// on a language without a Word template counts as Word (PRF-08).
fn engine_choice(
    request: &ConvertRequest,
    document: &FrontMatter,
    package: &ProfilePackage,
) -> PdfEngine {
    // `formwork: pdf: word` sets the variant's theme default aside.
    let asks_word = document.pdf == Some(Part::Word);
    let theme_default = (package.pdf_from_theme && !asks_word).then_some(PdfEngine::Theme);
    let engine = request
        .pdf_engine
        .or(document_engine(document))
        .or(theme_default)
        .or(package.profile.options.pdf_engine)
        .unwrap_or(PdfEngine::Auto);
    // A language without a Word template cannot honour `formwork: pdf: word`: asking for
    // Word makes its theme PDF say so (PRF-08).
    match engine {
        PdfEngine::Auto if asks_word && package.template.is_none() => PdfEngine::Word,
        engine => engine,
    }
}

/// The PDF engine a document asks for: the theme with `formwork: pdf: theme`, else its
/// `formwork: pdf_engine`.
fn document_engine(document: &FrontMatter) -> Option<PdfEngine> {
    match document.pdf {
        Some(Part::Theme) => Some(PdfEngine::Theme),
        _ => document.formwork.pdf_engine,
    }
}

/// Where the PDF of a Markdown conversion comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PdfSource {
    /// Exported from the DOCX with this engine choice.
    Word(PdfEngine),
    /// Rendered from the theme.
    Theme,
}

/// Checks that the variant of `package` can produce what `plan` asks for, and says where
/// its PDF comes from (SPEC §12, "Outputs"): a DOCX needs a Word template, a web page a
/// theme, and the PDF comes from the theme with [`PdfEngine::Theme`] or without a Word
/// template, else from the Word template. A Word engine asked for a language without a
/// Word template gives PRF-08. `theme` is the built-in theme used instead of a profile.
fn pdf_source(
    plan: &Plan,
    engine: PdfEngine,
    package: &ProfilePackage,
    theme: Option<&ThemeId>,
    warnings: &mut Vec<Warning>,
) -> Result<Option<PdfSource>, Error> {
    let id = &package.profile.id;
    if plan.document {
        if let (None, Some(theme)) = (&package.template, theme) {
            return Err(Error::Usage(message::usage_theme_no_docx(theme)));
        }
        package.word_template()?;
    }
    let needs_theme = plan.html || (plan.pdf && engine == PdfEngine::Theme);
    if needs_theme && package.theme.is_none() {
        return Err(Error::Usage(message::usage_no_theme(id)));
    }
    if !plan.pdf {
        return Ok(None);
    }
    Ok(Some(match engine {
        PdfEngine::Theme => PdfSource::Theme,
        _ if package.template.is_some() => PdfSource::Word(engine),
        PdfEngine::Auto => PdfSource::Theme,
        PdfEngine::Word | PdfEngine::Libreoffice | PdfEngine::Onlyoffice => {
            warnings.push(Warning::new(message::prf_08_theme_pdf(
                id,
                &package.lang,
                engine_id(engine),
            )));
            PdfSource::Theme
        }
    }))
}

/// A DOCX to export to PDF.
#[derive(Clone, Copy)]
enum ExportSource<'a> {
    /// A file, read for the copy the engine gets.
    File(&'a Path),
    /// A file just written, with its bytes, which the copy reuses instead of reading it.
    Written(&'a Path, &'a [u8]),
    /// Bytes without a file, exported through a temporary `document.docx`.
    Memory(&'a [u8]),
}

/// Exports the DOCX `source` to the PDF `pdf`, through a copy when it needs one: its
/// SharePoint properties part repaired and its bound fields in sync (SPEC §11, TPL-38,
/// TPL-39), and for LibreOffice the fields it shows wrong made their results, for
/// ONLYOFFICE the result of each field Formwork can work out stored (FLD-04). The copy
/// is opened, changed and saved once. The repair warnings go to `warnings`, those already
/// there left out; the engine's are in the result, with the engine used. The engine writes
/// into a temporary folder, so `pdf` is only written once the export succeeded, through
/// the held file when the name was reserved. The source file is never changed. Once
/// `cancel` is cancelled, the engine is stopped and nothing is written
/// ([`formwork_pdf::export_cancellable`]).
fn export_claimed(
    source: ExportSource,
    pdf: &Path,
    choice: PdfEngine,
    warnings: &mut Vec<Warning>,
    claim: &mut Claim,
    cancel: &crate::Cancel,
) -> Result<Output<Engine>, Error> {
    let (file, bytes) = match source {
        ExportSource::File(file) => (Some(file), std::borrow::Cow::Owned(read(file)?)),
        ExportSource::Written(file, bytes) => (Some(file), bytes.into()),
        ExportSource::Memory(bytes) => (None, bytes.into()),
    };
    let opened = formwork_docx::PdfCopy::open(&bytes)?;
    for warning in opened.warnings {
        add_once(warnings, warning);
    }
    let mut copy = opened.value;
    let work = temp_folder()?;
    let engine = formwork_pdf::engine_for(choice)?;
    let mut engine_warnings = match engine {
        Engine::LibreOffice => copy.for_libreoffice()?,
        Engine::OnlyOffice => copy.for_onlyoffice()?,
        Engine::Word => Vec::new(),
    };
    let name = file
        .and_then(Path::file_name)
        .unwrap_or("document.docx".as_ref());
    let exported_from = match (copy.into_copy()?, file) {
        (None, Some(file)) => file.to_path_buf(),
        (copied, _) => {
            let path = work.path().join(name);
            write(&path, copied.as_deref().unwrap_or(&bytes))?;
            path
        }
    };
    drop(bytes);
    let exported = work.path().join("export.pdf");
    let cancelled = || cancel.is_cancelled();
    let engine = formwork_pdf::export_cancellable(&exported_from, &exported, engine, &cancelled)?;
    claim.deliver(pdf, &exported)?;
    engine_warnings.extend(engine.warnings);
    Ok(Output {
        value: engine.value,
        warnings: engine_warnings,
    })
}

/// Exports the DOCX `input` to the PDF `pdf`, as [`export_claimed`] does. The copy's
/// repair warnings go to `warnings`, those the Markdown conversion of the same file gave
/// already left out. The input itself is never changed.
pub(crate) fn export_docx(
    input: &Path,
    pdf: &Path,
    choice: PdfEngine,
    warnings: &mut Vec<Warning>,
) -> Result<Output<Engine>, Error> {
    let mut claim = Claim::new(false);
    let source = ExportSource::File(input);
    let never = crate::Cancel::default();
    let mut exported = export_claimed(source, pdf, choice, warnings, &mut claim, &never)?;
    exported.warnings.extend(claim.take_warnings());
    Ok(exported)
}

/// The outcome of a DOCX export with the id of its engine, as [`record_pdf`] takes it.
fn named(export: Result<Output<Engine>, Error>) -> Result<Output<&'static str>, Error> {
    export.map(|engine| Output {
        value: engine.value.id(),
        warnings: engine.warnings,
    })
}

/// Records the outcome of the PDF export asked of `asked` in `converted`. A failure next
/// to a written document or web page becomes `pdf_error` (D18), with `asked` as its
/// `pdf_engine`; without one it is the conversion's error.
fn record_pdf(
    export: Result<Output<&'static str>, Error>,
    asked: PdfEngine,
    pdf: &Path,
    document_written: bool,
    converted: &mut Converted,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    match export {
        Ok(engine) => {
            // The conversion that made the DOCX may have given the same warnings.
            add_all_once(warnings, engine.warnings);
            converted.pdf = Some(pdf.to_path_buf());
            converted.pdf_engine = Some(engine.value.to_owned());
        }
        Err(error) if document_written => {
            converted.pdf_error = Some(PdfError::from(&error));
            converted.pdf_engine = Some(engine_id(asked));
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

/// The id of `engine` as the JSON writes it, e.g. `libreoffice`.
fn engine_id(engine: PdfEngine) -> String {
    let id = serde_json::to_value(engine).expect("an engine serializes");
    id.as_str().unwrap_or_default().to_owned()
}

/// The engine id a theme PDF records (`pdf_engine: "theme"`).
const THEME_ENGINE: &str = "theme";

/// A temporary folder that is removed when dropped.
fn temp_folder() -> Result<tempfile::TempDir, Error> {
    Ok(tempfile::Builder::new().prefix("formwork-").tempdir()?)
}

/// A conversion of Markdown before it runs: what [`output_paths`] and [`convert`] share.
struct MarkdownJob<'m> {
    /// The document parsed for `package`, when naming the outputs needed it.
    prepared: Option<PreparedMarkdown<'m>>,
    /// The variant to convert with, its date defaults settled.
    package: ProfilePackage,
    /// The built-in theme used instead of a profile.
    theme: Option<ThemeId>,
    /// The front matter with the explicit values applied.
    front_matter: FrontMatter,
    /// The explicit values changed the front matter.
    changed: bool,
    /// The outputs asked for.
    plan: Plan,
    /// Where the PDF comes from, when one is asked for.
    pdf: Option<PdfSource>,
    /// The path of the document, which the other outputs are named after.
    output: PathBuf,
    /// The document is parsed to be linted too: the check shares the conversion's tree.
    linted: bool,
    warnings: Vec<Warning>,
}

impl<'m> MarkdownJob<'m> {
    /// The document parsed for the job's variant, parsed once: the outputs share it.
    fn prepared(&mut self, markdown: &'m str) -> Result<PreparedMarkdown<'m>, Error> {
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
fn markdown_job<'m>(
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
/// conversion reports why.
pub(crate) fn check(
    store: &ProfileStore,
    markdown: &str,
    input: Option<&Path>,
    diagram_cli: Option<&Path>,
) -> Result<Vec<Warning>, Error> {
    let helper = crate::diagram::renderer(diagram_cli);
    // A diagram the check and the conversion draw in the same font is drawn once (MER-01).
    let renderer = crate::diagram::Shared::new(helper.as_ref());
    let request = ConvertRequest {
        input: input.unwrap_or(Path::new("document.md")).to_owned(),
        allow_missing: true,
        ..ConvertRequest::default()
    };
    // A document whose profile or theme cannot be chosen is linted with default options.
    let Some(mut job) = markdown_job(store, &request, markdown, true).ok() else {
        return formwork_docx::check(
            markdown,
            &formwork_core::profile::Options::default(),
            &renderer,
        );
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
fn chosen_theme(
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

/// Turns off, in the `package` used for one conversion, the rules `request` skips: the
/// typography also in the theme's own rules, when its language has them.
fn skip_rules(request: &ConvertRequest, package: &mut ProfilePackage) {
    if request.skip_typography {
        package.profile.typography = Typography::off();
        if let Some(theme) = &mut package.theme {
            theme.typography = theme.typography.as_ref().map(|_| Typography::off());
        }
    }
    if request.skip_layout {
        package.profile.layout.enabled = false;
    }
}

fn from_markdown(
    store: &ProfileStore,
    request: &ConvertRequest,
) -> Result<Output<Converted>, Error> {
    // Only write-back needs the source bytes as well as the normalized text.
    let source;
    let text;
    let (markdown, write_back) = if request.write_back {
        source = Source::read(&request.input)?;
        (&source.text, Some(&source))
    } else {
        text = read_text(&request.input)?;
        (&text, None)
    };
    let mut job = markdown_job(store, request, markdown, false)?;
    skip_rules(request, &mut job.package);
    // Front matter and body are parsed once for every output.
    let mut prepared = job.prepared(markdown)?;
    prepared.override_options(request.math, request.mermaid);
    let policy = request.on_existing();
    let paths = job.plan.paths(request, &job.output)?;
    let candidates = paths.preflight(request)?;

    let helper = crate::diagram::renderer(request.diagram_cli.as_deref());
    // The DOCX, the theme PDF and the web page share the diagrams: each is drawn once
    // (MER-01).
    let renderer = crate::diagram::Shared::new(helper.as_ref());
    // The theme job is written before anything, so that a document error writes nothing;
    // its PDF is written after the document (D18).
    let theme_job = match job.pdf {
        Some(PdfSource::Theme) => Some(formwork_typst_writer::write_prepared(
            &prepared,
            folder_of(&request.input),
            &job.package,
            &explicit_values(request),
            request.allow_missing,
            &renderer,
        )?),
        _ => None,
    };
    let (theme_warnings, typst_job) = match theme_job {
        Some(made) => (made.warnings, Some(made.value)),
        None => (Vec::new(), None),
    };
    // The theme PDF compiles in its helper while the other outputs are made; it is written
    // after them (D18). When they fail, the compile is stopped at once.
    let compile_cancel = request.cancel.follower();
    std::thread::scope(|scope| {
        let compiling = typst_job.as_ref().map(|typst_job| {
            scope.spawn(|| {
                crate::theme_pdf::render_pdf(
                    request.diagram_cli.as_deref(),
                    typst_job,
                    &compile_cancel,
                )
            })
        });
        let written = (|| {
            let made = make_outputs(request, &job, &prepared, &renderer, &paths)?;
            let docx = made.docx.as_deref();
            let mut warnings = made.warnings;
            warnings.extend(job.warnings);
            // The names are held once everything made in memory has succeeded.
            let (paths, claim) = Paths::claim(candidates, policy)?;
            let mut writing = Writing {
                request,
                converted: paths.converted(&job.package, job.theme.as_ref(), false),
                paths,
                claim,
                warnings,
            };
            writing.document_and_page(docx, made.html)?;
            let pdf = writing.paths.pdf.clone();
            if let (Some(pdf), Some(PdfSource::Word(choice))) = (&pdf, job.pdf) {
                writing.word_pdf(pdf, choice, docx.expect("a Word PDF has its DOCX"))?;
            }
            if let (Some(pdf), Some(compiling)) = (&pdf, compiling) {
                let compiled = compiling
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
                writing.theme_pdf(pdf, theme_warnings, compiled)?;
            }
            // Without a DOCX, a template that names no body font is the theme's own case: its
            // diagrams are outlines of the bundled font, as for a language without a template,
            // so the Word wording of MER-03 has nothing to tell.
            if docx.is_none() {
                let no_font = message::mer_03_no_font();
                (writing.warnings).retain(|warning| warning.text.key() != no_font.key());
            }
            if let Some(source) = write_back.filter(|_| job.changed) {
                writing.input(source, markdown, &job.front_matter)?;
            }
            Ok(writing.finish())
        })();
        // A compile still running here belongs to a conversion that failed.
        compile_cancel.cancel();
        written
    })
}

/// The outputs of a Markdown conversion made in memory, before anything is written.
struct Made {
    /// The document, for itself or for the PDF Word or LibreOffice makes from it.
    docx: Option<Vec<u8>>,
    /// The warnings of the document.
    warnings: Vec<Warning>,
    /// The web page, its fonts embedded by the CLI's helper.
    html: Option<Output<String>>,
}

/// Makes the outputs of `job` that `paths` asks for and that come from this process: the
/// DOCX and the web page.
fn make_outputs(
    request: &ConvertRequest,
    job: &MarkdownJob,
    prepared: &PreparedMarkdown,
    renderer: &dyn DiagramRenderer,
    paths: &Paths,
) -> Result<Made, Error> {
    let package = &job.package;
    let word_pdf = matches!(job.pdf, Some(PdfSource::Word(_)));
    let docx = if paths.document.is_some() || word_pdf {
        let made = formwork_docx::markdown_to_docx_prepared(
            prepared,
            folder_of(&request.input),
            package,
            &explicit_values(request),
            request.allow_missing,
            request.lang.as_deref(),
            renderer,
        );
        Some(made.map_err(|error| {
            let start = package.profile.body.start;
            formwork_docx::with_body_start_lang(error, start, &package.lang)
        })?)
    } else {
        None
    };
    let html = if paths.html.is_some() {
        let page = formwork_html_writer::write_prepared(
            prepared,
            folder_of(&request.input),
            package,
            &explicit_values(request),
            request.allow_missing,
            renderer,
        )?;
        let cli = request.diagram_cli.as_deref();
        let mut finished = crate::web_page::render_page(cli, &page.value, &request.cancel);
        finished.warnings.splice(0..0, page.warnings);
        Some(finished)
    } else {
        None
    };
    let (docx, warnings) = match docx {
        Some(docx) => (Some(docx.value), docx.warnings),
        None => (None, Vec::new()),
    };
    Ok(Made {
        docx,
        warnings,
        html,
    })
}

/// A Markdown conversion whose outputs are written to the names it holds.
struct Writing<'a> {
    request: &'a ConvertRequest,
    paths: Paths,
    claim: Claim,
    converted: Converted,
    warnings: Vec<Warning>,
}

impl Writing<'_> {
    /// Writes the document and the web page, when their paths ask for them.
    fn document_and_page(
        &mut self,
        docx: Option<&[u8]>,
        html: Option<Output<String>>,
    ) -> Result<(), Error> {
        if let (Some(path), Some(docx)) = (&self.paths.document, docx) {
            self.claim.write(path, docx)?;
        }
        if let (Some(path), Some(html)) = (&self.paths.html, html) {
            add_all_once(&mut self.warnings, html.warnings);
            self.claim.write(path, html.value.as_bytes())?;
            self.converted.html = Some(path.clone());
        }
        Ok(())
    }

    /// Exports `docx` to `pdf` with Word, LibreOffice or ONLYOFFICE, as `choice` says.
    fn word_pdf(&mut self, pdf: &Path, choice: PdfEngine, docx: &[u8]) -> Result<(), Error> {
        // The DOCX in memory is the copy's source: the file is not read back.
        let source = match &self.paths.document {
            Some(document) => ExportSource::Written(document, docx),
            None => ExportSource::Memory(docx),
        };
        let export = named(export_claimed(
            source,
            pdf,
            choice,
            &mut self.warnings,
            &mut self.claim,
            &self.request.cancel,
        ));
        self.record_pdf(export, choice, pdf)
    }

    /// Writes to `pdf` the theme PDF its helper `compiled` from a job with the warnings
    /// `job_warnings`.
    fn theme_pdf(
        &mut self,
        pdf: &Path,
        job_warnings: Vec<Warning>,
        compiled: Result<Output<Vec<u8>>, Error>,
    ) -> Result<(), Error> {
        add_all_once(&mut self.warnings, job_warnings);
        let rendered = compiled.and_then(|rendered| {
            self.claim.write(pdf, &rendered.value)?;
            Ok(Output {
                value: THEME_ENGINE,
                warnings: rendered.warnings,
            })
        });
        self.record_pdf(rendered, PdfEngine::Theme, pdf)
    }

    /// Records the outcome of a PDF export ([`record_pdf`]). A written document or web page
    /// stays when the PDF fails (D18).
    fn record_pdf(
        &mut self,
        export: Result<Output<&'static str>, Error>,
        asked: PdfEngine,
        pdf: &Path,
    ) -> Result<(), Error> {
        let document_written = self.paths.document.is_some() || self.converted.html.is_some();
        record_pdf(
            export,
            asked,
            pdf,
            document_written,
            &mut self.converted,
            &mut self.warnings,
        )
    }

    /// Writes the explicit values of the request into the front matter of its input, the
    /// `markdown` read from `source`.
    fn input(
        &mut self,
        source: &Source,
        markdown: &str,
        front_matter: &FrontMatter,
    ) -> Result<(), Error> {
        let rewritten = front_matter::update(markdown, front_matter)?;
        let path = self.request.input.display();
        match source.write_back(rewritten.value.as_bytes())? {
            Replaced::Done(lost) => {
                self.converted.input_updated = true;
                self.warnings.extend(rewritten.warnings);
                self.warnings.extend(replaced_warnings(path, &lost));
            }
            Replaced::Changed => {
                let text = message::enc_06_source_changed(path);
                self.warnings.push(Warning::new(text));
            }
            Replaced::Refused(error) => {
                let text = message::enc_06_source_refused(path, error);
                self.warnings.push(Warning::new(text));
            }
        }
        Ok(())
    }

    /// What the conversion wrote, with every warning.
    fn finish(mut self) -> Output<Converted> {
        // Beside a failed PDF, the written page is the conversion's output.
        if let (None, Some(_), Some(html)) = (
            &self.paths.document,
            &self.converted.pdf_error,
            &self.converted.html,
        ) {
            self.converted.output = html.clone();
        }
        self.warnings.extend(self.claim.take_warnings());
        Output {
            value: self.converted,
            warnings: self.warnings,
        }
    }
}

/// Adds the `more` warnings of another output of the same conversion: the document's own
/// were given by the DOCX, if any, once ([`add_once`]).
fn add_all_once(warnings: &mut Vec<Warning>, more: Vec<Warning>) {
    for warning in more {
        add_once(warnings, warning);
    }
}

/// Adds `warning` unless `warnings` has it. Two outputs of one conversion that each show
/// English words (SMP-19) give one warning that names the words of both.
pub(crate) fn add_once(warnings: &mut Vec<Warning>, warning: Warning) {
    if warnings.contains(&warning) {
        return;
    }
    let smp_19 = message::smp_19_english_words("", "").key();
    let same_language = |given: &Warning| {
        given.text.key() == smp_19
            && given.text.key() == warning.text.key()
            && given.text.arg("lang") == warning.text.arg("lang")
    };
    let Some(given) = warnings.iter_mut().find(|given| same_language(given)) else {
        warnings.push(warning);
        return;
    };
    let mut words: Vec<&str> = given
        .text
        .arg("words")
        .unwrap_or_default()
        .split(", ")
        .collect();
    let more = warning.text.arg("words").unwrap_or_default().split(", ");
    words.extend(
        more.filter(|word| !words.contains(word))
            .collect::<Vec<_>>(),
    );
    let lang = given.text.arg("lang").unwrap_or_default();
    *given = Warning::new(message::smp_19_english_words(lang, words.join(", ")));
}

/// The Markdown files of a DOCX, ready to write.
struct MarkdownFiles {
    files: formwork_docx::MarkdownFiles,
    /// The review file and its text, when the DOCX has comments or tracked changes.
    review: Option<(PathBuf, String)>,
}

/// What a DOCX conversion asks for: Markdown by default. A built-in theme or a web page is
/// [`Error::Usage`]: the theme outputs are made from Markdown only.
fn docx_plan(request: &ConvertRequest) -> Result<Plan, Error> {
    let plan = Plan::of(request, Format::Md)?;
    if plan.html || request.theme.is_some() {
        return Err(Error::Usage(message::usage_theme_from_docx(
            request.input.display(),
        )));
    }
    Ok(plan)
}

fn docx_to_markdown(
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
        // when the request or the document asks for the theme: the export fails (D18).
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
fn unused_options(request: &ConvertRequest) -> Option<Warning> {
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

/// The local time to the second, without offset, as the review file and the preview
/// records state it.
pub(crate) fn local_time() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Checks that `output` may be written: never the input file, whatever the policy
/// ([`Error::Usage`]), and not an existing file when the policy is to fail.
fn ensure_output(input: &Path, output: &Path, policy: OnExisting) -> Result<(), Error> {
    // A vanished input keeps its name even when its file identity is unavailable.
    if input == output || same_file::is_same_file(input, output).unwrap_or(false) {
        return Err(Error::Usage(message::usage_output_is_input(
            output.display(),
        )));
    }
    ensure_absent(output, policy != OnExisting::Fail)
}

/// The variant of the profile `id` to convert with, read alone from its package
/// ([`ProfileStore::load_variant`]) and chosen as [`choose_variant`] does. A template whose
/// bytes are damaged is named in the error (PRF-13). The family comes with the variant.
fn load_chosen(
    store: &ProfileStore,
    id: &str,
    explicit: Option<&str>,
    document: Option<&str>,
) -> Result<Output<VariantPackage>, Error> {
    choose_variant(explicit, document, |lang| {
        let loaded = store
            .load_variant(id, lang)
            .map_err(|error| damaged_template(store, id, error))?;
        let variants = loaded.value.family.variants.len();
        Ok((loaded, variants))
    })
}

/// `error`, the failure to read the profile `id`, or the PRF-13 error that names its
/// damaged template and the first language that uses it: bytes that no longer match the
/// CRC-32 of a template stored in the package fail only a whole read of it, with an I/O
/// error that names no entry, or with a profile error that names the path only.
pub(crate) fn damaged_template(store: &ProfileStore, id: &str, error: Error) -> Error {
    let (Error::Io(_) | Error::Profile(_), Ok(family)) = (&error, store.load_family(id)) else {
        return error;
    };
    let mut seen = Vec::new();
    for (lang, variant) in &family.variants {
        let Some(path) = variant.template.as_deref() else {
            continue;
        };
        if seen.contains(&path) {
            continue;
        }
        seen.push(path);
        if matches!(store.read_entry(id, path), Err(Error::Io(_))) {
            return Error::Usage(message::prf_13_template_damaged(id, lang, path));
        }
    }
    error
}

/// The profile variant to read a DOCX with, which embeds `metadata`. The profile is the
/// request's, else the embedded profile id, else the default; an embedded id that is not
/// installed falls back to the default (WRD-09), whose variant then ignores the embedded
/// language. The variant is chosen as [`convert`] says.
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

#[cfg(test)]
mod tests {
    use std::fs;

    use formwork_core::family::built_in_default;
    use formwork_core::layout::{Layout, LayoutRules};
    use formwork_core::theme::Theme;

    use super::*;

    /// The built-in profile's variant, with a theme part when `theme`, and without its
    /// Word template when `word` is false.
    fn variant(word: bool, theme: bool) -> ProfilePackage {
        let mut package = built_in_default().unwrap().resolve(None).unwrap().value;
        if !word {
            package.template = None;
            package.profile.template = None;
        }
        package.theme = theme.then(Theme::default);
        package
    }

    /// The plan of a Markdown conversion to `to`.
    fn plan(to: &[Format]) -> Plan {
        let request = ConvertRequest {
            input: "doc.md".into(),
            to: to.to_vec(),
            ..ConvertRequest::default()
        };
        Plan::of(&request, Format::Docx).unwrap()
    }

    /// Where the PDF of `to` comes from, with the warnings, for `engine` and `package`.
    fn source(
        to: &[Format],
        engine: PdfEngine,
        package: &ProfilePackage,
    ) -> Result<(Option<PdfSource>, Vec<&'static str>), Error> {
        let mut warnings = Vec::new();
        let source = pdf_source(&plan(to), engine, package, None, &mut warnings)?;
        Ok((source, warnings.iter().map(|w| w.id).collect()))
    }

    /// The catalog key of an error.
    fn key<T>(result: Result<T, Error>) -> &'static str {
        result.err().expect("an error").text().key()
    }

    #[test]
    fn a_docx_needs_a_word_template() {
        let theme_only = variant(false, true);
        assert_eq!(
            key(source(&[Format::Docx], PdfEngine::Auto, &theme_only)),
            "usage.no-word-template"
        );
        let mut warnings = Vec::new();
        let paper: ThemeId = "paper".parse().unwrap();
        let built_in = pdf_source(
            &plan(&[Format::Docx]),
            PdfEngine::Auto,
            &theme_only,
            Some(&paper),
            &mut warnings,
        );
        assert_eq!(key(built_in), "usage.theme-no-docx");
        assert!(source(&[Format::Docx], PdfEngine::Auto, &variant(true, false)).is_ok());
    }

    #[test]
    fn a_web_page_and_a_theme_pdf_need_a_theme() {
        let word_only = variant(true, false);
        assert_eq!(
            key(source(&[Format::Html], PdfEngine::Auto, &word_only)),
            "usage.no-theme"
        );
        assert_eq!(
            key(source(&[Format::Pdf], PdfEngine::Theme, &word_only)),
            "usage.no-theme"
        );
        let both = variant(true, true);
        assert_eq!(
            source(&[Format::Html], PdfEngine::Auto, &both).unwrap(),
            (None, vec![])
        );
    }

    #[test]
    fn the_pdf_comes_from_the_word_template_unless_the_theme_is_asked_or_alone() {
        let both = variant(true, true);
        for engine in [PdfEngine::Auto, PdfEngine::Word, PdfEngine::Libreoffice] {
            assert_eq!(
                source(&[Format::Pdf], engine, &both).unwrap(),
                (Some(PdfSource::Word(engine)), vec![])
            );
        }
        assert_eq!(
            source(&[Format::Docx, Format::Pdf], PdfEngine::Theme, &both).unwrap(),
            (Some(PdfSource::Theme), vec![])
        );
        // Without a Word template: the theme, with PRF-08 when a Word engine was asked.
        let theme_only = variant(false, true);
        assert_eq!(
            source(&[Format::Pdf], PdfEngine::Auto, &theme_only).unwrap(),
            (Some(PdfSource::Theme), vec![])
        );
        for engine in [PdfEngine::Word, PdfEngine::Libreoffice] {
            assert_eq!(
                source(&[Format::Pdf], engine, &theme_only).unwrap(),
                (Some(PdfSource::Theme), vec!["PRF-08"])
            );
        }
    }

    #[test]
    fn one_pdf_per_conversion() {
        let twice = plan(&[Format::Pdf, Format::Docx, Format::Pdf]);
        let request = ConvertRequest {
            input: "/w/doc.md".into(),
            ..ConvertRequest::default()
        };
        let paths = twice.paths(&request, Path::new("/w/doc.docx")).unwrap();
        let all: Vec<_> = paths.outputs().collect();
        assert_eq!(all, [Path::new("/w/doc.docx"), Path::new("/w/doc.pdf")]);
    }

    #[test]
    fn the_default_output_and_the_theme_variant_engine() {
        // The engine: the request, the document, the variant's theme default, the profile.
        let mut themed = variant(true, true);
        themed.pdf_from_theme = true;
        themed.profile.options.pdf_engine = Some(PdfEngine::Libreoffice);
        let request = ConvertRequest::default();
        let none = FrontMatter::default();
        assert_eq!(engine_choice(&request, &none, &themed), PdfEngine::Theme);
        let mut document = FrontMatter::default();
        document.formwork.pdf_engine = Some(PdfEngine::Word);
        assert_eq!(engine_choice(&request, &document, &themed), PdfEngine::Word);
        // `formwork: pdf: word` sets the theme default aside; `pdf: theme` asks for it.
        let word = FrontMatter {
            pdf: Some(Part::Word),
            ..FrontMatter::default()
        };
        assert_eq!(
            engine_choice(&request, &word, &themed),
            PdfEngine::Libreoffice
        );
        themed.pdf_from_theme = false;
        assert_eq!(
            engine_choice(&request, &none, &themed),
            PdfEngine::Libreoffice
        );
        let theme = FrontMatter {
            pdf: Some(Part::Theme),
            ..FrontMatter::default()
        };
        assert_eq!(engine_choice(&request, &theme, &themed), PdfEngine::Theme);
        // `-o` names the first output and must have its extension.
        let request = ConvertRequest {
            input: "/w/doc.md".into(),
            output: Some("/w/page.pdf".into()),
            ..ConvertRequest::default()
        };
        let pages = plan(&[Format::Html, Format::Pdf]);
        let paths = pages.paths(&request, Path::new("/w/x.docx")).unwrap();
        assert_eq!(paths.main(), Path::new("/w/page.pdf"));
        assert_eq!(paths.html.as_deref(), Some(Path::new("/w/page.html")));
        let html = plan(&[Format::Html]);
        assert_eq!(
            key(html.paths(&request, Path::new("/w/x.docx"))),
            "usage.output-extension"
        );
    }

    #[test]
    fn prf_08_a_document_asking_for_word_without_a_word_template() {
        let word = FrontMatter {
            pdf: Some(Part::Word),
            ..FrontMatter::default()
        };
        let request = ConvertRequest::default();
        let theme_only = variant(false, true);
        let engine = engine_choice(&request, &word, &theme_only);
        assert_eq!(engine, PdfEngine::Word);
        assert_eq!(
            source(&[Format::Pdf], engine, &theme_only).unwrap(),
            (Some(PdfSource::Theme), vec!["PRF-08"])
        );
        // With a Word template, `pdf: word` keeps the usual engine chain.
        assert_eq!(
            engine_choice(&request, &word, &variant(true, true)),
            PdfEngine::Auto
        );
    }

    #[test]
    fn a_built_in_theme_replaces_the_profile_and_says_so() {
        let paper: ThemeId = "paper".parse().unwrap();
        let named = FrontMatter {
            profile: Some("acme".into()),
            ..FrontMatter::default()
        };
        let mut warnings = Vec::new();
        let asked = ConvertRequest {
            theme: Some(paper.clone()),
            ..ConvertRequest::default()
        };
        assert_eq!(
            chosen_theme(&asked, &named, &mut warnings).unwrap(),
            Some(paper.clone())
        );
        assert_eq!(warnings[0].id, "SMP-05");
        // With a profile too: refused.
        let both = ConvertRequest {
            profile: Some("acme".into()),
            ..asked.clone()
        };
        assert_eq!(
            key(chosen_theme(&both, &named, &mut warnings)),
            "usage.theme-and-profile"
        );
        // The front matter's theme, unless the request names a profile.
        let themed = FrontMatter {
            theme: Some("memo".into()),
            ..FrontMatter::default()
        };
        let none = ConvertRequest::default();
        let memo = chosen_theme(&none, &themed, &mut warnings).unwrap();
        assert_eq!(memo.map(|theme| theme.to_string()), Some("memo".into()));
        let profile = ConvertRequest {
            profile: Some("acme".into()),
            ..ConvertRequest::default()
        };
        assert_eq!(
            chosen_theme(&profile, &themed, &mut warnings).unwrap(),
            None
        );
        let unknown = FrontMatter {
            theme: Some("glossy".into()),
            ..FrontMatter::default()
        };
        assert_eq!(
            key(chosen_theme(&none, &unknown, &mut warnings)),
            "usage.unknown-theme"
        );
    }

    #[test]
    fn skip_layout_turns_the_layout_off_for_one_conversion() {
        let mut package = variant(true, false);
        package.profile.layout = Layout {
            widow_control: Some(true),
            ..Layout::default()
        };
        let installed = package.profile.clone();

        skip_rules(&ConvertRequest::default(), &mut package);
        assert_eq!(package.profile, installed);
        assert_eq!(package.profile.layout.rules().table_width, None);

        let request = ConvertRequest {
            skip_layout: true,
            ..ConvertRequest::default()
        };
        skip_rules(&request, &mut package);
        let profile = &package.profile;
        assert_eq!(profile.layout.rules(), LayoutRules::OFF);
        // The rules stay in the record; the typography is untouched.
        assert_eq!(profile.layout.widow_control, Some(true));
        assert_eq!(profile.typography, installed.typography);
    }

    #[test]
    fn skip_typography_also_turns_off_the_theme_s_own_rules() {
        let request = ConvertRequest {
            skip_typography: true,
            ..ConvertRequest::default()
        };
        let mut linked = variant(true, true);
        skip_rules(&request, &mut linked);
        assert_eq!(linked.profile.typography, Typography::off());
        assert_eq!(linked.theme.unwrap().typography, None);

        let mut unlinked = variant(true, true);
        unlinked.theme.as_mut().unwrap().typography = Some(Typography::default());
        skip_rules(&request, &mut unlinked);
        assert_eq!(unlinked.theme.unwrap().typography, Some(Typography::off()));
    }

    #[test]
    fn pdf_10_names_the_markdown_options_a_docx_ignores() {
        assert_eq!(unused_options(&ConvertRequest::default()), None);
        let request = ConvertRequest {
            math: Some(true),
            skip_typography: true,
            ..ConvertRequest::default()
        };
        let warning = unused_options(&request).expect("a warning");
        assert_eq!(warning.text.key(), "PDF-10.options-unused");
        assert_eq!(warning.text.arg("options"), Some("math, typography"));
    }

    /// The text of `word/document.xml` in the DOCX at `path`.
    fn document_xml(path: &Path) -> String {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        let mut xml = String::new();
        let mut part = archive.by_name("word/document.xml").unwrap();
        std::io::Read::read_to_string(&mut part, &mut xml).unwrap();
        xml
    }

    /// The request's `math` and `mermaid` win over the front matter, which wins over the
    /// profile; the DOCX records them, so DOCX → MD reads the body as it was made and
    /// shows the `formwork:` keys; the input is never changed (MTH-01, MER-01).
    #[test]
    fn mth_01_mer_01_the_request_wins_and_the_docx_records_it() {
        let home = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(home.path().join("profiles"));
        let source = "---\ntitle: Prices\nformwork:\n  math: true\n  mermaid: true\n---\n\n\
                      From $x$ to $y$.\n\n```mermaid\ngraph TD\n  A-->B\n```\n";
        let input = home.path().join("doc.md");
        std::fs::write(&input, source).unwrap();
        let to_docx = |name: &str, math, mermaid| {
            let request = ConvertRequest {
                input: input.clone(),
                output: Some(home.path().join(name)),
                math,
                mermaid,
                ..ConvertRequest::default()
            };
            let ids: Vec<_> = convert(&store, &request)
                .unwrap()
                .warnings
                .iter()
                .map(|w| w.id)
                .collect();
            let xml = document_xml(&home.path().join(name));
            (ids, xml)
        };

        // Unset: the front matter's choice, formulas and a diagram that this test, with no
        // CLI to draw it, keeps as code (MER-02).
        let (ids, xml) = to_docx("asked.docx", None, None);
        assert!(xml.contains("<m:oMath"), "{xml}");
        assert!(ids.contains(&"MER-02"), "{ids:?}");

        let (ids, xml) = to_docx("off.docx", Some(false), Some(false));
        assert!(
            !xml.contains("<m:oMath") && xml.contains("From $x$ to $y$."),
            "{xml}"
        );
        assert!(!ids.contains(&"MER-02"), "{ids:?}");
        assert_eq!(std::fs::read_to_string(&input).unwrap(), source);

        let back = home.path().join("back.md");
        let request = ConvertRequest {
            input: home.path().join("off.docx"),
            output: Some(back.clone()),
            ..ConvertRequest::default()
        };
        convert(&store, &request).unwrap();
        let markdown = std::fs::read_to_string(back).unwrap();
        let head = "formwork:\n  math: false\n  mermaid: false\n";
        assert!(markdown.contains(head), "{markdown}");
        assert!(markdown.contains("From $x$ to $y$."), "{markdown}");
        assert!(
            markdown.contains("```mermaid\ngraph TD\n  A-->B\n```"),
            "{markdown}"
        );
    }

    /// The document's `formwork: math` and `mermaid` reach the app as the defaults it shows.
    #[test]
    fn document_choice_carries_the_front_matter_math_and_mermaid() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::write(&path, text).unwrap();
            path
        };
        let set = write(
            "set.md",
            "---\nformwork:\n  math: false\n  mermaid: true\n---\nBody\n",
        );
        let choice = document_choice(&set).unwrap();
        assert_eq!((choice.math, choice.mermaid), (Some(false), Some(true)));
        let plain = write("plain.md", "Body\n");
        let choice = document_choice(&plain).unwrap();
        assert_eq!((choice.math, choice.mermaid), (None, None));
    }

    /// A conversion reads back from its JSON as it was written: with the failure of its
    /// PDF (D18), in any language, and with the fields left out of the JSON when unset.
    #[test]
    fn a_conversion_reads_back_from_its_json() {
        let failed = Error::Pdf(message::pdf_timeout("LibreOffice", 120));
        let converted = Converted {
            output: "/work/a.docx".into(),
            images: vec!["/work/img/one.png".into()],
            review: None,
            profile: "default".into(),
            lang: "fr".into(),
            input_updated: true,
            pdf: None,
            pdf_engine: Some("libreoffice".into()),
            pdf_error: Some(PdfError::from(&failed)),
            html: None,
            theme: None,
        };
        let json = serde_json::to_string(&converted).unwrap();
        let read: Converted = serde_json::from_str(&json).unwrap();
        assert_eq!(read, converted);
        let text = read.pdf_error.unwrap().text;
        assert_eq!(text, failed.text());
        let plain = Converted {
            pdf_engine: None,
            pdf_error: None,
            ..converted
        };
        let json = serde_json::to_string(&plain).unwrap();
        assert!(!json.contains("pdf"), "{json}");
        assert_eq!(serde_json::from_str::<Converted>(&json).unwrap(), plain);
    }
}
