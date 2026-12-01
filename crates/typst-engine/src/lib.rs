//! Compiles the theme PDF of Formwork with Typst (V4-D10, SPEC §11). Only the `formwork`
//! CLI links this crate: the app and the other callers reach it through the CLI's helper.
//!
//! The [`TypstEngine`] compiles a [`TypstJob`] in an in-memory world: the job's files and
//! nothing else, no package import (`@preview/…` is refused, so nothing downloads), and
//! only the fonts shipped with Formwork, plus the system fonts when the theme names a font
//! Formwork does not ship. Typst's own embedded fonts are never used.

mod fonts;
mod world;

use std::path::{Path, PathBuf};

use formwork_typst_writer::{Render, Rendered, TypstCompiler, TypstJob};
use typst::diag::{SourceDiagnostic, Warned};
use typst::foundations::{Datetime, Smart};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, Timestamp};

use crate::fonts::Fonts;
use crate::world::FormworkWorld;

/// The folder of the shipped fonts beside an installed CLI: `fonts/` next to the program.
const FONTS_BESIDE: &str = "fonts";

/// The fonts folder of this source tree, which development builds and tests use.
const SOURCE_FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts");

/// The PDF creator Formwork records.
const CREATOR: &str = concat!("Formwork ", env!("CARGO_PKG_VERSION"), " (Typst)");

/// Compiles Typst jobs with the fonts of one folder.
#[derive(Debug, Clone)]
pub struct TypstEngine {
    fonts: PathBuf,
}

impl TypstEngine {
    /// An engine that loads the shipped fonts from `fonts` and its subfolders.
    pub fn new(fonts: impl Into<PathBuf>) -> Self {
        Self {
            fonts: fonts.into(),
        }
    }

    /// An engine with the fonts shipped with the program `exe`: the `fonts` folder beside
    /// it, else, in a development build, the fonts of the source tree.
    pub fn beside(exe: &Path) -> Self {
        let beside = exe.parent().map(|dir| dir.join(FONTS_BESIDE));
        let fonts = beside
            .filter(|dir| dir.is_dir())
            .unwrap_or_else(|| PathBuf::from(SOURCE_FONTS));
        Self::new(fonts)
    }

    /// The compiled document of `job`, with the families of `job.fonts` it did not find.
    fn document(&self, job: &TypstJob) -> Result<(PagedDocument, Vec<String>), String> {
        let wanted: Vec<&str> = job.fonts.iter().map(|f| f.family.as_str()).collect();
        let fonts = Fonts::load(&self.fonts, &wanted)?;
        let missing = fonts.missing(&wanted);
        let world = FormworkWorld::new(job, fonts)?;
        let Warned { output, .. } = typst::compile::<PagedDocument>(&world);
        let document = output.map_err(|errors| explain(&errors))?;
        Ok((document, missing))
    }
}

impl TypstCompiler for TypstEngine {
    fn compile(&self, job: &TypstJob, render: Render) -> Result<Rendered, String> {
        let (document, missing_fonts) = self.document(job)?;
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
            missing_fonts,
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
    typst_pdf::pdf(document, &options).map_err(|errors| explain(&errors))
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
fn explain(errors: &[SourceDiagnostic]) -> String {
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
    text
}
