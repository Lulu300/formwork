//! Profiles: the settings the engine converts with, and the store of installed profiles
//! (SPEC §6.1). The stored format, a family of language variants, is in [`crate::family`].

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{BufReader, Cursor, ErrorKind, Read};
use std::path::PathBuf;
use std::str::FromStr;

use chrono::Utc;
use indexmap::IndexMap;
use serde::de::{self, Visitor};
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::family::{
    FamilyPackage, PackageSummary, ProfileFamily, VariantPackage, VariantPreviews,
    built_in_default, needs_later_formwork, template_lang,
};
use crate::home;
use crate::layout::{Layout, PageNumbers};
use crate::message;
use crate::theme::{Parts, Theme};
use crate::typography::Typography;
use crate::warning::{Output, Warning};

/// The settings of one profile variant merged with its family data: what the engine
/// converts with. It is also the whole `profile.yaml` of format 1 (Formwork 2.0.0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Unique id, e.g. `corp-fr`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// File name of the Word template inside the package (`.docx` or `.dotx`); `None` for
    /// a language with a theme only (V4-D12). Format 1 always has one.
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

/// How one front matter key maps to the template.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    /// Place in the template; `None` only when the field is disabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// Front matter key to read; the field key when `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The conversion fails when the value is empty (SPEC §6.2).
    #[serde(skip_serializing_if = "is_false")]
    pub required: bool,
    /// Date format (`dd/MM/yyyy`) or version format (`x.yz`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// The values offered in the form, in template order: the options of a `choice:`
    /// group or of a drop-down list, or a list for any other place (V4.12). A value
    /// outside them warns: TPL-06 for a `choice:` group, TPL-25 for a drop-down list,
    /// TPL-41 elsewhere.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// The field holds several values (V4.12): a YAML list in the front matter, one value
    /// per line in an explicit value or a default. A `choice:` group checks a box for
    /// each; a text place shows them as [`join`](Self::join) says (TPL-41).
    #[serde(skip_serializing_if = "is_false")]
    pub multiple: bool,
    /// How the values of a `multiple` field are written into a text place or a content
    /// control; one per line when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join: Option<Join>,
    /// Value used when neither an explicit value nor the front matter gives one (D8).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<FieldDefault>,
    /// The template place is left untouched.
    #[serde(skip_serializing_if = "is_false")]
    pub disabled: bool,
    /// Name shown in the conversion form; the UI falls back to the key (D7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// How the values of a field with several values are written into a text place or a
/// content control (V4.12, TPL-41).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Join {
    /// One value per line: a line break (`w:br`) between two values.
    #[default]
    Line,
    /// On one line, separated by a comma and a space.
    Comma,
}

impl Join {
    /// The text between two values.
    pub fn separator(self) -> &'static str {
        match self {
            Self::Line => "\n",
            Self::Comma => ", ",
        }
    }
}

/// The default value of a field (D8): a fixed text, or for a date field a date found at
/// conversion. Written as a string, or as `{date: conversion}` / `{date: file}`. A number
/// or boolean written without quotes is read as its text; YAML reads `1.10` as a number,
/// so it comes back as `1.1`: quote it to keep it as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum FieldDefault {
    /// This text, e.g. `Limitée`.
    Fixed(String),
    /// A date taken when converting.
    Date {
        /// Which date.
        date: DateDefault,
    },
}

/// The date a `{date: …}` default stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DateDefault {
    /// The day of the conversion.
    Conversion,
    /// The modification day of the input file.
    File,
}

/// The days a date default can stand for, ISO `YYYY-MM-DD`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DefaultDates {
    /// The day of the conversion.
    pub conversion: String,
    /// The modification day of the input file; `None` when it is unknown.
    pub file: Option<String>,
}

impl Field {
    /// The front matter key this field reads: its `source`, else its own `key`.
    pub fn source_or<'a>(&'a self, key: &'a str) -> &'a str {
        self.source.as_deref().unwrap_or(key)
    }

    /// Whether this field, filed under `key`, takes several values: it is `multiple` and
    /// its source can hold them. `multiple` on a source that holds one value (`date`,
    /// `version`, ...) stays in the file as written but has no effect (TPL-41).
    pub fn holds_several(&self, key: &str) -> bool {
        self.multiple && crate::front_matter::holds_several(self.source_or(key))
    }

    /// The text between two values of this field when it is `multiple`: a line break,
    /// unless its `join` says a comma.
    pub fn separator(&self) -> &'static str {
        self.join.unwrap_or_default().separator()
    }
}

impl FieldDefault {
    /// The fixed text of this default; `None` for a date default.
    pub fn fixed(&self) -> Option<&str> {
        match self {
            Self::Fixed(text) => Some(text),
            Self::Date { .. } => None,
        }
    }

    /// The value this default gives on the days `dates`: the fixed text, or the ISO date.
    pub fn value(&self, dates: &DefaultDates) -> Option<String> {
        match self {
            Self::Fixed(text) => Some(text.clone()),
            Self::Date {
                date: DateDefault::Conversion,
            } => Some(dates.conversion.clone()),
            Self::Date {
                date: DateDefault::File,
            } => dates.file.clone(),
        }
    }
}

impl<'de> Deserialize<'de> for FieldDefault {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(FieldDefaultVisitor)
    }
}

