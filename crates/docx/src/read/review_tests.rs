//! Review file tests on synthetic packages: the whole review text is compared.

use std::io::{Cursor, Write};

use super::read_review;
use crate::package::Package;

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml""#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const EXT_REL: &str = "http://schemas.microsoft.com/office/2011/relationships/commentsExtended";

/// An extra part: file name under `word/`, XML, relationship type.
type Extra = (&'static str, String, String);

fn relationship(id: &str, ty: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{ty}" Target="{target}"/>"#)
}

/// A package whose main document holds `body`, with extra parts the document relates to.
fn package(body: &str, extra: &[Extra]) -> Package {
    let rels: String = extra
        .iter()
        .enumerate()
        .map(|(i, (name, _, ty))| relationship(&format!("rId{}", i + 1), ty, name))
        .collect();
    let mut parts: Vec<(String, String)> = vec![
        ("[Content_Types].xml".into(), "<Types/>".into()),
        (
            "_rels/.rels".into(),
            format!(
                "<Relationships>{}</Relationships>",
                relationship(
                    "rId0",
                    &format!("{REL}/officeDocument"),
                    "word/document.xml"
                )
            ),
        ),
        (
            "word/document.xml".into(),
            format!("<w:document {NS}><w:body>{body}</w:body></w:document>"),
        ),
        (
            "word/_rels/document.xml.rels".into(),
            format!("<Relationships>{rels}</Relationships>"),
        ),
    ];
    parts.extend(
        extra
            .iter()
            .map(|(name, xml, _)| (format!("word/{name}"), xml.clone())),
    );
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in parts {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
    }
    Package::open(&writer.finish().unwrap().into_inner()).unwrap()
}

fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn comments_part(comments: &str) -> Extra {
    (
        "comments.xml",
        format!("<w:comments {NS}>{comments}</w:comments>"),
        format!("{REL}/comments"),
    )
}

/// A one-paragraph comment dated 2026-10-2`id`.
fn comment(id: u32, author: &str, para_id: &str, text: &str) -> String {
    format!(
        r#"<w:comment w:id="{id}" w:author="{author}" w:date="2026-10-2{id}T09:30:00Z"><w:p w14:paraId="{para_id}">{}</w:p></w:comment>"#,
        run(text)
    )
}

fn render_as(package: &Package, source: &str) -> String {
    read_review(package)
        .unwrap()
        .expect("a review")
        .render(source, "2026-10-29T14:03:00")
}

fn render(package: &Package) -> String {
    render_as(package, "report.docx")
}

#[test]
fn a_document_without_comments_or_changes_has_no_review() {
    let package = package(&format!("<w:p>{}</w:p>", run("plain")), &[]);
    assert_eq!(read_review(&package).unwrap(), None);
}

#[test]
fn wrd_02_comment_with_a_reply_and_a_resolved_comment() {
    let body = r#"<w:p><w:commentRangeStart w:id="0"/><w:commentRangeStart w:id="1"/><w:r><w:t>first</w:t></w:r><w:commentRangeEnd w:id="0"/><w:commentRangeEnd w:id="1"/></w:p><w:p><w:commentRangeStart w:id="2"/><w:r><w:t>second</w:t></w:r><w:commentRangeEnd w:id="2"/></w:p>"#;
    let comments = [
        comment(0, "Marie Martin", "AA", "Please add the SLA figures."),
        comment(1, "Jean Dupont", "BB", "Done in v1.3."),
        comment(2, "Jean Dupont", "CC", "Fixed"),
    ]
    .concat();
    let extended = format!(
        r#"<w15:commentsEx {NS}><w15:commentEx w15:paraId="AA" w15:done="0"/><w15:commentEx w15:paraId="BB" w15:paraIdParent="AA" w15:done="0"/><w15:commentEx w15:paraId="CC" w15:done="1"/></w15:commentsEx>"#
    );
    let package = package(
        body,
        &[
            comments_part(&comments),
            ("commentsExtended.xml", extended, EXT_REL.into()),
        ],
    );
    assert_eq!(
        render(&package),
        "---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · Marie Martin · 2026-10-20
> first

Please add the SLA figures.
- Reply · Jean Dupont: Done in v1.3.
### C2 · Jean Dupont · 2026-10-22 (resolved)
> second

Fixed
"
    );
}

#[test]
fn wrd_02_anchor_spans_runs_paragraphs_and_cells_with_changes_accepted() {
    let body = format!(
        r#"<w:tbl><w:tr><w:tc><w:p><w:commentRangeStart w:id="0"/>{}<w:del w:id="9" w:author="A"><w:r><w:delText>gone</w:delText></w:r></w:del><w:ins w:id="8" w:author="A">{}</w:ins></w:p></w:tc><w:tc><w:p>{}<w:commentRangeEnd w:id="0"/></w:p></w:tc></w:tr></w:tbl><w:p><w:commentRangeStart w:id="1"/><w:commentRangeEnd w:id="1"/></w:p>"#,
        run("one "),
        run("two"),
        run("three")
    );
    let two_paragraphs = format!(
        r#"<w:comment w:id="0" w:author="A" w:date="2026-10-20T09:30:00Z"><w:p>{}</w:p><w:p>{}</w:p></w:comment>"#,
        run("Line one"),
        run("Line two")
    );
    // A comment that no range points to has no quote line either.
    let comments = [two_paragraphs, comment(1, "B", "BB", "Point")].concat();
    let text = render(&package(&body, &[comments_part(&comments)]));
    assert_eq!(
        text,
        r#"---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · A · 2026-10-20
> one two three

Line one

Line two
### C2 · B · 2026-10-21
Point

## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | delete | A |  | "gone" |
| 2 | insert | A |  | "two" |
"#
    );
}

#[test]
fn wrd_01_each_change_type_in_document_order() {
    let body = format!(
        r#"<w:p>{}<w:ins w:id="1" w:author="Marie Martin" w:date="2026-10-20T08:00:00Z">{}</w:ins><w:del w:id="2" w:author="Jean" w:date="2026-10-21T08:00:00Z"><w:r><w:delText>old | text</w:delText></w:r></w:del><w:moveFromRangeStart w:id="3" w:name="move1"/><w:moveFrom w:id="4" w:author="Jean" w:date="2026-10-22T08:00:00Z">{}</w:moveFrom><w:moveFromRangeEnd w:id="3"/></w:p><w:p><w:pPr><w:rPr><w:ins w:id="5" w:author="X"/></w:rPr></w:pPr><w:moveToRangeStart w:id="6" w:name="move1"/><w:moveTo w:id="7" w:author="Jean" w:date="2026-10-22T08:00:00Z">{}</w:moveTo><w:moveToRangeEnd w:id="6"/><w:r><w:rPr><w:b/><w:rPrChange w:id="10" w:author="Lea" w:date="2026-10-23T08:00:00Z"><w:rPr/></w:rPrChange></w:rPr><w:t>bold</w:t></w:r></w:p><w:tbl><w:tr><w:trPr><w:ins w:id="11" w:author="X"/></w:trPr><w:tc><w:tcPr><w:tcPrChange w:id="12" w:author="Lea" w:date="2026-10-24T08:00:00Z"><w:tcPr/></w:tcPrChange></w:tcPr><w:p>{}</w:p></w:tc></w:tr></w:tbl>"#,
        run("keep "),
        run("new"),
        run("moved"),
        run("moved"),
        run("cell"),
    );
    assert_eq!(
        render(&package(&body, &[])),
        r#"---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | insert | Marie Martin | 2026-10-20 | "new" |
| 2 | delete | Jean | 2026-10-21 | "old \| text" |
| 3 | move | Jean | 2026-10-22 | "moved" |
| 4 | format | Lea | 2026-10-23 | "bold" |
| 5 | format | Lea | 2026-10-24 | "cell" |
"#
    );
}

/// Word tracks a change inside an equation around its math run, whose deleted text
/// stays in `m:t` (MTH-02): both sides of the change are listed.
#[test]
fn wrd_01_changes_inside_an_equation_are_listed() {
    let body = r#"<w:p><m:oMath><m:r><m:t>t=</m:t></m:r><m:r><w:del w:id="1" w:author="Jean" w:date="2026-10-21T08:00:00Z"><w:rPr/><m:t>1</m:t></w:del></m:r><m:r><w:ins w:id="2" w:author="Jean" w:date="2026-10-21T08:00:00Z"><w:rPr/><m:t>5</m:t></w:ins></m:r></m:oMath></w:p>"#;
    assert_eq!(
        render(&package(body, &[])),
        r#"---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | delete | Jean | 2026-10-21 | "1" |
| 2 | insert | Jean | 2026-10-21 | "5" |
"#
    );
}

/// A comment on an equation quotes it as the body reads it: its LaTeX (MTH-02).
#[test]
fn wrd_02_the_anchor_of_a_comment_on_an_equation_reads_as_the_body() {
    let body = format!(
        r#"<w:p><w:commentRangeStart w:id="0"/>{}<m:oMath><m:r><m:t>f</m:t></m:r><m:d><m:dPr><m:ctrlPr/></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d></m:oMath><w:commentRangeEnd w:id="0"/></w:p>"#,
        run("Where ")
    );
    let text = render(&package(
        &body,
        &[comments_part(&comment(0, "A", "AA", "Why?"))],
    ));
    assert!(text.contains("> Where f\\left(x\\right)\n"), "{text}");
}

#[test]
fn wrd_01_changes_in_a_header_follow_the_comments() {
    let header = format!(
        r#"<w:hdr {NS}><w:p><w:ins w:id="1" w:author="Lea" w:date="2026-10-25T08:00:00Z">{}</w:ins></w:p></w:hdr>"#,
        run("Draft")
    );
    let package = package(
        &format!(
            r#"<w:p><w:commentRangeStart w:id="0"/>{}<w:commentRangeEnd w:id="0"/></w:p>"#,
            run("text")
        ),
        &[
            comments_part(&comment(0, "A", "AA", "Check")),
            ("header1.xml", header, format!("{REL}/header")),
        ],
    );
    assert_eq!(
        render(&package),
        r#"---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · A · 2026-10-20
> text

Check

## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | insert | Lea | 2026-10-25 | "Draft" |
"#
    );
}

#[test]
fn a_source_name_that_yaml_would_misread_is_quoted() {
    let package = package(
        &format!(
            r#"<w:p><w:ins w:id="1" w:author="A">{}</w:ins></w:p>"#,
            run("x")
        ),
        &[],
    );
    assert!(render_as(&package, "a: b.docx").contains("\nsource: \"a: b.docx\"\n"));
    assert!(render_as(&package, "report v2.docx").contains("\nsource: report v2.docx\n"));
}

fn extended_part(entries: &str) -> Extra {
    (
        "commentsExtended.xml",
        format!("<w15:commentsEx {NS}>{entries}</w15:commentsEx>"),
        EXT_REL.into(),
    )
}

#[test]
fn wrd_02_a_reply_to_a_reply_goes_under_the_root_of_its_thread() {
    let body = format!(
        r#"<w:p><w:commentRangeStart w:id="0"/>{}<w:commentRangeEnd w:id="0"/></w:p>"#,
        run("text")
    );
    let comments = [
        comment(0, "A", "AA", "Question"),
        comment(1, "B", "BB", "First answer"),
        comment(2, "C", "CC", "Answer to the answer"),
    ]
    .concat();
    let extended = extended_part(
        r#"<w15:commentEx w15:paraId="AA"/><w15:commentEx w15:paraId="BB" w15:paraIdParent="AA"/><w15:commentEx w15:paraId="CC" w15:paraIdParent="BB"/>"#,
    );
    let text = render(&package(&body, &[comments_part(&comments), extended]));
    assert_eq!(
        text,
        "---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · A · 2026-10-20
> text

Question
- Reply · B: First answer
- Reply · C: Answer to the answer
"
    );
}

#[test]
fn wrd_03_the_fallback_of_a_text_box_is_not_read_twice() {
    let boxed = format!(
        r#"<w:p><w:commentRangeStart w:id="0"/>{}<w:ins w:id="1" w:author="A">{}</w:ins><w:commentRangeEnd w:id="0"/></w:p>"#,
        run("before "),
        run("boxed")
    );
    let body = format!(
        "<w:p><w:r><mc:AlternateContent><mc:Choice>{boxed}</mc:Choice><mc:Fallback>{boxed}</mc:Fallback></mc:AlternateContent></w:r></w:p>"
    );
    let text = render(&package(
        &body,
        &[comments_part(&comment(0, "A", "AA", "Note"))],
    ));
    assert!(text.contains("> before boxed\n"), "{text}");
    assert_eq!(text.matches("| insert |").count(), 1, "{text}");
}

#[test]
fn comment_text_is_escaped_and_its_paragraphs_are_apart() {
    let body = format!(
        r#"<w:p><w:commentRangeStart w:id="0"/>{}<w:commentRangeEnd w:id="0"/></w:p>"#,
        run("# anchor")
    );
    let two = |id: u32, para_id: &str, first: &str, second: &str| {
        format!(
            r#"<w:comment w:id="{id}" w:author="A" w:date="2026-10-20T09:30:00Z"><w:p>{}</w:p><w:p w14:paraId="{para_id}">{}</w:p></w:comment>"#,
            run(first),
            run(second)
        )
    };
    let comments = [
        two(0, "AA", "# not a heading", "- not a list"),
        two(1, "BB", "1. nor this", "last"),
    ]
    .concat();
    let extended = extended_part(
        r#"<w15:commentEx w15:paraId="AA"/><w15:commentEx w15:paraId="BB" w15:paraIdParent="AA"/>"#,
    );
    assert_eq!(
        render(&package(&body, &[comments_part(&comments), extended])),
        r"---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · A · 2026-10-20
> \# anchor

\# not a heading

\- not a list
- Reply · A: 1\. nor this

  last
"
    );
}

#[test]
fn wrd_01_table_row_and_section_property_changes_are_format_rows() {
    let change = |name: &str, id: u32| {
        format!(r#"<w:{name} w:id="{id}" w:author="Lea" w:date="2026-10-23T08:00:00Z"/>"#)
    };
    let body = format!(
        r#"<w:tbl><w:tblPr>{}</w:tblPr><w:tr><w:trPr>{}</w:trPr><w:tc><w:p>{}</w:p></w:tc><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl><w:p><w:pPr><w:sectPr>{}</w:sectPr></w:pPr></w:p>"#,
        change("tblPrChange", 1),
        change("trPrChange", 2),
        run("Name"),
        run("Role"),
        change("sectPrChange", 3)
    );
    assert_eq!(
        render(&package(&body, &[])),
        r#"---
source: report.docx
extracted: 2026-10-29T14:03:00
---
## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | format | Lea | 2026-10-23 | "Name Role" |
| 2 | format | Lea | 2026-10-23 | "Name Role" |
| 3 | format | Lea | 2026-10-23 |  |
"#
    );
}
