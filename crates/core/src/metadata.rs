//! Metadata embedded in each generated DOCX as a custom XML part (SPEC §6.3).
//!
//! All hashes are lowercase hex SHA-256.

use serde::{Deserialize, Serialize};

use crate::profile::{HistoryColumn, HistoryOrder, Target};

/// Namespace of the custom XML part that carries [`EmbeddedMetadata`].
pub const NAMESPACE: &str = "urn:formwork:v1";

/// What a DOCX → MD conversion needs to restore the original Markdown.
///
/// When the part is missing, DOCX → MD runs in plain mode (WRD-09).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmbeddedMetadata {
    /// Version of this schema; bumped on incompatible changes.
    pub schema_version: u32,
    /// Version of Formwork that wrote the file.
    pub tool_version: String,
    /// Profile used for the conversion.
    pub profile: Option<ProfileRef>,
    /// The full front matter as YAML text, without `---` delimiters: the resolved values
    /// patched into the user's layout (FMT-09), so that DOCX → MD gives it back as
    /// written. Files written before 4.0.4 hold it rendered canonical.
    pub front_matter: String,
    /// The source Markdown body.
    pub source: String,
    /// For each block of `source`, in order, the hash of the model it reads back as from
    /// the generated DOCX; empty when Word holds no such block. DOCX → MD reuses the
    /// source text of the blocks whose hash it reads again (source reuse, SPEC §8).
    pub block_hashes: Vec<String>,
    /// One entry per distinct embedded image (SPEC §9).
    pub images: Vec<ImageEntry>,
    /// Language of each fenced code block, in document order; `None` when untagged (COD-04).
    pub code_languages: Vec<Option<String>>,
    /// Heading slug to Word bookmark name, for internal links (LNK-01).
    pub bookmarks: Vec<Bookmark>,
    /// One entry per filled field, to read values edited in Word back (V2, WRD-11).
    /// Empty in files written by 1.0.0.
    pub fields: Vec<FieldRecord>,
    /// Each Mermaid diagram drawn as a picture, in document order (MER-01). Written as
    /// `diagrams`: 3.x read `mermaid` as a list of strings and would refuse the whole file
    /// on these entries, while it ignores a key it does not know. The `mermaid` key that
    /// 3.x wrote, always empty, still reads.
    #[serde(rename = "diagrams", alias = "mermaid")]
    pub mermaid: Vec<MermaidEntry>,
    /// Each formula of the body, in document order, refused ones included (MTH-02).
    /// Written as `formulas`, for the same reason; the empty `equations` of 3.x still reads.
    #[serde(rename = "formulas", alias = "equations")]
    pub equations: Vec<Equation>,
    /// Where the title came from when the leading `# Heading` gave it (HDG-05), so that
    /// DOCX → MD gives it back there; `None` for a title from the front matter or an
    /// explicit value, and in files written before 4.0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_from: Option<TitleFrom>,
    /// The version table as filled, to read rows edited in Word back into `history`
    /// (SPEC §8, WRD-11). `None` without a version table, and in files written before 4.0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_table: Option<HistoryTable>,
}

/// How the leading `# Heading` of the Markdown gave the title (HDG-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TitleFrom {
    /// The heading became the title and left the body (`first_h1: title`).
    Heading,
    /// The heading became the title and stayed in the body (`first_h1: heading`).
    KeptHeading,
}

/// The version table of a generated document: where it is and what each row showed
/// (WRD-11). DOCX → MD reads it without the profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryTable {
    /// Position of the table among the tables of the main document outside the
    /// generated body, from 0.
    pub table: usize,
    /// The header row cells, as shown.
    pub header: Vec<String>,
    /// The `history` key of each column, in column order.
    pub columns: Vec<HistoryColumn>,
    /// Format the dates were written with; `None` when they show as in the front matter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    /// Language of the month and day names in the dates; `None` for English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_lang: Option<String>,
    /// Row order, which tells the newest entry.
    pub order: HistoryOrder,
    /// Each history row, in table order.
    pub rows: Vec<HistoryRow>,
}

/// One row of the version table as generated.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryRow {
    /// Index of its entry in the front matter `history`.
    pub entry: usize,
    /// The text of each cell.
    pub cells: Vec<String>,
}

/// A formula of the Markdown source as MD → DOCX wrote it: what DOCX → MD needs to give
/// back its LaTeX unchanged (MTH-02).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equation {
    /// The LaTeX as written in the Markdown, without its `$` delimiters.
    pub latex: String,
    /// The canonical form of the Word equation written (`formwork_math::fingerprint`),
    /// which a Word save keeps; empty for a refused formula, which has no equation.
    pub fingerprint: String,
    /// The formula could not become a Word equation and is kept as code.
    pub refused: bool,
    /// For a refused formula, the bookmark that marks its code, so that only that code
    /// reads back as the formula: `_FormworkMath<n>` around a code span, or the
    /// `_FormworkCode<n>` of a code block. `None` for an equation, and in files written
    /// before 4.0, whose refused formulas are found again by their text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// A Mermaid diagram as MD → DOCX drew it: what DOCX → MD needs to give its source back
