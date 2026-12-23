//! Profiles: the settings the engine converts with, and the store of installed profiles
//! (SPEC §6.1). The stored format, a family of language variants, is in [`crate::family`].

use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::family::{FamilyPackage, template_lang};
use crate::layout::{Layout, PageNumbers};
use crate::theme::{Parts, Theme};
use crate::typography::Typography;
use crate::{Error, message};

mod field;
mod store;

pub use field::{DateDefault, DefaultDates, Field, FieldDefault, Join, Target};
pub(crate) use store::plain_name;
pub use store::{DEFAULT_PROFILE_ID, DEFAULT_PROFILE_NAME, ProfileStore, package_file, package_id};

/// The settings of one profile variant merged with its family data: what the engine
/// converts with. It is also the whole `profile.yaml` of format 1 (Formwork 2.0.0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Unique id, e.g. `corp-fr`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// File name of the Word template inside the package (`.docx` or `.dotx`); `None` for
    /// a language with a theme only. Format 1 always has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// Output file name pattern, e.g. `{title}-FR-V{version}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_name: Option<String>,
    /// Where the generated body goes in the template.
    pub body: Body,
    /// Front matter key → place in the template, in `profile.yaml` order.
    #[serde(default)]
    pub fields: IndexMap<String, Field>,
    /// The template's version table, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_table: Option<VersionTable>,
    /// Style name overrides; roles not listed use their default name.
    #[serde(default)]
    pub styles: BTreeMap<StyleRole, String>,
    /// Tool options for every document of this profile.
    #[serde(default)]
    pub options: Options,
    /// Typography rules set for this variant; unset rules follow its language (V3).
    #[serde(default, skip_serializing_if = "Typography::is_unset")]
    pub typography: Typography,
    /// Layout rules set for this variant; unset rules leave the template as it is (V4).
    #[serde(default, skip_serializing_if = "Layout::is_unset")]
    pub layout: Layout,
    /// Page numbers in the footer; unset settings leave the template as it is (4.1).
    #[serde(default, skip_serializing_if = "PageNumbers::is_unset")]
    pub page_numbers: PageNumbers,
    /// One proofing language: every style of the template in another language takes the
    /// document's, except code styles and styles that are not proofed (TPL-14).
    #[serde(default, skip_serializing_if = "is_false")]
    pub align_proofing: bool,
    /// The option labels of other languages of the `choice:` fields (TPL-22).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub option_aliases: OptionAliases,
    /// The standard document properties linked to the fields that show them (TPL-40): the
    /// content controls of the fields that read the same front matter key as the
    /// property's `prop:` field are bound to the property, so Word keeps both in sync.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked_properties: Vec<String>,
}

/// The option labels of other languages of the `choice:` fields of a variant, by field
/// key: each label maps to the option at the same position (`Limitée` → `Restricted`), so
/// a value in either language checks the same box (TPL-22). A variant key since Formwork
/// 4.0.4: older versions keep it as a key they do not know (PRF-06).
pub type OptionAliases = IndexMap<String, IndexMap<String, String>>;

/// Body location settings (`body:` in `profile.yaml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Body {
    /// Where the generated body starts.
    pub start: BodyStart,
}

/// Where the generated body goes in the template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BodyStart {
    /// At a content control tagged `formwork:body`, or a `{{body}}` paragraph.
    Marker,
    /// After the template TOC; sample content after it is removed (TPL-09).
    AfterToc,
    /// At the first `Heading 1` paragraph, by built-in name or profile mapping; sample
    /// content from there to the end is removed (TPL-09).
    FirstHeading,
    /// Replaces the whole template body; only styles, headers and footers are kept.
    ReplaceAll,
}

/// The template's version table (TPL-07, TPL-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionTable {
    /// Header row cells; the row may sit inside a larger table.
    pub header: Vec<String>,
    /// History key shown in each column, in column order.
    pub columns: Vec<HistoryColumn>,
    /// Date format of the date column, e.g. `MM/yy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    /// Row order.
    pub order: HistoryOrder,
}

