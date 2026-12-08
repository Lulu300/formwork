//! The theme part of a profile (SPEC §6.1, V4-D12): one look for every language of a
//! family, from which Formwork makes a PDF and a web page without Word or LibreOffice.
//! This module holds the `theme` records as `profile.yaml` stores them, the built-in
//! themes, and what a family or a variant can produce ([`Parts`]). The Typst and HTML
//! writers render it; the package's `theme/` files hold its logo and custom files.

use std::fmt;
use std::str::FromStr;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::family::{UnknownKeys, merge_unknown_keys};
use crate::message::{self, Language};
use crate::typography::Typography;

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

/// The theme words a language changes (4.2, SPEC §6.1): a word key, such as `contents`,
/// to the text the theme outputs show for it. An open map: a key this Formwork does not
/// know, a later Formwork's word, is kept as written (SMP-04).
pub type ThemeWords = IndexMap<String, String>;

/// The 26 keys of the theme words Formwork knows, in the order of the built-in table;
/// any other key of a `words` record is unknown (SMP-04).
pub const WORD_KEYS: [&str; 26] = [
    "note",
    "tip",
    "important",
    "warning",
    "caution",
    "contents",
    "on-this-page",
    "footnotes",
    "back-to-text",
    "abstract",
    "history",
    "version",
    "date",
    "author",
    "authors",
    "status",
    "changes",
    "memo",
    "to",
    "from",
    "subject",
    "specification",
    "draft",
    "figure",
    "page",
    "of",
];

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
    /// 4.2: one line above the title, or at the top of the cover, with field tokens and
    /// inline Markdown; a variant may give its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    /// 4.2: text under the title block, or at the foot of the cover, with field tokens and
    /// inline Markdown; a variant may give its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_note: Option<String>,
    /// 4.2: text after the body, before the footnotes, with field tokens and inline
    /// Markdown; a variant may give its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closing: Option<String>,
    /// The paper size of the PDF.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<PageSize>,
    /// Settings of the web page only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<HtmlSettings>,
    /// Advanced: Typst and CSS files of the package that extend the theme (theme API 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomFiles>,
    /// The theme words of the language in use, which [`Theme::for_variant`] takes from its
    /// override. Never part of the family record: a family `words` key is an unknown key.
    #[serde(skip)]
    pub words: ThemeWords,
    /// The typography rules of the theme outputs in the language in use, which
    /// [`Theme::for_variant`] takes from its override; `None` uses the variant's. Never
    /// part of the family record.
    #[serde(skip)]
    pub typography: Option<Typography>,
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
    /// 4.2: this language's notice, instead of the family's; `""` shows none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    /// 4.2: this language's cover note, instead of the family's; `""` shows none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_note: Option<String>,
    /// 4.2: this language's closing text, instead of the family's; `""` shows none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closing: Option<String>,
    /// 4.2: the theme words this language changes, and only those. Never inherited.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub words: ThemeWords,
    /// 4.2: the typography of this language's theme outputs. Absent, they use the
    /// variant's `typography` (linked); present, even empty, this record alone (unlinked).
    /// Never inherited.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typography: Option<Typography>,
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
    /// which a front end sends for a language whose override it emptied, removes that
    /// language's override, as `theme: null` does in a mapping. An override that holds
    /// only `words`, or only `typography`, stays one.
    pub fn over(mut self, installed: Option<VariantTheme>) -> Option<VariantTheme> {
        if let Some(installed) = installed {
            self.unknown = merge_unknown_keys(installed.unknown, self.unknown);
        }
        (self != Self::default()).then_some(self)
    }
}

impl Theme {
    /// This record as an edit leaves it over the `installed` one: the installed keys this
    /// Formwork does not know stay unless the edit gives them, so a front end that reads
    /// the record as JSON, which drops them, never loses them (SMP-04, WP-60 S2).
    pub fn over(mut self, installed: Option<&Theme>) -> Theme {
        if let Some(installed) = installed {
            self.unknown = merge_unknown_keys(installed.unknown.clone(), self.unknown);
            self.records_over(installed);
        }
        self
    }