/// Reads a [`FieldDefault`] from a scalar or a `{date: …}` mapping.
struct FieldDefaultVisitor;

impl<'de> Visitor<'de> for FieldDefaultVisitor {
    type Value = FieldDefault;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a text, or {date: conversion} or {date: file}")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<FieldDefault, E> {
        Ok(FieldDefault::Fixed(text.to_owned()))
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<FieldDefault, E> {
        self.visit_str(&value.to_string())
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<FieldDefault, E> {
        self.visit_str(&value.to_string())
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<FieldDefault, E> {
        self.visit_str(&value.to_string())
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<FieldDefault, E> {
        self.visit_str(&value.to_string())
    }

    fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<FieldDefault, A::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct DateKey {
            date: DateDefault,
        }
        let key = DateKey::deserialize(de::value::MapAccessDeserializer::new(map))?;
        Ok(FieldDefault::Date { date: key.date })
    }
}

impl From<&str> for FieldDefault {
    fn from(text: &str) -> Self {
        Self::Fixed(text.to_owned())
    }
}

/// Place in the template that receives a field value. Written as `<kind>:<name>` in YAML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Target {
    /// `cc:<tag>`: content control with this tag or title.
    ContentControl(String),
    /// `prop:<name>`: core or custom document property.
    Property(String),
    /// `text:<placeholder>[#n]`: literal text in body, headers and footers (TPL-01 to TPL-04).
    Text {
        /// The placeholder text, e.g. `x.yz`.
        placeholder: String,
        /// 1-based occurrence to replace; every occurrence when `None` (TPL-02).
        occurrence: Option<usize>,
    },
    /// `choice:<label>`: checkbox group next to this label (TPL-06).
    Choice(String),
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
    /// characters than letters, digits, `-`, `_` and `.` go; `true` when unset (D16).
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
    /// First available engine: Word, then LibreOffice, then ONLYOFFICE. Never the theme
    /// (V4-D10).
    Auto,
    /// Microsoft Word.
    Word,
    /// LibreOffice.
    Libreoffice,
    /// The `x2t` converter of ONLYOFFICE Desktop Editors or Euro-Office (4.10): a choice of
    /// the conversion, never a profile option or a front matter, where Formwork 4.9 cannot
    /// read it (PRF-09, FMT-12).
    Onlyoffice,
    /// The theme of the profile, or a built-in theme, rendered through Typst (V4-D12): a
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

/// The folder where installed profiles live, one `<id>.formwork-profile` file each.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    location: Location,
}

/// Where a [`ProfileStore`] finds its folder.
#[derive(Debug, Clone)]
enum Location {
    /// This folder.
    Folder(PathBuf),
    /// The profile folder of this Formwork folder, read from its `config.json` at each use.
    Home(PathBuf),
}

/// File extension of a profile package.
const PACKAGE_EXTENSION: &str = "formwork-profile";
/// Id of the profile built into Formwork, used when neither the caller nor the document
/// names a profile.
pub const DEFAULT_PROFILE_ID: &str = "default";
/// Display name of the built-in `default` profile; a profile that replaces it keeps it.
pub const DEFAULT_PROFILE_NAME: &str = "Default";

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
    /// spaces do not count.
    pub fn option_for<'a>(&'a self, key: &str, value: &'a str) -> &'a str {
        let same = |a: &str| a.trim().to_lowercase() == value.trim().to_lowercase();
        let options = self
            .fields
            .get(key)
            .map_or(&[][..], |f| f.options.as_slice());
        if options.iter().any(|option| same(option)) {
            return value;
        }
        self.option_aliases
            .get(key)
            .and_then(|aliases| aliases.iter().find(|(alias, _)| same(alias)))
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

impl ProfileStore {
    /// Opens the store in `dir`. The folder is created on first save.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            location: Location::Folder(dir.into()),
        }
    }

    /// Opens the store of the Formwork folder `home`: its profile folder
    /// ([`home::profiles_dir`]), looked up again at each use, so that a changed folder
    /// takes effect at once.
    pub fn in_home(home: impl Into<PathBuf>) -> Self {
        Self {
            location: Location::Home(home.into()),
        }
    }

    /// The folder in use. A folder set in `config.json` that cannot be reached is an
    /// error naming it.
    pub fn dir(&self) -> Result<PathBuf, Error> {
        match &self.location {
            Location::Folder(dir) => Ok(dir.clone()),
            Location::Home(home) => home::profiles_dir(home),
        }
    }

