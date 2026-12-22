//! Tests of the style list, on styles parts made here.

use std::io::Write;

use super::*;

/// A DOCX with only a styles part holding `styles`.
fn docx_with_styles(styles: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/styles.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    write!(
        zip,
        r#"<w:styles xmlns:w="w"><w:docDefaults/><w:latentStyles><w:lsdException w:name="Ghost"/></w:latentStyles>{styles}</w:styles>"#
    )
    .unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn styles_are_listed_with_their_kind_name_and_origin() {
    let docx = docx_with_styles(
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
               <w:style w:type="paragraph" w:customStyle="1" w:styleId="Callout1"><w:name w:val="Mon &amp; Callout"/></w:style>
               <w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/></w:style>
               <w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/></w:style>
               <w:style w:type="numbering" w:styleId="NoList"><w:name w:val="No List"/></w:style>
               <w:style w:type="paragraph" w:styleId="Nameless"/>"#,
    );
    let styles = styles_of(&docx).unwrap();
    let listed: Vec<_> = styles
        .iter()
        .map(|s| (s.id.as_str(), s.name.as_str(), s.kind, s.built_in))
        .collect();
    assert_eq!(
        listed,
        [
            ("Normal", "Normal", StyleKind::Paragraph, true),
            ("Callout1", "Mon & Callout", StyleKind::Paragraph, false),
            ("Strong", "Strong", StyleKind::Character, true),
            ("TableGrid", "Table Grid", StyleKind::Table, true),
            ("Nameless", "Nameless", StyleKind::Paragraph, true),
        ]
    );
}

#[test]
fn a_template_without_styles_has_none_and_a_broken_one_fails() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    assert!(
        styles_of(&zip.finish().unwrap().into_inner())
            .unwrap()
            .is_empty()
    );
    assert!(styles_of(b"not a zip").is_err());
    let broken = docx_with_styles("<w:style w:type=\"paragraph\"><w:name></w:style>");
    assert!(styles_of(&broken).is_err());
}