    /// The keys of this record this Formwork does not know, then those of its nested
    /// records as `record.key` (`html.sidebar`): what the SMP-04 warnings name.
    pub fn unknown_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.unknown.keys().cloned().collect();
        for (name, unknown) in self.records_unknown() {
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

    /// This theme as a language uses it: each text the variant gives (header, footer,
    /// notice, cover note, closing), even `""`, replaces the family's; the words and the
    /// typography are the variant's own, never the family's.
    pub fn for_variant(&self, variant: Option<&VariantTheme>) -> Theme {
        let mut theme = self.clone();
        let own = variant.cloned().unwrap_or_default();
        for (used, given) in [
            (&mut theme.header, own.header),
            (&mut theme.footer, own.footer),
            (&mut theme.notice, own.notice),
            (&mut theme.cover_note, own.cover_note),
            (&mut theme.closing, own.closing),
        ] {
            if given.is_some() {
                *used = given;
            }
        }
        theme.words = own.words;
        theme.typography = own.typography;
        theme
    }
}

/// A record nested in the family `theme` record, which keeps the keys this Formwork does
/// not know as the theme record does (SMP-04).
pub(crate) trait ThemeRecord: Default {
    /// Its keys this Formwork does not know.
    fn unknown(&self) -> &UnknownKeys;
    /// The same keys, to change.
    fn unknown_mut(&mut self) -> &mut UnknownKeys;
}

/// Calls the macro `$then` with the records nested in the family `theme` record, as
/// `field: Type`: the one list of them, so that what keeps their unknown keys (SMP-04)
/// never forgets one. A test checks it against the fields of [`Theme`].
macro_rules! with_theme_records {
    ($then:ident) => {
        $then! { fonts: ThemeFonts, toc: ThemeToc, html: HtmlSettings, custom: CustomFiles }
    };
}
pub(crate) use with_theme_records;

/// What [`Theme`] does with each nested record.
macro_rules! theme_records {
    ($($field:ident: $record:ty),*) => {
        $(impl ThemeRecord for $record {
            fn unknown(&self) -> &UnknownKeys {
                &self.unknown
            }

            fn unknown_mut(&mut self) -> &mut UnknownKeys {
                &mut self.unknown
            }
        })*

        impl Theme {
            /// Each nested record's name, with its unknown keys when it is set.
            pub(crate) fn records_unknown(&self) -> Vec<(&'static str, Option<&UnknownKeys>)> {
                vec![$((stringify!($field), self.$field.as_ref().map(ThemeRecord::unknown))),*]
            }

            /// Each nested record as an edit leaves it over the `installed` one ([`record_over`]).
            fn records_over(&mut self, installed: &Theme) {
                $(self.$field = record_over(self.$field.take(), installed.$field.as_ref());)*
            }
        }
    };
}

with_theme_records!(theme_records);

/// The nested record `edited` over the `installed` one: the installed keys this Formwork
/// does not know stay unless the edit gives them, in a record of their own when the edit
/// removed it.
fn record_over<T: ThemeRecord>(edited: Option<T>, installed: Option<&T>) -> Option<T> {
    let kept = installed
        .map(|record| record.unknown().clone())
        .unwrap_or_default();
    if kept.is_empty() {
        return edited;
    }
    let mut record = edited.unwrap_or_default();
    let given = std::mem::take(record.unknown_mut());
    *record.unknown_mut() = merge_unknown_keys(kept, given);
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
    use std::io::{Cursor, Read};

    use super::*;
    use crate::family::{FamilyPackage, theme_from_yaml, theme_to_yaml};
    use crate::profile::tests::{fake_docx, zip_of};
    use crate::typography::{Quotes, SpaceBefore};

    /// A family with both parts as Formwork 4.0 and 4.1 write it, none of the 4.2 keys
    /// used.
    const SAVED_4_1: &str = include_str!("family/fixtures/theme-profile.yaml");

    /// The package of `yaml`, with its templates and theme files.
    fn package(yaml: &str) -> FamilyPackage {
        let svg: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        let zip = zip_of(&[
            ("profile.yaml", yaml.as_bytes()),
            ("templates/fr.docx", &fake_docx()),
            ("templates/en.docx", &fake_docx()),
            ("theme/logo.svg", svg),
            ("theme/custom.typ", b"// custom"),
            ("theme/custom.css", b"/* custom */"),
        ]);
        FamilyPackage::from_bytes(&zip).unwrap()
    }

    /// The `profile.yaml` that saving `package` writes.
    fn saved(package: &FamilyPackage) -> String {
        let bytes = package.to_bytes().unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut yaml = String::new();
        archive
            .by_name("profile.yaml")
            .unwrap()
            .read_to_string(&mut yaml)
            .unwrap();
        yaml
    }

    #[test]
    fn a_profile_without_the_4_2_keys_is_written_as_in_4_1() {
        let package = package(SAVED_4_1);
        assert!(package.warnings.is_empty(), "{:?}", package.warnings);
        assert_eq!(saved(&package), SAVED_4_1);
        // The words and typography a resolved theme carries are never written or hashed.
        let resolved = package.resolve(Some("fr")).unwrap().value;
        assert_eq!(resolved.hash, package.hash().unwrap());
        let mut used = resolved.theme.unwrap();
        used.words.insert("contents".into(), "Contents".into());
        used.typography = Some(Typography::default());
        let family = package.family.theme.as_ref().unwrap();
        assert_eq!(
            theme_to_yaml(&used).unwrap(),
            theme_to_yaml(family).unwrap()
        );
    }

    #[test]
    fn the_theme_texts_words_and_typography_round_trip() {
        let yaml = SAVED_4_1
            .replace(
                "  page: a4\n",
                "  notice: DIFFUSION INTERNE\n  cover_note: Préparé par **{organization}**.\n  \
                 closing: \"[Support](mailto:support@acme.example)\"\n  page: a4\n",
            )
            .replace(
                "        width: content\n",
                "        width: content\n    theme:\n      typography: {}\n",
            )
            .replace(
                "      pdf: default",
                "      notice: INTERNAL USE\n      cover_note: \"\"\n      closing: Questions? Ask us.\n      \
                 words:\n        contents: Table of contents\n        later_word: Kept\n      \
                 typography:\n        space_before: nbsp\n        quotes: keep\n      pdf: default",
            );
        let package = package(&yaml);
        // A word key this Formwork does not know is kept, with SMP-04.
        assert_eq!(
            package.warnings,
            [crate::Warning::new(crate::message::smp_04_unknown_key(
                "acme-rapport",
                "words.later_word"
            ))]
        );
        let family = &package.family;
        let theme = family.theme.as_ref().unwrap();
        assert_eq!(theme.notice.as_deref(), Some("DIFFUSION INTERNE"));
        assert_eq!(
            theme.cover_note.as_deref(),
            Some("Préparé par **{organization}**.")
        );
        assert!(theme.closing.as_deref().unwrap().starts_with("[Support]"));
        let en = family.variants["en"].theme.as_ref().unwrap();
        assert_eq!(en.cover_note.as_deref(), Some(""));
        assert_eq!(en.words["contents"], "Table of contents");
        // A word key this Formwork does not know is kept, in its place.
        assert_eq!(
            en.words.keys().collect::<Vec<_>>(),
            ["contents", "later_word"]
        );
        let typography = en.typography.as_ref().unwrap();
        assert_eq!(typography.space_before, Some(SpaceBefore::Nbsp));
        assert_eq!(typography.quotes, Some(Quotes::Keep));
        // `typography: {}` is present, so unlinked: the theme uses it alone.
        let fr = family.variants["fr"].theme.as_ref().unwrap();
        assert_eq!(fr.typography, Some(Typography::default()));

        assert_eq!(saved(&package), yaml);
        let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
        assert_eq!(again.family, package.family);
    }

    #[test]
    fn words_and_typography_are_never_on_the_family_record() {
        let theme = theme_from_yaml("base: memo\nwords: { contents: Sommaire }\n").unwrap();
        assert!(theme.words.is_empty());
        assert_eq!(theme.unknown_keys(), ["words"]);
    }

    #[test]
    fn an_override_with_only_words_or_typography_stays_one() {
        let words = VariantTheme {
            words: ThemeWords::from([("draft".into(), "Projet".into())]),
            ..VariantTheme::default()
        };
        assert_eq!(words.clone().over(None), Some(words));
        let typography = VariantTheme {
            typography: Some(Typography::default()),
            ..VariantTheme::default()
        };
        assert_eq!(typography.clone().over(None), Some(typography));
        let notice = VariantTheme {
            notice: Some(String::new()),
            ..VariantTheme::default()
        };
        assert_eq!(notice.clone().over(None), Some(notice));
        assert_eq!(VariantTheme::default().over(None), None);
    }

    #[test]
    fn an_empty_text_shows_nothing_while_an_unset_one_is_the_family_s() {
        let theme = Theme {
            notice: Some("DIFFUSION INTERNE".into()),
            cover_note: Some("Préparé par {organization}.".into()),
            closing: Some("Fin.".into()),
            ..Theme::default()
        };
        let en = VariantTheme {
            notice: Some("INTERNAL USE".into()),
            cover_note: Some(String::new()),
            words: ThemeWords::from([("contents".into(), "Index".into())]),
            typography: Some(Typography::off()),
            ..VariantTheme::default()
        };
        let used = theme.for_variant(Some(&en));
        assert_eq!(used.notice.as_deref(), Some("INTERNAL USE"));
        assert_eq!(used.cover_note.as_deref(), Some(""));
        assert_eq!(used.closing.as_deref(), Some("Fin."));
        assert_eq!(used.words, en.words);
        assert_eq!(used.typography, Some(Typography::off()));
        // Words and typography come from the variant only.
        let fr = theme.for_variant(Some(&VariantTheme::default()));
        assert!(fr.words.is_empty() && fr.typography.is_none());
        assert_eq!(fr.notice, theme.notice);
    }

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
