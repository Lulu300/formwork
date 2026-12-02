//! The theme part of a profile (SPEC §6.1, V4-D12): one look for every language of a
//! family, from which Formwork makes a PDF and a web page without Word or LibreOffice.
//! This module holds the `theme` records as `profile.yaml` stores them, the built-in
//! themes, and what a family or a variant can produce ([`Parts`]). The Typst and HTML
//! writers render it; the package's `theme/` files hold its logo and custom files.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::family::{UnknownKeys, merge_unknown_keys};
use crate::message::{self, Language};

/// The folder of a package that holds the theme files: the logo and the custom files.
pub const THEME_FOLDER: &str = "theme";

/// The built-in theme a theme part starts from when its `base` is unset, and the one
/// `--theme` stands for in the app's default choice.
pub const DEFAULT_THEME: &str = "paper";

/// The deepest heading level a theme TOC lists.
pub const MAX_THEME_TOC_DEPTH: u8 = 6;

/// A look that ships with Formwork (V4-D11). Built-in themes are not profiles: a profile
/// starts its theme part from one (`base`), and `--theme` converts with one directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltInTheme {
    /// Id, as `base`, `--theme` and the front matter `formwork: theme` name it.
    pub id: &'static str,
    /// Display name in English.
    pub name_en: &'static str,
    /// Display name in French.
    pub name_fr: &'static str,
    /// What it is for, in English.
    pub purpose_en: &'static str,
    /// What it is for, in French.
    pub purpose_fr: &'static str,
}

/// The built-in themes, the default first (V4-D11).
pub const BUILT_IN_THEMES: &[BuiltInTheme] = &[
    BuiltInTheme {
        id: "paper",
        name_en: "Paper",
        name_fr: "Papier",
        purpose_en: "READMEs, notes, release notes; the safe default",
        purpose_fr: "README, notes, notes de version ; le choix sûr par défaut",
    },
    BuiltInTheme {
        id: "article",
        name_en: "Article",
        name_fr: "Article",
        purpose_en: "Papers, essays, course work",
        purpose_fr: "Articles, essais, travaux de cours",
    },
    BuiltInTheme {
        id: "report",
        name_en: "Report",
        name_fr: "Rapport",
        purpose_en: "Business and technical reports",
        purpose_fr: "Rapports d’activité et rapports techniques",
    },
    BuiltInTheme {
        id: "memo",
        name_en: "Memo",
        name_fr: "Note",
        purpose_en: "Short internal notes and decisions",
        purpose_fr: "Notes internes courtes et décisions",
    },
    BuiltInTheme {
        id: "spec",
        name_en: "Spec",
        name_fr: "Spécification",
        purpose_en: "Specifications, procedures, standards",
        purpose_fr: "Spécifications, procédures, normes",
    },
    BuiltInTheme {
        id: "docs",
        name_en: "Docs",
        name_fr: "Documentation",
        purpose_en: "Manuals and how-tos; online docs",
        purpose_fr: "Manuels et guides pratiques ; documentation en ligne",
    },
    BuiltInTheme {
        id: "handout",
        name_en: "Handout",
        name_fr: "Polycopié",
        purpose_en: "Handouts, briefs, essays with notes",
        purpose_fr: "Polycopiés, synthèses, essais avec notes",
    },
];

impl BuiltInTheme {
    /// The display name in `language`.
    pub fn name(&self, language: Language) -> &'static str {
        match language {
            Language::En => self.name_en,
            Language::Fr => self.name_fr,
        }
    }

    /// What the theme is for, in `language`.
    pub fn purpose(&self, language: Language) -> &'static str {
        match language {
            Language::En => self.purpose_en,
            Language::Fr => self.purpose_fr,
        }
    }
}

/// The built-in theme `id`; `None` when Formwork ships none of that id.
pub fn built_in_theme(id: &str) -> Option<&'static BuiltInTheme> {
    BUILT_IN_THEMES.iter().find(|theme| theme.id == id)
}

/// The id of a built-in theme, checked against [`BUILT_IN_THEMES`]: what `base`,
/// `--theme`, MCP `theme` and the front matter `formwork: theme` hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ThemeId(String);