/// A key of a front matter `history` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HistoryColumn {
    /// The entry version.
    Version,
    /// The entry date.
    Date,
    /// The entry author.
    Author,
    /// The change description.
    Changes,
}

/// Row order of the version table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HistoryOrder {
    /// First version on top.
    OldestFirst,
    /// Latest version on top.
    NewestFirst,
}

/// Role of a Word style used by Formwork (SPEC §7). Each doc comment gives the default name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleRole {
    /// `Heading 1`.
    Heading1,
    /// `Heading 2`.
    Heading2,
    /// `Heading 3`.
    Heading3,
    /// `Heading 4`.
    Heading4,
    /// `Heading 5`.
    Heading5,
    /// `Heading 6`.
    Heading6,
    /// Body paragraphs: `Normal`.
    Body,
    /// Inline code: `Code Char`.
    CodeChar,
    /// Code block lines: `Code Block`.
    CodeBlock,
    /// Bulleted list items: `List Bullet`.
    ListBullet,
    /// Numbered list items: `List Number`.
    ListNumber,
    /// Block quotes: `Quote`.
    Quote,
    /// `[!NOTE]` alerts: `Callout Note` (V2).
    CalloutNote,
    /// `[!TIP]` alerts: `Callout Tip` (V2).
    CalloutTip,
    /// `[!IMPORTANT]` alerts: `Callout Important` (V2).
    CalloutImportant,
    /// `[!WARNING]` alerts: `Callout Warning` (V2).
    CalloutWarning,
    /// `[!CAUTION]` alerts: `Callout Caution` (V2).
    CalloutCaution,
    /// Table style: `Table Grid`.
    Table,
    /// Paragraphs inside table cells: `Normal`.
    TableText,
    /// Hyperlinks: `Hyperlink`.
    Hyperlink,
    /// Footnote text: `Footnote Text`.
    FootnoteText,
    /// Thematic breaks: `Horizontal Rule`.
    HorizontalRule,
}

/// Tool options. Unset options fall back to the profile, then to built-in behavior.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// What to do with a leading `# Heading`; `title` when unset (HDG-05).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_h1: Option<FirstH1>,
    /// Remove manual numbers like `1.2` from headings (HDG-04). Unset, they are removed
    /// when the template numbers its headings (a numbered heading chain, HDG-08).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strip_heading_numbers: Option<bool>,
    /// Default date format, e.g. `dd/MM/yyyy` (FMT-07).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    /// Syntax highlighting theme for code blocks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_theme: Option<String>,
    /// PDF engine (V2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_engine: Option<PdfEngine>,
    /// Joins a list of authors into one field value; `, ` when unset (FMT-06).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_separator: Option<String>,
    /// Learn style formatting from the template's sample paragraphs; `true` when unset (TPL-16).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub styles_from_samples: Option<bool>,
    /// How thematic breaks show in Word; `rule` when unset (BRK-01).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thematic_break: Option<ThematicBreak>,
    /// Start the body on a new page after the TOC; `true` when unset (TPL-18).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_break_after_toc: Option<bool>,
    /// Mark the TOC so Word fills its page numbers when it opens the file, after asking
    /// the user; off when unset (FLD-01).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toc_update_on_open: Option<bool>,
    /// Clean the names built from `output_name`: spaces become `_`, accents and other
    /// characters than letters, digits, `-`, `_` and `.` go; `true` when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clean_file_names: Option<bool>,
    /// Read `$…$`, `$$…$$` and ```` ```math ```` as formulas, written as Word equations;
    /// `true` when unset. Off, `$` is text, as in 3.0 (MTH-01).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub math: Option<bool>,
    /// Draw ```` ```mermaid ```` fences as pictures of their diagrams; `true` when unset.
    /// Off, they stay code blocks, as in 3.x (MER-01).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mermaid: Option<bool>,
}

/// Handling of a leading `# Heading`, with or without a front matter title (HDG-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FirstH1 {
    /// Remove it from the body only when keeping it would be redundant: without a title it
    /// becomes the title; with the same text as the title it is a duplicate. A different
    /// heading stays.
    Title,
    /// Keep it in the body, and use it as the title when there is none.
    Heading,
    /// Change nothing.
    Keep,
}