    /// Lists the installed profile families and the built-in `default`, sorted by id. An
    /// installed profile with the id `default` replaces the built-in one.
    ///
    /// A package that cannot be read or parsed, or whose file name differs from its id
    /// (`load` could not find it), is skipped with a `PRF-01` warning naming the file; the
    /// other profiles stay available. A package of a later format than this Formwork reads
    /// is skipped with a `PRF-06` warning. An unknown theme setting adds its `SMP-04`, an
    /// option that asks for the theme PDF its `PRF-09`, previews that cannot be read their
    /// `PRF-05` and unsafe entries their `PRF-07`. A missing folder lists as empty; only an
    /// existing folder that cannot be read is an error.
    pub fn list(&self) -> Result<Output<Vec<ProfileFamily>>, Error> {
        let mut profiles = Vec::new();
        let mut warnings = Vec::new();
        match fs::read_dir(self.dir()?) {
            Ok(entries) => {
                for entry in entries {
                    let path = entry?.path();
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let Some(file_id) = package_id(&name) else {
                        continue;
                    };
                    let loaded = File::open(&path)
                        .map_err(Error::from)
                        .and_then(|file| FamilyPackage::family_from_reader(BufReader::new(file)));
                    match loaded {
                        // `load` finds a package by its file name, so `list` must agree.
                        Ok(read) if file_id != read.value.id => {
                            let id = &read.value.id;
                            warnings.push(Warning::new(message::prf_01_misnamed(
                                path.display(),
                                format!("{id:?}"),
                                format!("{id}.{PACKAGE_EXTENSION}"),
                            )));
                        }
                        Ok(read) => {
                            warnings.extend(read.warnings);
                            profiles.push(read.value);
                        }
                        Err(e) if needs_later_formwork(&e) => warnings
                            .push(Warning::new(message::prf_06_newer_format(path.display()))),
                        Err(e) => warnings
                            .push(Warning::new(message::prf_01_unreadable(path.display(), e))),
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        if !profiles.iter().any(|p| p.id == DEFAULT_PROFILE_ID) {
            profiles.push(built_in_default()?.family);
        }
        profiles.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Output {
            value: profiles,
            warnings,
        })
    }

    /// The ids of the installed profile packages, sorted, from their file names alone: a
    /// package is not opened, so one that `list` would skip is named here. The built-in
    /// `default` is not in it unless installed. A missing folder lists as empty.
    pub fn list_ids(&self) -> Result<Vec<String>, Error> {
        let mut ids = Vec::new();
        match fs::read_dir(self.dir()?) {
            Ok(entries) => {
                for entry in entries {
                    let name = entry?.file_name();
                    ids.extend(package_id(&name.to_string_lossy()).map(str::to_owned));
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        ids.sort();
        Ok(ids)
    }

    /// This store with its folder resolved now: for an operation that tests many profiles,
    /// so that `config.json` is read once, not at each test.
    pub fn pinned(&self) -> Result<Self, Error> {
        Ok(Self::new(self.dir()?))
    }

    /// The family of an installed profile, as [`ProfileStore::load`] reads it but without
    /// the templates and the other files, and with the same errors: what a caller that
    /// needs only its settings, such as `modified`, opens. The id `default` gives the
    /// built-in profile when none is installed.
    pub fn load_family(&self, id: &str) -> Result<ProfileFamily, Error> {
        match self.open(id)? {
            Some(file) => Ok(FamilyPackage::family_from_reader(file)?.value),
            None => Ok(built_in_default()?.family),
        }
    }

    /// Reads a single entry (e.g. one variant template or a theme logo) from an installed
    /// profile package without unpacking the rest of the archive; `None` when absent.
    pub fn read_entry(&self, id: &str, entry: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(file) = self.open(id)? else {
            let default = built_in_default()?;
            return Ok(default
                .templates
                .get(entry)
                .or_else(|| default.theme_files.get(entry))
                .or_else(|| default.unknown_files.get(entry))
                .cloned());
        };
        FamilyPackage::read_entry_from_reader(file, entry)
    }

    /// Reads only the `theme/` files of an installed profile without unpacking templates,
    /// originals or previews.
    pub fn load_theme_files(&self, id: &str) -> Result<BTreeMap<String, Vec<u8>>, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::theme_files_from_reader(file),
            None => Ok(built_in_default()?.theme_files),
        }
    }

    /// Loads one profile family with its templates; [`Error::ProfileNotFound`] if absent.
    /// The id `default` loads the built-in profile when none is installed. A format 1 file
    /// loads as a family of one variant, and stays as it is on disk until it is saved.
    pub fn load(&self, id: &str) -> Result<FamilyPackage, Error> {
        let Some(mut file) = self.open(id)? else {
            return built_in_default();
        };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        FamilyPackage::from_bytes(&bytes)
    }

    /// One language of an installed profile, `lang` else the default one, as
    /// [`ProfileStore::load`] followed by [`FamilyPackage::variant`] gives it, with the same
    /// errors and warnings, but reading of the package only `profile.yaml`, the zip
    /// directories, and that language's template and previews and the theme files whole:
    /// never the originals, the other languages' previews or the entries this Formwork does
    /// not know, and the other templates only a piece at a time through the hash. What a
    /// conversion or a theme render needs. A language the profile lacks gives the
    /// default one with a PRF-03 warning; a damaged entry that only a whole read finds,
    /// such as another language's preview image, gives the warning a load gives only when
    /// it is that language's.
    pub fn load_variant(
        &self,
        id: &str,
        lang: Option<&str>,
    ) -> Result<Output<VariantPackage>, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::variant_from_reader(file, lang),
            None => built_in_default()?.variant(lang),
        }
    }

    /// The previews of one language of an installed profile, `lang` else the default one,
    /// and the Word hash they are current with, as [`ProfileStore::load`] followed by
    /// [`FamilyPackage::variant_previews`] gives them, with the same errors and warnings,
    /// but reading of the package only `profile.yaml`, the zip directories and that
    /// language's previews whole, and the templates a piece at a time through the hash.
    pub fn load_previews(
        &self,
        id: &str,
        lang: Option<&str>,
    ) -> Result<Output<VariantPreviews>, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::previews_from_reader(file, lang),
            None => built_in_default()?.variant_previews(lang),
        }
    }

