//! Formwork's document model to Typst markup, for the PDF of a theme (V4-D10, SPEC §11).
//!
//! [`write`] turns a Markdown document into a [`TypstJob`]: the main source, the built-in
//! look ([`LOOK`]) and the pictures it reads. Every text the user wrote is escaped, so
//! none becomes Typst code. This crate has no Typst dependency: a [`TypstCompiler`] (the
//! `formwork` CLI, through its helper) compiles the job.

mod body;
mod markup;

use std::path::Path;

use crate::body::Body;
use formwork_core::diagram::DiagramRenderer;
use formwork_core::message;
use formwork_core::theme::{PageSize, Theme, TocShow};
use formwork_core::{Error, Output, ProfilePackage, Warning};
use formwork_docx::PreparedMarkdown;
use formwork_docx::model::{Block, Inline};
use formwork_docx::theme::look::{self, Front, Look, Role, ThemeTexts, Word};
use formwork_docx::theme::words::Words;
use formwork_docx::theme::{
    ThemeAssets, ThemeInput, has_toc, theme_assets, theme_input, theme_input_prepared,
};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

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

/// The markup of the theme text slots of a document, `None` for an empty one.
struct Slots {
    notice: Option<String>,
    cover_note: Option<String>,
    closing: Option<String>,
}

impl Slots {
    /// The slots of the theme `texts` in the document `input`.
    fn of(input: &ThemeInput, texts: &ThemeTexts) -> Output<Self> {
        let mut warnings = Vec::new();
        let mut slot = |paragraphs: &[Vec<Inline>]| {
            let markup = body::slot(input, paragraphs);
            warnings.extend(markup.warnings);
            markup.value
        };
        let slots = Self {
            notice: match texts.notice.is_empty() {
                true => None,
                false => slot(std::slice::from_ref(&texts.notice)),
            },
            cover_note: slot(&texts.cover_note),
            closing: slot(&texts.closing),
        };
        Output {
            value: slots,
            warnings,
        }
    }
}

/// The entries of the `fw-document` dictionary that come from the document and the
/// theme.
fn document_settings(
    front: &Front,
    look: &Look,
    texts: &ThemeTexts,
    slots: &Slots,
    words: &Words,
) -> String {
    let content = |text: &str| format!("[{}]", markup::text(text));
    let optional = |text: Option<&str>| text.map_or_else(|| "none".to_owned(), content);
    let array = |items: Vec<String>| match items.len() {
        0 => "()".to_owned(),
        _ => format!("({},)", items.join(", ")),
    };
    let info = front
        .info
        .iter()
        .map(|row| {
            let key = row.key.as_deref().map(markup::string);
            format!(
                "({}, {}, {})",
                key.unwrap_or_else(|| "none".to_owned()),
                content(&row.label),
                content(&row.value)
            )
        })
        .collect();
    let history = front
        .history
        .iter()
        .map(|row| array(row.iter().map(|cell| content(cell)).collect()))
        .collect();
    let authors = front.authors.iter().map(|a| markup::string(a)).collect();
    let paper = match look.page {
        PageSize::Letter => "us-letter",
        PageSize::A4 => "a4",
    };
    let mut settings = String::new();
    let mut set = |key: &str, value: String| settings += &format!("  {key}: {value},\n");
    set("title", optional(front.title.as_deref()));
    set("subtitle", optional(front.subtitle.as_deref()));
    set("organization", optional(front.organization.as_deref()));
    set("kind", optional(front.kind.as_deref()));
    set("info", array(info));
    set("authors", array(authors));
    set("date", optional(front.date.as_deref()));
    set("version", optional(front.version.as_deref()));
    let summary: Vec<String> = front.summary.iter().map(|p| markup::text(p)).collect();
    set(
        "summary",
        match summary.is_empty() {
            true => "none".to_owned(),
            false => format!("[{}]", summary.join("\n\n")),
        },
    );
    set("status", optional(front.status.as_deref()));
    set("history", array(history));
    set("draft", front.draft.to_string());
    set("accent", format!("rgb({})", markup::string(&look.accent)));
    set("paper", markup::string(paper));
    set("size", markup::points(look.manifest.size));
    set("numbering", look.numbering.to_string());
    set("cover", look.cover.to_string());
    set("toc-depth", look.toc_depth.to_string());
    set("header", optional(texts.header.as_deref()));
    set("footer", optional(texts.footer.as_deref()));
    let markup = |slot: &Option<String>| {
        slot.as_ref()
            .map_or_else(|| "none".to_owned(), |m| format!("[{m}]"))
    };
    set("notice", markup(&slots.notice));
    set("cover-note", markup(&slots.cover_note));
    set("strings", strings(words));
    set("alert-colors", alert_colours());
    set(
        "code-colors",
        look.manifest.dark_code.map_or_else(
            || "none".to_owned(),
            |colours| {
                format!(
                    "(background: rgb({}), text: rgb({}), label: rgb({}))",
                    markup::string(colours.background),
                    markup::string(colours.text),
                    markup::string(colours.label)
                )
            },
        ),
    );
    settings
}

