//! Markdown ⇄ DOCX conversion: template injection, DOCX reading and
//! canonical Markdown output. See SPEC.md §7, §8 and docs/PITFALLS.md.

use std::path::{Path, PathBuf};

use formwork_core::{EmbeddedMetadata, Error, Output, Profile, ProfilePackage, Warning};

use crate::model::Document;

pub mod emit;
pub mod markdown;
pub mod model;
pub mod package;
pub mod read;
pub mod template;
pub mod write;

/// The files produced by a DOCX → MD conversion. The caller writes them.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkdownFiles {
    /// The Markdown document, front matter included.
    pub markdown: String,
    /// Images to write, excluding identical files already on disk (SPEC §9).
    pub images: Vec<ImageFile>,
}

/// An image extracted from a DOCX.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageFile {
    /// Path relative to the Markdown file's folder, as referenced in the Markdown.
    pub path: PathBuf,
    /// Image bytes.
    pub data: Vec<u8>,
}

/// Converts Markdown to a DOCX built on the profile template (SPEC §7, `formwork convert`).
///
/// `base_dir` resolves relative image paths (SPEC §9). `values` are explicit field
/// values (`--set`, app form, MCP argument) that win over the front matter.
/// Returns the DOCX bytes.
#[expect(unused_variables, reason = "stub until WP-08")]
pub fn markdown_to_docx(
    markdown: &str,
    base_dir: &Path,
    profile: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
) -> Result<Output<Vec<u8>>, Error> {
    todo!()
}

/// Converts a DOCX to Markdown and images (SPEC §8, `formwork convert`).
///
/// `markdown_path` is where the caller will write the Markdown: it gives the image
/// folder and `<name>_assets/`. Existing files there are read, never written.
#[expect(unused_variables, reason = "stub until WP-09")]
pub fn docx_to_markdown(
    docx: &[u8],
    profile: &Profile,
    markdown_path: &Path,
) -> Result<Output<MarkdownFiles>, Error> {
    todo!()
}

/// Reads the embedded metadata part, e.g. to pick the profile by id (SPEC §6.3).
///
/// Returns `None` for a DOCX without the part (plain mode, WRD-09).
#[expect(unused_variables, reason = "stub until WP-05")]
pub fn read_metadata(docx: &[u8]) -> Result<Option<EmbeddedMetadata>, Error> {
    todo!()
}

/// Detects the fields, version table and body start of a template (SPEC §10, `formwork inspect`).
///
/// Returns the proposed mapping as a profile whose `id`, `name` and `template`
/// are empty, for the caller to fill.
#[expect(unused_variables, reason = "stub until WP-08")]
pub fn inspect(template: &[u8]) -> Result<Output<Profile>, Error> {
    todo!()
}

/// Lints Markdown against the pitfalls without producing output (`formwork check`).
#[expect(unused_variables, reason = "stub until WP-03")]
pub fn check(markdown: &str) -> Result<Vec<Warning>, Error> {
    todo!()
}

/// Parses Markdown, front matter included, into the document model.
#[expect(unused_variables, reason = "stub until WP-03")]
pub fn parse_markdown(markdown: &str) -> Result<Output<Document>, Error> {
    todo!()
}

/// Emits canonical Markdown, front matter included, from the document model (SPEC §8).
#[expect(unused_variables, reason = "stub until WP-04")]
pub fn emit_markdown(document: &Document) -> Output<String> {
    todo!()
}
