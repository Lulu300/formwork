//! Profiles: one Word template plus its settings, shared as a `.formwork-profile` zip (SPEC §6.1).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{Cursor, ErrorKind, Read, Write};
use std::path::PathBuf;
use std::str::FromStr;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::Error;
use crate::message;
use crate::warning::{Output, Warning};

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
    dir: PathBuf,
}

/// Name of the settings file inside a package.
const PROFILE_YAML: &str = "profile.yaml";
/// File extension of a profile package.
const PACKAGE_EXTENSION: &str = "formwork-profile";
/// Id of the profile built into Formwork, used when neither the caller nor the document
/// names a profile.
pub const DEFAULT_PROFILE_ID: &str = "default";
/// Display name of the built-in `default` profile; a profile that replaces it keeps it.
pub const DEFAULT_PROFILE_NAME: &str = "Default";
/// `profile.yaml` of the built-in profile, generated by `crates/docx/tests/default_profile.rs`.
const DEFAULT_PROFILE: &[u8] = include_bytes!("../../../profiles/default/profile.yaml");
/// Template of the built-in profile.
const DEFAULT_TEMPLATE: &[u8] = include_bytes!("../../../profiles/default/template.docx");

impl Profile {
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
        }
    }
}

impl ProfilePackage {
    /// Reads a `.formwork-profile` zip.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| Error::Profile(format!("not a zip file: {e}")))?;
        let yaml = read_entry(&mut archive, PROFILE_YAML)?;
        let profile: Profile = serde_saphyr::from_slice(&yaml)
            .map_err(|e| Error::Profile(format!("{PROFILE_YAML}: {e}")))?;
        let template = read_entry(&mut archive, &profile.template)?;
        if ZipArchive::new(Cursor::new(&template)).is_err() {
            return Err(Error::Profile(format!(
                "template {} is not a .docx or .dotx file",
                profile.template
            )));
        }
        Ok(Self { profile, template })
    }

    /// Writes a `.formwork-profile` zip.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        let yaml = serde_saphyr::to_string(&self.profile)
            .map_err(|e| Error::Profile(format!("{PROFILE_YAML}: {e}")))?;
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        let mut add = |name: &str, data: &[u8]| -> Result<(), Box<dyn std::error::Error>> {
            writer.start_file(name, options)?;
            writer.write_all(data)?;
            Ok(())
        };
        add(PROFILE_YAML, yaml.as_bytes())
            .and_then(|()| add(&self.profile.template, &self.template))
            .map_err(|e| Error::Profile(format!("cannot write package: {e}")))?;
        let cursor = writer
            .finish()
            .map_err(|e| Error::Profile(format!("cannot write package: {e}")))?;
        Ok(cursor.into_inner())
    }
}

/// The profile built into Formwork: a blank template with a content control per field.
pub fn built_in_default() -> Result<ProfilePackage, Error> {
    let profile = serde_saphyr::from_slice(DEFAULT_PROFILE)
        .map_err(|e| Error::Profile(format!("built-in {PROFILE_YAML}: {e}")))?;
    Ok(ProfilePackage {
        profile,
        template: DEFAULT_TEMPLATE.to_vec(),
    })
}

/// Reads one named entry of a package, or fails with a message naming it.
fn read_entry(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Vec<u8>, Error> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| Error::Profile(format!("package has no {name}")))?;
    let mut data = Vec::new();
    entry.read_to_end(&mut data)?;
    Ok(data)
}

