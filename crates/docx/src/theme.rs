//! What the theme writers (the Typst PDF, the web page) take from a Markdown document
//! (SPEC §6.1, V4-D12): the front matter, the fields, the typography, the formulas, the
//! tables, the pictures and the diagrams of a DOCX conversion, without a Word template.
//! Each function reuses the DOCX path, so that a document reads the same in every output.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

use formwork_core::diagram::{DiagramFont, DiagramRenderer, DiagramResult};
use formwork_core::front_matter::FrontMatter;
use formwork_core::message::{self, Language, Text};
use formwork_core::profile::{Field, Join, Target};
use formwork_core::theme::ThemeFile;
use formwork_core::{Error, Output, Profile, ProfilePackage, Warning};
use percent_encoding::percent_decode_str;

use crate::html_table::{HtmlTable, Parsed};
use crate::math::Display;
use crate::model::{Alignment, Block, Inline};
use crate::package::Package;
use crate::template::convert::{Document, PreparedMarkdown, read_document, read_prepared};
pub use crate::write::code::{syntect_syntaxes, syntect_themes};
use crate::write::slug::Slugger;
use crate::write::{ensure_styles_part, html_only_table, image, plain_text, visit_blocks};
use crate::{diagram, math};
use look::Word;
use words::Words;

/// The front matter keys a theme shows when its profile has no fields, as a built-in
/// theme has none (V4-D12): fields from the front matter only.
const FRONT_MATTER_FIELDS: [&str; 6] = ["title", "subtitle", "author", "date", "version", "status"];

/// A Markdown document as the theme writers take it.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeInput {
    /// The front matter, the explicit values applied and the title taken from a leading
    /// `# H1` (HDG-05).
    pub front_matter: FrontMatter,
    /// The enabled fields that have a value, in profile order, their text typeset
    /// (TYP-04); without profile fields, the front matter's title, subtitle, author, date,
    /// version and status.
    pub fields: Vec<ThemeField>,
    /// The body, typography applied (TYP-01). With `toc: true` and no `<!-- toc -->`, a
    /// TOC comes first.
    pub blocks: Vec<Block>,
    /// The GitHub slug of each heading of `blocks`, in order, from its text before
    /// typography, so that `#slug` links keep their target (LNK-01…03).
    pub slugs: Vec<String>,
    /// Whether ```` ```mermaid ```` fences are diagrams (MER-01).
    pub mermaid: bool,
    /// The organization a theme shows: the front matter's `organization`, else the
    /// profile family's.
    pub organization: Option<String>,
}

/// One heading of a [`ThemeInput`], as [`ThemeInput::headings`] lists them.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeHeading<'a> {
    /// Its level, 1 to 6 as written.
    pub level: u8,
    /// Its unique GitHub slug.
    pub slug: &'a str,
    /// Its text, without formatting, footnotes or comments; a formula as its LaTeX.
    pub text: String,
}

/// One field of a [`ThemeInput`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeField {
    /// The field key, e.g. `title`.
    pub key: String,
    /// Its label in the profile; `None` when the profile gives none.
    pub label: Option<String>,
    /// Its value, formatted and typeset.
    pub text: String,
}

impl ThemeField {
    /// The label a theme output shows: the profile label, else the name of a front matter
    /// key in the document's language, else the key.
    pub fn shown_label(&self, words: &Words) -> String {
        if let Some(label) = &self.label {
            return label.clone();
        }
        let word = match self.key.as_str() {
            "author" => Word::Author,
            "date" => Word::Date,
            "version" => Word::Version,
            "status" => Word::Status,
            key => return key.to_owned(),
        };
        words.text(word)
    }
}

impl ThemeInput {
    /// The index in [`ThemeInput::slugs`] of the heading a `#slug` link names, as written
    /// or percent-encoded (LNK-01).
    pub fn heading_of(&self, slug: &str) -> Option<usize> {
        let decoded = percent_decode_str(slug).decode_utf8_lossy();
        self.slugs
            .iter()
            .position(|known| known == slug || *known == decoded)
    }