impl ThemeId {
    /// The id, e.g. `paper`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The built-in theme this id names.
    pub fn theme(&self) -> &'static BuiltInTheme {
        built_in_theme(&self.0).expect("a ThemeId names a built-in theme")
    }
}

impl FromStr for ThemeId {
    type Err = Error;

    /// Accepts the id of a built-in theme; any other is [`Error::Usage`] listing them.
    fn from_str(id: &str) -> Result<Self, Error> {
        match built_in_theme(id) {
            Some(theme) => Ok(Self(theme.id.to_owned())),
            None => Err(Error::Usage(message::usage_unknown_theme(id, theme_ids()))),
        }
    }
}

impl TryFrom<String> for ThemeId {
    type Error = Error;

    fn try_from(id: String) -> Result<Self, Error> {
        id.parse()
    }
}

impl From<ThemeId> for String {
    fn from(id: ThemeId) -> String {
        id.0
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The ids of the built-in themes, comma separated, for messages.
fn theme_ids() -> String {
    BUILT_IN_THEMES
        .iter()
        .map(|theme| theme.id)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The family `theme` record (SPEC §6.1): the look of the theme part, for every language.
/// Each setting left unset takes the value of the `base` theme. Its presence, even empty
/// (`theme: {}`), gives the family a theme part.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// The built-in theme it starts from; [`DEFAULT_THEME`] when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<ThemeId>,
    /// The accent colour, `#RRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Accent>,
    /// The font families of the text, the headings and the code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fonts: Option<ThemeFonts>,
    /// The logo, a file of the package under `theme/`, shown on the cover and in the header.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<ThemeFile>,
    /// Whether the document opens with a cover page (a title band in a web page).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<bool>,
    /// When the table of contents shows and how deep it goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toc: Option<ThemeToc>,
    /// Whether the headings are numbered (`1.2.3`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering: Option<bool>,
    /// The page header, with field tokens as in `output_name` (`{title}`); a variant may
    /// give its own ([`VariantTheme`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    /// The page footer, with field tokens; a variant may give its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    /// The paper size of the PDF.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<PageSize>,
    /// Settings of the web page only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<HtmlSettings>,
    /// Advanced: Typst and CSS files of the package that extend the theme (theme API 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomFiles>,
    /// Keys of the record this Formwork does not know, kept as read and written last
    /// (SMP-04).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
}

/// The `theme` override of a variant: what differs in that language. Every other look
/// setting is the family's (V4-D12: one look per profile).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VariantTheme {
    /// This language's page header, instead of the family's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    /// This language's page footer, instead of the family's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    /// `default`: this language's PDF comes from the theme unless the conversion asks for
    /// another engine. Unset, it comes from the Word template when the language has one.
    /// Formwork 4.0 refuses `options.pdf_engine: theme`, so the choice lives here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf: Option<ThemePdf>,
    /// Keys of the record this Formwork does not know, kept as read and written last
    /// (SMP-04).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
}

/// The `pdf` value of a [`VariantTheme`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePdf {
    /// The theme makes the language's PDF by default.
    Default,
}

/// An accent colour, `#` and six hexadecimal digits, kept as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Accent(String);

impl Accent {
    /// The colour as written, e.g. `#5E3A8C`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Accent {
    type Error = String;

    fn try_from(colour: String) -> Result<Self, String> {
        let digits = colour.strip_prefix('#').unwrap_or_default();
        if digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(Self(colour))
        } else {
            Err(format!(
                "theme accent {colour:?} is not a colour such as \"#5E3A8C\""
            ))
        }
    }
}

impl From<Accent> for String {
    fn from(accent: Accent) -> String {
        accent.0
    }
}

/// A file of the package under `theme/`, such as `theme/logo.svg`: a plain relative path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ThemeFile(String);

impl ThemeFile {
    /// The path inside the package.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ThemeFile {
    type Error = String;

    fn try_from(path: String) -> Result<Self, String> {
        let plain = path
            .strip_prefix(THEME_FOLDER)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|rest| {
                !rest.contains(['\\', ':'])
                    && rest
                        .split('/')
                        .all(|part| !part.is_empty() && part != "." && part != "..")
            });
        if plain {
            Ok(Self(path))
        } else {
            Err(format!(
                "theme file {path:?} must be a path under {THEME_FOLDER}/, such as {THEME_FOLDER}/logo.svg"
            ))
        }
    }
}

