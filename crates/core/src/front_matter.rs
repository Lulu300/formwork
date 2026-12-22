//! Front matter of a Markdown document and field value resolution (SPEC §6.2).

use serde::{Deserialize, Serialize};

use crate::message;
use crate::profile::{Options, Target};
use crate::theme::Part;
use crate::warning::Location;
use crate::{Error, Output, Warning};

mod date;
mod fields;
mod read;
mod update;
mod write;

pub use date::{
    date_forms, date_lang, field_date_format, format_date, is_date_format, is_free_text,
    ldml_to_word, parse_date, read_date, word_to_ldml,
};
pub use fields::{holds_several, resolve_fields, settle_date_defaults, value_lines};
use read::from_yaml;
pub use update::update;

/// The YAML block at the top of a Markdown document.
///
/// Reserved keys are typed fields. Text values stay strings exactly as written,
/// so `version: 1.10` stays `"1.10"` (FMT-01). Dates stay as written: ISO `YYYY-MM-DD`,
/// or a form [`read_date`] accepts (FMT-07).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrontMatter {
    /// Document title.
    pub title: Option<String>,
    /// Document subtitle.
    pub subtitle: Option<String>,
    /// Authors. YAML accepts a single string or a list (FMT-06).
    pub author: Vec<String>,
    /// Document date, as written: ISO `YYYY-MM-DD` or a form [`read_date`] accepts.
    pub date: Option<String>,
    /// Document version, e.g. `1.2`. Always emitted quoted (FMT-01).
    pub version: Option<String>,
    /// Document status, e.g. `Validé`.
    pub status: Option<String>,
    /// Language tag for Word proofing and month names, e.g. `fr-FR`.
    pub lang: Option<String>,
    /// Id of the profile to convert with.
    pub profile: Option<String>,
    /// Insert a table of contents.
    pub toc: Option<bool>,
    /// Version history, in the order written.
    pub history: Vec<HistoryEntry>,
    /// Per-document tool options; they override the profile options.
    pub formwork: Options,
    /// The built-in theme `formwork: theme` names, to convert without a profile (V4-D12),
    /// as written: an id Formwork does not ship fails at conversion. A document option
    /// only, so it is not one of the profile [`Options`].
    pub theme: Option<String>,
    /// The part that makes the PDF, `formwork: pdf: word | theme` (V4-D12): `theme` asks
    /// for the PDF of the theme, `word` for the one of the Word template. A document option
    /// only; Formwork 4.0 drops the key with FMT-05, where `pdf_engine: theme` would fail.
    pub pdf: Option<Part>,
    /// Every other key, in source order. Kept through the round trip (FMT-05).
    pub custom: Vec<(String, Value)>,
}

/// One entry of the `history` list, i.e. one row of the version table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryEntry {
    /// Version string, e.g. `1.0`.
    pub version: String,
    /// Date of the version, as written: ISO `YYYY-MM-DD` or a form [`read_date`] accepts.
    pub date: String,
    /// Author of the change.
    pub author: Option<String>,
    /// Description of the change.
    pub changes: Option<String>,
}

/// A custom front matter value. Scalars keep their source text (FMT-01).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Any scalar: string, number, boolean or date, as written.
    Scalar(String),
    /// A YAML sequence.
    List(Vec<Value>),
    /// A YAML mapping, in source order.
    Map(Vec<(String, Value)>),
}

/// A profile field resolved to the text to put into the template.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedField {
    /// Field key in the profile, e.g. `title`.
    pub key: String,
    /// Where the text goes in the template.
    pub target: Target,
    /// Final text, formatted with the field's date or version format. The values of a
    /// `multiple` field are joined as its `join` says: one per line (`\n`) or with `, `.
    pub text: String,
    /// The values of the field, each formatted, in order, before typography: the one
    /// value of a field (none when it is empty), or each value of a `multiple` field. A
    /// `choice:` group checks a box for each (TPL-41).
    pub values: Vec<String>,
}

/// Splits a Markdown document into its front matter and the body that follows.
///
/// Only a block at the very top counts (FMT-04). Strips a BOM (ENC-01), tolerates
/// leading blank lines (FMT-03) and ignores TOML front matter (FMT-08), with warnings.
/// A document without front matter gives an empty [`FrontMatter`] and the whole text as body.
pub fn parse(markdown: &str) -> Result<Output<(FrontMatter, &str)>, Error> {
    let mut warnings = Vec::new();
    let text = markdown.strip_prefix('\u{feff}').unwrap_or(markdown);
    let blank_len = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty())
        .map(str::len)
        .sum();
    let rest = &text[blank_len..];
    let without_front_matter = |warnings| {
        Ok(Output {
            value: (FrontMatter::default(), text),
            warnings,
        })
    };

    let mut lines = rest.split_inclusive('\n');
    match lines.next().map(str::trim_end) {
        Some("---") => {}
        Some("+++") => {
            warnings.push(Warning::new(message::fmt_08_toml()).at(Location::Line(1)));
            return without_front_matter(warnings);
        }
        _ => return without_front_matter(warnings),
    }

    let opening_len = rest.find('\n').map_or(rest.len(), |i| i + 1);
    let mut offset = opening_len;
    let mut closing = None;
    for line in lines {
        if matches!(line.trim_end(), "---" | "...") {
            closing = Some((offset, offset + line.len()));
            break;
        }
        offset += line.len();
    }
    // An unclosed block is a thematic break, not front matter.
    let Some((yaml_end, body_start)) = closing else {
        return without_front_matter(warnings);
    };

    if blank_len > 0 {
        warnings.push(Warning::new(message::fmt_03_blank_lines()).at(Location::Line(1)));
    }
    let front_matter = from_yaml(&rest[opening_len..yaml_end], &mut warnings)?;
    Ok(Output {
        value: (front_matter, &rest[body_start..]),
        warnings,
    })
}

/// `text` with each lone CR, the line ending of classic Mac OS, as LF; CRLF stays
/// (ENC-02). CommonMark reads a lone CR as a line ending, but the front matter and the
/// source blocks are found by LF, so a Markdown file is read through this.
pub fn lone_cr_as_lf(text: String) -> String {
    if !text.contains('\r') {
        return text;
    }
    let mut lines = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() != Some(&'\n') => lines.push('\n'),
            c => lines.push(c),
        }
    }
    lines
}

/// The line ending `text` uses: `\r\n` when it holds one, else `\n` (ENC-02).
pub fn line_ending(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

#[cfg(test)]
mod tests;
