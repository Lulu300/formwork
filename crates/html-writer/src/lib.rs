//! Formwork's document model → one self-contained web page (V4-D11): semantic HTML with
//! its CSS, pictures and diagrams inside, and no script. See SPEC §12 and the SMP rows of
//! docs/pitfalls/SMP.md.
//!
//! [`write`] turns a Markdown document into a [`PageJob`]: the page without its fonts,
//! and the faces it uses with their characters. This crate links no font: a
//! [`FontEmbedder`] (the `formwork` CLI, through its helper) reduces the shipped fonts to
//! those faces, and [`PageJob::page`] puts the page together.

mod code;
mod look;
mod writer;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use base64::Engine;
use formwork_core::diagram::DiagramRenderer;
use formwork_core::{Error, Output, ProfilePackage, Warning, message};
use formwork_docx::PreparedMarkdown;
use formwork_docx::theme::look::{self as theme_look, Front, Look, Role};
use formwork_docx::theme::words::Words;
use formwork_docx::theme::{Picture, ThemeInput, theme_assets, theme_input, theme_input_prepared};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use crate::look::css_family;
use crate::writer::{Face, PageParts, Writer, escape};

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
    write_input(read, base_dir, package, diagrams)
}

/// [`write`] on a document [`formwork_docx::prepare_markdown`] parsed, with the same
/// variant `package`: the job is the same, without parsing the Markdown again.
pub fn write_prepared(
    prepared: &PreparedMarkdown,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<PageJob>, Error> {
    let read = theme_input_prepared(prepared, package, values, allow_missing)?;
    write_input(read, base_dir, package, diagrams)
}

/// The page job of a document read for the variant `package` ([`write`]).
fn write_input(
    read: Output<ThemeInput>,
    base_dir: &Path,
    package: &ProfilePackage,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<PageJob>, Error> {
    let mut warnings = read.warnings;
    let input = read.value;
    let theme = package.theme.clone().unwrap_or_default();
    let options = package
        .profile
        .options
        .with_overrides(&input.front_matter.formwork);
    let look = Look::of(&theme);
    warnings.extend(look.warnings(true));
    let assets = theme_assets(package);
    warnings.extend(assets.warnings);
    let assets = assets.value;
    let (tag, lang) = theme_look::language(&input, package);
    let words = Words::of(&theme, package, &lang);
    let front = Front::of(&input, look.manifest, &words);
    warnings.extend(front.warnings.iter().cloned());
    let texts = look.texts(&input, &package.profile, &lang);
    warnings.extend(texts.warnings);
    let alt = input.organization.as_deref().unwrap_or("Logo");
    let parts = PageParts {
        look: &look,
        front,
        texts: texts.value,
        logo: assets.logo.as_ref().map(|logo| logo_element(logo, alt)),
    };

    let mut writer = Writer::new(&input, package, base_dir, &words, diagrams)?;
    let body = writer.page_body(&input, &parts);
    warnings.extend(writer.warnings);
    warnings.extend(words.warning());
    let faces = match look.embed_fonts {
        true => text_faces(&writer.chars)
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
            color_scheme: crate::look::schemes(&look).to_owned(),
            css: crate::look::css(&look, writer.highlighted, options.code_theme.as_deref())
                + &custom_css(assets.css.as_deref()),
            body,
            faces,
        },
        warnings,
    })
}

/// The logo `picture` as an `<img>` element holding it as a `data:` URI, with `alt`.
fn logo_element(picture: &Picture, alt: &str) -> String {
    let mime = match picture.ext {
        "svg" => "image/svg+xml",
        ext => &format!("image/{ext}"),
    };
    format!(
        "<img class=\"fw-logo\" src=\"data:{mime};base64,{}\" alt=\"{}\">",
        base64::engine::general_purpose::STANDARD.encode(&picture.data),
        escape(alt)
    )
}

/// The profile's custom CSS (theme API 1), to add after the theme's, its `<` written as
/// the CSS escape `\3c ` so that it never leaves the page's `<style>` element (SMP-17).
/// Anything it loads from outside the page, the page's policy refuses.
fn custom_css(css: Option<&str>) -> String {
    css.map_or_else(String::new, |css| {
        format!("/* custom */\n{}\n", css.replace('<', "\\3c "))
    })
}

/// The characters of each face, the text and headings roles sharing theirs: a theme's
/// CSS sets some text in its headings family (a kicker, a table, a caption) and the
/// reverse, so each family carries the characters and weights of both, and no glyph
/// falls back to another font or a synthesized weight.
fn text_faces(chars: &BTreeMap<Face, BTreeSet<char>>) -> BTreeMap<Face, BTreeSet<char>> {
    let mut faces = chars.clone();
    for (face, shown) in chars {
        let other = match face.role {
            Role::Text => Role::Headings,
            Role::Headings => Role::Text,
            _ => continue,
        };
        let mirrored = Face {
            role: other,
            ..*face
        };
        faces.entry(mirrored).or_default().extend(shown);
    }
    faces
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
