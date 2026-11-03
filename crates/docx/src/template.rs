//! Template inspection and filling: fields, choices, version table, TOC, properties (WP-08).

use std::ops::Range;

use formwork_core::Error;
use formwork_core::profile::BodyStart;

/// Hidden bookmark that spans the body Formwork wrote, so DOCX → MD finds it again.
pub const BODY_BOOKMARK: &str = "_FormworkBody";

/// Byte range of the body elements inside `document_xml` (the main document part).
///
/// The [`BODY_BOOKMARK`] range wins when present. Otherwise `start` decides
/// (SPEC §6.1, TPL-09). The range never includes the final `w:sectPr`.
#[expect(unused_variables, reason = "stub until WP-08")]
pub fn body_range(document_xml: &str, start: BodyStart) -> Result<Range<usize>, Error> {
    todo!()
}