    /// Each heading of [`ThemeInput::blocks`], nested ones and those of footnotes
    /// included, with its slug (LNK-01) and its text. They come in document order, a
    /// footnote's content at its reference, so that a writer that walks the blocks that
    /// way meets its n-th heading at index n; a table's cells come row by row.
    pub fn headings(&self) -> Vec<ThemeHeading<'_>> {
        let mut headings = Vec::new();
        visit_blocks(&self.blocks, &mut |block| {
            if let Block::Heading { level, content } = block {
                headings.push((*level, plain_text(content)));
            }
        });
        headings
            .into_iter()
            .zip(&self.slugs)
            .map(|((level, text), slug)| ThemeHeading { level, slug, text })
            .collect()
    }

    /// The value of the field `key`, if it has one.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .map(|field| field.text.as_str())
    }
}

/// Reads `markdown` for a theme output with the variant `package`, as
/// [`markdown_to_docx`](crate::markdown_to_docx) reads it: options from the front matter
/// win, `values` win over the front matter, required fields must have a value unless
/// `allow_missing`, `first_h1` applies, then the typography. The Word settings of the
/// variant (`layout`, `body`, `styles`…) do not apply.
pub fn theme_input(
    markdown: &str,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
) -> Result<Output<ThemeInput>, Error> {
    let read = read_document(markdown, package, values, allow_missing, |fm| {
        theme_profile(package, fm)
    })?;
    theme_document(read, package)
}

/// [`theme_input`] on a document [`prepare_markdown`](crate::prepare_markdown) parsed,
/// with the same variant `package`: the result is the same, without parsing the Markdown
/// again.
pub fn theme_input_prepared(
    prepared: &PreparedMarkdown,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
) -> Result<Output<ThemeInput>, Error> {
    let read = read_prepared(prepared, package, values, allow_missing, |fm| {
        theme_profile(package, fm)
    })?;
    theme_document(read, package)
}

/// The theme input of a document read for the variant `package` ([`theme_input`]).
fn theme_document(
    read: Output<Document>,
    package: &ProfilePackage,
) -> Result<Output<ThemeInput>, Error> {
    let Output {
        value: document,
        mut warnings,
    } = read;
    for warning in &mut warnings {
        theme_wording(warning);
    }
    let Document {
        front_matter: mut fm,
        profile,
        mut blocks,
        fields: resolved,
        typographer,
        version,
        ..
    } = document;
    // The theme shows the version the Word document shows (FMT-10).
    fm.version = version;
    if fm.toc == Some(true) && !has_toc(&blocks) {
        blocks.insert(0, Block::Toc);
    }
    let slugs = slugs(&blocks);
    if let Some(typographer) = &typographer {
        typographer.apply(&mut blocks);
    }
    let fields = resolved
        .into_iter()
        .filter(|field| !field.text.trim().is_empty())
        .map(|field| ThemeField {
            label: profile.fields[&field.key].label.clone(),
            key: field.key,
            text: field.text,
        })
        .collect();
    Ok(Output {
        value: ThemeInput {
            fields,
            blocks,
            slugs,
            mermaid: diagram::enabled(&profile.options),
            organization: fm
                .text("organization", &profile)
                .or_else(|| package.organization.clone()),
            front_matter: fm,
        },
        warnings,
    })
}

/// A refused formula's warning in the words of a theme output, which has no Word
/// equation (MTH-02); any other warning stays as it is.
fn theme_wording(warning: &mut Warning) {
    if warning.text.key() != "MTH-02.refused" {
        return;
    }
    let formula = warning.text.arg("formula").unwrap_or_default().to_owned();
    let location = warning.location.take();
    *warning = Warning::new(message::mth_02_refused_theme(formula));
    warning.location = location;
}

/// The profile a theme output reads the document with: the document's options win, and
/// each field has a place, since a theme shows every field by its label rather than in a
/// template (V4-D12), the values of a field with several values joined with `, `. Without
/// fields, the front matter's own keys stand in. The theme's own typography, when the
/// language unlinked it, replaces the variant's (4.2).
fn theme_profile(package: &ProfilePackage, fm: &FrontMatter) -> Profile {
    let profile = &package.profile;
    let mut fields = profile.fields.clone();
    if fields.is_empty() {
        fields = FRONT_MATTER_FIELDS
            .iter()
            .map(|key| ((*key).to_owned(), Field::default()))
            .collect();
    }
    for (key, field) in &mut fields {
        if field.target.is_none() {
            field.target = Some(Target::Property(key.clone()));
        }
        // A theme shows the values of a field on one line (TPL-41).
        field.join = Some(Join::Comma);
    }
    Profile {
        options: profile.options.with_overrides(&fm.formwork),
        fields,
        typography: package
            .theme
            .as_ref()
            .and_then(|theme| theme.typography.clone())
            .unwrap_or_else(|| profile.typography.clone()),
        ..profile.clone()
    }
}

