//! Template inspection and filling: fields, choices, version table, TOC, properties,
//! styles learned from samples (WP-08, TPL-16).

use std::ops::Range;

use formwork_core::profile::BodyStart;
use formwork_core::{Error, Output, Warning};

mod checkbox;
pub(crate) mod convert;
mod fill;
pub(crate) mod headings;
pub(crate) mod inspect;
mod learn;
mod props;
#[cfg(test)]
mod synthetic;
pub(crate) mod toc;
pub(crate) mod toc_break;
mod version_table;
mod xml;

use xml::Element;

/// Hidden bookmark that spans the body Formwork wrote, so DOCX → MD finds it again.
pub const BODY_BOOKMARK: &str = "_FormworkBody";

/// Tag of the content control that marks the body location (`body.start: marker`).
const BODY_TAG: &str = "formwork:body";
/// Paragraph text that marks the body location (`body.start: marker`).
const BODY_TEXT: &str = "{{body}}";

/// Byte range of the body elements inside `document_xml` (the main document part).
///
/// The [`BODY_BOOKMARK`] range wins when present. Otherwise `start` decides
/// (SPEC §6.1, TPL-09). The range never includes the final `w:sectPr`.
pub fn body_range(document_xml: &str, start: BodyStart) -> Result<Range<usize>, Error> {
    locate_body(document_xml, start).map(|found| found.value)
}

/// The body to read from a document (DOCX → MD): as [`body_range`], but when the body
/// start cannot be found, e.g. in a plain Word file, the whole body is read with a
/// WRD-09 warning.
pub(crate) fn read_range(
    document_xml: &str,
    start: BodyStart,
) -> Result<Output<Range<usize>>, Error> {
    let mut warnings = Vec::new();
    let range = match start_range(document_xml, start, &mut warnings)? {
        Some(range) => range,
        None => {
            warnings.push(Warning::new(
                "WRD-09",
                format!(
                    "the document has {}; its whole body is read",
                    missing_start(start)
                ),
            ));
            // Any TPL-09 warning was given by the first pass.
            start_range(document_xml, BodyStart::ReplaceAll, &mut Vec::new())?
                .expect("the whole body is always found")
        }
    };
    Ok(Output {
        value: range,
        warnings,
    })
}

/// [`body_range`], with warnings: a [`BODY_BOOKMARK`] that ends before it starts is
/// ignored (TPL-09), and a section break inside the range is lost (BRK-03).
pub(crate) fn locate_body(
    document_xml: &str,
    start: BodyStart,
) -> Result<Output<Range<usize>>, Error> {
    let mut warnings = Vec::new();
    let range = start_range(document_xml, start, &mut warnings)?
        .ok_or_else(|| Error::Docx(format!("the template has {}", missing_start(start))))?;
    if document_xml[range.clone()].contains("<w:sectPr") {
        warnings.push(Warning::new(
            "BRK-03",
            "the template content replaced by the body holds a section break; that section ends with it",
        ));
    }
    Ok(Output {
        value: range,
        warnings,
    })
}

/// What is missing when `start` cannot be found, e.g. "no table of contents".
fn missing_start(start: BodyStart) -> String {
    match start {
        BodyStart::Marker => format!(
            "no body marker: a content control tagged {BODY_TAG} or a {BODY_TEXT} paragraph"
        ),
        BodyStart::AfterToc => "no table of contents for body.start after-toc".into(),
        BodyStart::ReplaceAll => "no body".into(),
    }
}

/// The body range, before any check on its content; `None` when `start` is not found.
fn start_range(
    document_xml: &str,
    start: BodyStart,
    warnings: &mut Vec<Warning>,
) -> Result<Option<Range<usize>>, Error> {
    let root = xml::parse(document_xml)?;
    let body = root
        .find("w:body")
        .ok_or_else(|| Error::Docx("the main document has no w:body".into()))?;
    let end = match body.children.last() {
        Some(last) if last.name == "w:sectPr" => last.span.start,
        _ => body.inner.end,
    };
    match bookmark_range(body, document_xml) {
        Some(range) if range.start <= range.end => return Ok(Some(range)),
        Some(_) => warnings.push(Warning::new(
            "TPL-09",
            format!("the {BODY_BOOKMARK} bookmark ends before it starts; body.start used instead"),
        )),
        None => {}
    }
    Ok(match start {
        BodyStart::ReplaceAll => Some(body.inner.start..end),
        BodyStart::Marker => marker(body, document_xml).map(|block| block.span.clone()),
        BodyStart::AfterToc => toc::block_index(body, document_xml).map(|toc| {
            let from = body
                .children
                .get(toc + 1)
                .map_or(end, |block| block.span.start);
            from.min(end)..end
        }),
    })
}

/// The body blocks spanned by the [`BODY_BOOKMARK`], bookmark included. The range is
/// reversed when Word moved the end before the start.
fn bookmark_range(body: &Element, xml: &str) -> Option<Range<usize>> {
    let marks = body.descendants();
    let start = marks.iter().find(|e| {
        e.name == "w:bookmarkStart" && e.attr(xml, "w:name").as_deref() == Some(BODY_BOOKMARK)
    })?;
    let id = start.attr(xml, "w:id")?;
    let end = marks
        .iter()
        .find(|e| e.name == "w:bookmarkEnd" && e.attr(xml, "w:id").as_deref() == Some(&id))?;
    let block = |at: usize| body.children.iter().find(|b| b.span.contains(&at));
    Some(block(start.span.start)?.span.start..block(end.span.start)?.span.end)
}