impl From<ThemeFile> for String {
    fn from(file: ThemeFile) -> String {
        file.0
    }
}

/// The font families of a theme; unset ones are the base theme's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeFonts {
    /// The body text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The headings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headings: Option<String>,
    /// Code spans and blocks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Keys of the record this Formwork does not know, kept as read and written last
    /// (SMP-04).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
}

/// The table of contents of a theme.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeToc {
    /// When it shows; [`TocShow::Auto`] when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<TocShow>,
    /// How many heading levels it lists, 1 to [`MAX_THEME_TOC_DEPTH`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<ThemeTocDepth>,
    /// Keys of the record this Formwork does not know, kept as read and written last
    /// (SMP-04).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
}

/// When a theme shows its table of contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TocShow {
    /// When the document asks for one (front matter `toc`).
    Auto,
    /// Always.
    Always,
    /// Never.
    Never,
}

/// A theme TOC depth, from 1 to [`MAX_THEME_TOC_DEPTH`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct ThemeTocDepth(u8);

impl ThemeTocDepth {
    /// The number of levels.
    pub fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for ThemeTocDepth {
    type Error = String;

    fn try_from(depth: u8) -> Result<Self, String> {
        if (1..=MAX_THEME_TOC_DEPTH).contains(&depth) {
            Ok(Self(depth))
        } else {
            Err(format!(
                "theme toc depth {depth} is not between 1 and {MAX_THEME_TOC_DEPTH}"
            ))
        }
    }
}

impl From<ThemeTocDepth> for u8 {
    fn from(depth: ThemeTocDepth) -> u8 {
        depth.0
    }
}

/// The paper size of a theme PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageSize {
    /// ISO A4.
    A4,
    /// US Letter.
    Letter,
}

/// Settings of the web page a theme makes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HtmlSettings {
    /// Light or dark colours; [`ColorScheme::Auto`] follows the reader's system.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<ColorScheme>,
    /// Whether the fonts travel inside the page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fonts: Option<HtmlFonts>,
    /// Keys of the record this Formwork does not know, kept as read and written last
    /// (SMP-04).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
}

/// The colours of a web page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorScheme {
    /// Follows the reader's system.
    Auto,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Where the fonts of a web page come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HtmlFonts {
    /// Inside the page, reduced to the characters it uses.
    Embed,
    /// The reader's system fonts: the smallest file.
    System,
}

/// Files of the package that extend a theme (theme API 1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomFiles {
    /// Typst code run after the theme, for the PDF.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typst: Option<ThemeFile>,
    /// CSS added after the theme's, for the web page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub css: Option<ThemeFile>,
    /// Keys of the record this Formwork does not know, kept as read and written last
    /// (SMP-04).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
}

impl VariantTheme {
    /// This override as an edit leaves it over the `installed` one: the installed keys
    /// this Formwork does not know stay unless the edit gives them (SMP-04), and an
    /// override that then sets nothing is no override. So an empty override (`theme: {}`),
    /// which a front end sends for a language whose header and footer it cleared, removes
    /// that language's override, as `theme: null` does in a mapping.
    pub fn over(mut self, installed: Option<VariantTheme>) -> Option<VariantTheme> {
        if let Some(installed) = installed {
            self.unknown = merge_unknown_keys(installed.unknown, self.unknown);
        }
        let empty = self.header.is_none()
            && self.footer.is_none()
            && self.pdf.is_none()
            && self.unknown.is_empty();
        (!empty).then_some(self)
    }
}

impl Theme {
    /// This record as an edit leaves it over the `installed` one: the installed keys this
    /// Formwork does not know stay unless the edit gives them, so a front end that reads
    /// the record as JSON, which drops them, never loses them (SMP-04, WP-60 S2).
    pub fn over(mut self, installed: Option<&Theme>) -> Theme {
        if let Some(installed) = installed {
            self.unknown = merge_unknown_keys(installed.unknown.clone(), self.unknown);
            self.fonts = record_over(self.fonts, installed.fonts.as_ref());
            self.toc = record_over(self.toc, installed.toc.as_ref());
            self.html = record_over(self.html, installed.html.as_ref());
            self.custom = record_over(self.custom, installed.custom.as_ref());
        }
        self
    }