/// The unique GitHub slug of each heading of `blocks`, in document order.
fn slugs(blocks: &[Block]) -> Vec<String> {
    let mut slugger = Slugger::default();
    let mut slugs = Vec::new();
    visit_blocks(blocks, &mut |block| {
        if let Block::Heading { content, .. } = block {
            slugs.push(slugger.slug(&plain_text(content)));
        }
    });
    slugs
}

pub mod look;
pub mod words;

/// A table laid out on its grid: a pipe table, or an HTML table with merged cells (TBL-09).
#[derive(Debug, Clone, PartialEq)]
pub struct TableGrid {
    /// Rows, top to bottom; each holds the cells that start in it, left to right.
    pub rows: Vec<Vec<GridCell>>,
    /// Number of leading header rows (TBL-07).
    pub header_rows: usize,
    /// Number of columns.
    pub columns: usize,
}

/// One cell of a [`TableGrid`].
#[derive(Debug, Clone, PartialEq)]
pub struct GridCell {
    /// Its content; line breaks separate its paragraphs (TBL-02).
    pub content: Vec<Inline>,
    /// Its alignment (TBL-05).
    pub align: Alignment,
    /// Rows it spans, at least 1.
    pub rows: usize,
    /// Columns it spans, at least 1.
    pub columns: usize,
}

/// The table `block` holds: a [`Block::Table`], or a [`Block::Html`] that holds only a
/// table, with the warnings of what its HTML lost (HTM-01). `None` for any other block.
pub fn table_grid(block: &Block) -> Option<Output<TableGrid>> {
    let (table, warnings) = match block {
        Block::Table(table) => (HtmlTable::from(table), Vec::new()),
        Block::Html(html) => {
            let Parsed {
                table, warnings, ..
            } = html_only_table(html)?;
            (table, warnings)
        }
        _ => return None,
    };
    Some(Output {
        value: grid_of(table),
        warnings: warnings.into_iter().map(Warning::new).collect(),
    })
}

fn grid_of(mut table: HtmlTable) -> TableGrid {
    let columns = table.layout().first().map_or(1, Vec::len).max(1);
    TableGrid {
        header_rows: table.header_rows,
        columns,
        rows: table
            .rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|cell| GridCell {
                        content: cell.content,
                        align: cell.align,
                        rows: cell.rows,
                        columns: cell.columns,
                    })
                    .collect()
            })
            .collect(),
    }
}

/// The text a [`Block::Html`] that is no table shows, one line per paragraph, as the
/// DOCX path writes it (HTM-01).
pub fn html_lines(html: &str) -> Vec<String> {
    crate::write::html_text(html)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `blocks` hold a `<!-- toc -->` marker, also in quotes, alerts and list items.
pub fn has_toc(blocks: &[Block]) -> bool {
    blocks.iter().any(|block| match block {
        Block::Toc => true,
        Block::Quote(content) | Block::Alert { content, .. } => has_toc(content),
        Block::List(list) => list.items.iter().any(|item| has_toc(&item.content)),
        _ => false,
    })
}

/// Whether an image or link address points to the network (IMG-08, SMP-02).
pub fn is_remote(url: &str) -> bool {
    crate::markdown::is_remote(url)
}

/// A picture ready for a theme output.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The file: PNG, JPEG, GIF or SVG.
    pub data: Vec<u8>,
    /// Its extension: `png`, `jpeg`, `gif` or `svg`.
    pub ext: &'static str,
    /// Native width in pixels at 96 DPI (IMG-02).
    pub width: f64,
    /// Native height in pixels at 96 DPI.
    pub height: f64,
}

/// Loads the local or `data:` image `src` of a Markdown file in `base_dir`, as the DOCX
/// path does: WebP, TIFF and BMP become PNG. An SVG is redrawn self-contained, its linked
/// pictures read from its folder and embedded and its text as outlines, so that a reader
/// that opens no file shows it whole; a linked picture that cannot be read is left out,
/// with a warning (IMG-04). A missing, unreadable or unsupported image gives `None` and
/// its warning (IMG-01, IMG-04, IMG-10). The caller handles remote images first
/// ([`is_remote`], SMP-02).
pub fn load_picture(src: &str, base_dir: &Path) -> Output<Option<Picture>> {
    let mut warnings = Vec::new();
    let picture = read_picture(src, base_dir, &mut warnings);
    Output {
        value: picture,
        warnings,
    }
}

