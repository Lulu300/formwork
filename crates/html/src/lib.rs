//! Markdown → one self-contained web page (V4-D11): semantic HTML written from Formwork's
//! document model, with its CSS, pictures, diagrams and subset fonts inside, and no
//! script. See SPEC §12 and the SMP rows of docs/PITFALLS.md.

mod code;
mod fonts;
mod labels;
mod look;
mod math;
mod writer;

use std::path::Path;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::theme::{HtmlFonts, Theme};
use formwork_core::{Error, Output, ProfilePackage};
use formwork_docx::theme_input;

use crate::look::Look;
use crate::writer::Writer;

/// Converts Markdown to a web page with the theme of the variant `package` (SPEC §12).
///
/// `base_dir` resolves relative image paths (SPEC §9). `values` are explicit field values
/// that win over the front matter, and `allow_missing` lets required fields stay empty,
/// as for a DOCX. `diagrams` draws the Mermaid diagrams, in one call; a diagram it refuses
/// stays code, with a warning (MER-02). `fonts` is the folder of the fonts Formwork ships:
/// the page embeds the faces it uses, reduced to its characters, unless the theme sets
/// `html: { fonts: system }`; a font it lacks gives an SMP-03 warning. Returns the page.
pub fn markdown_to_html(
    markdown: &str,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    diagrams: &dyn DiagramRenderer,
    fonts: Option<&Path>,
) -> Result<Output<String>, Error> {
    let prepared = theme_input::prepare(markdown, package, values, allow_missing)?;
    let mut warnings = prepared.warnings;
    let document = prepared.value;
    let theme = package.theme.clone().unwrap_or_default();
    let look = Look::of(&theme, document.options.code_theme.as_deref());
    let lang = document
        .front_matter
        .lang
        .clone()
        .unwrap_or_else(|| package.lang.clone());

    let mut writer = Writer::new(&document, base_dir, &lang, diagrams);
    let body = writer.page_body(&document, &look);
    warnings.extend(writer.warnings);
    let embedded = match (embeds_fonts(&theme), fonts) {
        (false, _) => String::new(),
        (true, folder) => {
            let faces = fonts::embed(folder, &look.families(), &writer.chars);
            warnings.extend(faces.warnings);
            faces.value
        }
    };
    let title = document
        .title_block
        .title
        .clone()
        .or_else(|| writer.first_heading.clone())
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