/// How a thematic break `---` shows in Word (BRK-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThematicBreak {
    /// A bordered empty paragraph.
    Rule,
    /// The same paragraph, hidden in Word and still restored as `---`.
    Hidden,
}

/// PDF engine selection (SPEC §11, V2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PdfEngine {
    /// First available engine: Word, then LibreOffice, then ONLYOFFICE. Never the theme.
    Auto,
    /// Microsoft Word.
    Word,
    /// LibreOffice.
    Libreoffice,
    /// The `x2t` converter of ONLYOFFICE Desktop Editors or Euro-Office (4.10): a choice of
    /// the conversion, never a profile option or a front matter, where Formwork 4.9 cannot
    /// read it (PRF-09, FMT-12).
    Onlyoffice,
    /// The theme of the profile, or a built-in theme, rendered through Typst: a
    /// choice of the conversion or of the document, never a profile option, since
    /// Formwork 4.0 refuses it there. `typst`, as 4.0 spelled it, reads as this.
    #[serde(alias = "typst")]
    Theme,
}

/// One variant of a profile family with its template and its theme, resolved by
/// [`FamilyPackage::resolve`]: what the engines convert with.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfilePackage {
    /// The variant merged with the family data.
    pub profile: Profile,
    /// Bytes of the Word template named by `profile.template`; `None` for a language with
    /// a theme only. [`ProfilePackage::word_template`] says why it is missing.
    pub template: Option<Vec<u8>>,
    /// The family's theme with this language's header and footer; `None` without a theme
    /// part.
    pub theme: Option<Theme>,
    /// The variant makes its PDF from the theme by default (`theme: { pdf: default }`).
    pub pdf_from_theme: bool,
    /// The theme files of the family by path inside the package (`theme/logo.svg`), which
    /// the theme outputs read: the logo and the custom Typst and CSS. Empty without a
    /// theme part.
    pub theme_files: BTreeMap<String, Vec<u8>>,
    /// The family's organization, which a theme shows unless the document names its own
    /// (front matter `organization`).
    pub organization: Option<String>,
    /// Key of the variant in its family, e.g. `fr`.
    pub lang: String,
    /// Hash of the family package ([`FamilyPackage::hash`]), recorded in each DOCX.
    pub hash: String,
}

impl Profile {
    /// The front matter key the field `key` reads ([`Field::source_or`]); `key` itself for
    /// a key with no field.
    pub fn source_of<'a>(&'a self, key: &'a str) -> &'a str {
        self.fields
            .get(key)
            .map_or(key, |field| field.source_or(key))
    }

    /// The option of the field `key` (a `choice:` group or a drop-down list) that `value` names: one of the field's own
    /// options as written, else the option an alias of another language stands for
    /// (`Limitée` → `Restricted`, TPL-22), else `value` itself. Case and surrounding
    /// spaces do not count, but of several aliases the one in the very case of `value` wins.
    pub fn option_for<'a>(&'a self, key: &str, value: &'a str) -> &'a str {
        let same = |a: &str| a.trim().to_lowercase() == value.trim().to_lowercase();
        let options = self
            .fields
            .get(key)
            .map_or(&[][..], |f| f.options.as_slice());
        if options.iter().any(|option| same(option)) {
            return value;
        }
        let mut aliases = self.option_aliases.get(key).into_iter().flatten();
        let exact = aliases
            .clone()
            .find(|(alias, _)| alias.trim() == value.trim());
        exact
            .or_else(|| aliases.find(|(alias, _)| same(alias)))
            .map_or(value, |(_, option)| option.as_str())
    }

    /// Adds `field` under `key`, or under `key-2`, `key-3`… when the key is taken, and
    /// returns the key used (SPEC §10). A renamed field still reads the front matter key
    /// `key`, unless it already reads another one.
    pub fn add_field(&mut self, key: String, mut field: Field) -> String {
        let mut unique = key.clone();
        let mut n = 1;
        while self.fields.contains_key(&unique) {
            n += 1;
            unique = format!("{key}-{n}");
        }
        if unique != key {
            field.source.get_or_insert(key);
        }
        self.fields.insert(unique.clone(), field);
        unique
    }