    /// The keys of this record this Formwork does not know, then those of its nested
    /// records as `record.key` (`html.sidebar`): what the SMP-04 warnings name.
    pub fn unknown_keys(&self) -> Vec<String> {
        let nested = [
            ("fonts", self.fonts.as_ref().map(|record| &record.unknown)),
            ("toc", self.toc.as_ref().map(|record| &record.unknown)),
            ("html", self.html.as_ref().map(|record| &record.unknown)),
            ("custom", self.custom.as_ref().map(|record| &record.unknown)),
        ];
        let mut keys: Vec<String> = self.unknown.keys().cloned().collect();
        for (name, unknown) in nested {
            let unknown = unknown.into_iter().flat_map(UnknownKeys::keys);
            keys.extend(unknown.map(|key| format!("{name}.{key}")));
        }
        keys
    }

    /// A theme part that starts from the built-in theme `base`, every setting unset.
    pub fn from_base(base: ThemeId) -> Self {
        Self {
            base: Some(base),
            ..Self::default()
        }
    }

    /// The built-in theme this part starts from.
    pub fn base_theme(&self) -> &'static BuiltInTheme {
        self.base.as_ref().map_or_else(
            || built_in_theme(DEFAULT_THEME).expect("the default theme is built in"),
            ThemeId::theme,
        )
    }

    /// The package files this theme names, each once: the logo, then the custom Typst and
    /// CSS.
    pub fn files(&self) -> Vec<&ThemeFile> {
        let custom = self.custom.as_ref();
        let mut files: Vec<&ThemeFile> = Vec::new();
        for file in [
            self.logo.as_ref(),
            custom.and_then(|custom| custom.typst.as_ref()),
            custom.and_then(|custom| custom.css.as_ref()),
        ]
        .into_iter()
        .flatten()
        {
            if !files.contains(&file) {
                files.push(file);
            }
        }
        files
    }

    /// This theme as a language uses it: the variant's header and footer, when it gives
    /// them, replace the family's.
    pub fn for_variant(&self, variant: Option<&VariantTheme>) -> Theme {
        let mut theme = self.clone();
        if let Some(variant) = variant {
            if variant.header.is_some() {
                theme.header.clone_from(&variant.header);
            }
            if variant.footer.is_some() {
                theme.footer.clone_from(&variant.footer);
            }
        }
        theme
    }
}

/// A record nested in the family `theme` record (`fonts`, `toc`, `html`, `custom`), which
/// keeps the keys this Formwork does not know as the theme record does (SMP-04).
pub(crate) trait ThemeRecord: Default + Clone {
    /// Its keys this Formwork does not know.
    fn unknown(&mut self) -> &mut UnknownKeys;
}

macro_rules! theme_records {
    ($($record:ty),*) => {
        $(impl ThemeRecord for $record {
            fn unknown(&mut self) -> &mut UnknownKeys {
                &mut self.unknown
            }
        })*
    };
}

theme_records!(ThemeFonts, ThemeToc, HtmlSettings, CustomFiles);

/// The nested record `edited` over the `installed` one: the installed keys this Formwork
/// does not know stay unless the edit gives them, in a record of their own when the edit
/// removed it.
fn record_over<T: ThemeRecord>(edited: Option<T>, installed: Option<&T>) -> Option<T> {
    let kept = installed
        .cloned()
        .map(|mut record| std::mem::take(record.unknown()))
        .unwrap_or_default();
    if kept.is_empty() {
        return edited;
    }
    let mut record = edited.unwrap_or_default();
    let given = std::mem::take(record.unknown());
    *record.unknown() = merge_unknown_keys(kept, given);
    Some(record)
}

/// What a family or a variant can produce (V4-D12): Word documents and their PDF from its
/// Word templates, a PDF and a web page from its theme, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Parts {
    /// Word templates only, as every profile before 4.1.
    #[serde(rename = "word")]
    Word,
    /// A theme only.
    #[serde(rename = "theme")]
    Theme,
    /// Word templates and a theme.
    #[serde(rename = "word+theme")]
    Both,
}

