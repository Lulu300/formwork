//! Front matter of a Markdown document and field value resolution (SPEC §6.2).

use crate::profile::{Options, Profile, Target};
use crate::{Error, Output};

/// The YAML block at the top of a Markdown document.
///
/// Reserved keys are typed fields. Text values stay strings exactly as written,
/// so `version: 1.10` stays `"1.10"` (FMT-01). Dates stay ISO `YYYY-MM-DD` strings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrontMatter {
    /// Document title.
    pub title: Option<String>,
    /// Document subtitle.
    pub subtitle: Option<String>,
    /// Authors. YAML accepts a single string or a list (FMT-06).
    pub author: Vec<String>,
    /// Document date, ISO `YYYY-MM-DD`.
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
    /// Every other key, in source order. Kept through the round trip (FMT-05).
    pub custom: Vec<(String, Value)>,
}

/// One entry of the `history` list, i.e. one row of the version table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HistoryEntry {
    /// Version string, e.g. `1.0`.
    pub version: String,
    /// Date of the version, ISO `YYYY-MM-DD`.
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
    /// Final text, formatted with the field's date or version format.
    pub text: String,
}

/// Splits a Markdown document into its front matter and the body that follows.
///
/// Only a block at the very top counts (FMT-04). Strips a BOM (ENC-01), tolerates
/// leading blank lines (FMT-03) and ignores TOML front matter (FMT-08), with warnings.
/// A document without front matter gives an empty [`FrontMatter`] and the whole text as body.
#[expect(unused_variables, reason = "stub until WP-01")]
pub fn parse(markdown: &str) -> Result<Output<(FrontMatter, &str)>, Error> {
    todo!()
}

impl FrontMatter {
    /// Renders the front matter block with its `---` delimiters, or `""` when it is empty.
    ///
    /// Reserved keys come first, then custom keys. Values are quoted when needed (FMT-02).
    pub fn render(&self) -> String {
        todo!()
    }
}

/// Resolves every enabled profile field to its display text.
///
/// Order: `explicit` value (`--set`, app form, MCP argument), then front matter,
/// then profile default, then empty (SPEC §6.2). Dates and versions are formatted
/// with the field format and `lang` (FMT-07, TPL-05). Fails with
/// [`Error::MissingFields`] when a required field is empty, unless `allow_missing`.
#[expect(unused_variables, reason = "stub until WP-01")]
pub fn resolve_fields(
    profile: &Profile,
    front_matter: &FrontMatter,
    explicit: &[(String, String)],
    allow_missing: bool,
) -> Result<Output<Vec<ResolvedField>>, Error> {
    todo!()
}