    /// Name of the style to use for `role`: the override, else the default name.
    pub fn style(&self, role: StyleRole) -> &str {
        self.styles
            .get(&role)
            .map(String::as_str)
            .unwrap_or_else(|| role.default_name())
    }
}

impl StyleRole {
    /// The Formwork default style name of this role (SPEC §7).
    fn default_name(self) -> &'static str {
        match self {
            Self::Heading1 => "Heading 1",
            Self::Heading2 => "Heading 2",
            Self::Heading3 => "Heading 3",
            Self::Heading4 => "Heading 4",
            Self::Heading5 => "Heading 5",
            Self::Heading6 => "Heading 6",
            Self::Body | Self::TableText => "Normal",
            Self::CodeChar => "Code Char",
            Self::CodeBlock => "Code Block",
            Self::ListBullet => "List Bullet",
            Self::ListNumber => "List Number",
            Self::Quote => "Quote",
            Self::CalloutNote => "Callout Note",
            Self::CalloutTip => "Callout Tip",
            Self::CalloutImportant => "Callout Important",
            Self::CalloutWarning => "Callout Warning",
            Self::CalloutCaution => "Callout Caution",
            Self::Table => "Table Grid",
            Self::Hyperlink => "Hyperlink",
            Self::FootnoteText => "Footnote Text",
            Self::HorizontalRule => "Horizontal Rule",
        }
    }
}

impl Options {
    /// Returns these options with every option set in `overrides` replaced.
    pub fn with_overrides(&self, overrides: &Options) -> Options {
        Options {
            first_h1: overrides.first_h1.or(self.first_h1),
            strip_heading_numbers: overrides
                .strip_heading_numbers
                .or(self.strip_heading_numbers),
            date_format: overrides
                .date_format
                .clone()
                .or_else(|| self.date_format.clone()),
            code_theme: overrides
                .code_theme
                .clone()
                .or_else(|| self.code_theme.clone()),
            pdf_engine: overrides.pdf_engine.or(self.pdf_engine),
            author_separator: overrides
                .author_separator
                .clone()
                .or_else(|| self.author_separator.clone()),
            styles_from_samples: overrides.styles_from_samples.or(self.styles_from_samples),
            thematic_break: overrides.thematic_break.or(self.thematic_break),
            page_break_after_toc: overrides.page_break_after_toc.or(self.page_break_after_toc),
            toc_update_on_open: overrides.toc_update_on_open.or(self.toc_update_on_open),
            clean_file_names: overrides.clean_file_names.or(self.clean_file_names),
            math: overrides.math.or(self.math),
            mermaid: overrides.mermaid.or(self.mermaid),
        }
    }
}

impl ProfilePackage {
    /// A package of one variant made in memory from a profile and its template, e.g. for
    /// tests. Its language is the template's ([`template_lang`]).
    pub fn new(profile: Profile, template: Vec<u8>) -> Result<Self, Error> {
        let lang = template_lang(&template);
        Ok(FamilyPackage::single(profile, lang, template)
            .resolve(None)?
            .value)
    }

    /// The bytes of the Word template, which a Word document and its PDF need. A language
    /// with a theme only fails with [`Error::Usage`] naming the profile and the language.
    pub fn word_template(&self) -> Result<&[u8], Error> {
        self.template.as_deref().ok_or_else(|| {
            Error::Usage(message::usage_no_word_template(
                &self.profile.id,
                &self.lang,
            ))
        })
    }

    /// What this language can produce: from its Word template, its theme, or both.
    pub fn parts(&self) -> Parts {
        Parts::of(self.template.is_some(), self.theme.is_some())
    }
}

/// Lets serde skip `false` flags when writing `profile.yaml`.
pub(crate) fn is_false(flag: &bool) -> bool {
    !flag
}

#[cfg(test)]
pub(crate) mod tests;
