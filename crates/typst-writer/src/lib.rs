//! Formwork's document model to Typst markup, for the PDF of a theme (V4-D10, SPEC §11).
//!
//! [`write`] turns a Markdown document into a [`TypstJob`]: the main source, the built-in
//! look ([`LOOK`]) and the pictures it reads. Every text the user wrote is escaped, so
//! none becomes Typst code. This crate has no Typst dependency: a [`TypstCompiler`] (the
//! `formwork` CLI, through its helper) compiles the job.

mod body;
mod markup;

use std::path::Path;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::front_matter::FrontMatter;
use formwork_core::message;
use formwork_core::theme::{PageSize, Theme, TocShow};
use formwork_core::{Error, Output, Profile, ProfilePackage, Warning};
use formwork_docx::model::Block;
use formwork_docx::theme::look::{self, Word};
use formwork_docx::theme::{ThemeInput, theme_input};

/// The built-in look: the `fw-*` functions the markup calls (theme API 1, draft).
pub const LOOK: &str = include_str!("formwork.typ");

/// The path of [`LOOK`] among the files of a job.
pub const LOOK_FILE: &str = "formwork.typ";

/// The default look's fonts, all shipped with Formwork, by role ([`look`]).
const DEFAULT_FONTS: [(&str, &str); 4] = [
    ("text", look::TEXT_FONT),
    ("headings", look::TEXT_FONT),
    ("code", look::CODE_FONT),
    ("math", look::MATH_FONT),
];

/// What Typst compiles: the main source and the files it may read, nothing else.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TypstJob {
    /// The main source, `main.typ`.
    pub main: String,
    /// The other files, by path relative to the main source: the look, pictures, diagrams.
    pub files: Vec<(String, Vec<u8>)>,
    /// The fonts the theme names, each with the font used when it is missing (SMP-03).
    pub fonts: Vec<FontRequest>,
    /// The creation date the PDF records, `(year, month, day)`; none when unset, so that
    /// the same document always gives the same PDF.
    pub date: Option<(i32, u8, u8)>,
}

/// A font family a theme names, and the family used instead when it is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontRequest {
    /// The family the theme names.
    pub family: String,
    /// The base theme's family for the same role.
    pub fallback: String,
}

/// What a [`TypstCompiler`] makes of a job.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Render {
    /// A tagged PDF.
    Pdf,
    /// One PNG image per page, at most `pages` pages, at `ppi` pixels per inch.
    Png {
        /// Pixels per inch.
        ppi: f32,
        /// The most pages drawn, from the first.
        pages: usize,
    },
}

/// What a [`TypstCompiler`] made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rendered {
    /// The PDF, or one PNG image per page drawn.
    pub files: Vec<Vec<u8>>,
    /// The number of pages of the document.
    pub pages: usize,
    /// The families of [`TypstJob::fonts`] that were not found.
    pub missing_fonts: Vec<String>,
    /// What no font covers, which shows as boxes: script names, and characters of no
    /// particular script as they are or as `U+…` codes.
    pub uncovered: Vec<String>,
    /// Typst's own warnings, in English.
    pub warnings: Vec<String>,
}

/// Compiles a [`TypstJob`]: the Typst engine, or the CLI helper that runs it.
pub trait TypstCompiler {
    /// Compiles `job` into `render`, or says why it could not, in English.
    fn compile(&self, job: &TypstJob, render: Render) -> Result<Rendered, String>;
}