    /// The [`PackageSummary`] of an installed profile: its family, its warnings as
    /// [`ProfileStore::list`] gives them, its preview records and the digests that stand
    /// for its hashes, read from `profile.yaml` and the zip directories alone. What finding
    /// a render made before needs. The id `default` gives the built-in profile when none is
    /// installed.
    pub fn load_summary(&self, id: &str) -> Result<PackageSummary, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::summary_from_reader(file),
            None => {
                FamilyPackage::summary_from_reader(Cursor::new(built_in_default()?.to_bytes()?))
            }
        }
    }

    /// The package file of the installed profile `id`, buffered; `None` for the built-in
    /// `default` when none is installed, and [`Error::ProfileNotFound`] for another id.
    fn open(&self, id: &str) -> Result<Option<BufReader<File>>, Error> {
        match File::open(self.path_of(id)?) {
            Ok(file) => Ok(Some(BufReader::new(file))),
            Err(e) if e.kind() == ErrorKind::NotFound && id == DEFAULT_PROFILE_ID => Ok(None),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Error::ProfileNotFound(id.to_owned())),
            Err(e) => Err(e.into()),
        }
    }

    /// Whether a profile file with this id is installed. The built-in `default` alone is not.
    pub fn is_installed(&self, id: &str) -> Result<bool, Error> {
        Ok(self.path_of(id)?.is_file())
    }

    /// Deletes an installed profile and its pending templates; [`Error::ProfileNotFound`]
    /// if absent. Removing an installed `default` brings back the built-in one; the
    /// built-in itself, installed nowhere, cannot be removed.
    pub fn remove(&self, id: &str) -> Result<(), Error> {
        self.drop_all_pending(id)?;
        match fs::remove_file(self.path_of(id)?) {
            Err(e) if e.kind() == ErrorKind::NotFound && id == DEFAULT_PROFILE_ID => Err(
                Error::Usage(message::usage_built_in_profile(DEFAULT_PROFILE_ID)),
            ),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Error::ProfileNotFound(id.to_owned())),
            Err(e) => Err(e.into()),
            Ok(()) => Ok(()),
        }
    }

    /// Installs or replaces a profile, in format 2, stamped with the time of the save
    /// (`modified`, UTC). Returns the saved family. The package goes to a temporary file in
    /// the same folder, renamed over the old one, so a reader never sees half a package.
    pub fn save(&self, package: &FamilyPackage) -> Result<ProfileFamily, Error> {
        self.save_flushed(package).map(|(family, _)| family)
    }

    /// As [`ProfileStore::save`], and also returns the file when its file system could not
    /// confirm a full flush to disk (see [`home::write_atomic_flushed`]), so that the
    /// caller can warn (ENC-06.flush-weakened).
    pub fn save_flushed(
        &self,
        package: &FamilyPackage,
    ) -> Result<(ProfileFamily, Option<PathBuf>), Error> {
        let mut stamped = package.clone();
        stamped.family.modified = Some(Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());
        let weakened = self.install_flushed(&stamped)?;
        Ok((stamped.family, weakened))
    }

    /// Installs or replaces a profile as it is, keeping its `modified`, e.g. one imported
    /// from a file. Atomic, as [`ProfileStore::save`].
    pub fn install(&self, package: &FamilyPackage) -> Result<(), Error> {
        self.install_flushed(package).map(|_| ())
    }

    /// As [`ProfileStore::install`], and also returns the file when its file system could
    /// not confirm a full flush to disk, as [`ProfileStore::save_flushed`] does.
    pub fn install_flushed(&self, package: &FamilyPackage) -> Result<Option<PathBuf>, Error> {
        let path = self.path_of(&package.family.id)?;
        let full_flush = home::write_atomic_flushed(&path, &package.to_bytes()?)?;
        Ok((!full_flush).then_some(path))
    }

    /// File of the profile `id`; an id that is not a plain file name is rejected.
    pub(crate) fn path_of(&self, id: &str) -> Result<PathBuf, Error> {
        Ok(self.dir()?.join(package_file(id)?))
    }
}

/// The file name of the package of profile `id`, `<id>.formwork-profile`. An id that is
/// not a plain file name is rejected.
pub fn package_file(id: &str) -> Result<String, Error> {
    Ok(format!(
        "{}.{PACKAGE_EXTENSION}",
        plain_name(id, "profile id")?
    ))
}

/// `name` when it is a plain file name on every system, so that joined to a folder it
/// stays inside it: one normal path component, without a character Windows forbids in a
/// file name (`:` makes `C:` a drive). Else an error naming it as `what`, e.g. "language".
pub(crate) fn plain_name<'a>(name: &'a str, what: &str) -> Result<&'a str, Error> {
    let forbidden = |c: char| c.is_control() || r#"<>:"|?*/\"#.contains(c);
    let mut components = std::path::Path::new(name).components();
    let single = matches!(
        (components.next(), components.next()),
        (Some(std::path::Component::Normal(_)), None)
    );
    if !single || name.contains(forbidden) {
        return Err(Error::Profile(format!("invalid {what} {name:?}")));
    }
    Ok(name)
}

/// The profile id a package file name stands for; `None` for another file.
pub fn package_id(file_name: &str) -> Option<&str> {
    file_name
        .strip_suffix(PACKAGE_EXTENSION)?
        .strip_suffix('.')
        .filter(|id| !id.is_empty())
}

