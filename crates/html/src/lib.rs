//! Markdown → one self-contained web page (V4-D11): semantic HTML written from Formwork's
//! document model, with its CSS, pictures, diagrams and subset fonts inside, and no
//! script. See SPEC §12 and the SMP rows of docs/PITFALLS.md.

mod code;
mod fonts;
mod labels;
mod look;
mod writer;

use std::path::Path;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::theme::{HtmlFonts, Theme};
use formwork_core::{Error, Output, ProfilePackage};
use formwork_docx::theme::theme_input;

use crate::look::Look;
use crate::writer::Writer;

/// Converts Markdown to a web page with the theme of the variant `package` (SPEC §12).
///
/// The document reads as for the theme PDF ([`theme_input`]): `values` are explicit field
/// values that win over the front matter, and `allow_missing` lets required fields stay
/// empty. `base_dir` resolves relative image paths (SPEC §9). `diagrams` draws the Mermaid
/// diagrams, in one call; a diagram it refuses stays code, with a warning (MER-02). The
/// page embeds the faces of the fonts Formwork ships that it uses, reduced to its
/// characters, unless the theme sets `html: { fonts: system }`; a font Formwork does not
/// ship gives an SMP-03 warning. Returns the page.
pub fn markdown_to_html(
    markdown: &str,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<String>, Error> {
    let read = theme_input(markdown, package, values, allow_missing)?;
    let mut warnings = read.warnings;
    let input = read.value;
    let theme = package.theme.clone().unwrap_or_default();
    let options = package
        .profile
        .options
        .with_overrides(&input.front_matter.formwork);
    let look = Look::of(&theme, options.code_theme.as_deref());
    let lang = input
        .front_matter
        .lang
        .clone()
        .unwrap_or_else(|| package.lang.clone());

    let mut writer = Writer::new(&input, package, base_dir, &lang, diagrams)?;
    let body = writer.page_body(&input, &look);
    warnings.extend(writer.warnings);
    let embedded = if embeds_fonts(&theme) {
        let faces = fonts::embed(&look.families(), &writer.chars);
        warnings.extend(faces.warnings);
        faces.value
    } else {
        String::new()
    };
    let title = input
        .field("title")
        .map(str::to_owned)
        .or(writer.first_heading)
        .unwrap_or_default();
    Ok(Output {
        value: look.page(&lang, &title, &embedded, &body),
        warnings,
    })
}

/// Whether the page carries its fonts: unless the theme sets `html: { fonts: system }`.
fn embeds_fonts(theme: &Theme) -> bool {
    theme.html.as_ref().and_then(|html| html.fonts) != Some(HtmlFonts::System)
}
