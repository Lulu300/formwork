//! `convert`: Markdown → DOCX, PDF and web page, and DOCX → Markdown and PDF, from file to
//! file (SPEC §7, §8, §11, §12). Here are the request, the result and the public functions;
//! each way of converting is in a module below.

mod docx;
mod markdown;
mod markdown_job;
mod pdf;
mod plan;

pub(crate) use markdown_job::check;
pub(crate) use pdf::export_docx;

use std::path::{Path, PathBuf};

use formwork_core::family::VariantPackage;
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message::{self, Language, Text};
use formwork_core::profile::{PdfEngine, ProfileStore};
use formwork_core::theme::{Part, ThemeId};
use formwork_core::{EmbeddedMetadata, Error, Output, Warning};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::convert::docx::{docx_plan, docx_to_markdown};
use crate::convert::markdown::from_markdown;
use crate::convert::markdown_job::{markdown_job, markdown_output};
use crate::convert::pdf::engine_id;
use crate::convert::plan::document_engine;
use crate::files::{format_of, read, read_text};
use crate::{Format, choose_variant};

/// What to convert and how. Only `input` is required.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvertRequest {
    /// The `.md` or `.docx` file to convert.
    pub input: PathBuf,
    /// Output file. By default it sits in `output_dir`, else next to the input; see
    /// [`output_paths`] for its name. It names the document (DOCX or Markdown) when one is
    /// asked for, else the PDF, else the web page; the other outputs take its name. With
    /// an empty `to`, an extension `.docx`, `.md`, `.markdown`, `.pdf`, `.html` or `.htm`
    /// chooses the format. One of these, or `.docm`, must match the file it names. Another
    /// one, or none, is accepted only for a document that is the only output
    /// ([`Error::Usage`]).
    pub output: Option<PathBuf>,
    /// Folder for the outputs when `output` is not set, instead of the input's folder. The
    /// names stay the default ones, with their warnings (PRF-02). The app's Settings folder;
    /// the CLI and the MCP server do not set it.
    pub output_dir: Option<PathBuf>,
    /// Output formats. Empty: the one the extension of `output` names; else, for Markdown,
    /// DOCX when the variant has a Word template, else PDF, and for DOCX, Markdown. A format
    /// equal to the input's is an error; [`Format::Pdf`] comes from both input types,
    /// [`Format::Html`] from Markdown only.
    pub to: Vec<Format>,
    /// Profile id. By default it comes from the document, else [`DEFAULT_PROFILE_ID`](formwork_core::profile::DEFAULT_PROFILE_ID).
    /// Cannot be given with `theme`.
    pub profile: Option<String>,
    /// A built-in theme to convert with instead of a profile: it makes a PDF and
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
    /// What to do when an output file already exists.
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
    /// that a front end cannot name a program to run: only the job helper takes
    /// it, as its own field of the [`Job`](crate::job::Job). Markdown input only.
    #[serde(skip)]
    pub diagram_cli: Option<PathBuf>,
    /// Gives up the helper runs of the diagrams, the theme PDF and the web page, and a Word,
    /// LibreOffice or ONLYOFFICE PDF export, when cancelled, e.g. a preview that a newer
    /// edit supersedes or a cancelled MCP call: the conversion then ends with the failure
    /// [`Cancel::caused`](crate::Cancel::caused) tells apart. Never read from JSON.
    #[serde(skip)]
    pub cancel: crate::Cancel,
}

/// What a conversion does when an output file already exists.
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
    /// LibreOffice) or `theme`, so that a retry keeps the same source. Left out when
    /// no PDF was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_engine: Option<String>,
    /// Why the PDF asked for next to the document was not written; the document was.
    /// Left out of the JSON when there is no such failure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_error: Option<PdfError>,
    /// The web page, when one was written. Left out of the JSON otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<PathBuf>,
    /// The built-in theme used instead of a profile. Left out of the JSON otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