impl FromStr for Target {
    type Err = Error;

    /// Parses `cc:<tag>`, `prop:<name>`, `text:<placeholder>[#n]` or `choice:<label>`.
    fn from_str(s: &str) -> Result<Self, Error> {
        let (kind, value) = s
            .split_once(':')
            .ok_or_else(|| Error::Profile(format!("target {s:?} has no `<kind>:` prefix")))?;
        if value.is_empty() {
            return Err(Error::Profile(format!("target {s:?} has an empty value")));
        }
        match kind {
            "cc" => Ok(Self::ContentControl(value.to_owned())),
            "prop" => Ok(Self::Property(value.to_owned())),
            "choice" => Ok(Self::Choice(value.to_owned())),
            "text" => {
                let (placeholder, occurrence) = match value.rsplit_once('#') {
                    Some((placeholder, n)) => (placeholder, Some(parse_occurrence(s, n)?)),
                    None => (value, None),
                };
                if placeholder.is_empty() {
                    return Err(Error::Profile(format!("target {s:?} has an empty value")));
                }
                Ok(Self::Text {
                    placeholder: placeholder.to_owned(),
                    occurrence,
                })
            }
            _ => Err(Error::Profile(format!(
                "target {s:?} has an unknown kind {kind:?}"
            ))),
        }
    }
}

/// Parses the 1-based `#n` occurrence of a `text:` target.
fn parse_occurrence(target: &str, n: &str) -> Result<usize, Error> {
    n.parse::<usize>()
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| Error::Profile(format!("target {target:?} has a bad occurrence #{n}")))
}

impl fmt::Display for Target {
    /// Writes the `<kind>:<name>` form read by [`Target::from_str`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ContentControl(tag) => write!(f, "cc:{tag}"),
            Self::Property(name) => write!(f, "prop:{name}"),
            Self::Choice(label) => write!(f, "choice:{label}"),
            Self::Text {
                placeholder,
                occurrence: None,
            } => write!(f, "text:{placeholder}"),
            Self::Text {
                placeholder,
                occurrence: Some(n),
            } => write!(f, "text:{placeholder}#{n}"),
        }
    }
}

impl TryFrom<String> for Target {
    type Error = Error;

    fn try_from(s: String) -> Result<Self, Error> {
        s.parse()
    }
}

impl From<Target> for String {
    fn from(target: Target) -> String {
        target.to_string()
    }
}

/// Lets serde skip `false` flags when writing `profile.yaml`.
pub(crate) fn is_false(flag: &bool) -> bool {
    !flag
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Cursor, Read, Write};

    use zip::write::SimpleFileOptions;
    use zip::{ZipArchive, ZipWriter};

    use super::*;

    #[test]
    fn tpl_41_multiple_on_a_single_value_source_is_kept_but_has_no_effect() {
        let yaml = SPEC_YAML.replace(
            "  version:    { target: \"text:x.yz\", format: \"x.yz\" }",
            "  version:    { target: \"text:x.yz\", format: \"x.yz\", multiple: true }",
        );
        let profile = serde_saphyr::from_str::<Profile>(&yaml).unwrap();
        let version = &profile.fields["version"];
        assert!(version.multiple && !version.holds_several("version"));
        // An alias of a key that holds several still does.
        let alias = Field {
            multiple: true,
            source: Some("date".into()),
            ..version.clone()
        };
        assert!(!alias.holds_several("issued"));
        let custom = Field {
            source: None,
            ..alias
        };
        assert!(custom.holds_several("scope"));
        // The file keeps what the user wrote.
        assert!(
            serde_saphyr::to_string(&profile)
                .unwrap()
                .contains("multiple: true")
        );
    }

    /// The format 1 example of SPEC §6.1, verbatim apart from comments.
    pub(crate) const SPEC_YAML: &str = r#"
id: corp-fr
name: Corporate document (FR)
template: template.docx
output_name: "{title}-FR-V{version}"
body:
  start: after-toc
fields:
  title:      { target: "text:TITRE", required: true }
  version:    { target: "text:x.yz", format: "x.yz" }
  scope:      { target: "text:Groupe XXX" }
  applicable: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy" }
  issued:     { source: date, target: "text:XX juin 2026", format: "dd MMMM yyyy" }
  owner:      { target: "text:Prénom NOM et rôle#1" }
  approvers:  { target: "text:Prénom NOM et rôle#2" }
  access:     { target: "choice:Accessibilité", options: [Libre, Groupe, Limitée, Confidentielle], default: Limitée }
  status:     { disabled: true }
version_table:
  header: [Version, Date, Suivi des versions]
  columns: [version, date, changes]
  date_format: "MM/yy"
  order: oldest-first
styles:
  code_block: "Code Block"
  table: "Table Grid Light"
  table_text: "Texte tableau"
options:
  first_h1: title
  strip_heading_numbers: true
  date_format: "dd/MM/yyyy"
  code_theme: "InspiredGitHub"
  pdf_engine: auto
