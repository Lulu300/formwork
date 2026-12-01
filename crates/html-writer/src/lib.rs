//! Formwork's document model → one self-contained web page (V4-D11): semantic HTML with
//! its CSS, pictures and diagrams inside, and no script. See SPEC §12 and the SMP rows of
//! docs/PITFALLS.md.
//!
//! [`write`] turns a Markdown document into a [`PageJob`]: the page without its fonts,
//! and the faces it uses with their characters. This crate links no font: a
//! [`FontEmbedder`] (the `formwork` CLI, through its helper) reduces the shipped fonts to
//! those faces, and [`PageJob::page`] puts the page together.

mod code;
mod look;
mod writer;

use std::path::Path;

use base64::Engine;
use formwork_core::diagram::DiagramRenderer;
use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::theme::{HtmlFonts, Theme};
use formwork_core::{Error, Output, ProfilePackage, Warning, message};
use formwork_docx::theme::theme_input;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::look::Look;
pub use crate::look::css_family;
use crate::writer::{Face, Writer, escape};

/// A web page without its fonts, and the faces it uses (V4-D11).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageJob {
    /// The document's language tag, for `<html lang>`.
    pub lang: String,
    /// The page title.
    pub title: String,
    /// The value of the `color-scheme` meta element: `light dark`, `light` or `dark`.
    pub color_scheme: String,
    /// The page's CSS, without the `@font-face` rules.
    pub css: String,
    /// The `<body>` content.
    pub body: String,
    /// The faces of the fonts the page shows, with their characters; empty when the
    /// theme sets `html: { fonts: system }`.
    pub faces: Vec<FaceRequest>,
}

/// A font face a page shows, and the characters it shows in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceRequest {
    /// The family the theme names.
    pub family: String,
    /// The shipped family that stands in for it when Formwork does not ship it (SMP-03).
    pub fallback: String,
    /// The weight: 400, 600 or 700.
    pub weight: u16,
    /// Whether it is the italic face.
    pub italic: bool,
    /// The characters it shows, each once.
    pub chars: String,
}

/// The `@font-face` rules of the faces of a page, as a [`FontEmbedder`] made them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbeddedFonts {
    /// The rules, each with its font as a `data:` URI.
    pub css: String,
    /// The families the page names that Formwork does not ship: their fallback was
    /// embedded instead.
    pub missing: Vec<String>,
}

/// Something that reduces the shipped fonts to the faces a page shows.
pub trait FontEmbedder {
    /// The `@font-face` rules of `faces`; `Err` with a short English reason when it
    /// cannot make them.
    fn embed(&self, faces: &[FaceRequest]) -> Result<EmbeddedFonts, String>;
}

/// The page job of the Markdown document `markdown` for the variant `package` and its
/// theme part (SPEC §12).
///
/// The document reads as for the theme PDF ([`theme_input`]): `values` are explicit field
/// values that win over the front matter, and `allow_missing` lets required fields stay
/// empty. `base_dir` resolves relative image paths (SPEC §9). `diagrams` draws the Mermaid
/// diagrams, in one call; a diagram it refuses stays code, with a warning (MER-02).
pub fn write(
    markdown: &str,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<PageJob>, Error> {
    let read = theme_input(markdown, package, values, allow_missing)?;
    let mut warnings = read.warnings;
    let input = read.value;
    let theme = package.theme.clone().unwrap_or_default();
    let options = package
        .profile
        .options
        .with_overrides(&input.front_matter.formwork);
    let look = Look::of(&theme, options.code_theme.as_deref());
    let tag = input
        .front_matter
        .lang
        .clone()
        .unwrap_or_else(|| package.lang.clone());
    let lang = match primary_subtag(&tag) {
        lang if lang == UNDETERMINED => "en".to_owned(),
        lang => lang,
    };

    let mut writer = Writer::new(&input, package, base_dir, &lang, diagrams)?;
    let body = writer.page_body(&input, &look);
    warnings.extend(writer.warnings);
    let faces = match embeds_fonts(&theme) {
        true => writer
            .chars
            .iter()
            .filter(|(_, chars)| !chars.is_empty())
            .map(|(face, chars)| face_request(&look, *face, chars.iter().collect()))
            .collect(),
        false => Vec::new(),
    };
    let title = input
        .field("title")
        .map(str::to_owned)
        .or(writer.first_heading)
        .unwrap_or_default();
    Ok(Output {
        value: PageJob {
            lang: tag,
            title,
            color_scheme: look.schemes().to_owned(),
            css: look.css(writer.highlighted),
            body,
            faces,
        },
        warnings,
    })
}

/// The request of one face of the page.
fn face_request(look: &Look, face: Face, chars: String) -> FaceRequest {
    let (family, fallback) = look.family(face.role);
    FaceRequest {
        family: family.to_owned(),
        fallback: fallback.to_owned(),
        weight: face.weight,
        italic: face.italic,
        chars,
    }
}

/// Whether the page carries its fonts: unless the theme sets `html: { fonts: system }`.
fn embeds_fonts(theme: &Theme) -> bool {
    theme.html.as_ref().and_then(|html| html.fonts) != Some(HtmlFonts::System)
}

impl PageJob {
    /// The whole page, with `fonts` (the `@font-face` rules) before its CSS. Its policy
    /// forbids scripts and anything from outside the page: only its own `<style>`, by its
    /// hash, the `style` attributes of its tables and MathML, and `data:` pictures and
    /// fonts.
    pub fn page(&self, fonts: &str) -> String {
        let style = format!("\n{fonts}{}", self.css);
        let hash = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(&style));
        format!(
            "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; font-src data:; style-src-elem 'sha256-{hash}'; style-src-attr 'unsafe-inline'; base-uri 'none'; form-action 'none'\">\n\
             <meta name=\"color-scheme\" content=\"{schemes}\">\n\
             <meta name=\"generator\" content=\"Formwork {version}\">\n\
             <title>{title}</title>\n<style>{style}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
            lang = escape(&self.lang),
            schemes = escape(&self.color_scheme),
            version = env!("CARGO_PKG_VERSION"),
            title = escape(&self.title),
            body = self.body,
        )
    }

    /// The SMP-03 warning of each family of the page in `missing`, those Formwork does
    /// not ship ([`EmbeddedFonts::missing`]), once.
    pub fn font_warnings(&self, missing: &[String]) -> Vec<Warning> {
        let mut warned: Vec<&str> = Vec::new();
        self.faces
            .iter()
            .filter(|face| missing.contains(&face.family))
            .filter_map(|face| {
                if warned.contains(&face.family.as_str()) {
                    return None;
                }
                warned.push(&face.family);
                Some(Warning::new(message::smp_03_font(
                    &face.family,
                    &face.fallback,
                )))
            })
            .collect()
    }
}
