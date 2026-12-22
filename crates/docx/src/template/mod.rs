//! Template inspection and filling: fields, choices, version table, TOC, properties,
//! styles learned from samples (WP-08, TPL-16), field values read back (WRD-11), and
//! the marks of fields (TPL-28, TPL-29), and the fixed texts (TPL-31 to TPL-35).

use std::ops::Range;

use formwork_core::Profile;
use formwork_core::profile::BodyStart;
use formwork_core::{Error, Output, Warning, message};

pub(crate) mod bake;
pub(crate) mod binding;
mod body_style;
pub(crate) mod bound_copies;
mod checkbox;
pub(crate) mod convert;
pub(crate) mod field_results;
mod fill;
pub(crate) mod heading_break;
pub(crate) mod headings;
pub(crate) mod inspect;
mod layout;
pub(crate) mod layout_report;
mod learn;
pub(crate) mod link;
pub(crate) mod mark;
pub(crate) mod page_numbers;
pub(crate) mod places;
pub(crate) mod props;
pub(crate) mod read_back;
#[cfg(test)]
mod synthetic;
pub(crate) mod texts;
pub(crate) mod toc;
pub(crate) mod toc_break;
mod version_table;
pub(crate) mod xml;

use crate::package::Package;
use crate::write::ensure_styles_part;
use props::text_part;
use xml::Element;

/// Hidden bookmark that spans the body Formwork wrote, so DOCX → MD finds it again.
pub(crate) const BODY_BOOKMARK: &str = "_FormworkBody";

/// Tag of the content control that marks the body location (`body.start: marker`).
const BODY_TAG: &str = "formwork:body";
/// Paragraph text that marks the body location (`body.start: marker`).
const BODY_TEXT: &str = "{{body}}";

/// Byte range of the body elements inside `document_xml` (the main document part).
///
/// The [`BODY_BOOKMARK`] range wins when present. Otherwise `start` decides
/// (SPEC §6.1, TPL-09). `h1` holds the ids of the `Heading 1` styles, for `first-heading`.
/// The range never includes the final `w:sectPr`.
pub(crate) fn body_range(
    document_xml: &str,
    start: BodyStart,
    h1: &[String],
) -> Result<Range<usize>, Error> {
    locate_body(document_xml, start, h1).map(|found| found.value)
}

/// Ids of the `Heading 1` styles of `package`, by the profile's mapping or the built-in
/// name (HDG-02): the paragraphs `body.start: first-heading` looks for.
pub(crate) fn heading_1_ids(package: &Package, profile: &Profile) -> Result<Vec<String>, Error> {
    let mut ids = Vec::new();
    for name in [headings::heading_name(profile, 1), "heading 1".to_owned()] {
        ids.extend(package.find_style_id(&name)?);
    }
    ids.dedup();
    Ok(ids)
}