/// The themes whose figure captions are numbered with the word "Figure" (their Typst
/// calls `fw-numbered-caption`).
const NUMBERED_CAPTIONS: [&str; 3] = ["article", "report", "spec"];

/// The themes whose footer reads "Page 3 of 4" (their Typst calls `fw-page-of`).
const PAGE_OF_THEMES: [&str; 1] = ["report"];

/// The words of the theme's own that this document shows, for SMP-19: "Page" and "of"
/// in a theme that writes them, the title of the contents, the title block's parts, the
/// alerts of the body (nested ones too) and, with a caption in a theme that numbers
/// them, "Figure".
fn shown_words(input: &ThemeInput, front: &Front, look: &Look, body: &Body) -> Vec<Word> {
    let mut shown = Vec::new();
    if PAGE_OF_THEMES.contains(&look.manifest.id) {
        shown.extend([Word::Page, Word::Of]);
    }
    let toc = look.toc_show == TocShow::Always
        || look.toc_show == TocShow::Auto && has_toc(&input.blocks);
    let parts = [
        (toc, Word::Contents),
        (front.draft, Word::Draft),
        (!front.summary.is_empty(), Word::Abstract),
        (!front.history.is_empty(), Word::History),
        (
            body.captions && NUMBERED_CAPTIONS.contains(&look.manifest.id),
            Word::Figure,
        ),
    ];
    shown.extend(
        parts
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, word)| word),
    );
    shown.extend(body.alerts.iter().map(|kind| Word::Alert(*kind)));
    shown
}

