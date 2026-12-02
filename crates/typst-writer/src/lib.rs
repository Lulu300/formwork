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
use formwork_core::message;
use formwork_core::theme::{PageSize, TocShow};
use formwork_core::{Error, Output, ProfilePackage, Warning};
use formwork_docx::model::Block;
use formwork_docx::theme::look::{self, Front, Look, Role, Word};
use formwork_docx::theme::{theme_assets, theme_input};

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
/// the theme, and every file of its `theme/` folder under its own path, so that the custom
/// Typst can read them; nothing else of the package.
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
    let look = Look::of(&theme);
    warnings.extend(look.warnings(false));
    let assets = theme_assets(package);
    warnings.extend(assets.warnings);
    let assets = assets.value;
    match look.toc_show {
        TocShow::Auto => {}
        TocShow::Always if !input.blocks.contains(&Block::Toc) => {
            input.blocks.insert(0, Block::Toc);
        }
        TocShow::Always => {}
        TocShow::Never => input.blocks.retain(|block| *block != Block::Toc),
    }
    let (tag, lang) = look::language(&input, package);
    let body = body::write(&input, base_dir, package, diagrams)?;
    warnings.extend(body.warnings);
    let body = body.value;
    let (fonts, requests) = fonts(&look, &tag);
    let theme_file = THEMES
        .iter()
        .find(|(id, _)| *id == look.manifest.id)
        .map_or(THEMES[0].1, |(_, typst)| typst);
    let mut main = format!("#import {}: *\n", markup::string(THEME_FILE));
    if assets.typst.is_some() {
        main += &format!("#import {}: *\n", markup::string(CUSTOM_FILE));
    }
    main += "\n";
    main += "#show: fw-document.with((\n";
    main += &format!("  lang: {},\n", markup::string(&lang));
    let front = Front::of(&input, look.manifest, &lang);
    warnings.extend(front.warnings.iter().cloned());
    let texts = look.page_texts(&input, &package.profile, &lang);
    warnings.extend(texts.warnings);
    let logo = assets.logo.as_ref().map(|logo| {
        let path = format!("{LOGO_NAME}.{}", logo.ext);
        let alt = input.organization.as_deref().unwrap_or("Logo");
        (path, alt)
    });
    main += &document_settings(&front, &look, texts.value, &lang);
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
    files.extend(body.files);
    if let (Some(picture), Some((path, _))) = (&assets.logo, &logo) {
        files.push((path.clone(), picture.data.clone()));
    }
    if let Some(typst) = assets.typst {
        files.push((CUSTOM_FILE.to_owned(), typst.into_bytes()));
    }
    files.extend(
        package
            .theme_files
            .iter()
            .map(|(path, data)| (path.clone(), data.clone())),
    );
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

/// The warnings of a compilation of `job`: each font the theme names that was not found
/// (SMP-03), the characters no font covers (SMP-08), Typst's own warnings (SMP-09) and
/// the theme's own (SMP-13; a key Formwork does not know is passed on as SMP-09).
pub fn compile_warnings(job: &TypstJob, rendered: &Rendered) -> Vec<Warning> {
    let fonts = job
        .fonts
        .iter()
        .filter(|request| rendered.missing_fonts.contains(&request.family))
        .map(|request| message::smp_03_font(&request.family, &request.fallback));
    let scripts = (!rendered.uncovered.is_empty())
        .then(|| message::smp_08_script(rendered.uncovered.join(", ")));
    let typst = rendered.warnings.iter().map(message::smp_09_typst);
    let theme = rendered.notices.iter().map(|key| match key.as_str() {
        "sidenotes-at-end" => message::smp_13_sidenotes(),
        other => message::smp_09_typst(other),
    });
    fonts
        .chain(scripts)
        .chain(typst)
        .chain(theme)
        .map(Warning::new)
        .collect()
}

/// The entries of the `fw-document` dictionary that come from the document and the
/// theme.
fn document_settings(
    front: &Front,
    look: &Look,
    (header, footer): (Option<String>, Option<String>),
    lang: &str,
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
    set("kind", optional(front.kind));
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
    set("header", optional(header.as_deref()));
    set("footer", optional(footer.as_deref()));
    set("strings", strings(lang));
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

/// Every word the themes show, in the document's language `lang`, as a Typst dictionary
/// keyed as `fw-string` asks: the alert kinds, `contents`, `page`…
fn strings(lang: &str) -> String {
    let entries: String = Word::ALL
        .iter()
        .map(|word| {
            format!(
                "{}: {}, ",
                markup::string(word.key()),
                markup::string(word.text(lang))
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
