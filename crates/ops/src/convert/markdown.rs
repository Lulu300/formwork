//! Markdown to DOCX, PDF and web page: the outputs are made side by side, then written in order.

use std::path::Path;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message;
use formwork_core::profile::{PdfEngine, ProfileStore};
use formwork_core::typography::Typography;
use formwork_core::{Error, Output, ProfilePackage, Warning};
use formwork_docx::PreparedMarkdown;

use crate::convert::markdown_job::{MarkdownJob, explicit_values, markdown_job};
use crate::convert::pdf::{ExportSource, THEME_ENGINE, export_claimed, named, record_pdf};
use crate::convert::plan::{Paths, PdfSource};
use crate::convert::{ConvertRequest, Converted, add_all_once};
use crate::files::{Claim, Replaced, Source, folder_of, read_text, replaced_warnings};

/// Turns off, in the `package` used for one conversion, the rules `request` skips: the
/// typography also in the theme's own rules, when its language has them.
pub(super) fn skip_rules(request: &ConvertRequest, package: &mut ProfilePackage) {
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

pub(super) fn from_markdown(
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

    let helper = crate::diagram::renderer(request.diagram_cli.as_deref(), &request.cancel);
    // The DOCX, the theme PDF and the web page share the diagrams: each is drawn once
    // (MER-01).
    let renderer = crate::diagram::Shared::new(helper.as_ref());
    // The theme job is written before anything, so that a document error writes nothing;
    // its PDF is written after the document.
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
    // after them. When they fail, the compile is stopped at once.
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
            renderer.finished(&request.cancel)?;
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
    /// stays when the PDF fails.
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
