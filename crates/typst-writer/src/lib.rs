//! Formwork's document model to Typst markup, for the PDF of a theme (V4-D10, SPEC §11).
//!
//! [`write`] turns a Markdown document into a [`TypstJob`]: the main source, the built-in
//! look ([`LOOK`]) and the pictures it reads. Every text the user wrote is escaped, so
//! none becomes Typst code. This crate has no Typst dependency: a [`TypstCompiler`] (the
//! `formwork` CLI, through its helper) compiles the job.

use std::path::Path;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::theme::{Theme, TocShow};
use formwork_core::{Error, Output, ProfilePackage, Warning, message};
use formwork_docx::PreparedMarkdown;
use formwork_docx::model::Block;
use formwork_docx::theme::look::{self, Front, Look};
use formwork_docx::theme::words::Words;
use formwork_docx::theme::{
    ThemeAssets, ThemeInput, has_toc, theme_assets, theme_input, theme_input_prepared,
};
use settings::{Slots, document_settings, fonts, iso_date, shown_words};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

mod body;
mod markup;
mod settings;

pub use settings::cjk_families;

/// The theme base: the `fw-*` functions the markup calls, in the look of `paper` (theme
/// API 1, draft).
pub const LOOK: &str = include_str!("formwork.typ");

/// The path of [`LOOK`] among the files of a job.
pub const LOOK_FILE: &str = "formwork.typ";

/// The path of the theme file among the files of a job: the base theme's Typst, which
/// imports [`LOOK`] and redefines what it styles its own way.
pub const THEME_FILE: &str = "theme.typ";

/// The path of the profile's custom Typst among the files of a job (theme API 1): the
/// main source imports it after [`THEME_FILE`], so that its definitions win.
pub const CUSTOM_FILE: &str = "custom.typ";

/// The name of the profile's logo among the files of a job, before its extension.
const LOGO_NAME: &str = "logo";

/// The code theme of the themes whose code blocks are dark, its colours filled from the
/// manifest ([`look::CodeColours`]).
const CODE_DARK: (&str, &str) = (
    "code-dark.tmTheme",
    include_str!("themes/code-dark.tmTheme"),
);

/// The Typst file of each built-in theme, by id.
const THEMES: [(&str, &str); 7] = [
    ("paper", include_str!("themes/paper.typ")),
    ("article", include_str!("themes/article.typ")),
    ("report", include_str!("themes/report.typ")),
    ("memo", include_str!("themes/memo.typ")),
    ("spec", include_str!("themes/spec.typ")),
    ("docs", include_str!("themes/docs.typ")),
    ("handout", include_str!("themes/handout.typ")),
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
    /// The document's language tag, e.g. `ja` or `zh-TW`: it picks the installed face
    /// for Chinese, Japanese or Korean text the shipped fonts lack (SMP-08).
    pub lang: String,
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
    /// The warnings the theme raised, by key: the values of its `<fw-warning>` metadata,
    /// such as `sidenotes-at-end` (SMP-13).
    pub notices: Vec<String>,
}

/// Compiles a [`TypstJob`]: the Typst engine, or the CLI helper that runs it.
pub trait TypstCompiler {
    /// Compiles `job` into `render`, or says why it could not, in English.
    fn compile(&self, job: &TypstJob, render: Render) -> Result<Rendered, String>;
}

