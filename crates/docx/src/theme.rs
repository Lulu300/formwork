//! What the theme writers (the Typst PDF, the web page) take from a Markdown document
//! (SPEC §6.1, V4-D12): the front matter, the fields, the typography, the formulas, the
//! tables, the pictures and the diagrams of a DOCX conversion, without a Word template.
//! Each function reuses the DOCX path, so that a document reads the same in every output.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::Path;

use formwork_core::diagram::{DiagramRenderer, DiagramResult};
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message::{self, Language, Text};
use formwork_core::profile::{Field, Target};
use formwork_core::{Error, Output, Profile, ProfilePackage, Warning};
use percent_encoding::percent_decode_str;

use crate::html_table::{HtmlTable, Parsed};
use crate::markdown::{parse_with_math, to_file_lines};
use crate::math::Display;
use crate::model::{Alignment, Block, Inline};
use crate::template::convert::{first_h1, formula_fields, typeset_fields};
use crate::typography::Typographer;
use crate::write::slug::Slugger;
use crate::write::{html_only_table, image, plain_text, visit_blocks};
use crate::{diagram, math};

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

impl ThemeInput {
    /// The index in [`ThemeInput::slugs`] of the heading a `#slug` link names, as written
    /// or percent-encoded (LNK-01).
    pub fn heading_of(&self, slug: &str) -> Option<usize> {
        let decoded = percent_decode_str(slug).decode_utf8_lossy();
        self.slugs
            .iter()
            .position(|known| known == slug || *known == decoded)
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
    let Output {
        value: (mut fm, source),
        mut warnings,
    } = front_matter::parse(markdown)?;
    let profile = &theme_profile(&package.profile, &fm);
    fm.apply_values(profile, values)?;
    let math = math::enabled(&profile.options);
    let Output {
        value: mut blocks,
        warnings: mut parse_warnings,
    } = parse_with_math(source, math);
    to_file_lines(&mut parse_warnings, markdown, source);
    warnings.extend(parse_warnings);
    let title_formulas = first_h1(&mut blocks, &mut fm, profile.options.first_h1);
    let mut resolved =
        front_matter::resolve_fields(profile, &fm, values, allow_missing, &package.lang)?;
    warnings.extend(resolved.warnings);
    if math {
        warnings.extend(formula_fields(profile, &resolved.value, &title_formulas));
    }
    if fm.toc == Some(true) && !blocks.contains(&Block::Toc) {
        blocks.insert(0, Block::Toc);
    }
    let slugs = slugs(&blocks);
    if let Some(rules) = profile.typography.rules(&package.lang) {
        let made = Typographer::new(rules, &package.lang);
        warnings.extend(made.warnings);
        let typographer = made.value.keep_code_tags(source);
        typeset_fields(&typographer, profile, &fm, &mut resolved.value);
        blocks = typographer.blocks(&blocks);
    }
    let fields = resolved
        .value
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
            front_matter: fm,
            fields,
            blocks,
            slugs,
            mermaid: diagram::enabled(&profile.options),
        },
        warnings,
    })
}

/// The profile a theme output reads the document with: the document's options win, and
/// each field has a place, since a theme shows every field by its label rather than in a
/// template (V4-D12). Without fields, the front matter's own keys stand in.
fn theme_profile(profile: &Profile, fm: &FrontMatter) -> Profile {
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
    }
    Profile {
        options: profile.options.with_overrides(&fm.formwork),
        fields,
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
/// path does: WebP, TIFF and BMP become PNG, an SVG stays SVG. A missing, unreadable or
/// unsupported image gives `None` and its warning (IMG-01, IMG-04, IMG-10). The caller
/// handles remote images first ([`is_remote`], SMP-02).
pub fn load_picture(src: &str, base_dir: &Path) -> Output<Option<Picture>> {
    let mut warnings = Vec::new();
    let picture = image::load(src, base_dir, &mut warnings).and_then(|picture| {
        let (data, ext) = match (picture.svg, picture.ext) {
            (Some(svg), _) => (svg, "svg"),
            (None, "bmp") => (to_png(&picture.raster)?, "png"),
            (None, ext) => (picture.raster, ext),
        };
        Some(Picture {
            data,
            ext,
            width: picture.width,
            height: picture.height,
        })
    });
    Output {
        value: picture,
        warnings,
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

/// Draws the Mermaid fences of `blocks` with one call to `renderer`, their text outlined
/// with the bundled font, since a theme output has no Word template font (MER-03). Each
/// source maps to its diagram; each refusal, and each note of the renderer, gives its
/// warning, numbered in document order (MER-02). `lang` is the variant's language, for
/// the alt text.
pub fn draw_diagrams(
    blocks: &[Block],
    renderer: &dyn DiagramRenderer,
    lang: &str,
) -> Output<HashMap<String, Diagram>> {
    let sources = diagram::sources(blocks);
    let mut warnings = Vec::new();
    if sources.is_empty() {
        return Output {
            value: HashMap::new(),
            warnings,
        };
    }
    let drawn = diagram::draw(&sources, renderer, &diagram::outlined());
    let mut diagrams = HashMap::new();
    let mut warned = HashSet::new();
    for (index, source) in sources.iter().enumerate() {
        let number = index + 1;
        let result = &drawn[*source];
        let warn = |text: Text, warnings: &mut Vec<Warning>| warnings.push(Warning::new(text));
        let diagram = match result {
            DiagramResult::Refused(reason) => {
                warn(diagram::refusal(number, source, reason), &mut warnings);
                Diagram::Refused
            }
            DiagramResult::Svg { svg, notes } => {
                if warned.insert(*source) {
                    for note in notes {
                        warn(diagram::note(number, source, note), &mut warnings);
                    }
                }
                match image::render_svg(source, svg.clone()) {
                    Ok(picture) => {
                        let (alt, title) = diagram::alt_and_title(source, lang);
                        Diagram::Drawn {
                            svg: svg.clone(),
                            width: picture.width,
                            height: picture.height,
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
    Output {
        value: diagrams,
        warnings,
    }
}

/// A formula as Typst math markup, for the theme PDF; `display` for a block (MTH-02).
/// `None` when it is refused: the writer keeps its LaTeX as code, with the MTH-02 warning
/// unless reading the Markdown already gave it, as for a formula Word refuses.
pub fn typst_formula(latex: &str, display: bool) -> Output<Option<String>> {
    let display = if display {
        Display::Block
    } else {
        Display::Inline
    };
    let typst = math::to_typst(latex, display);
    let warned = math::to_omml(latex, display).is_err();
    let warnings = match (&typst, warned) {
        (None, false) => vec![Warning::new(message::mth_02_refused(math::shown(latex)))],
        _ => Vec::new(),
    };
    Output {
        value: typst,
        warnings,
    }
}