/// while the picture is unchanged (MER-01).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MermaidEntry {
    /// The diagram source, as written between the fences.
    pub source: String,
    /// Hash of the SVG part written for the diagram. Word and LibreOffice saves keep that
    /// part byte for byte, so a picture whose SVG still has this hash is unchanged.
    pub hash: String,
}

/// Identifies the profile a document was generated with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileRef {
    /// Profile id.
    pub id: String,
    /// Hash of the profile package (`profile.yaml` and templates), to detect a changed
    /// profile.
    pub hash: String,
    /// Language of the variant used, e.g. `fr`. Absent in files written by 2.0.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

/// Image manifest entry: maps an embedded image back to its original file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ImageEntry {
    /// Hash of the image bytes as embedded.
    pub hash: String,
    /// Path as written in the Markdown source.
    pub path: String,
    /// Alt text.
    pub alt: String,
}

/// Link between a GitHub heading slug and the Word bookmark that replaces it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    /// GitHub slug used in Markdown links, without `#`.
    pub slug: String,
    /// Sanitized Word bookmark name.
    pub name: String,
}

/// A field filled at MD → DOCX, with what reading its value back from Word needs:
/// no profile or template is used then (SPEC §8, WRD-09, WRD-11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldRecord {
    /// Field key in the profile.
    pub key: String,
    /// Front matter key the field reads (`source`).
    pub source: String,
    /// Where the value went.
    pub target: Target,
    /// What the generated document shows for the field: the text written, or for a
    /// `choice:` target the checked options, one per line.
    pub text: String,
    /// Date format (`dd MMMM yyyy`) or version format (`x.yz`) the text was written with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Separator a list value was joined with (FMT-06); `None` for a single value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separator: Option<String>,
    /// Where each filled occurrence of a `text:` placeholder sits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub occurrences: Vec<TextOccurrence>,
}

/// One filled occurrence of a `text:` placeholder, found again by the text around it
/// (WRD-11).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextOccurrence {
    /// Part that holds it, e.g. `word/footer1.xml`.
    pub part: String,
    /// Paragraph text before the value, e.g. `Version : `.
    pub before: String,
    /// Paragraph text after the value.
    pub after: String,
    /// When the value fills its paragraph: the label `inspect` gives it, from the cell on
    /// its left or the cell above.
    pub label: String,
    /// The label comes from the cell above.
    pub above: bool,
    /// 1-based position among the paragraphs of the part with the same surrounding text.
    pub index: usize,
    /// How many paragraphs of the part have that surrounding text.
    pub count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mer_01_entries_round_trip_and_3x_files_still_read() {
        let entry = MermaidEntry {
            source: "flowchart LR\n  A --> B".into(),
            hash: "ab12".into(),
        };
        let meta = EmbeddedMetadata {
            mermaid: vec![entry],
            ..Default::default()
        };
        let json = serde_json::to_string(&meta).unwrap();
        assert_eq!(
            serde_json::from_str::<EmbeddedMetadata>(&json).unwrap(),
            meta
        );
        // 3.x wrote an empty list of strings, or nothing at all.
        for old in [
            r#"{"schema_version":1,"mermaid":[],"equations":[]}"#,
            r#"{"schema_version":1}"#,
        ] {
            let read: EmbeddedMetadata = serde_json::from_str(old).unwrap();
            assert!(read.mermaid.is_empty() && read.equations.is_empty());
        }
    }

    /// The metadata as Formwork 3.x reads it: its two lists held strings.
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Read3x {
        source: String,
        mermaid: Vec<String>,
        equations: Vec<String>,
    }

    #[test]
    fn mer_01_mth_02_formwork_3x_still_reads_a_4_0_file() {
        let meta = EmbeddedMetadata {
            source: "Area $x^2$.".into(),
            mermaid: vec![MermaidEntry {
                source: "pie".into(),
                hash: "ab12".into(),
            }],
            equations: vec![Equation {
                latex: "x^2".into(),
                fingerprint: "f".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let json = serde_json::to_string(&meta).unwrap();
        let read: Read3x = serde_json::from_str(&json).expect("3.x reads the 4.0 metadata");
        assert_eq!(read.source, "Area $x^2$.");
        assert!(read.mermaid.is_empty() && read.equations.is_empty());
    }
}