/// The body block that marks the body location: a `formwork:body` content control or a
/// `{{body}}` paragraph.
fn marker<'a>(body: &'a Element, xml: &str) -> Option<&'a Element> {
    body.children
        .iter()
        .find(|block| match block.name.as_str() {
            "w:sdt" => xml::control_name(block, xml).as_deref() == Some(BODY_TAG),
            "w:p" => block.plain_text(xml).trim() == BODY_TEXT,
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(body: &str) -> String {
        format!(
            r#"<w:document xmlns:w="w"><w:body>{body}<w:sectPr><w:pgSz/></w:sectPr></w:body></w:document>"#
        )
    }

    fn paragraph(text: &str) -> String {
        format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
    }

    const TOC: &str = r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/></w:docPartObj></w:sdtPr><w:sdtContent><w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>TOC \o "1-3"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Sample 1</w:t></w:r></w:p><w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:sdtContent></w:sdt>"#;

    #[test]
    fn tpl_09_after_toc_spans_the_sample_content_to_the_end() {
        let sample = format!("{}{}", paragraph("Titre 1"), paragraph("Texte normal"));
        let xml = document(&format!("{}{TOC}{sample}", paragraph("Cover")));
        let range = body_range(&xml, BodyStart::AfterToc).unwrap();
        assert_eq!(&xml[range], sample);
    }

    #[test]
    fn after_toc_finds_a_toc_field_without_control() {
        let field = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>TOC</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r></w:p><w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
        let xml = document(&format!("{field}{}", paragraph("Sample")));
        let range = body_range(&xml, BodyStart::AfterToc).unwrap();
        assert_eq!(&xml[range], paragraph("Sample"));
        assert!(body_range(&document(&paragraph("x")), BodyStart::AfterToc).is_err());
    }

    #[test]
    fn marker_is_a_tagged_control_or_a_body_paragraph() {
        let control = r#"<w:sdt><w:sdtPr><w:tag w:val="formwork:body"/></w:sdtPr><w:sdtContent><w:p/></w:sdtContent></w:sdt>"#;
        let xml = document(&format!("{}{control}{}", paragraph("a"), paragraph("b")));
        assert_eq!(&xml[body_range(&xml, BodyStart::Marker).unwrap()], control);
        let xml = document(&format!("{}{}", paragraph("a"), paragraph(" {{body}} ")));
        let range = body_range(&xml, BodyStart::Marker).unwrap();
        assert_eq!(&xml[range], paragraph(" {{body}} "));
        assert!(body_range(&document(""), BodyStart::Marker).is_err());
    }

    #[test]
    fn wrd_09_a_missing_body_start_reads_the_whole_body() {
        let xml = document(&format!("{}{}", paragraph("a"), paragraph("b")));
        for start in [BodyStart::Marker, BodyStart::AfterToc] {
            let found = read_range(&xml, start).unwrap();
            assert_eq!(
                found.value,
                body_range(&xml, BodyStart::ReplaceAll).unwrap()
            );
            assert_eq!(found.warnings.len(), 1);
            assert_eq!(found.warnings[0].id, "WRD-09");
            assert!(!found.warnings[0].message.contains("template"));
        }
        let marked = document(&format!("{}{}", paragraph("a"), paragraph("{{body}}")));
        let found = read_range(&marked, BodyStart::Marker).unwrap();
        assert_eq!(&marked[found.value], paragraph("{{body}}"));
        assert!(found.warnings.is_empty());
    }

    #[test]
    fn replace_all_spans_the_whole_body_but_the_section() {
        let xml = document(&paragraph("a"));
        let range = body_range(&xml, BodyStart::ReplaceAll).unwrap();
        assert_eq!(&xml[range], paragraph("a"));
    }

    #[test]
    fn the_body_bookmark_wins() {
        let body = format!(
            r#"<w:bookmarkStart w:id="7" w:name="_FormworkBody"/>{}<w:bookmarkEnd w:id="7"/>"#,
            paragraph("generated")
        );
        let xml = document(&format!("{TOC}{body}{}", paragraph("after")));
        assert_eq!(&xml[body_range(&xml, BodyStart::AfterToc).unwrap()], body);
        // Word may move the bookmark into the paragraphs it spans.
        let inside = r#"<w:p><w:bookmarkStart w:id="1" w:name="_FormworkBody"/><w:r><w:t>x</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>"#;
        let xml = document(&format!("{}{inside}", paragraph("cover")));
        assert_eq!(
            &xml[body_range(&xml, BodyStart::ReplaceAll).unwrap()],
            inside
        );
    }

    #[test]
    fn a_reversed_body_bookmark_falls_back_to_the_start_rule() {
        let xml = document(&format!(
            r#"<w:p><w:bookmarkEnd w:id="3"/></w:p>{}<w:p><w:bookmarkStart w:id="3" w:name="_FormworkBody"/></w:p>"#,
            paragraph("a")
        ));
        let found = locate_body(&xml, BodyStart::ReplaceAll).unwrap();
        assert_eq!(
            found.value,
            body_range(&xml, BodyStart::ReplaceAll).unwrap()
        );
        assert!(found.value.start < found.value.end);
        assert_eq!(found.warnings[0].id, "TPL-09");
    }

    #[test]
    fn brk_03_a_removed_section_break_warns() {
        let section = r#"<w:p><w:pPr><w:sectPr><w:pgSz/></w:sectPr></w:pPr></w:p>"#;
        let xml = document(&format!("{TOC}{section}{}", paragraph("Sample")));
        let found = locate_body(&xml, BodyStart::AfterToc).unwrap();
        let ids: Vec<&str> = found.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["BRK-03"]);
        let xml = document(&format!("{TOC}{}", paragraph("Sample")));
        assert!(
            locate_body(&xml, BodyStart::AfterToc)
                .unwrap()
                .warnings
                .is_empty()
        );
    }
}