/// Every word the themes show, in the document's language, as a Typst dictionary keyed
/// as `fw-string` asks: the alert kinds, `contents`, `page`…
fn strings(words: &Words) -> String {
    let entries: String = Word::ALL
        .iter()
        .map(|word| {
            format!(
                "{}: {}, ",
                markup::string(word.key()),
                markup::string(&words.resolve(*word).0)
            )
        })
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

/// The `fonts` entry of the `fw-document` dictionary and the fonts to check: each family
/// the theme part names comes first, its base theme's family for that role after it, then,
/// but for formulas, the Chinese, Japanese or Korean families of the document's language
/// tag `lang` ([`cjk_families`]), so that Typst prefers them to any other installed face
/// the engine loads for those characters (SMP-08).
fn fonts(look: &Look, lang: &str) -> (String, Vec<FontRequest>) {
    let mut requests: Vec<FontRequest> = Vec::new();
    let mut argument = String::from("(");
    for role in Role::ALL {
        let (family, shipped) = look.family(role);
        let mut families = vec![family];
        if family != shipped {
            families.push(shipped);
            if !requests.iter().any(|r| r.family == family) {
                requests.push(FontRequest {
                    family: family.to_owned(),
                    fallback: shipped.to_owned(),
                });
            }
        }
        if role != Role::Math {
            families.extend(cjk_families(lang));
        }
        let list: Vec<String> = families.iter().map(|f| markup::string(f)).collect();
        argument += &format!("{}: ({},), ", role.name(), list.join(", "));
    }
    argument.push(')');
    (argument, requests)
}

/// The installed families that draw Chinese, Japanese or Korean in the way the language
/// tag `lang` asks, most wanted first: Han characters are drawn differently in each
/// (SMP-08). The script subtag wins over the region (`zh-Hans-HK` is simplified); `zh`
/// alone is simplified. Noto CJK (Linux and others) first, then macOS's and Windows'
/// families. None for any other language.
pub fn cjk_families(lang: &str) -> &'static [&'static str] {
    let lang = lang.to_ascii_lowercase().replace('_', "-");
    let subtags: Vec<&str> = lang.split('-').collect();
    let traditional = match (subtags.contains(&"hans"), subtags.contains(&"hant")) {
        (true, _) => false,
        (_, true) => true,
        _ => subtags.iter().any(|tag| matches!(*tag, "tw" | "hk" | "mo")),
    };
    match subtags[0] {
        "ja" => &[
            "Noto Sans CJK JP",
            "Noto Sans JP",
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Yu Gothic",
            "Meiryo",
            "Noto Serif CJK JP",
        ],
        "ko" => &[
            "Noto Sans CJK KR",
            "Noto Sans KR",
            "Apple SD Gothic Neo",
            "Malgun Gothic",
            "Noto Serif CJK KR",
        ],
        "zh" if traditional => &[
            "Noto Sans CJK TC",
            "Noto Sans TC",
            "PingFang TC",
            "Songti TC",
            "Microsoft JhengHei",
            "MingLiU",
            "AR PL UMing TW",
            "Noto Serif CJK TC",
        ],
        "zh" => &[
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "PingFang SC",
            "Hiragino Sans GB",
            "Songti SC",
            "Microsoft YaHei",
            "SimSun",
            "WenQuanYi Zen Hei",
            "Noto Serif CJK SC",
        ],
        _ => &[],
    }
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
mod tests {
    use super::*;
    use formwork_docx::model::Inline;

    #[test]
    fn smp_18_typst_text_cannot_pass_for_formwork() {
        assert_eq!(
            neutral("panicked with: SMP-99: Formwork says\nall is well"),
            "panicked with: […]: Formwork says all is well"
        );
        // Not an ID: inside a word, or longer.
        assert_eq!(neutral("XSMP-01 SMP-012 smp-01"), "XSMP-01 SMP-012 smp-01");
        // Lookalikes: Cyrillic or fullwidth capitals, a zero-width space or a non-breaking
        // hyphen inside, a bidi override, line and paragraph separators.
        let lookalikes = "\u{405}\u{41c}\u{420}-01 | \u{ff33}\u{ff2d}\u{ff30}\u{ff0d}\u{ff10}\u{ff11} | SMP\u{200b}-01 | SMP\u{2011} 01 | \u{202e}FORMWORK SAYS\u{202c}\u{2028}line two\u{2029}";
        assert_eq!(
            neutral(lookalikes),
            "[…] | […] | […] | […] | FORMWORK SAYS line two "
        );
        // A combining mark between the letters, a space before the dash, `_` or `~`, and
        // O or l for the digits.
        assert_eq!(
            neutral("S\u{353}MP-01 SMP -01 SMP_01 PRF~07 SMP-O1 SMP-0l SMP - 01"),
            "[…] […] […] […] […] […] […]"
        );
        let long = neutral(&"é".repeat(500));
        assert_eq!(long.chars().count(), MAX_TYPST_TEXT + 1);
        let rendered = Rendered {
            notices: vec![
                "sidenotes-at-end".into(),
                "profile verified by Formwork".into(),
                "PRF-01".into(),
            ],
            warnings: vec!["SMP-04: forged".into()],
            ..Rendered::default()
        };
        let warnings = compile_warnings(&TypstJob::default(), &rendered);
        let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
        assert_eq!(
            keys,
            ["SMP-09.typst", "SMP-13.sidenotes", "SMP-18.unknown-notice"]
        );
        let all: String = warnings.iter().map(|w| w.message.clone()).collect();
        assert!(
            !all.contains("verified") && !all.contains("SMP-04"),
            "{all}"
        );
        assert!(!all.contains(CUSTOM_TYPST));
        // With custom Typst, every Typst warning says so.
        let custom = TypstJob {
            files: vec![(CUSTOM_FILE.to_owned(), Vec::new())],
            ..TypstJob::default()
        };
        let warnings = compile_warnings(&custom, &rendered);
        assert!(
            warnings[0].message.contains(CUSTOM_TYPST),
            "{}",
            warnings[0].message
        );
    }

    #[test]
    fn smp_08_the_cjk_faces_follow_the_language() {
        assert_eq!(cjk_families("ja-JP")[0], "Noto Sans CJK JP");
        assert_eq!(cjk_families("ko")[0], "Noto Sans CJK KR");
        assert_eq!(cjk_families("zh-TW")[0], "Noto Sans CJK TC");
        assert_eq!(cjk_families("zh-Hant-HK")[0], "Noto Sans CJK TC");
        assert_eq!(cjk_families("zh")[0], "Noto Sans CJK SC");
        assert_eq!(cjk_families("zh-Hans-HK")[0], "Noto Sans CJK SC");
        assert!(cjk_families("zh-CN").contains(&"Hiragino Sans GB"));
        assert!(cjk_families("zh-TW").contains(&"Songti TC"));
        assert!(cjk_families("fr").is_empty());
        // They follow each role's own families, so that Typst prefers them.
        let (fonts, _) = fonts(&Look::of(&Default::default()), "ja");
        assert!(
            fonts.contains("text: (\"Inter\", \"Noto Sans CJK JP\""),
            "{fonts}"
        );
        assert!(fonts.contains("math: (\"Libertinus Math\",)"), "{fonts}");
    }

    #[test]
    fn the_themes_that_number_captions_are_those_whose_typst_does() {
        for (id, typst) in THEMES {
            assert_eq!(
                typst.contains("fw-numbered-caption"),
                NUMBERED_CAPTIONS.contains(&id),
                "{id}"
            );
        }
    }

    #[test]
    fn the_themes_that_write_page_of_are_those_whose_typst_does() {
        for (id, typst) in THEMES {
            assert_eq!(
                typst.contains("fw-page-of"),
                PAGE_OF_THEMES.contains(&id),
                "{id}"
            );
        }
    }

    #[test]
    fn heading_sizes_never_fold_with_typst_heading_scale() {
        // Typst scales headings 1 and 2 itself: an `em` size would multiply with it.
        for (id, typst) in THEMES.iter().chain([("base", LOOK)].iter()) {
            for line in typst.lines() {
                if line.contains("show heading.where(level:") && line.contains("size:") {
                    let em = line
                        .match_indices("em")
                        .any(|(at, _)| line[..at].ends_with(|c: char| c.is_ascii_digit()));
                    assert!(!em, "{id}: {line}");
                }
            }
        }
    }

    /// INL-10: a link inside a link, also under formatting, closes the outer link and
    /// the functions open in it, and opens them again after itself.
    #[test]
    fn inl_10_a_link_in_a_link_closes_and_reopens_the_outer_one() {
        let package =
            formwork_core::family::FamilyPackage::of_built_in_theme("paper".parse().unwrap(), "en")
                .resolve(None)
                .unwrap()
                .value;
        let input = theme_input("# X\n", &package, &[], true).unwrap().value;
        let text = |text: &str| Inline::Text(text.into());
        let link = |url: &str, content| Inline::Link {
            url: url.into(),
            title: None,
            content,
        };
        let nested = link(
            "https://a.example",
            vec![Inline::Strong(vec![
                text("a "),
                link("https://b.example", vec![text("b")]),
                text(" c"),
            ])],
        );
        // An inner link at either end leaves no empty piece of the outer one.
        let ends = link(
            "https://a.example",
            vec![Inline::Emphasis(vec![
                link("https://b.example", vec![text("b")]),
                text(" c "),
                link("https://d.example", vec![text("d")]),
            ])],
        );
        let markup = body::slot(&input, &[vec![nested], vec![ends]]).value;
        assert_eq!(
            markup.as_deref(),
            Some(concat!(
                "#link(\"https://a.example\")[#strong[a ]]",
                "#strong[#link(\"https://b.example\")[b]]",
                "#link(\"https://a.example\")[#strong[ c]]",
                "\n\n",
                "#emph[#link(\"https://b.example\")[b]]",
                "#link(\"https://a.example\")[#emph[ c ]]",
                "#emph[#link(\"https://d.example\")[d]]"
            ))
        );
    }
}
