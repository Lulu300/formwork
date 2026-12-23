//! What a conversion writes: its formats and paths, checked and claimed before any work, and
//! where its PDF comes from.

use std::path::{Path, PathBuf};

use formwork_core::front_matter::FrontMatter;
use formwork_core::message;
use formwork_core::profile::PdfEngine;
use formwork_core::theme::{Part, ThemeId};
use formwork_core::{Error, ProfilePackage, Warning};

use crate::Format;
use crate::convert::pdf::engine_id;
use crate::convert::{ConvertRequest, Converted, OnExisting};
use crate::files::{Claim, ensure_absent, format_of, remove_stale};
use crate::naming::with_suffix;

/// What a request asks for, given the input type.
pub(super) struct Plan {
    /// The input format: Markdown or Docx.
    from: Format,
    /// The other document format is an output (DOCX from Markdown, Markdown from DOCX).
    pub(super) document: bool,
    /// A PDF is an output.
    pdf: bool,
    /// A web page is an output.
    pub(super) html: bool,
}

impl Plan {
    /// What `request` asks for. When its `to` is empty, the extension of its `output`
    /// chooses the format, else `default` applies.
    pub(super) fn of(request: &ConvertRequest, default: Format) -> Result<Plan, Error> {
        let from = format_of(&request.input)?;
        // Before the rules on formats: an output that is the input is the clearer error.
        if let Some(output) = &request.output {
            ensure_not_input(&request.input, output)?;
        }
        let named = request.output.as_deref().and_then(format_named);
        let implied = named.unwrap_or(default);
        let to = match request.to.as_slice() {
            [] => std::slice::from_ref(&implied),
            to => to,
        };
        if to.contains(&from) {
            return Err(Error::Usage(match from {
                Format::Md => message::usage_already_markdown(request.input.display()),
                _ => message::usage_already_docx(request.input.display()),
            }));
        }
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
    pub(super) fn paths(
        &self,
        request: &ConvertRequest,
        default_document: &Path,
    ) -> Result<Paths, Error> {
        let named = request.output.as_deref();
        // An extension Formwork does not know, or none, may name a document that is the
        // only output. `.docm` counts as known: Word refuses a DOCX under that name.
        let checked = named.filter(|output| {
            !self.document
                || self.pdf
                || self.html
                || format_named(output).is_some()
                || extension_of(output).as_deref() == Some("docm")
        });
        if let Some(output) = checked {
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
pub(super) struct Paths {
    pub(super) document: Option<PathBuf>,
    pub(super) pdf: Option<PathBuf>,
    pub(super) html: Option<PathBuf>,
    /// The review file a DOCX → MD conversion writes when the DOCX has comments or
    /// tracked changes.
    pub(super) review: Option<PathBuf>,
}

impl Paths {
    /// The first output: the document, else the PDF, else the web page.
    pub(super) fn main(&self) -> &Path {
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
    pub(super) fn outputs(&self) -> impl Iterator<Item = &PathBuf> {
        self.document.iter().chain(&self.pdf).chain(&self.html)
    }

    /// Under keep-both every output moves together, including the review file.
    /// Even a dangling link takes its name, and a vanished input keeps its own. An empty
    /// reservation a killed job left is removed first: its name is free (ENC-06).
    pub(super) fn candidates<'a>(
        &'a self,
        request: &'a ConvertRequest,
    ) -> impl Iterator<Item = Paths> + 'a {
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
    pub(super) fn preflight<'a>(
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
    pub(super) fn claim(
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
    pub(super) fn converted(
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

/// The extension of `path`, in lowercase.
fn extension_of(path: &Path) -> Option<String> {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
}

/// The output format the extension of `path` names; `None` for another one.
fn format_named(path: &Path) -> Option<Format> {
    match extension_of(path)?.as_str() {
        "docx" => Some(Format::Docx),
        "md" | "markdown" => Some(Format::Md),
        "pdf" => Some(Format::Pdf),
        "html" | "htm" => Some(Format::Html),
        _ => None,
    }
}

/// Fails with [`Error::Usage`] unless `path` ends in one of the `accepted` extensions
/// (the first is the one the message names).
fn ensure_extension(path: &Path, accepted: &[&str]) -> Result<(), Error> {
    if extension_of(path).is_some_and(|ext| accepted.contains(&ext.as_str())) {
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
pub(super) fn engine_choice(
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
pub(super) fn document_engine(document: &FrontMatter) -> Option<PdfEngine> {
    match document.pdf {
        Some(Part::Theme) => Some(PdfEngine::Theme),
        _ => document.formwork.pdf_engine,
    }
}

/// Where the PDF of a Markdown conversion comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PdfSource {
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
pub(super) fn pdf_source(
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

/// Fails with [`Error::Usage`] when `output` is the input file.
fn ensure_not_input(input: &Path, output: &Path) -> Result<(), Error> {
    // A vanished input keeps its name even when its file identity is unavailable.
    if input == output || same_file::is_same_file(input, output).unwrap_or(false) {
        return Err(Error::Usage(message::usage_output_is_input(
            output.display(),
        )));
    }
    Ok(())
}

/// Checks that `output` may be written: never the input file, whatever the policy, and
/// not an existing file when the policy is to fail.
fn ensure_output(input: &Path, output: &Path, policy: OnExisting) -> Result<(), Error> {
    ensure_not_input(input, output)?;
    ensure_absent(output, policy != OnExisting::Fail)
}
