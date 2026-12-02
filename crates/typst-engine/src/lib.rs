//! Compiles the theme PDF of Formwork with Typst (V4-D10, SPEC §11). Only the `formwork`
//! CLI links this crate: the app and the other callers reach it through the CLI's helper.
//!
//! The [`TypstEngine`] compiles a [`TypstJob`] in an in-memory world: the job's files and
//! nothing else, no package import (`@preview/…` is refused, so nothing downloads), and
//! the fonts shipped with Formwork, built into the CLI. Installed fonts are read only
//! for a family the theme names that Formwork does not ship (SMP-03), or for characters
//! the shipped fonts do not cover (SMP-08). Typst's own embedded fonts are never used.

mod fonts;
mod world;

use formwork_typst_writer::{CUSTOM_FILE, Render, Rendered, TypstCompiler, TypstJob, neutral};
use typst::diag::{SourceDiagnostic, Warned};
use typst::foundations::{Datetime, Label, Selector, Smart, Value};
use typst::introspection::{Introspector, MetadataElem};
use typst::utils::PicoStr;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, Timestamp};

use crate::fonts::Fonts;
use crate::world::FormworkWorld;

/// The label of the metadata through which a theme raises a warning (theme API 1).
const THEME_WARNING: &str = "fw-warning";

/// The PDF creator Formwork records.
const CREATOR: &str = concat!("Formwork ", env!("CARGO_PKG_VERSION"), " (Typst)");

/// Compiles Typst jobs with the shipped fonts.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypstEngine;

impl TypstEngine {
    /// The compiled document of `job`, with the families of `job.fonts` it did not find,
    /// the scripts no font covers and Typst's own warnings.
    fn document(&self, job: &TypstJob) -> Result<(PagedDocument, Notes), String> {
        let wanted: Vec<&str> = job.fonts.iter().map(|f| f.family.as_str()).collect();
        let fonts = Fonts::load(&wanted, &job.main, &job.lang);
        let notes = Notes {
            missing_fonts: fonts.missing(&wanted),
            uncovered: crate::fonts::scripts(&fonts.uncovered(&job.main)),
            warnings: Vec::new(),
            notices: Vec::new(),
        };
        let world = FormworkWorld::new(job, fonts)?;
        let Warned { output, warnings } = typst::compile::<PagedDocument>(&world);
        let document = output.map_err(|errors| explain(&errors, job))?;
        let warnings = warnings
            .iter()
            .map(|warning| warning.message.to_string())
            // A missing named family is SMP-03, told once by the caller.
            .filter(|message| !message.starts_with("unknown font family"))
            .collect();
        let notices = theme_notices(&document);
        Ok((
            document,
            Notes {
                warnings,
                notices,
                ..notes
            },
        ))
    }
}

/// The warnings the theme raised: the string values of its `<fw-warning>` metadata, each
/// once, in document order.
fn theme_notices(document: &PagedDocument) -> Vec<String> {
    let Some(label) = Label::new(PicoStr::intern(THEME_WARNING)) else {
        return Vec::new();
    };
    let mut notices: Vec<String> = Vec::new();
    for content in document.introspector().query(&Selector::Label(label)) {
        let Some(metadata) = content.to_packed::<MetadataElem>() else {
            continue;
        };
        if let Value::Str(key) = &metadata.value
            && !notices.iter().any(|known| known == key.as_str())
        {
            notices.push(key.to_string());
        }
    }
    notices
}

/// What a compilation reports besides its output.
struct Notes {
    missing_fonts: Vec<String>,
    uncovered: Vec<String>,
    warnings: Vec<String>,
    notices: Vec<String>,
}

impl TypstCompiler for TypstEngine {
    fn compile(&self, job: &TypstJob, render: Render) -> Result<Rendered, String> {
        let (document, notes) = self.document(job)?;
        let pages = document.pages().len();
        let files = match render {
            Render::Pdf => vec![pdf(&document, job)?],
            Render::Png { ppi, pages } => png_pages(&document, ppi, pages)?,
        };
        // Typst's caches hold the fonts and layouts; the helper exits after one job, and a
        // longer-lived caller frees them here.
        typst::comemo::evict(0);
        Ok(Rendered {
            files,
            pages,
            missing_fonts: notes.missing_fonts,
            uncovered: notes.uncovered,
            warnings: notes.warnings,
            notices: notes.notices,
        })
    }
}

/// The tagged PDF of `document`, dated as the job says.
fn pdf(document: &PagedDocument, job: &TypstJob) -> Result<Vec<u8>, String> {
    let timestamp = job
        .date
        .and_then(|(year, month, day)| Datetime::from_ymd(year, month, day))
        .map(Timestamp::new_utc);
    let options = PdfOptions {
        creator: Smart::Custom(Some(CREATOR.to_owned())),
        timestamp,
        tagged: true,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(document, &options).map_err(|errors| explain(&errors, job))
}

/// The first `count` pages of `document` as PNG images at `ppi` pixels per inch.
fn png_pages(document: &PagedDocument, ppi: f32, count: usize) -> Result<Vec<Vec<u8>>, String> {
    let options = typst_render::RenderOptions {
        pixel_per_pt: (f64::from(ppi) / 72.0).into(),
        render_bleed: false,
    };
    document
        .pages()
        .iter()
        .take(count)
        .map(|page| {
            typst_render::render(page, &options)
                .encode_png()
                .map_err(|e| format!("cannot encode a page as PNG: {e}"))
        })
        .collect()
}

/// Typst's errors as one English text: the first error, its hints, and how many more.
fn explain(errors: &[SourceDiagnostic], job: &TypstJob) -> String {
    let Some(first) = errors.first() else {
        return "Typst failed without a message".to_owned();
    };
    let mut text = first.message.to_string();
    for hint in &first.hints {
        text += &format!(" (hint: {})", hint.v);
    }
    if errors.len() > 1 {
        text += &format!(" (and {} more errors)", errors.len() - 1);
    }
    let text = neutral(&text);
    match from_custom(first, job) {
        true => format!("{CUSTOM_ERROR}: {text}"),
        false => text,
    }
}

/// What an error raised from the profile's custom Typst starts with (SMP-18).
const CUSTOM_ERROR: &str = "in the profile's custom Typst (theme/), not in Formwork";

/// Whether `error` was raised in the profile's custom Typst, or in a theme function it
/// called.
fn from_custom(error: &SourceDiagnostic, job: &TypstJob) -> bool {
    if !job.files.iter().any(|(path, _)| path == CUSTOM_FILE) {
        return false;
    }
    let Ok(custom) = crate::world::id(CUSTOM_FILE) else {
        return false;
    };
    error.span.id() == Some(custom)
        || error
            .trace
            .iter()
            .any(|point| point.span.id() == Some(custom))
}