/// The picture of [`load_picture`], its warnings pushed to `warnings`. An SVG is only
/// redrawn and measured, never rasterized: no theme output uses a PNG of it.
fn read_picture(src: &str, base_dir: &Path, warnings: &mut Vec<Warning>) -> Option<Picture> {
    let source = image::read_source(src, base_dir, warnings)?;
    if image::is_svg(&source.bytes, source.svg_hint) {
        let folder = source.file.as_deref().and_then(Path::parent);
        let redrawn = self_contained(src, &source.bytes, folder.or(Some(base_dir)), warnings)?;
        return Some(Picture {
            data: redrawn.svg,
            ext: "svg",
            width: redrawn.width,
            height: redrawn.height,
        });
    }
    let picture = image::convert_or_warn(src, source.bytes, source.svg_hint, warnings)?;
    let (data, ext) = match picture.ext {
        "bmp" => (to_png(&picture.raster)?, "png"),
        ext => (picture.raster, ext),
    };
    Some(Picture {
        data,
        ext,
        width: picture.width,
        height: picture.height,
    })
}

/// The files of a theme part that both theme outputs use (theme API 1), read from the
/// package: the logo and the custom Typst and CSS.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeAssets {
    /// The logo, ready to show ([`theme_logo`]).
    pub logo: Option<Picture>,
    /// The custom Typst, run after the theme in the PDF, as the package holds it: the
    /// Typst writer checks that it is UTF-8, which the web page does not need.
    pub typst: Option<Vec<u8>>,
    /// The custom CSS, added after the theme's in the web page.
    pub css: Option<String>,
}

/// The logo and custom files the theme part of `package` names. A file the package lacks
/// is left out with an SMP-16 warning naming it, as is a logo that cannot be shown.
pub fn theme_assets(package: &ProfilePackage) -> Output<ThemeAssets> {
    let mut warnings = Vec::new();
    let Some(theme) = &package.theme else {
        return Output {
            value: ThemeAssets::default(),
            warnings,
        };
    };
    let custom = theme.custom.as_ref();
    let logo = named_file(package, theme.logo.as_ref(), &mut warnings);
    let typst = named_file(
        package,
        custom.and_then(|c| c.typst.as_ref()),
        &mut warnings,
    );
    let css = named_file(package, custom.and_then(|c| c.css.as_ref()), &mut warnings);
    let text = |file: Option<(&str, &[u8])>| {
        file.map(|(_, data)| String::from_utf8_lossy(data).into_owned())
    };
    let mut assets = ThemeAssets {
        logo: None,
        typst: typst.map(|(_, data)| data.to_vec()),
        css: text(css),
    };
    if let Some((path, data)) = logo {
        let read = theme_logo(path, data);
        warnings.extend(read.warnings);
        assets.logo = read.value;
    }
    Output {
        value: assets,
        warnings,
    }
}

/// The path and bytes of the theme file `file` of `package`; one it lacks adds an SMP-16
/// warning.
fn named_file<'a>(
    package: &'a ProfilePackage,
    file: Option<&'a ThemeFile>,
    warnings: &mut Vec<Warning>,
) -> Option<(&'a str, &'a [u8])> {
    let path = file?.as_str();
    let data = package.theme_files.get(path);
    if data.is_none() {
        warnings.push(Warning::new(message::smp_16_missing(
            &package.profile.id,
            path,
        )));
    }
    data.map(|data| (path, data.as_slice()))
}