/// One part of a profile, to filter profiles by what they hold (`--part`, MCP `part`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// The Word templates.
    Word,
    /// The theme.
    Theme,
}

impl Parts {
    /// The parts of something that has a Word template (`word`) and a theme (`theme`).
    /// Holding neither is refused when a profile is read or saved; it counts as Word.
    pub fn of(word: bool, theme: bool) -> Self {
        match (word, theme) {
            (true, true) => Self::Both,
            (false, true) => Self::Theme,
            _ => Self::Word,
        }
    }

    /// Whether these parts include `part`.
    pub fn has(self, part: Part) -> bool {
        match part {
            Part::Word => self != Self::Theme,
            Part::Theme => self != Self::Word,
        }
    }

    /// The name the CLI prints: `word`, `theme` or `word+theme`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::Theme => "theme",
            Self::Both => "word+theme",
        }
    }
}

impl fmt::Display for Parts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_themes_have_unique_ids_and_the_default_first() {
        assert_eq!(BUILT_IN_THEMES[0].id, DEFAULT_THEME);
        let ids: Vec<_> = BUILT_IN_THEMES.iter().map(|theme| theme.id).collect();
        assert_eq!(
            ids,
            [
                "paper", "article", "report", "memo", "spec", "docs", "handout"
            ]
        );
        assert_eq!(built_in_theme("memo").unwrap().name(Language::Fr), "Note");
    }

    #[test]
    fn a_theme_id_names_a_built_in_theme() {
        assert_eq!("report".parse::<ThemeId>().unwrap().as_str(), "report");
        let error = "glossy".parse::<ThemeId>().unwrap_err().to_string();
        assert!(
            error.contains("glossy") && error.contains("paper, article"),
            "{error}"
        );
    }

    #[test]
    fn checked_values_refuse_what_the_renderers_cannot_use() {
        assert!(Accent::try_from("#5E3A8C".to_owned()).is_ok());
        for colour in ["5E3A8C", "#14507", "#14507G", "blue"] {
            assert!(Accent::try_from(colour.to_owned()).is_err(), "{colour}");
        }
        assert!(ThemeFile::try_from("theme/logo.svg".to_owned()).is_ok());
        for path in [
            "logo.svg",
            "theme/",
            "theme/../x",
            "theme//x",
            "theme/a\\b",
            "/theme/x",
        ] {
            assert!(ThemeFile::try_from(path.to_owned()).is_err(), "{path}");
        }
        assert!(ThemeTocDepth::try_from(6).is_ok());
        assert!(ThemeTocDepth::try_from(0).is_err() && ThemeTocDepth::try_from(7).is_err());
    }

    #[test]
    fn a_variant_override_replaces_only_the_header_and_footer() {
        let theme = Theme {
            header: Some("{title}".into()),
            footer: Some("{organization} · Diffusion interne".into()),
            cover: Some(true),
            ..Theme::from_base("report".parse().unwrap())
        };
        let en = VariantTheme {
            footer: Some("{organization} · Internal".into()),
            ..VariantTheme::default()
        };
        let used = theme.for_variant(Some(&en));
        assert_eq!(used.header, theme.header);
        assert_eq!(used.footer.as_deref(), Some("{organization} · Internal"));
        assert_eq!(used.cover, Some(true));
        assert_eq!(theme.for_variant(None), theme);
        assert_eq!(Theme::default().base_theme().id, DEFAULT_THEME);
    }

    #[test]
    fn parts_say_what_a_profile_produces() {
        assert_eq!(Parts::of(true, false), Parts::Word);
        assert_eq!(Parts::of(false, true), Parts::Theme);
        assert_eq!(Parts::of(true, true), Parts::Both);
        assert!(Parts::Both.has(Part::Word) && Parts::Both.has(Part::Theme));
        assert!(!Parts::Word.has(Part::Theme) && !Parts::Theme.has(Part::Word));
        assert_eq!(Parts::Both.to_string(), "word+theme");
        assert_eq!(serde_json::to_value(Parts::Both).unwrap(), "word+theme");
    }
}