impl ProfileStore {
    /// Opens the store in `dir`. The folder is created on first save.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Lists the installed profiles and the built-in `default`, sorted by id. An installed
    /// profile with the id `default` replaces the built-in one.
    ///
    /// A package that cannot be read or parsed, or whose file name differs from its id
    /// (`load` could not find it), is skipped with a `PRF-01` warning naming the file; the
    /// other profiles stay available. A missing folder lists as empty; only an existing
    /// folder that cannot be read is an error.
    pub fn list(&self) -> Result<Output<Vec<Profile>>, Error> {
        let mut profiles = Vec::new();
        let mut warnings = Vec::new();
        match fs::read_dir(&self.dir) {
            Ok(entries) => {
                for entry in entries {
                    let path = entry?.path();
                    if path.extension().is_none_or(|ext| ext != PACKAGE_EXTENSION) {
                        continue;
                    }
                    let loaded = fs::read(&path)
                        .map_err(Error::from)
                        .and_then(|bytes| ProfilePackage::from_bytes(&bytes));
                    match loaded {
                        // `load` finds a package by its file name, so `list` must agree.
                        Ok(package)
                            if path
                                .file_stem()
                                .is_none_or(|s| s != package.profile.id.as_str()) =>
                        {
                            let id = &package.profile.id;
                            warnings.push(Warning::new(message::prf_01_misnamed(
                                path.display(),
                                format!("{id:?}"),
                                format!("{id}.{PACKAGE_EXTENSION}"),
                            )));
                        }
                        Ok(package) => profiles.push(package.profile),
                        Err(e) => warnings
                            .push(Warning::new(message::prf_01_unreadable(path.display(), e))),
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        if !profiles.iter().any(|p| p.id == DEFAULT_PROFILE_ID) {
            profiles.push(built_in_default()?.profile);
        }
        profiles.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Output {
            value: profiles,
            warnings,
        })
    }

    /// Loads one profile with its template; [`Error::ProfileNotFound`] if absent. The id
    /// `default` loads the built-in profile when none is installed.
    pub fn load(&self, id: &str) -> Result<ProfilePackage, Error> {
        let bytes = match fs::read(self.path_of(id)?) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound && id == DEFAULT_PROFILE_ID => {
                return built_in_default();
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Err(Error::ProfileNotFound(id.to_owned()));
            }
            Err(e) => return Err(e.into()),
        };
        ProfilePackage::from_bytes(&bytes)
    }

    /// Whether a profile file with this id is installed. The built-in `default` alone is not.
    pub fn is_installed(&self, id: &str) -> Result<bool, Error> {
        Ok(self.path_of(id)?.is_file())
    }

    /// Deletes an installed profile; [`Error::ProfileNotFound`] if absent. Removing an
    /// installed `default` brings back the built-in one; the built-in itself, installed
    /// nowhere, cannot be removed.
    pub fn remove(&self, id: &str) -> Result<(), Error> {
        match fs::remove_file(self.path_of(id)?) {
            Err(e) if e.kind() == ErrorKind::NotFound && id == DEFAULT_PROFILE_ID => Err(
                Error::Usage(message::usage_built_in_profile(DEFAULT_PROFILE_ID)),
            ),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Error::ProfileNotFound(id.to_owned())),
            Err(e) => Err(e.into()),
            Ok(()) => Ok(()),
        }
    }

    /// Installs or replaces a profile.
    pub fn save(&self, package: &ProfilePackage) -> Result<(), Error> {
        let path = self.path_of(&package.profile.id)?;
        let bytes = package.to_bytes()?;
        fs::create_dir_all(&self.dir)?;
        fs::write(path, bytes)?;
        Ok(())
    }

    /// File of the profile `id`; an id that is not a plain file name is rejected.
    fn path_of(&self, id: &str) -> Result<PathBuf, Error> {
        let plain = !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != "..";
        if !plain {
            return Err(Error::Profile(format!("invalid profile id {id:?}")));
        }
        Ok(self.dir.join(format!("{id}.{PACKAGE_EXTENSION}")))
    }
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
fn is_false(flag: &bool) -> bool {
    !flag
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The SPEC §6.1 example, verbatim apart from comments.
    const SPEC_YAML: &str = r#"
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

    fn spec_profile() -> Profile {
        serde_saphyr::from_str(SPEC_YAML).unwrap()
    }

    /// A tiny zip standing in for a `.docx`.
    fn fake_docx() -> Vec<u8> {
        zip_of(&[("word/document.xml", b"<w:document/>")])
    }

    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn package(id: &str) -> ProfilePackage {
        let mut profile = spec_profile();
        profile.id = id.to_owned();
        ProfilePackage {
            profile,
            template: fake_docx(),
        }
    }

    #[test]
    fn spec_example_parses() {
        let profile = spec_profile();
        assert_eq!(profile.id, "corp-fr");
        assert_eq!(profile.body.start, BodyStart::AfterToc);
        assert_eq!(profile.fields.len(), 9);
        assert_eq!(profile.fields["issued"].source.as_deref(), Some("date"));
        assert!(profile.fields["status"].disabled);
        assert_eq!(profile.fields["access"].default.as_deref(), Some("Limitée"));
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
    fn package_round_trips() {
        let original = package("corp-fr");
        let read = ProfilePackage::from_bytes(&original.to_bytes().unwrap()).unwrap();
        assert_eq!(read, original);
    }

    #[test]
    fn package_errors() {
        let yaml = serde_saphyr::to_string(&spec_profile()).unwrap();
        let no_yaml = zip_of(&[("template.docx", &fake_docx())]);
        let no_template = zip_of(&[("profile.yaml", yaml.as_bytes())]);
        let bad_template = zip_of(&[
            ("profile.yaml", yaml.as_bytes()),
            ("template.docx", b"not a zip"),
        ]);
        let bad_yaml = zip_of(&[("profile.yaml", b"id: [")]);
        for bytes in [
            &no_yaml[..],
            &no_template,
            &bad_template,
            &bad_yaml,
            b"not a zip",
        ] {
            assert!(matches!(
                ProfilePackage::from_bytes(bytes),
                Err(Error::Profile(_))
            ));
        }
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
        changed.profile.name = "Renamed".into();
        store.save(&changed).unwrap();
        assert_eq!(store.load("a-profile").unwrap(), changed);
        assert_eq!(ids(&store).len(), 3);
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
    fn built_in_default_is_listed_and_loaded_until_one_is_installed() {
        let dir = tempfile::tempdir().unwrap();
        // The folder does not exist yet.
        let store = ProfileStore::new(dir.path().join("profiles"));
        let listed = store.list().unwrap().value;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "default");
        let built_in = store.load("default").unwrap();
        assert_eq!(built_in.profile, listed[0]);
        assert_eq!(built_in.profile.body.start, BodyStart::Marker);
        assert!(!store.is_installed("default").unwrap());

        let mut installed = package("default");
        installed.profile.name = "Company".into();
        store.save(&installed).unwrap();
        let listed = store.list().unwrap().value;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Company");
        assert_eq!(store.load("default").unwrap(), installed);
        assert!(store.is_installed("default").unwrap());
    }

    #[test]
    fn store_rejects_unknown_and_unsafe_ids() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        assert!(matches!(store.load("nope"), Err(Error::ProfileNotFound(id)) if id == "nope"));
        assert!(matches!(store.load("../x"), Err(Error::Profile(_))));
    }
}