/// The Typst job of the Markdown document `markdown`, for the variant `package` and its
/// theme part. Its text is read as for a DOCX ([`theme_input`]); local pictures are read
/// from `base_dir`, and `diagrams` draws the Mermaid diagrams. Each element the PDF
/// cannot show gives a warning: a comment (SMP-01), a remote picture (SMP-02).
pub fn write(
    markdown: &str,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<TypstJob>, Error> {
    let Output {
        value: mut input,
        mut warnings,
    } = theme_input(markdown, package, values, allow_missing)?;
    let theme = package.theme.clone().unwrap_or_default();
    let toc = theme.toc.clone().unwrap_or_default();
    match toc.show.unwrap_or(TocShow::Auto) {
        TocShow::Auto => {}
        TocShow::Always if !input.blocks.contains(&Block::Toc) => {
            input.blocks.insert(0, Block::Toc);
        }
        TocShow::Always => {}
        TocShow::Never => input.blocks.retain(|block| *block != Block::Toc),
    }
    let lang = match primary_subtag(input.front_matter.lang.as_deref().unwrap_or(&package.lang)) {
        lang if lang == UNDETERMINED => "en".to_owned(),
        lang => lang,
    };
    let body = body::write(&input, base_dir, package, diagrams)?;
    warnings.extend(body.warnings);
    let body = body.value;
    let (fonts, requests) = fonts(&theme);
    let mut main = format!("#import {}: *\n\n", markup::string(LOOK_FILE));
    main += "#show: fw-document.with(\n";
    main += &format!("  lang: {},\n", markup::string(&lang));
    main += &document_settings(&input, &package.profile, &theme, &lang);
    main += &format!("  fonts: {fonts},\n");
    main += ")\n\n";
    main += &body.markup;
    let mut files = vec![(LOOK_FILE.to_owned(), LOOK.as_bytes().to_vec())];
    files.extend(body.files);
    Ok(Output {
        value: TypstJob {
            main,
            files,
            fonts: requests,
            date: input.front_matter.date.as_deref().and_then(iso_date),
        },
        warnings,
    })
}

/// The warnings of a compilation of `job`: each font the theme names that was not found
/// (SMP-03), the characters no font covers (SMP-08) and Typst's own warnings (SMP-09).
pub fn compile_warnings(job: &TypstJob, rendered: &Rendered) -> Vec<Warning> {
    let fonts = job
        .fonts
        .iter()
        .filter(|request| rendered.missing_fonts.contains(&request.family))
        .map(|request| message::smp_03_font(&request.family, &request.fallback));
    let scripts = (!rendered.uncovered.is_empty())
        .then(|| message::smp_08_script(rendered.uncovered.join(", ")));
    let typst = rendered.warnings.iter().map(message::smp_09_typst);
    fonts
        .chain(scripts)
        .chain(typst)
        .map(Warning::new)
        .collect()
}

/// The arguments of `fw-document` that come from the document and the theme.
fn document_settings(input: &ThemeInput, profile: &Profile, theme: &Theme, lang: &str) -> String {
    let fm = &input.front_matter;
    let content = |text: &str| format!("[{}]", markup::text(text));
    let title = input.field("title").or(fm.title.as_deref());
    let subtitle = input.field("subtitle").or(fm.subtitle.as_deref());
    let info: String = input
        .fields
        .iter()
        .filter(|field| field.key != "title" && field.key != "subtitle")
        .map(|field| {
            format!(
                "({}, {}), ",
                content(&field.shown_label(lang)),
                content(&field.text)
            )
        })
        .collect();
    let authors: String = fm
        .author
        .iter()
        .map(|author| format!("{}, ", markup::string(author)))
        .collect();
    let optional = |text: Option<&str>| text.map_or_else(|| "none".to_owned(), content);
    let filled = |pattern: &Option<String>| {
        pattern
            .as_deref()
            .map(|pattern| fill_tokens(pattern, fm, profile))
    };
    let accent = theme
        .accent
        .as_ref()
        .map_or(look::ACCENT, |accent| accent.as_str());
    let paper = match theme.page {
        Some(PageSize::Letter) => "us-letter",
        _ => "a4",
    };
    let depth = theme
        .toc
        .as_ref()
        .and_then(|toc| toc.depth)
        .map_or(look::TOC_DEPTH, |depth| depth.get());
    let mut settings = String::new();
    settings += &format!("  title: {},\n", optional(title));
    settings += &format!("  subtitle: {},\n", optional(subtitle));
    settings += &format!("  info: ({info}),\n");
    settings += &format!("  author: ({authors}),\n");
    settings += &format!("  accent: rgb({}),\n", markup::string(accent));
    settings += &format!("  paper: {},\n", markup::string(paper));
    settings += &format!("  numbering: {},\n", theme.numbering == Some(true));
    settings += &format!("  toc-depth: {depth},\n");
    settings += &format!("  strings: {},\n", strings(lang));
    settings += &format!("  alert-colors: {},\n", alert_colours());
    settings += &format!(
        "  header: {},\n",
        optional(filled(&theme.header).as_deref())
    );
    settings += &format!(
        "  footer: {},\n",
        optional(filled(&theme.footer).as_deref())
    );
    if theme.cover == Some(true) {
        settings += "  cover: true,\n";
    }
    settings
}

/// The words the look shows, in the document's language `lang`, as a Typst dictionary
/// keyed as `fw-string` asks: the alert kinds and `contents`.
fn strings(lang: &str) -> String {
    let mut words: Vec<(&str, Word)> = look::ALERTS
        .iter()
        .map(|kind| (look::alert_name(*kind), Word::Alert(*kind)))
        .collect();
    words.push(("contents", Word::Contents));
    let entries: String = words
        .into_iter()
        .map(|(key, word)| format!("{key}: {}, ", markup::string(word.text(lang))))
        .collect();
    format!("({entries})")
}

/// The colour of each alert kind, as a Typst dictionary.
fn alert_colours() -> String {
    let entries: String = look::ALERTS
        .iter()
        .map(|kind| {
            format!(
                "{}: rgb({}), ",
                look::alert_name(*kind),
                markup::string(look::alert_colour(*kind))
            )
        })
        .collect();
    format!("({entries})")
}

/// `pattern` with each `{key}` replaced by the document's value, empty when it has none,
/// as the header and footer of a theme show it.
fn fill_tokens(pattern: &str, fm: &FrontMatter, profile: &Profile) -> String {
    let mut filled = String::new();
    let mut rest = pattern;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((key, after)) = after.split_once('}') else {
            break;
        };
        filled.push_str(before);
        filled.push_str(&fm.text(key, profile).unwrap_or_default());
        rest = after;
    }
    filled.push_str(rest);
    filled
}

