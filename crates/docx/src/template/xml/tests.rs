//! Tests of the XML elements, paragraphs and controls.

use super::*;

#[test]
fn spans_cover_tags_and_content() {
    let xml = r#"<w:p a="1"><w:r><w:t>x &amp; y</w:t></w:r><w:br/></w:p>"#;
    let root = parse(xml).unwrap();
    let p = root.child("w:p").unwrap();
    assert_eq!(p.raw(xml), xml);
    assert_eq!(p.attr(xml, "a").as_deref(), Some("1"));
    assert_eq!(p.find("w:t").unwrap().text(xml), "x & y");
    assert_eq!(p.child("w:br").unwrap().raw(xml), "<w:br/>");
    assert!(parse("<a><b></a>").is_err());
}

#[test]
fn parsing_outside_a_run_of_elements_keeps_the_others_where_they_are() {
    let xml = r#"<w:body><w:p>a</w:p><w:tbl><w:p>b</w:p></w:tbl><w:p>c</w:p><w:sectPr/></w:body>"#;
    let skip = xml.find("<w:tbl>").unwrap()..xml.find("<w:p>c").unwrap() + "<w:p>c</w:p>".len();
    let whole = parse(xml).unwrap();
    let outside = parse_outside(xml, skip.clone()).unwrap();
    let spans = |root: &Element| -> Vec<_> {
        root.find("w:body")
            .unwrap()
            .children
            .iter()
            .map(|c| c.span.clone())
            .collect()
    };
    let kept: Vec<_> = spans(&whole)
        .into_iter()
        .filter(|span| span.end <= skip.start || span.start >= skip.end)
        .collect();
    assert_eq!(spans(&outside), kept);
    assert_eq!(outside.find("w:sectPr").unwrap().raw(xml), "<w:sectPr/>");
    assert!(parse_outside("<a><b>x</b></c>", 3..11).is_err());
}

#[test]
fn replacement_across_runs_keeps_the_first_run() {
    let xml = r#"<w:p><w:r><w:t>Version : x.</w:t></w:r><w:r><w:t>yz end</w:t></w:r></w:p>"#;
    let root = parse(xml).unwrap();
    let paragraphs = paragraphs(&root, xml);
    let p = &paragraphs[0];
    assert_eq!(p.text, "Version : x.yz end");
    let at = p.text.find("x.yz").unwrap();
    let edits = p.replace(&[(at..at + 4, "1.2".into())]);
    assert_eq!(
        splice(xml, edits),
        r#"<w:p><w:r><w:t xml:space="preserve">Version : 1.2</w:t></w:r><w:r><w:t xml:space="preserve"> end</w:t></w:r></w:p>"#
    );
}

#[test]
fn tpl_26_set_attr_adds_replaces_and_removes() {
    let xml = r#"<w:sdtPr><w:date w:fullDate="2026-01-15T00:00:00Z"><w:lid w:val="fr-FR"/></w:date><w:x a="1"/></w:sdtPr>"#;
    let root = parse(xml).unwrap();
    let date = root.find("w:date").unwrap();
    let set = set_attr(date, xml, "w:fullDate", Some("2026-03-04T00:00:00Z"));
    assert_eq!(
        splice(xml, set.into_iter().collect()),
        xml.replace("2026-01-15", "2026-03-04")
    );
    let removed = set_attr(date, xml, "w:fullDate", None).unwrap();
    assert_eq!(removed.1, "<w:date>");
    let empty = root.find("w:x").unwrap();
    let added = set_attr(empty, xml, "b", Some("<2>")).unwrap();
    assert_eq!(added.1, r#"<w:x a="1" b="&lt;2&gt;"/>"#);
    assert_eq!(set_attr(empty, xml, "a", Some("1")), None);
}

#[test]
fn tpl_27_marks_give_their_key() {
    assert_eq!(marked_key("formwork:date-2").as_deref(), Some("date-2"));
    assert_eq!(
        marked_key("formwork:Date d'application").as_deref(),
        Some("date-application")
    );
    assert_eq!(marked_key("formwork:"), None);
    assert_eq!(marked_key("title"), None);
    // Text inside a tagged control is found with its control, nested ones first.
    let xml = r#"<w:p><w:r><w:t>Date : </w:t></w:r><w:sdt><w:sdtPr><w:tag w:val="formwork:box"/></w:sdtPr><w:sdtContent><w:sdt><w:sdtPr><w:tag w:val="formwork:date"/></w:sdtPr><w:sdtContent><w:r><w:t>JJ/MM/AAAA</w:t></w:r></w:sdtContent></w:sdt></w:sdtContent></w:sdt></w:p>"#;
    let root = parse(xml).unwrap();
    let paragraph = &paragraphs(&root, xml)[0];
    let name = |at| control_name(paragraph.control_at(at)?, xml);
    assert_eq!(name(0), None);
    assert_eq!(name(8).as_deref(), Some("formwork:date"));
    assert_eq!(paragraph.marks.len(), 2);
}

#[test]
fn fields_collect_code_and_result() {
    let xml = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> DOCPROPERTY "Client name" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>ACME</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
    let root = parse(xml).unwrap();
    let fields = fields(&root, xml);
    assert_eq!(fields.len(), 1);
    assert_eq!(
        field_kind(&fields[0].instr),
        ("DOCPROPERTY".into(), "Client name".into())
    );
    assert_eq!(fields[0].result.len(), 1);
}