/// The Typst job of the Markdown document `markdown`, for the variant `package` and its
/// theme part. Its text is read as for a DOCX ([`theme_input`]); local pictures are read
/// from `base_dir`, and `diagrams` draws the Mermaid diagrams. Each element the PDF
/// cannot show gives a warning: a comment (SMP-01), a remote picture (SMP-02), a theme
/// file the profile lacks or a logo that cannot be shown (SMP-16).
///
/// The job holds the profile's logo, its custom Typst as [`CUSTOM_FILE`], imported after
/// the theme, and the files the theme names (logo, custom Typst and CSS) under their own
/// paths, so that the custom Typst can read them as bytes; no other file of the package.
/// A custom Typst that is not UTF-8 fails with [`Error::Usage`].
pub fn write(
    markdown: &str,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<TypstJob>, Error> {
    let input = theme_input(markdown, package, values, allow_missing)?;
    write_input(input, base_dir, package, diagrams)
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
) -> Result<Output<TypstJob>, Error> {
    let input = theme_input_prepared(prepared, package, values, allow_missing)?;
    write_input(input, base_dir, package, diagrams)
}

/// The Typst job of a document read for the variant `package` ([`write`]).
fn write_input(
    input: Output<ThemeInput>,
    base_dir: &Path,
    package: &ProfilePackage,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<TypstJob>, Error> {
    let Output {
        value: mut input,
        mut warnings,
    } = input;
    let theme = package.theme.clone().unwrap_or_default();
    let look = Look::of(&theme);
    warnings.extend(look.warnings(false));
    let assets = theme_assets(package);
    warnings.extend(assets.warnings);
    let assets = assets.value;
    let custom = custom_typst(&assets, &theme)?;
    match look.toc_show {
        TocShow::Auto => hoist_toc(&mut input.blocks),
        TocShow::Always if !has_toc(&input.blocks) => {
            input.blocks.insert(0, Block::Toc);
        }
        TocShow::Always => hoist_toc(&mut input.blocks),
        TocShow::Never => remove_toc(&mut input.blocks),
    }
    let (tag, lang) = look::language(&input, package);
    let body = body::write(&input, base_dir, package, diagrams)?;
    warnings.extend(body.warnings);
    let body = body.value;
    let (fonts, requests) = fonts(&look, &tag);
    let mut main = format!("#import {}: *\n", markup::string(THEME_FILE));
    if custom.is_some() {
        main += &format!("#import {}: *\n", markup::string(CUSTOM_FILE));
    }
    main += "\n";
    main += "#show: fw-document.with((\n";
    main += &format!("  lang: {},\n", markup::string(&lang));
    let words = Words::of(&theme, package, &lang);
    let front = Front::of(&input, look.manifest, &words);
    warnings.extend(front.warnings.iter().cloned());
    let texts = look.texts(&input, &package.profile, &lang);
    warnings.extend(texts.warnings);
    let texts = texts.value;
    let slots = Slots::of(&input, &texts);
    warnings.extend(slots.warnings);
    let slots = slots.value;
    let logo = assets.logo.as_ref().map(|logo| {
        let path = format!("{LOGO_NAME}.{}", logo.ext);
        let alt = input.organization.as_deref().unwrap_or("Logo");
        (path, alt)
    });
    for word in shown_words(&input, &front, &look, &body) {
        words.text(word);
    }
    warnings.extend(words.warning());
    main += &document_settings(&front, &look, &texts, &slots, &words);
    main += &format!(
        "  logo: {},\n",
        logo.as_ref().map_or_else(
            || "none".to_owned(),
            |(path, alt)| format!(
                "(path: {}, alt: {})",
                markup::string(path),
                markup::string(alt)
            )
        )
    );
    main += &format!("  fonts: {fonts},\n");
    main += "))\n\n";
    main += &body.markup;
    if let Some(closing) = &slots.closing {
        main += &format!("#fw-closing[{closing}]\n");
    }
    let mut files = theme_files(&look);
    files.extend(body.files);
    if let (Some(picture), Some((path, _))) = (&assets.logo, &logo) {
        files.push((path.clone(), picture.data.clone()));
    }
    if let Some(typst) = custom {
        files.push((CUSTOM_FILE.to_owned(), typst.into_bytes()));
    }
    // The files the theme names, which the custom Typst may read as bytes: the engine
    // runs no source but the look, the theme and [`CUSTOM_FILE`].
    for file in theme.files() {
        if let Some(data) = package.theme_files.get(file.as_str()) {
            files.push((file.as_str().to_owned(), data.clone()));
        }
    }
    Ok(Output {
        value: TypstJob {
            main,
            files,
            fonts: requests,
            date: input.front_matter.date.as_deref().and_then(iso_date),
            lang: tag,
        },
        warnings,
    })
}

/// The custom Typst of `theme`, a source: one that is not UTF-8 is an error.
fn custom_typst(assets: &ThemeAssets, theme: &Theme) -> Result<Option<String>, Error> {
    let file = theme.custom.as_ref().and_then(|c| c.typst.as_ref());
    match (&assets.typst, file) {
        (Some(data), Some(file)) => String::from_utf8(data.clone())
            .map(Some)
            .map_err(|_| Error::Usage(message::usage_theme_not_utf8(file.as_str()))),
        _ => Ok(None),
    }
}

/// The built-in files of a job in the look `look`: the theme base, the theme and the code
/// theme of a theme whose code blocks are dark.
fn theme_files(look: &Look) -> Vec<(String, Vec<u8>)> {
    let theme_file = THEMES
        .iter()
        .find(|(id, _)| *id == look.manifest.id)
        .map_or(THEMES[0].1, |(_, typst)| typst);
    let mut files = vec![
        (LOOK_FILE.to_owned(), LOOK.as_bytes().to_vec()),
        (THEME_FILE.to_owned(), theme_file.as_bytes().to_vec()),
    ];
    if let Some(colours) = look.manifest.dark_code {
        let code_theme = CODE_DARK
            .1
            .replace("{background}", colours.background)
            .replace("{text}", colours.text)
            .replace("{label}", colours.label);
        files.push((CODE_DARK.0.to_owned(), code_theme.into_bytes()));
    }
    files
}

/// The longest text of Typst that Formwork passes on in a warning or an error.
const MAX_TYPST_TEXT: usize = 200;

/// What every Typst warning and error of a job with custom Typst starts with (SMP-18):
/// that Typst may then show text the profile wrote, wherever it places it.
pub const CUSTOM_TYPST: &str = "with the profile's custom Typst (theme/)";

/// Whether `job` holds the profile's custom Typst ([`CUSTOM_FILE`]).
pub fn has_custom_typst(job: &TypstJob) -> bool {
    job.files.iter().any(|(path, _)| path == CUSTOM_FILE)
}

/// The warnings of a compilation of `job`: each font the theme names that was not found
/// (SMP-03), the characters no font covers (SMP-08), Typst's own warnings, made
/// [`neutral`] and labelled [`CUSTOM_TYPST`] when the job has custom Typst (SMP-09), and
/// the theme's own (SMP-13). A notice key Formwork does not
/// know, which only a profile's custom Typst can raise, gives one fixed warning that never
/// shows its text (SMP-18).
pub fn compile_warnings(job: &TypstJob, rendered: &Rendered) -> Vec<Warning> {
    let fonts = job
        .fonts
        .iter()
        .filter(|request| rendered.missing_fonts.contains(&request.family))
        .map(|request| message::smp_03_font(&request.family, &request.fallback));
    let scripts = (!rendered.uncovered.is_empty())
        .then(|| message::smp_08_script(rendered.uncovered.join(", ")));
    let custom = has_custom_typst(job);
    let typst = rendered.warnings.iter().map(|warning| {
        let text = neutral(warning);
        message::smp_09_typst(match custom {
            true => format!("{CUSTOM_TYPST}: {text}"),
            false => text,
        })
    });
    let known = rendered
        .notices
        .iter()
        .filter(|key| key.as_str() == "sidenotes-at-end")
        .map(|_| message::smp_13_sidenotes());
    let unknown = rendered
        .notices
        .iter()
        .any(|key| key.as_str() != "sidenotes-at-end")
        .then(message::smp_18_unknown_notice);
    fonts
        .chain(scripts)
        .chain(typst)
        .chain(known)
        .chain(unknown)
        .map(Warning::new)
        .collect()
}

/// `text` from Typst as Formwork passes it on (SMP-18): in NFKC form, on one line, with
/// no invisible formatting character (bidi overrides, zero-width characters) nor
/// combining mark, at most
/// [`MAX_TYPST_TEXT`] characters, and with whatever looks like a Formwork warning ID
/// taken out (`SMP-01`, in any script's capitals, with any dash), since a profile's custom
/// Typst may put any text into a Typst message.
pub fn neutral(text: &str) -> String {
    let chars: Vec<char> = text
        .nfkc()
        .filter(|c| !is_format(*c) && !is_combining_mark(*c))
        .map(
            |c| match c.is_control() || c == '\u{2028}' || c == '\u{2029}' {
                true => ' ',
                false => c,
            },
        )
        .collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        match id_at(&chars, i) {
            Some(end) => {
                out.push_str("[…]");
                i = end;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    match out.char_indices().nth(MAX_TYPST_TEXT) {
        Some((end, _)) => format!("{}…", &out[..end]),
        None => out,
    }
}

/// The end of the warning-ID-shaped text that starts at `i` in `chars`, if any: three
/// capitals of any script, a dash, `_` or `~` with spaces around it or not, then two
/// digits (or `O` and `l` standing for them), alone as a word.
fn id_at(chars: &[char], i: usize) -> Option<usize> {
    let word_edge = |c: Option<&char>| c.is_none_or(|c| !c.is_alphanumeric());
    if i > 0 && !word_edge(chars.get(i - 1)) {
        return None;
    }
    let letters = chars.get(i..i + 3)?;
    if !letters.iter().all(|c| c.is_uppercase()) {
        return None;
    }
    let spaces = |mut at: usize| {
        while chars.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        at
    };
    let separator = spaces(i + 3);
    if !chars
        .get(separator)
        .is_some_and(|c| is_dash(*c) || matches!(c, '_' | '~'))
    {
        return None;
    }
    let at = spaces(separator + 1);
    let digits = chars.get(at..at + 2)?;
    let digit = |c: &char| c.is_numeric() || matches!(c, 'O' | 'l');
    (digits.iter().all(digit) && word_edge(chars.get(at + 2))).then_some(at + 2)
}

/// Whether `c` is a dash (Unicode `Pd`) or the minus sign.
fn is_dash(c: char) -> bool {
    matches!(
        c,
        '-' | '\u{058A}' | '\u{05BE}' | '\u{1400}' | '\u{1806}' | '\u{2010}'
            ..='\u{2015}'
                | '\u{2212}'
                | '\u{2E17}'
                | '\u{2E1A}'
                | '\u{2E3A}'
                | '\u{2E3B}'
                | '\u{2E40}'
                | '\u{301C}'
                | '\u{3030}'
                | '\u{30A0}'
                | '\u{FE31}'
                | '\u{FE32}'
                | '\u{FE58}'
                | '\u{FE63}'
                | '\u{FF0D}'
    )
}

/// Whether `c` is an invisible formatting character (Unicode `Cf`): bidi controls,
/// zero-width characters, the soft hyphen, tags.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{0600}'..='\u{0605}'
            | '\u{061C}'
            | '\u{06DD}'
            | '\u{070F}'
            | '\u{0890}'..='\u{0891}'
            | '\u{08E2}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{110BD}'
            | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

/// Removes every `<!-- toc -->` marker of `blocks`, also in quotes, alerts and list items.
fn remove_toc(blocks: &mut Vec<Block>) {
    blocks.retain(|block| *block != Block::Toc);
    blocks.iter_mut().for_each(remove_nested_toc);
}

/// Removes the `<!-- toc -->` markers that `block` holds.
fn remove_nested_toc(block: &mut Block) {
    match block {
        Block::Quote(content) | Block::Alert { content, .. } => remove_toc(content),
        Block::List(list) => {
            for item in &mut list.items {
                remove_toc(&mut item.content);
            }
        }
        _ => {}
    }
}

/// Moves each `<!-- toc -->` marker that a quote, an alert or a list holds right before
/// the top-level block that holds it: a theme's contents may start a page, which no
/// container allows. A quote left empty goes.
fn hoist_toc(blocks: &mut Vec<Block>) {
    let mut placed = Vec::with_capacity(blocks.len());
    for mut block in std::mem::take(blocks) {
        if block != Block::Toc && has_toc(std::slice::from_ref(&block)) {
            remove_nested_toc(&mut block);
            placed.push(Block::Toc);
            if block == Block::Quote(Vec::new()) {
                continue;
            }
        }
        placed.push(block);
    }
    *blocks = placed;
}

#[cfg(test)]
mod tests;