/// The `fonts` argument of `fw-document` and the fonts to check: each family the theme
/// names comes first, its role's default after it.
fn fonts(theme: &Theme) -> (String, Vec<FontRequest>) {
    let named = theme.fonts.clone().unwrap_or_default();
    let mut requests = Vec::new();
    let mut argument = String::from("(");
    for (role, default) in DEFAULT_FONTS {
        let asked = match role {
            "text" => named.text.as_deref(),
            "headings" => named.headings.as_deref(),
            "code" => named.code.as_deref(),
            _ => None,
        };
        let families = match asked.filter(|family| *family != default) {
            Some(family) => {
                if !requests.iter().any(|r: &FontRequest| r.family == family) {
                    requests.push(FontRequest {
                        family: family.to_owned(),
                        fallback: default.to_owned(),
                    });
                }
                format!("({}, {})", markup::string(family), markup::string(default))
            }
            None => format!("({},)", markup::string(default)),
        };
        argument += &format!("{role}: {families}, ");
    }
    argument.push(')');
    (argument, requests)
}

/// The date of an ISO `YYYY-MM-DD` text, if it is one.
fn iso_date(text: &str) -> Option<(i32, u8, u8)> {
    let mut parts = text.trim().splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month = parts
        .next()?
        .parse()
        .ok()
        .filter(|m| (1..=12).contains(m))?;
    let day = parts
        .next()?
        .parse()
        .ok()
        .filter(|d| (1..=31).contains(d))?;
    Some((year, month, day))
}