/// The logo of a theme part, the package file `file` holding `data`, ready for a theme
/// output: an SVG, a PNG or a JPEG. An SVG is redrawn self-contained with no folder to
/// read from, so a picture it links to is left out with a warning (IMG-04). Any other
/// format, or a file that cannot be read whole, gives `None` and an SMP-16 warning.
pub fn theme_logo(file: &str, data: &[u8]) -> Output<Option<Picture>> {
    let mut warnings = Vec::new();
    let refused = |detail: &str| Warning::new(message::smp_16_logo(file, detail.to_owned()));
    let picture = if image::is_svg(data, false) {
        match image::self_contained_svg(file, data, None) {
            Ok(redrawn) => {
                if redrawn.dropped {
                    warnings.push(Warning::new(message::img_04_svg_link(file)));
                }
                Some(Picture {
                    data: redrawn.svg,
                    ext: "svg",
                    width: redrawn.width,
                    height: redrawn.height,
                })
            }
            Err(_) => {
                warnings.push(refused("it cannot be read as a picture"));
                None
            }
        }
    } else {
        // The header gives the size: a broken body is not decoded here.
        match image::convert(file, data.to_vec(), false) {
            Ok(picture) if matches!(picture.ext, "png" | "jpeg") => Some(Picture {
                data: picture.raster,
                ext: picture.ext,
                width: picture.width,
                height: picture.height,
            }),
            Ok(_) => {
                warnings.push(refused("it is not SVG, PNG or JPEG"));
                None
            }
            Err(_) => {
                warnings.push(refused("it cannot be read as a picture"));
                None
            }
        }
    };
    Output {
        value: picture,
        warnings,
    }
}

/// The SVG of the image `src` redrawn self-contained and measured, with the IMG-04
/// warning of a linked picture left out, or of an SVG that cannot be redrawn (then `None`).
fn self_contained(
    src: &str,
    svg: &[u8],
    resources: Option<&Path>,
    warnings: &mut Vec<Warning>,
) -> Option<image::Redrawn> {
    match image::self_contained_svg(src, svg, resources) {
        Ok(redrawn) => {
            if redrawn.dropped {
                warnings.push(Warning::new(message::img_04_svg_link(src)));
            }
            Some(redrawn)
        }
        Err(text) => {
            warnings.push(Warning::new(text));
            None
        }
    }
}