"#;

    pub(crate) fn spec_profile() -> Profile {
        serde_saphyr::from_str(SPEC_YAML).unwrap()
    }

    /// A tiny zip standing in for a `.docx`.
    pub(crate) fn fake_docx() -> Vec<u8> {
        zip_of(&[("word/document.xml", b"<w:document/>")])
    }

    pub(crate) fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    /// The SPEC profile under `id`, as a family of one `fr` variant.
    pub(crate) fn package(id: &str) -> FamilyPackage {
        let mut profile = spec_profile();
        profile.id = id.to_owned();
        FamilyPackage::single(profile, "fr".into(), fake_docx())
    }

    #[test]
    fn spec_example_parses() {
        let profile = spec_profile();
        assert_eq!(profile.id, "corp-fr");
        assert_eq!(profile.body.start, BodyStart::AfterToc);
        assert_eq!(profile.fields.len(), 9);
        assert_eq!(profile.fields["issued"].source.as_deref(), Some("date"));
        assert!(profile.fields["status"].disabled);
        assert_eq!(profile.fields["access"].default, Some("Limitée".into()));
        assert_eq!(
            profile.fields["owner"].target,
            Some(Target::Text {
                placeholder: "Prénom NOM et rôle".into(),
                occurrence: Some(1)
            })
        );
        assert_eq!(
            profile.version_table.as_ref().unwrap().order,
            HistoryOrder::OldestFirst
        );
        assert_eq!(profile.options.pdf_engine, Some(PdfEngine::Auto));
    }

    #[test]
    fn d8_defaults_read_as_text_or_as_a_date() {
        let yaml = "fields:\n  a: { default: Limitée }\n  b: { default: { date: conversion } }\n  c: { default: { date: file } }\n  d: { default: \"1.10\" }\n  e: { default: 2 }\n  f: { default: true }\n";
        #[derive(Deserialize, Serialize)]
        struct Fields {
            fields: IndexMap<String, Field>,
        }
        let parsed: Fields = serde_saphyr::from_str(yaml).unwrap();
        let defaults: Vec<_> = parsed.fields.values().map(|f| f.default.clone()).collect();
        assert_eq!(
            defaults,
            [
                Some(FieldDefault::Fixed("Limitée".into())),
                Some(FieldDefault::Date {
                    date: DateDefault::Conversion
                }),
                Some(FieldDefault::Date {
                    date: DateDefault::File
                }),
                Some(FieldDefault::Fixed("1.10".into())),
                Some(FieldDefault::Fixed("2".into())),
                Some(FieldDefault::Fixed("true".into())),
            ]
        );
        let again: Fields =
            serde_saphyr::from_str(&serde_saphyr::to_string(&parsed).unwrap()).unwrap();
        assert_eq!(again.fields, parsed.fields);
        let json = serde_json::to_value(&parsed.fields["b"]).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "default": { "date": "conversion" } })
        );
    }

    #[test]
    fn spec_example_round_trips_with_field_order() {
        let profile = spec_profile();
        let yaml = serde_saphyr::to_string(&profile).unwrap();
        let again: Profile = serde_saphyr::from_str(&yaml).unwrap();
        assert_eq!(profile, again);
        let keys: Vec<_> = again.fields.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            [
                "title",
                "version",
                "scope",
                "applicable",
                "issued",
                "owner",
                "approvers",
                "access",
                "status"
            ]
        );
    }

    #[test]
    fn target_forms_parse_and_display() {
        let cases = [
            ("cc:doc-title", Target::ContentControl("doc-title".into())),
            ("prop:Title", Target::Property("Title".into())),
            (
                "text:x.yz",
                Target::Text {
                    placeholder: "x.yz".into(),
                    occurrence: None,
                },
            ),
            (
                "text:Name#2",
                Target::Text {
                    placeholder: "Name".into(),
                    occurrence: Some(2),
                },
            ),
            (
                "choice:Accessibilité",
                Target::Choice("Accessibilité".into()),
            ),
        ];
        for (text, target) in cases {
            assert_eq!(text.parse::<Target>().unwrap(), target, "{text}");
            assert_eq!(target.to_string(), text);
        }
    }

    #[test]
    fn bad_targets_fail() {
        let cases = [
            "",
            "title",
            "foo:bar",
            "cc:",
            "text:",
            "text:#1",
            "text:a#",
            "text:a#0",
            "text:a#x",
            "text:a#-1",
        ];
        for text in cases {
            assert!(
                matches!(text.parse::<Target>(), Err(Error::Profile(_))),
                "{text}"
            );
        }
    }

    #[test]
    fn style_uses_override_then_default() {
        let profile = spec_profile();
        assert_eq!(profile.style(StyleRole::CodeBlock), "Code Block");
        assert_eq!(profile.style(StyleRole::Table), "Table Grid Light");
        assert_eq!(profile.style(StyleRole::TableText), "Texte tableau");
        assert_eq!(profile.style(StyleRole::Heading1), "Heading 1");
        assert_eq!(profile.style(StyleRole::Body), "Normal");
        assert_eq!(profile.style(StyleRole::HorizontalRule), "Horizontal Rule");
    }

    #[test]
    fn overrides_win_and_unset_fall_back() {
        let base = Options {
            first_h1: Some(FirstH1::Title),
            date_format: Some("dd/MM/yyyy".into()),
            strip_heading_numbers: Some(true),
            ..Options::default()
        };
        let overrides = Options {
            first_h1: Some(FirstH1::Keep),
            code_theme: Some("Solarized".into()),
            ..Options::default()
        };
        let merged = base.with_overrides(&overrides);
        assert_eq!(merged.first_h1, Some(FirstH1::Keep));
        assert_eq!(merged.code_theme.as_deref(), Some("Solarized"));
        assert_eq!(merged.date_format.as_deref(), Some("dd/MM/yyyy"));
        assert_eq!(merged.strip_heading_numbers, Some(true));
        assert_eq!(merged.pdf_engine, None);
    }

    #[test]
    fn store_saves_lists_loads_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path().join("profiles"));
        let ids = |store: &ProfileStore| -> Vec<String> {
            store
                .list()
                .unwrap()
                .value
                .into_iter()
                .map(|p| p.id)
                .collect()
        };
        assert_eq!(ids(&store), ["default"]);

        store.save(&package("b-profile")).unwrap();
        store.save(&package("a-profile")).unwrap();
        assert_eq!(ids(&store), ["a-profile", "b-profile", "default"]);
        assert!(
            dir.path()
                .join("profiles/a-profile.formwork-profile")
                .is_file()
        );

        let mut changed = package("a-profile");
        changed.family.name = "Renamed".into();
        let saved = store.save(&changed).unwrap();
        let loaded = store.load("a-profile").unwrap();
        assert_eq!(loaded.family, saved);
        assert_eq!(loaded.templates, changed.templates);
        assert_eq!(ids(&store).len(), 3);
    }

    #[test]
    fn save_stamps_modified_and_install_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        let mut corp = package("corp");
        assert_eq!(corp.family.modified, None);
        let saved = store.save(&corp).unwrap();
        let stamp = saved.modified.clone().unwrap();
        assert!(
            stamp.len() == 20 && stamp.ends_with('Z') && stamp.as_bytes()[10] == b'T',
            "{stamp}"
        );
        assert_eq!(store.load("corp").unwrap().family.modified, Some(stamp));
        // The stamp is not content: the hash stays.
        assert_eq!(
            store.load("corp").unwrap().hash().unwrap(),
            corp.hash().unwrap()
        );
        corp.family.modified = Some("2020-01-02T03:04:05Z".into());
        store.install(&corp).unwrap();
        assert_eq!(store.load("corp").unwrap(), corp);
    }

    #[test]
    fn save_replaces_the_file_atomically_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.save(&package("corp")).unwrap();
        let mut changed = package("corp");
        changed.family.name = "Renamed".into();
        store.save(&changed).unwrap();
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["corp.formwork-profile"]);
        assert_eq!(store.load("corp").unwrap().family.name, "Renamed");
    }

    #[test]
    fn a_store_in_a_home_follows_its_config() {
        let home = tempfile::tempdir().unwrap();
        let store = ProfileStore::in_home(home.path());
        assert_eq!(store.dir().unwrap(), home.path().join("profiles"));
        let shared = home.path().join("shared");
        fs::create_dir(&shared).unwrap();
        home::Config {
            profiles_dir: Some(shared.clone()),
            ..home::Config::default()
        }
        .save(home.path())
        .unwrap();
        store.save(&package("corp")).unwrap();
        assert!(shared.join("corp.formwork-profile").is_file());

        fs::remove_dir_all(&shared).unwrap();
        let error = store.list().unwrap_err().to_string();
        assert!(error.contains(&shared.display().to_string()), "{error}");
        assert!(store.load("default").is_err());
    }

    #[test]
    fn store_skips_package_named_differently_from_its_id() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.save(&package("good")).unwrap();
        fs::copy(
            dir.path().join("good.formwork-profile"),
            dir.path().join("copy.formwork-profile"),
        )
        .unwrap();
        let listed = store.list().unwrap();
        let ids: Vec<_> = listed.value.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["default", "good"]);
        assert_eq!(listed.warnings.len(), 1);
        assert_eq!(listed.warnings[0].id, "PRF-01");
        assert!(listed.warnings[0].message.contains("copy.formwork-profile"));
    }

    #[test]
    fn store_skips_corrupt_package_with_warning() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.save(&package("good")).unwrap();
        fs::write(dir.path().join("broken.formwork-profile"), b"not a zip").unwrap();
        let listed = store.list().unwrap();
        let ids: Vec<_> = listed.value.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["default", "good"]);
        assert_eq!(listed.warnings.len(), 1);
        assert_eq!(listed.warnings[0].id, "PRF-01");
        assert!(
            listed.warnings[0]
                .message
                .contains("broken.formwork-profile")
        );
    }

    #[test]
    fn list_gives_the_families_and_warnings_of_a_full_read() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        let acme = package("acme");
        let (path, template) = acme.templates.iter().next().unwrap();
        let bytes = acme.to_bytes().unwrap();
        let mut yaml = Vec::new();
        let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
        archive
            .by_name("profile.yaml")
            .unwrap()
            .read_to_end(&mut yaml)
            .unwrap();
        // A bad preview record (PRF-05) and an unsafe entry (PRF-07) next to the template.
        let broken = zip_of(&[
            ("profile.yaml", &yaml),
            (path, template),
            ("notes.txt", &[1; 99]),
            ("previews/en/previews.yaml", b"pages: many"),
            ("../x", b"x"),
        ]);
        fs::write(dir.path().join("acme.formwork-profile"), &broken).unwrap();
        let full = FamilyPackage::from_bytes(&broken).unwrap();
        let listed = store.list().unwrap();
        assert_eq!(listed.value[0], full.family);
        let texts = |warnings: &[Warning]| {
            warnings
                .iter()
                .map(|w| w.message.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(texts(&listed.warnings), texts(&full.warnings));
        assert!(listed.warnings.iter().any(|w| w.id == "PRF-07"));
        assert_eq!(store.list_ids().unwrap(), ["acme"]);
        assert_eq!(store.load_family("acme").unwrap(), full.family);
        // A corrupt Word template is skipped with PRF-01, as a full read fails.
        let corrupt = zip_of(&[("profile.yaml", &yaml), (path, b"not a zip")]);
        fs::write(dir.path().join("acme.formwork-profile"), &corrupt).unwrap();
        let listed = store.list().unwrap();
        assert_eq!(listed.value.len(), 1, "only the built-in default");
        assert_eq!(listed.warnings[0].id, "PRF-01");
    }

    #[test]
    fn prf_06_store_skips_a_package_of_a_later_format_with_its_warning() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.save(&package("acme")).unwrap();
        let globex = package("globex");
        let yaml = format!(
            "format_version: 4\n{}",
            serde_saphyr::to_string(&globex.family).unwrap()
        );
        let path = dir.path().join("globex.formwork-profile");
        fs::write(
            &path,
            zip_of(&[
                ("profile.yaml", yaml.as_bytes()),
                ("template.docx", &fake_docx()),
            ]),
        )
        .unwrap();
        let listed = store.list().unwrap();
        let ids: Vec<_> = listed.value.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["acme", "default"]);
        assert_eq!(listed.warnings.len(), 1);
        assert_eq!(
            listed.warnings[0].text,
            message::prf_06_newer_format(path.display())
        );
        assert!(matches!(store.load("globex"), Err(Error::Unsupported(_))));
    }

    #[test]
    fn built_in_default_is_listed_and_loaded_until_one_is_installed() {
        let dir = tempfile::tempdir().unwrap();
        // The folder does not exist yet.
        let store = ProfileStore::new(dir.path().join("profiles"));
        let listed = store.list().unwrap().value;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "default");
        let built_in = store.load("default").unwrap();
        assert_eq!(built_in.family, listed[0]);
        assert_eq!(built_in.family.default_lang, "en");
        let profile = built_in.family.default_profile().unwrap();
        assert_eq!(profile.body.start, BodyStart::Marker);
        assert!(!store.is_installed("default").unwrap());

        let mut installed = package("default");
        installed.family.name = "Company".into();
        store.install(&installed).unwrap();
        let listed = store.list().unwrap().value;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Company");
        assert_eq!(store.load("default").unwrap(), installed);
        assert!(store.is_installed("default").unwrap());
    }

    #[test]
    fn a_variant_and_a_summary_read_what_a_load_reads() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        let corp = package("corp");
        store.install(&corp).unwrap();
        // The built-in `default` until one is installed, then the installed profiles.
        for id in ["default", "corp"] {
            let loaded = store.load(id).unwrap();
            for lang in [None, Some("fr-FR"), Some("de")] {
                let variant = store.load_variant(id, lang).unwrap();
                assert_eq!(variant, loaded.variant(lang).unwrap(), "{id} {lang:?}");
                let previews = store.load_previews(id, lang).unwrap();
                assert_eq!(previews, loaded.variant_previews(lang).unwrap());
            }
            let summary = store.load_summary(id).unwrap();
            assert_eq!(summary.family, loaded.family);
            assert_eq!(summary.warnings, loaded.warnings);
            let records: Vec<_> = summary.previews.values().map(|p| &p.record).collect();
            let shown: Vec<_> = loaded.previews.values().map(|p| &p.record).collect();
            assert_eq!(records, shown);
        }
        for missing in [
            store.load_variant("nope", None).map(drop),
            store.load_previews("nope", None).map(drop),
            store.load_summary("nope").map(drop),
        ] {
            assert!(matches!(missing, Err(Error::ProfileNotFound(id)) if id == "nope"));
        }
        assert!(matches!(
            store.load_variant("../x", None),
            Err(Error::Profile(_))
        ));
    }

    #[test]
    fn store_rejects_unknown_and_unsafe_ids() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        assert!(matches!(store.load("nope"), Err(Error::ProfileNotFound(id)) if id == "nope"));
        assert!(matches!(store.load("../x"), Err(Error::Profile(_))));
    }

    #[test]
    fn package_file_names_and_ids_match() {
        assert_eq!(package_file("corp").unwrap(), "corp.formwork-profile");
        assert_eq!(package_id("corp.formwork-profile"), Some("corp"));
        assert_eq!(package_id(".formwork-profile"), None);
        assert_eq!(package_id("corp.docx"), None);
    }

    #[test]
    fn only_a_plain_file_name_is_an_id_or_a_language() {
        assert_eq!(plain_name("acme-2", "profile id").unwrap(), "acme-2");
        for name in [
            "", ".", "..", "a/b", "a\\b", "C:", "C:x", "a*", "a?", "a|b", "<a>", "a\"b", "a\tb",
        ] {
            assert!(plain_name(name, "language").is_err(), "{name:?}");
        }
        let error = plain_name("C:", "language").unwrap_err().to_string();
        assert!(error.contains(r#"invalid language "C:""#), "{error}");
    }
}