/// The body to read from a document (DOCX → MD): as [`body_range`], but when the body
/// start cannot be found, e.g. in a plain Word file, the whole body is read with a
/// WRD-09 warning.
pub(crate) fn read_range(
    document_xml: &str,
    start: BodyStart,
    h1: &[String],
) -> Result<Output<Range<usize>>, Error> {
    let mut warnings = Vec::new();
    let range = match start_range(document_xml, start, h1, &mut warnings)? {
        Some(range) => range,
        None => {
            warnings.push(Warning::new(match start {
                BodyStart::Marker => message::wrd_09_no_marker(BODY_TAG, BODY_TEXT),
                BodyStart::AfterToc => message::wrd_09_no_toc(),
                BodyStart::FirstHeading => message::wrd_09_no_heading(),
                BodyStart::ReplaceAll => message::wrd_09_no_body(),
            }));
            // Any TPL-09 warning was given by the first pass.
            start_range(document_xml, BodyStart::ReplaceAll, h1, &mut Vec::new())?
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
    h1: &[String],
) -> Result<Output<Range<usize>>, Error> {
    let mut warnings = Vec::new();
    let range = start_range(document_xml, start, h1, &mut warnings)?
        .ok_or_else(|| missing_start(start, None))?;
    if document_xml[range.clone()].contains("<w:sectPr") {
        warnings.push(Warning::new(message::brk_03_template_section()));
    }
    Ok(Output {
        value: range,
        warnings,
    })
}

/// The error of a template that lacks where `start` puts the body: it says what is
/// missing and how to fix it, and names the language `lang` of the variant when it is
/// known (TPL-21).
pub(crate) fn missing_start(start: BodyStart, lang: Option<&str>) -> Error {
    let lang = lang.map(str::to_uppercase);
    Error::Usage(match (start, lang) {
        (BodyStart::Marker, None) => message::usage_body_start_marker(BODY_TAG, BODY_TEXT),
        (BodyStart::Marker, Some(lang)) => {
            message::usage_lang_body_start_marker(lang, BODY_TAG, BODY_TEXT)
        }
        (BodyStart::AfterToc, None) => message::usage_body_start_toc(),
        (BodyStart::AfterToc, Some(lang)) => message::usage_lang_body_start_toc(lang),
        (BodyStart::FirstHeading, None) => message::usage_body_start_heading(),
        (BodyStart::FirstHeading, Some(lang)) => message::usage_lang_body_start_heading(lang),
        (BodyStart::ReplaceAll, _) => unreachable!("replace-all always finds the whole body"),
    })
}

/// The TPL-21 warning of a `template` that lacks where the `body.start` of `profile`
/// puts the body, as a conversion looks for it; `None` when the template has it. `lang`
/// names the variant.
pub(crate) fn missing_start_warning(
    template: &[u8],
    profile: &Profile,
    lang: &str,
) -> Result<Option<Warning>, Error> {
    let mut package = Package::open(template)?;
    // A conversion looks for the `Heading 1` styles once the default styles are in.
    ensure_styles_part(&mut package, profile)?;
    let document = text_part(&package, &package.main_document()?)?;
    let h1 = start_heading_ids(&package, profile)?;
    if start_range(&document, profile.body.start, &h1, &mut Vec::new())?.is_some() {
        return Ok(None);
    }
    Ok(match profile.body.start {
        BodyStart::Marker => Some(message::tpl_21_no_marker(lang, BODY_TAG, BODY_TEXT)),
        BodyStart::AfterToc => Some(message::tpl_21_no_toc(lang)),
        BodyStart::FirstHeading => Some(message::tpl_21_no_heading(lang)),
        BodyStart::ReplaceAll => None,
    }
    .map(Warning::new))
}

/// The body range, before any check on its content; `None` when `start` is not found.
fn start_range(
    document_xml: &str,
    start: BodyStart,
    h1: &[String],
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
        Some(_) => warnings.push(Warning::new(message::tpl_09_bookmark_order(BODY_BOOKMARK))),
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
        BodyStart::FirstHeading => body
            .children
            .iter()
            .find(|block| is_heading_1(block, document_xml, h1))
            .map(|heading| heading.span.start.min(end)..end),
    })
}

/// [`heading_1_ids`] when the profile's `body.start` needs them, else none: a package
/// without styles is fine for the other starts.
pub(crate) fn start_heading_ids(
    package: &Package,
    profile: &Profile,
) -> Result<Vec<String>, Error> {
    match profile.body.start {
        BodyStart::FirstHeading => heading_1_ids(package, profile),
        _ => Ok(Vec::new()),
    }
}

