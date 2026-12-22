//! Tests of the edits on content controls.

use super::cut::raw_offset;
use super::*;

#[test]
fn raw_offsets_skip_entities() {
    assert_eq!(raw_offset("a&amp;b", 1), 1);
    assert_eq!(raw_offset("a&amp;b", 2), 6);
    assert_eq!(raw_offset("é&lt;", 2), 2);
    assert_eq!(raw_offset("é&lt;", 3), 6);
}

#[test]
fn tpl_29_unwrapping_joins_the_runs_marking_split() {
    let xml = r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : </w:t></w:r><w:sdt><w:sdtPr><w:tag w:val="formwork:version"/></w:sdtPr><w:sdtContent><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">x.</w:t></w:r><w:r><w:t>yz</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t xml:space="preserve"> end</w:t></w:r></w:p>"#;
    let out = take_off(xml.to_owned(), vec![xml.find("<w:sdt>").unwrap()]).unwrap();
    assert_eq!(
        out,
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : x.</w:t></w:r><w:r><w:t xml:space="preserve">yz end</w:t></w:r></w:p>"#
    );
    // A whole run inside: one run again.
    let xml = r#"<w:p><w:r><w:t>a</w:t></w:r><w:sdt><w:sdtPr><w:tag w:val="formwork:x"/></w:sdtPr><w:sdtContent><w:r><w:t>b</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t>c</w:t></w:r></w:p>"#;
    let out = take_off(xml.to_owned(), vec![xml.find("<w:sdt>").unwrap()]).unwrap();
    assert_eq!(
        out,
        r#"<w:p><w:r><w:t xml:space="preserve">abc</w:t></w:r></w:p>"#
    );
}