/// A BMP as PNG, which every theme output reads.
fn to_png(bmp: &[u8]) -> Option<Vec<u8>> {
    let decoded = ::image::load_from_memory(bmp).ok()?;
    let mut png = Vec::new();
    decoded
        .write_to(&mut Cursor::new(&mut png), ::image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

/// A Mermaid diagram of a theme output.
#[derive(Debug, Clone, PartialEq)]
pub enum Diagram {
    /// Drawn: the SVG, its native size in pixels, its alt text and title (MER-01).
    Drawn {
        /// The SVG.
        svg: Vec<u8>,
        /// Native width in pixels at 96 DPI.
        width: f64,
        /// Native height in pixels at 96 DPI.
        height: f64,
        /// Alt text, in the variant's language.
        alt: String,
        /// The diagram's `accTitle`.
        title: Option<String>,
    },
    /// Not drawn: the fence stays a code block, with its warning (MER-02).
    Refused,
}

/// The font the diagrams of a theme output use: the Word template's body font when the
/// variant has a template, as in its DOCX, so that a caller drawing both outputs draws
/// each diagram once (MER-03); else the bundled font, as outlines.
fn diagram_font(package: &ProfilePackage) -> Result<Output<DiagramFont>, Error> {
    let Some(template) = &package.template else {
        return Ok(Output {
            value: diagram::outlined(),
            warnings: Vec::new(),
        });
    };
    let mut docx = Package::open(template)?;
    ensure_styles_part(&mut docx, &package.profile)?;
    diagram::font(&docx, &package.profile)
}

/// Draws the Mermaid fences of `blocks` with one call to `renderer`, their text in the
/// font of the variant `package`'s diagrams: its Word template's body font, as in its
/// DOCX, so that a caller drawing both outputs draws each diagram once, else the bundled
/// font (MER-03). Each source maps to its diagram, its SVG redrawn self-contained with
/// its text as outlines; each refusal, and each note of the renderer, gives its warning,
/// numbered in document order (MER-02). The alt text is in the variant's language.
pub fn draw_diagrams(
    blocks: &[Block],
    renderer: &dyn DiagramRenderer,
    package: &ProfilePackage,
) -> Result<Output<HashMap<String, Diagram>>, Error> {
    let sources = diagram::sources(blocks);
    if sources.is_empty() {
        return Ok(Output {
            value: HashMap::new(),
            warnings: Vec::new(),
        });
    }
    let Output {
        value: font,
        mut warnings,
    } = diagram_font(package)?;
    let lang = &package.lang;
    let drawn = diagram::draw(&sources, renderer, &font);
    let mut diagrams = HashMap::new();
    for (index, source) in sources.iter().enumerate() {
        // A source repeated in the document is drawn, and warned about, once.
        if diagrams.contains_key(*source) {
            continue;
        }
        let number = index + 1;
        let result = &drawn[*source];
        let warn = |text: Text, warnings: &mut Vec<Warning>| warnings.push(Warning::new(text));
        let diagram = match result {
            DiagramResult::Refused(reason) => {
                warn(diagram::refusal(number, source, reason), &mut warnings);
                Diagram::Refused
            }
            DiagramResult::Svg { svg, notes } => {
                for note in notes {
                    warn(diagram::note(number, source, note), &mut warnings);
                }
                match image::self_contained_svg(source, svg, None) {
                    Ok(redrawn) => {
                        let (alt, title) = diagram::alt_and_title(source, lang);
                        Diagram::Drawn {
                            svg: redrawn.svg,
                            width: redrawn.width,
                            height: redrawn.height,
                            alt,
                            title,
                        }
                    }
                    Err(text) => {
                        warn(
                            diagram::refusal(number, source, &text.render(Language::En)),
                            &mut warnings,
                        );
                        Diagram::Refused
                    }
                }
            }
        };
        diagrams.insert((*source).to_owned(), diagram);
    }
    Ok(Output {
        value: diagrams,
        warnings,
    })
}

/// A formula as a Typst equation, `$` signs included, for the theme PDF; `display` for
/// a block. `None` when it is refused: the writer keeps its LaTeX as code. Reading the
/// document already warned about it ([`theme_input`], MTH-02); no character of the
/// formula can become Typst code.
pub fn typst_formula(latex: &str, display: bool) -> Option<String> {
    math::to_typst(latex, display_of(display))
}

/// A formula as a MathML Core `<math>` element, for the web page; `display` for a block.
/// `None` when it is refused: the writer keeps its LaTeX as code. Reading the document
/// already warned about it ([`theme_input`], MTH-02); all its text is escaped.
pub fn mathml_formula(latex: &str, display: bool) -> Option<String> {
    math::to_mathml(latex, display_of(display))
}

/// Where a formula sits: a display block when `display`, else inline.
fn display_of(display: bool) -> Display {
    if display {
        Display::Block
    } else {
        Display::Inline
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20"/></svg>"#;

    /// A PNG or GIF of 3 × 2 pixels.
    fn raster(format: ::image::ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        ::image::RgbaImage::new(3, 2)
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    fn keys(warnings: &[Warning]) -> Vec<&'static str> {
        warnings.iter().map(|w| w.text.key()).collect()
    }

    #[test]
    fn img_04_a_theme_svg_keeps_its_native_size_without_a_raster() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.svg"), SVG).unwrap();
        let loaded = load_picture("a.svg", dir.path());
        let picture = loaded.value.expect("a picture");
        assert_eq!(
            (picture.ext, picture.width, picture.height),
            ("svg", 40.0, 20.0)
        );
        assert!(String::from_utf8(picture.data).unwrap().contains("<svg"));
        assert!(loaded.warnings.is_empty());

        std::fs::write(dir.path().join("b.svg"), "<svg").unwrap();
        let broken = load_picture("b.svg", dir.path());
        assert!(broken.value.is_none());
        assert_eq!(keys(&broken.warnings), ["IMG-04.invalid-svg"]);
        let missing = load_picture("c.svg", dir.path());
        assert!(missing.value.is_none());
        assert_eq!(keys(&missing.warnings), ["IMG-01.not-found"]);
    }

    #[test]
    fn img_04_a_theme_logo_is_an_svg_png_or_jpeg() {
        let svg = theme_logo("logo.svg", SVG.as_bytes());
        let logo = svg.value.expect("an SVG logo");
        assert_eq!((logo.ext, logo.width, logo.height), ("svg", 40.0, 20.0));
        assert!(svg.warnings.is_empty());

        let png = theme_logo("logo.png", &raster(::image::ImageFormat::Png));
        let logo = png.value.expect("a PNG logo");
        assert_eq!((logo.ext, logo.width, logo.height), ("png", 3.0, 2.0));

        let gif = theme_logo("logo.gif", &raster(::image::ImageFormat::Gif));
        assert!(gif.value.is_none());
        assert_eq!(keys(&gif.warnings), ["SMP-16.logo"]);
        let junk = theme_logo("logo.svg", b"<svg");
        assert!(junk.value.is_none());
        assert_eq!(keys(&junk.warnings), ["SMP-16.logo"]);
    }
}
