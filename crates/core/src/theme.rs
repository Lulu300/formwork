//! The theme part of a profile (SPEC §6.1, V4-D12): one look for every language of a
//! family, from which Formwork makes a PDF and a web page without Word or LibreOffice.
//! This module holds the `theme` records as `profile.yaml` stores them, the built-in
//! themes, and what a family or a variant can produce ([`Parts`]). The Typst and HTML
//! writers render it; the package's `theme/` files hold its logo and custom files.

use std::fmt;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::family::{UnknownKeys, merge_unknown_keys};
use crate::typography::Typography;

mod built_in;

pub use built_in::{BUILT_IN_THEMES, BuiltInTheme, DEFAULT_THEME, ThemeId, built_in_theme};

/// The folder of a package that holds the theme files: the logo and the custom files.
pub const THEME_FOLDER: &str = "theme";

/// The deepest heading level a theme TOC lists.
pub const MAX_THEME_TOC_DEPTH: u8 = 6;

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
mod tests;
