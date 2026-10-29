//! Profiles: one Word template plus its settings, shared as a `.formwork-profile` zip (SPEC §6.1).

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::Error;

/// The settings of a profile, as stored in `profile.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Unique id, e.g. `corp-fr`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// File name of the template inside the package (`.docx` or `.dotx`).
    pub template: String,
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
}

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
    /// Allowed values of a `choice:` target, in template order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// Value used when neither an explicit value nor the front matter gives one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// The template place is left untouched.
    #[serde(skip_serializing_if = "is_false")]
    pub disabled: bool,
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
    /// What to do with a leading `# Title` (HDG-05).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_h1: Option<FirstH1>,
    /// Remove manual numbers like `1.2` from headings (HDG-04).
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
}

/// Handling of a first `# Heading` when the front matter also has a title (HDG-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FirstH1 {
    /// Remove it from the body; use it as the title if `title` is missing.
    Title,
    /// Keep it as a heading in the body.
    Heading,
    /// Leave the document as written.
    Keep,
}

/// PDF engine selection (SPEC §11, V2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PdfEngine {
    /// First available engine: Word, then LibreOffice, then Typst.
    Auto,
    /// Microsoft Word.
    Word,
    /// LibreOffice.
    Libreoffice,
    /// Built-in Typst (V3).
    Typst,
}

/// A profile with its template: the content of a `.formwork-profile` zip.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfilePackage {
    /// Parsed `profile.yaml`.
    pub profile: Profile,
    /// Bytes of the template file named by `profile.template`.
    pub template: Vec<u8>,
}

/// The folder where installed profiles live, one `<id>.formwork-profile` file each.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    #[expect(dead_code, reason = "stub until WP-02")]
    dir: PathBuf,
}

impl Profile {
    /// Name of the style to use for `role`: the override, else the default name.
    #[expect(unused_variables, reason = "stub until WP-02")]
    pub fn style(&self, role: StyleRole) -> &str {
        todo!()
    }
}

impl Options {
    /// Returns these options with every option set in `overrides` replaced.
    #[expect(unused_variables, reason = "stub until WP-02")]
    pub fn with_overrides(&self, overrides: &Options) -> Options {
        todo!()
    }
}

impl ProfilePackage {
    /// Reads a `.formwork-profile` zip.
    #[expect(unused_variables, reason = "stub until WP-02")]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        todo!()
    }

    /// Writes a `.formwork-profile` zip.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        todo!()
    }
}

impl ProfileStore {
    /// Opens the store in `dir`. The folder is created on first save.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Lists the installed profiles, sorted by id.
    pub fn list(&self) -> Result<Vec<Profile>, Error> {
        todo!()
    }

    /// Loads one profile with its template; [`Error::ProfileNotFound`] if absent.
    #[expect(unused_variables, reason = "stub until WP-02")]
    pub fn load(&self, id: &str) -> Result<ProfilePackage, Error> {
        todo!()
    }

    /// Installs or replaces a profile.
    #[expect(unused_variables, reason = "stub until WP-02")]
    pub fn save(&self, package: &ProfilePackage) -> Result<(), Error> {
        todo!()
    }
}

impl FromStr for Target {
    type Err = Error;

    /// Parses `cc:<tag>`, `prop:<name>`, `text:<placeholder>[#n]` or `choice:<label>`.
    #[expect(unused_variables, reason = "stub until WP-02")]
    fn from_str(s: &str) -> Result<Self, Error> {
        todo!()
    }
}

impl fmt::Display for Target {
    /// Writes the `<kind>:<name>` form read by [`Target::from_str`].
    #[expect(unused_variables, reason = "stub until WP-02")]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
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
fn is_false(flag: &bool) -> bool {
    !flag
}
