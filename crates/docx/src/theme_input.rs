//! What the theme writers (the web page, the theme PDF) take from the DOCX pipeline, so
//! that every output reads a document the same way: the front matter with the explicit
//! values, the body model with its typography, heading slugs, merged-cell tables, images
//! and diagrams (V4-D11).

use std::collections::HashMap;
use std::path::Path;

use formwork_core::diagram::{DiagramRenderer, DiagramResult};
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message::Text;
use formwork_core::profile::Options;
use formwork_core::{Error, Output, ProfilePackage, Warning};

use crate::markdown::{parse_with_math, to_file_lines};
use crate::model::Block;
use crate::template::convert::first_h1;
use crate::typography::Typographer;
use crate::write::slug::Slugger;
use crate::{diagram, math};

pub use crate::html_table::{HtmlCell, HtmlTable};
pub use crate::markdown::is_remote;
pub use crate::write::{html_text, plain_text, visit_blocks};

/// The catalog key of the formula refusals parsing reports for Word equations.
const OMML_REFUSAL: &str = "MTH-02.refused";

/// A Markdown document ready for a theme writer.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeDocument {
    /// The front matter, with the explicit values applied and a title taken from the first
    /// heading (HDG-05). Its texts are as written.
    pub front_matter: FrontMatter,
    /// The title block, typeset (TYP-04).
    pub title_block: TitleBlock,
    /// The body, typeset (TYP-01), without a leading heading that became the title.
    pub blocks: Vec<Block>,
    /// The GitHub slug of each heading, in the order [`visit_blocks`] meets them, from the
    /// text before typography so that `#slug` links keep their target (LNK-01…03).
    pub slugs: Vec<String>,
    /// The variant's options, with the front matter's `formwork:` options over them.
    pub options: Options,
}

/// The texts of a title block, empty when the document does not give them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitleBlock {
    /// The title.
    pub title: Option<String>,
    /// The subtitle.
    pub subtitle: Option<String>,
    /// The authors, joined with the `author_separator` option.
    pub authors: Option<String>,
    /// The date, written with the `date_format` option, else as a long date in the
    /// document's language.
    pub date: Option<String>,
    /// The version, as written.
    pub version: Option<String>,
    /// The status.
    pub status: Option<String>,
}

/// The date format of a title block when the options set none.
const LONG_DATE: &str = "d MMMM yyyy";

/// Reads `markdown` for a theme writer with the variant `package`: front matter, explicit
/// `values` (SPEC §6.2), body, first heading (HDG-05) and typography (§7.1). Fails with
/// [`Error::MissingFields`] when a required field of the variant is empty, unless
/// `allow_missing`. The warnings carry lines of the whole file. Formula refusals are the
/// writer's to report, as each writer converts formulas its own way (MTH-02).
pub fn prepare(
    markdown: &str,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
) -> Result<Output<ThemeDocument>, Error> {
    let Output {
        value: (mut fm, source),
        mut warnings,
    } = front_matter::parse(markdown)?;
    let options = package.profile.options.with_overrides(&fm.formwork);
    fm.apply_values(&package.profile, values)?;
    let parsed = parse_with_math(source, math::enabled(&options));
    let mut parse_warnings: Vec<Warning> = parsed
        .warnings
        .into_iter()
        .filter(|warning| warning.text.key() != OMML_REFUSAL)
        .collect();
    to_file_lines(&mut parse_warnings, markdown, source);
    warnings.extend(parse_warnings);
    let mut blocks = parsed.value;
    first_h1(&mut blocks, &mut fm, options.first_h1);
    let resolved =
        front_matter::resolve_fields(&package.profile, &fm, values, allow_missing, &package.lang)?;
    warnings.extend(resolved.warnings);

    let mut slugger = Slugger::default();
    let mut slugs = Vec::new();
    visit_blocks(&blocks, &mut |block| {
        if let Block::Heading { content, .. } = block {
            slugs.push(slugger.slug(&plain_text(content)));
        }
    });
    let typographer = package
        .profile
        .typography
        .rules(&package.lang)
        .map(|rules| {
            let made = Typographer::new(rules, &package.lang);
            warnings.extend(made.warnings);
            made.value.keep_code_tags(source)
        });
    let typeset = |text: &str, dates_and_numbers: bool| match &typographer {
        Some(typographer) => typographer.text(text, dates_and_numbers),
        None => text.to_owned(),
    };
    let date_lang = front_matter::date_lang(fm.lang.as_deref(), &package.lang);
    let date = fm.date.as_deref().map(|date| {
        let format = options.date_format.as_deref().unwrap_or(LONG_DATE);
        let formatted = front_matter::format_date(date, format, date_lang);
        warnings.extend(formatted.warnings);
        formatted.value
    });
    let separator = options.author_separator.as_deref().unwrap_or(", ");
    let authors = (!fm.author.is_empty()).then(|| fm.author.join(separator));
    let title_block = TitleBlock {
        title: fm.title.as_deref().map(|text| typeset(text, true)),
        subtitle: fm.subtitle.as_deref().map(|text| typeset(text, true)),
        authors: authors.map(|text| typeset(&text, true)),
        date,
        version: fm.version.clone(),
        status: fm.status.as_deref().map(|text| typeset(text, true)),
    };
    if let Some(typographer) = &typographer {
        blocks = typographer.blocks(&blocks);
    }
    Ok(Output {
        value: ThemeDocument {
            front_matter: fm,
            title_block,
            blocks,
            slugs,
            options,
        },
        warnings,
    })
}