/// A PDF export that failed after the document was written.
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
///   in the DOCX, else [`DEFAULT_PROFILE_ID`](formwork_core::profile::DEFAULT_PROFILE_ID). A DOCX whose profile is not installed is
///   read with the default profile and a WRD-09 warning. A Markdown file may use a
///   built-in theme instead (`theme`, else `formwork: theme`): see [`ConvertRequest::theme`].
/// - **Variant.** `lang`, else the front matter `lang` of a Markdown file, or for a DOCX
///   the variant language it records (else its embedded front matter `lang`), else the
///   profile's default language. The document's language counts only for a profile with
///   several variants; a language the profile lacks gives its default variant and a
///   PRF-03 warning. A Word template that lacks where the variant's `body.start` puts the
///   body is an [`Error::Usage`] that names the variant's language (TPL-21).
/// - **Outputs of a Markdown file** (SPEC §12), checked before anything is written. An
///   empty `to` takes the format the extension of `output` names. By default DOCX when the
///   variant has a Word template, else PDF. DOCX needs a Word template; the web page needs
///   a theme. One PDF: from the Word template (exported with the engine chain), or from the
///   theme with [`PdfEngine::Theme`] or when the variant has no Word template (PRF-08 when
///   a Word engine was asked for).
/// - **Math and Mermaid.** `math` and `mermaid`, else the front matter `formwork:`
///   options, else the variant's; the DOCX metadata records the choice (MTH-01, MER-01).
/// - **Values.** A field without a value takes its profile default; a date default is
///   the day of the conversion or the day the input was last modified.
/// - **Output.** See [`output_paths`].
/// - **Existing files.** `on_existing` (`force` means replace) applies to every output,
///   checked before anything is written: fail with [`Error::OutputExists`], replace, or
///   keep both with one `_2`, `_3`… suffix for the document, the PDF, the web page and the
///   review file. An `output` that is the input file fails with [`Error::Usage`], whatever
///   `to` and the policy. Another output that is the input file, through a link, the review
///   file included, fails the same way, except under keep-both, which moves every output to
///   the next suffix. Unless replacing, the names are held with empty files before anything
///   is written, so that another conversion cannot take them. Only an unchanged reservation
///   can be filled or removed. Images are never replaced (SPEC §9): an image whose name is
///   taken gets a new name; a name taken while this conversion runs fails it, unless the
///   file is the same image.
/// - **PDF.** The document is written first, then the PDF is exported from it with
///   `pdf_engine`, else the document's engine, else the profile's, else auto (SPEC §11),
///   or rendered from the theme. When the PDF fails, the document stays and the result
///   reports the failure in `pdf_error`. When only a PDF is asked for, a Markdown
///   input goes through a temporary DOCX (none for a theme PDF) and a failure is an error
///   that leaves nothing behind. A DOCX never gives a theme PDF: asking for one, or a DOCX
///   whose front matter asks for one (`formwork: pdf: theme`), is a PDF failure. A DOCX
///   whose SharePoint properties part lost its root, or whose bound fields disagree, is
///   exported through a repaired copy (TPL-38, TPL-39); the input is never changed.
/// - **Web page.** One self-contained file from the theme (`formwork_html_writer`), with
///   the shipped fonts it uses inside, embedded by the `formwork` CLI at `diagram_cli`
///   ([`crate::web_page`]); without one, the page names its fonts (SMP-07). It is rendered in memory before anything is written,
///   so a failure writes nothing, and it is written before the PDF: a PDF that fails
///   beside it is `pdf_error`, and `output` then names the page. A DOCX input
///   refuses it ([`Error::Usage`]).
/// - **Theme PDF.** Rendered by the `formwork` CLI at `diagram_cli` ([`crate::theme_pdf`]),
///   after the document is written: its failure next to a written document is
///   `pdf_error`. Without a CLI, it fails with [`Error::Pdf`].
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
/// result: a DOCX → PDF [`convert`]. The engine is `engine`, else the one the DOCX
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
/// `output` names the document when one is asked for, else the PDF, else the web page;
/// see [`ConvertRequest::output`] for its extension. Otherwise the files sit in
/// `output_dir`, else next to the input: a document made from Markdown is named by the
/// profile `output_name` pattern, filled from the front matter and the explicit values and
/// cleaned, else after the input; Markdown is named after the input. A PDF and a web page
/// take the name the document has, with `.pdf` and `.html`.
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

/// The local time to the second, without offset, as the review file and the preview
/// records state it.
pub(crate) fn local_time() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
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

#[cfg(test)]
mod tests;
