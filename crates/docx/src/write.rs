//! Document model → DOCX body (WP-07).

use std::path::Path;

use formwork_core::metadata::{Bookmark, ImageEntry};
use formwork_core::{Error, Output, Profile};

use crate::model::Block;
use crate::package::Package;

/// The body XML written from the model, and what the embedded metadata needs to restore it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WrittenBody {
    /// `w:p` and `w:tbl` elements, in order, ready to insert inside `w:body`.
    pub xml: String,
    /// Headings, in order, for tables of contents.
    pub headings: Vec<TocEntry>,
    /// One entry per distinct embedded image (SPEC §9).
    pub images: Vec<ImageEntry>,
    /// Language of each code block, in document order (COD-04).
    pub code_languages: Vec<Option<String>>,
    /// Heading slug to Word bookmark name (LNK-01).
    pub bookmarks: Vec<Bookmark>,
}

/// One heading listed in a table of contents.
#[derive(Debug, Clone, PartialEq)]
pub struct TocEntry {
    /// Heading level, 1 to 6.
    pub level: u8,
    /// Heading text, as displayed.
    pub text: String,
    /// Bookmark on the heading, the target of the entry.
    pub bookmark: String,
}

/// Writes the body blocks as DOCX XML into `package` (SPEC §7).
///
/// Adds what the body needs to the package: missing styles, numbering instances,
/// hyperlink relationships, images and footnotes. `base_dir` resolves relative
/// image paths (SPEC §9).
#[expect(unused_variables, reason = "stub until WP-07")]
pub fn write_body(
    blocks: &[Block],
    package: &mut Package,
    profile: &Profile,
    base_dir: &Path,
) -> Result<Output<WrittenBody>, Error> {
    todo!()
}

/// The entry paragraphs of a TOC field listing `entries` down to `depth` (FLD-01).
///
/// Entries are pre-filled so the TOC reads right before Word refreshes page numbers.
/// Used for `Block::Toc` and for the template TOC (TPL-10).
#[expect(unused_variables, reason = "stub until WP-07")]
pub fn toc_entries_xml(
    package: &Package,
    entries: &[TocEntry],
    depth: u8,
) -> Result<String, Error> {
    todo!()
}