/// The table an HTML block holds when it holds nothing else, laid out: spans that overlap
/// a cell or pass the last row are shortened, and every row is filled to the table width
/// (TBL-09). The warnings name what a table cannot hold (HTM-01). `None` for any other
/// HTML, whose text a writer keeps with an HTM-01 warning ([`html_text`]).
pub fn html_table(html: &str) -> Option<Output<HtmlTable>> {
    let parsed = crate::write::html_only_table(html)?;
    let mut table = parsed.table;
    table.layout();
    Some(Output {
        value: table,
        warnings: parsed.warnings.into_iter().map(Warning::new).collect(),
    })
}

/// A picture ready to embed in a page: its bytes and their media type.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The image bytes: the original PNG, JPEG, GIF, BMP or SVG, else a PNG made from it.
    pub data: Vec<u8>,
    /// The media type of `data`, e.g. `image/png`.
    pub media_type: &'static str,
    /// Native width in pixels.
    pub width: f64,
    /// Native height in pixels.
    pub height: f64,
}

/// Loads the local image `src` as written in Markdown, from the Markdown's folder
/// `base_dir` (SPEC §9). A missing or unsupported image gives `None` and a warning
/// (IMG-01, IMG-04); the caller handles remote images ([`is_remote`]) itself.
pub fn load_image(src: &str, base_dir: &Path, warnings: &mut Vec<Warning>) -> Option<Picture> {
    let picture = crate::write::image::load(src, base_dir, warnings)?;
    Some(match picture.svg {
        Some(svg) => Picture {
            data: svg,
            media_type: crate::write::image::content_type("svg"),
            width: picture.width,
            height: picture.height,
        },
        None => Picture {
            media_type: crate::write::image::content_type(picture.ext),
            data: picture.raster,
            width: picture.width,
            height: picture.height,
        },
    })
}

/// The source of a Mermaid fence, `None` for any other block (MER-01).
pub fn diagram_source(block: &Block) -> Option<&str> {
    diagram::source(block)
}

/// Draws the Mermaid diagrams of `blocks` with one call to `renderer`, their text as
/// outlines, unless `options` turn diagrams off (MER-01): the result of each distinct
/// source. Empty when there is nothing to draw.
pub fn draw_diagrams(
    blocks: &[Block],
    options: &Options,
    renderer: &dyn DiagramRenderer,
) -> HashMap<String, DiagramResult> {
    let sources = diagram::sources(blocks);
    if !diagram::enabled(options) || sources.is_empty() {
        return HashMap::new();
    }
    diagram::draw(&sources, renderer, &diagram::outlined())
}

/// The MER-02 warning of the diagram `number` that was refused for `reason`.
pub fn diagram_refusal(number: usize, source: &str, reason: &str) -> Text {
    diagram::refusal(number, source, reason)
}

/// The MER-03 warning of a renderer note on the diagram `number`.
pub fn diagram_note(number: usize, source: &str, note: &str) -> Text {
    diagram::note(number, source, note)
}

/// The alt text and title of a diagram in `lang` (MER-01).
pub fn diagram_alt(source: &str, lang: &str) -> (String, Option<String>) {
    diagram::alt_and_title(source, lang)
}

/// A formula as warnings name it: its first characters (MTH-02).
pub fn formula_shown(latex: &str) -> String {
    math::shown(latex)
}

#[cfg(test)]
mod tests {
    use formwork_core::family::built_in_default;

    use super::*;

    fn package() -> ProfilePackage {
        built_in_default().unwrap().resolve(None).unwrap().value
    }

    #[test]
    fn a_document_reads_as_for_word_with_slugs_from_the_markdown_text() {
        let markdown = "---\nauthor: [Ann, Bob]\ndate: 2026-11-20\n---\n# Title\n\n## Café\n\n## Café\n\nA $x^{$ b\n";
        let values = [("subtitle".to_owned(), "Sub".to_owned())];
        let read = prepare(markdown, &package(), &values, false).unwrap();
        let document = read.value;
        assert_eq!(document.title_block.title.as_deref(), Some("Title"));
        assert_eq!(document.title_block.subtitle.as_deref(), Some("Sub"));
        assert_eq!(document.title_block.authors.as_deref(), Some("Ann, Bob"));
        assert_eq!(
            document.title_block.date.as_deref(),
            Some("20 November 2026")
        );
        assert_eq!(document.slugs, ["café", "café-1"]);
        assert_eq!(document.blocks.len(), 3);
        // A formula refusal is the writer's to report.
        assert!(
            read.warnings.iter().all(|w| w.id != "MTH-02"),
            "{:?}",
            read.warnings
        );
    }

    #[test]
    fn tbl_09_an_html_table_is_laid_out() {
        let table =
            html_table("<table><tr><td colspan=\"2\">a</td></tr><tr><td>b</td></tr></table>")
                .unwrap()
                .value;
        assert_eq!(table.rows[1].len(), 2);
        assert!(html_table("<div>x</div>").is_none());
    }
}
