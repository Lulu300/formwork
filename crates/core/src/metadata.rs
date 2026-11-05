//! Metadata embedded in each generated DOCX as a custom XML part (SPEC §6.3).
//!
//! All hashes are lowercase hex SHA-256.

use serde::{Deserialize, Serialize};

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
    /// The full front matter as YAML text, without `---` delimiters.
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
    /// Source of each Mermaid diagram, in document order (V3, MER-01).
    pub mermaid: Vec<String>,
    /// LaTeX source of each equation, in document order (V3, MTH-02).
    pub equations: Vec<String>,
}

/// Identifies the profile a document was generated with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileRef {
    /// Profile id.
    pub id: String,
    /// Hash of the profile package, to detect a changed profile.
    pub hash: String,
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