/// Whether `block` is a paragraph in one of the `Heading 1` styles `h1`.
pub(crate) fn is_heading_1(block: &Element, xml: &str, h1: &[String]) -> bool {
    block.name == "w:p"
        && block
            .child("w:pPr")
            .and_then(|pr| pr.child_val(xml, "w:pStyle"))
            .is_some_and(|style| h1.contains(&style))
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

/// The body block that marks the body location: a `formwork:body` content control, a
/// paragraph holding one (a LibreOffice save moves a block control into a paragraph,
/// TPL-27), or a `{{body}}` paragraph.
fn marker<'a>(body: &'a Element, xml: &str) -> Option<&'a Element> {
    let is_marker = |sdt: &Element| xml::control_name(sdt, xml).as_deref() == Some(BODY_TAG);
    body.children
        .iter()
        .find(|block| match block.name.as_str() {
            "w:sdt" => is_marker(block),
            "w:p" => {
                block.plain_text(xml).trim() == BODY_TEXT
                    || block
                        .descendants()
                        .into_iter()
                        .any(|e| e.name == "w:sdt" && is_marker(e))
            }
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
        let range = body_range(&xml, BodyStart::AfterToc, &[]).unwrap();
        assert_eq!(&xml[range], sample);
    }

    #[test]
    fn after_toc_finds_a_toc_field_without_control() {
        let field = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>TOC</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r></w:p><w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
        let xml = document(&format!("{field}{}", paragraph("Sample")));
        let range = body_range(&xml, BodyStart::AfterToc, &[]).unwrap();
        assert_eq!(&xml[range], paragraph("Sample"));
        assert!(body_range(&document(&paragraph("x")), BodyStart::AfterToc, &[]).is_err());
    }

    #[test]
    fn marker_is_a_tagged_control_or_a_body_paragraph() {
        let control = r#"<w:sdt><w:sdtPr><w:tag w:val="formwork:body"/></w:sdtPr><w:sdtContent><w:p/></w:sdtContent></w:sdt>"#;
        let xml = document(&format!("{}{control}{}", paragraph("a"), paragraph("b")));
        assert_eq!(
            &xml[body_range(&xml, BodyStart::Marker, &[]).unwrap()],
            control
        );
        let xml = document(&format!("{}{}", paragraph("a"), paragraph(" {{body}} ")));
        let range = body_range(&xml, BodyStart::Marker, &[]).unwrap();
        assert_eq!(&xml[range], paragraph(" {{body}} "));
        // TPL-27: a LibreOffice save moves the block control into a paragraph.
        let inline = r#"<w:p><w:sdt><w:sdtPr><w:tag w:val="formwork:body"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Body</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
        let xml = document(&format!("{}{inline}{}", paragraph("a"), paragraph("b")));
        assert_eq!(
            &xml[body_range(&xml, BodyStart::Marker, &[]).unwrap()],
            inline
        );
        assert!(body_range(&document(""), BodyStart::Marker, &[]).is_err());
    }

    #[test]
    fn wrd_09_a_missing_body_start_reads_the_whole_body() {
        let xml = document(&format!("{}{}", paragraph("a"), paragraph("b")));
        for start in [BodyStart::Marker, BodyStart::AfterToc] {
            let found = read_range(&xml, start, &[]).unwrap();
            assert_eq!(
                found.value,
                body_range(&xml, BodyStart::ReplaceAll, &[]).unwrap()
            );
            assert_eq!(found.warnings.len(), 1);
            assert_eq!(found.warnings[0].id, "WRD-09");
            assert!(!found.warnings[0].message.contains("template"));
        }
        let marked = document(&format!("{}{}", paragraph("a"), paragraph("{{body}}")));
        let found = read_range(&marked, BodyStart::Marker, &[]).unwrap();
        assert_eq!(&marked[found.value], paragraph("{{body}}"));
        assert!(found.warnings.is_empty());
    }

    #[test]
    fn replace_all_spans_the_whole_body_but_the_section() {
        let xml = document(&paragraph("a"));
        let range = body_range(&xml, BodyStart::ReplaceAll, &[]).unwrap();
        assert_eq!(&xml[range], paragraph("a"));
    }

    #[test]
    fn the_body_bookmark_wins() {
        let body = format!(
            r#"<w:bookmarkStart w:id="7" w:name="_FormworkBody"/>{}<w:bookmarkEnd w:id="7"/>"#,
            paragraph("generated")
        );
        let xml = document(&format!("{TOC}{body}{}", paragraph("after")));
        assert_eq!(
            &xml[body_range(&xml, BodyStart::AfterToc, &[]).unwrap()],
            body
        );
        // Word may move the bookmark into the paragraphs it spans.
        let inside = r#"<w:p><w:bookmarkStart w:id="1" w:name="_FormworkBody"/><w:r><w:t>x</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>"#;
        let xml = document(&format!("{}{inside}", paragraph("cover")));
        assert_eq!(
            &xml[body_range(&xml, BodyStart::ReplaceAll, &[]).unwrap()],
            inside
        );
    }

    #[test]
    fn a_reversed_body_bookmark_falls_back_to_the_start_rule() {
        let xml = document(&format!(
            r#"<w:p><w:bookmarkEnd w:id="3"/></w:p>{}<w:p><w:bookmarkStart w:id="3" w:name="_FormworkBody"/></w:p>"#,
            paragraph("a")
        ));
        let found = locate_body(&xml, BodyStart::ReplaceAll, &[]).unwrap();
        assert_eq!(
            found.value,
            body_range(&xml, BodyStart::ReplaceAll, &[]).unwrap()
        );
        assert!(found.value.start < found.value.end);
        assert_eq!(found.warnings[0].id, "TPL-09");
    }

    #[test]
    fn brk_03_a_removed_section_break_warns() {
        let section = r#"<w:p><w:pPr><w:sectPr><w:pgSz/></w:sectPr></w:pPr></w:p>"#;
        let xml = document(&format!("{TOC}{section}{}", paragraph("Sample")));
        let found = locate_body(&xml, BodyStart::AfterToc, &[]).unwrap();
        let ids: Vec<&str> = found.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["BRK-03"]);
        let xml = document(&format!("{TOC}{}", paragraph("Sample")));
        assert!(
            locate_body(&xml, BodyStart::AfterToc, &[])
                .unwrap()
                .warnings
                .is_empty()
        );
    }
}
