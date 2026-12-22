//! A field of a profile: its default, how several values join, and the template location
//! it fills.

use std::fmt;
use std::str::FromStr;

use serde::de::Visitor;
use serde::{Deserialize, Serialize, de};

use super::is_false;
use crate::Error;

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
