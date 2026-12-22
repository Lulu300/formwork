//! A synthetic template with one of each Word content control (STUDY-74 §1.1): plain and
//! rich text, date pickers with Word formats, a drop-down list, a combo box, checkbox
//! controls, a control with a title only, one showing its placeholder, a `formwork:` mark,
//! `{{…}}` texts, controls in a table cell and around a cell, a repeating section, a
//! control of another tool, controls in the header and the footer, and the body marker.
//! Also a version table whose rows sit in a repeating section (TPL-37). All content is
//! made up.

#![allow(dead_code, reason = "each test binary uses a few of the helpers")]

use super::zip_parts;

/// The namespaces of every part root, with `w14` and `w15` ignorable, as Word writes them.
pub const NAMESPACES: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml" mc:Ignorable="w14 w15""#;

/// A run of text.
pub fn r(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// A paragraph of runs.
pub fn p(runs: &str) -> String {
    format!("<w:p>{runs}</w:p>")
}

/// An inline content control with an optional tag and title, the extra `w:sdtPr`
/// content `pr` (its type), showing `text`.
pub fn sdt_run(tag: Option<&str>, alias: Option<&str>, pr: &str, text: &str) -> String {
    let alias = alias.map_or(String::new(), |a| format!(r#"<w:alias w:val="{a}"/>"#));
    let tag = tag.map_or(String::new(), |t| format!(r#"<w:tag w:val="{t}"/>"#));
    format!(
        r#"<w:sdt><w:sdtPr>{alias}{tag}<w:id w:val="{}"/>{pr}</w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        id(&format!("{alias}{tag}")),
        r(text)
    )
}

/// A stable control id for a name.
fn id(name: &str) -> u32 {
    name.bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)))
        % 900_000
        + 1
}

/// A checkbox content control tagged `tag`.
pub fn checkbox(tag: &str, checked: bool) -> String {
    let (value, glyph) = if checked { (1, '☒') } else { (0, '☐') };
    format!(
        r#"<w:sdt><w:sdtPr><w:tag w:val="{tag}"/><w:id w:val="{}"/><w14:checkbox><w14:checked w14:val="{value}"/><w14:checkedState w14:val="2612" w14:font="MS Gothic"/><w14:uncheckedState w14:val="2610" w14:font="MS Gothic"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:rPr><w:rFonts w:ascii="MS Gothic" w:hAnsi="MS Gothic"/></w:rPr><w:t>{glyph}</w:t></w:r></w:sdtContent></w:sdt>"#,
        id(tag)
    )
}

/// The `w:sdtPr` content of a date picker in a Word format and language.
pub fn date(format: &str, lid: &str) -> String {
    format!(
        r#"<w:date w:fullDate="2026-01-15T00:00:00Z"><w:dateFormat w:val="{format}"/><w:lid w:val="{lid}"/><w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date>"#
    )
}

/// The `w:sdtPr` content of a list (`w:dropDownList` or `w:comboBox`) of these items.
pub fn list(kind: &str, items: &[&str]) -> String {
    let items: String = items
        .iter()
        .map(|item| format!(r#"<w:listItem w:displayText="{item}" w:value="{item}"/>"#))
        .collect();
    format!("<w:{kind}>{items}</w:{kind}>")
}

/// The repeating section of the template, holding one item with a tagged text control.
pub const REPEATING: &str = r#"<w:sdt><w:sdtPr><w:alias w:val="Items"/><w:tag w:val="items"/><w:id w:val="7003"/><w15:repeatingSection/></w:sdtPr><w:sdtContent><w:sdt><w:sdtPr><w:id w:val="7004"/><w15:repeatingSectionItem/></w:sdtPr><w:sdtContent><w:p><w:r><w:t xml:space="preserve">Item: </w:t></w:r><w:sdt><w:sdtPr><w:alias w:val="Item"/><w:tag w:val="item"/><w:id w:val="7005"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve">First item</w:t></w:r></w:sdtContent></w:sdt></w:p></w:sdtContent></w:sdt></w:sdtContent></w:sdt>"#;

/// A plain table cell holding `text`, as Word writes it.
fn word_cell(text: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="2250" w:type="dxa"/></w:tcPr><w:p w:rsidR="0057212D" w:rsidRDefault="00C74E9C"><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>"#
    )
}

/// The date cell of a version table row as Word 2024 writes a date picker put in an empty
/// cell: the control holds the whole cell. `picked` is the date shown and its ISO day;
/// without it, the picker shows its placeholder text.
fn word_date_cell(id: i32, format: &str, picked: Option<(&str, &str)>) -> String {
    let (full, state, rpr, text) = match picked {
        Some((text, day)) => (format!(r#" w:fullDate="{day}T00:00:00Z""#), "", "", text),
        None => (
            String::new(),
            "<w:showingPlcHdr/>",
            r#"<w:rPr><w:rStyle w:val="PlaceholderText"/></w:rPr>"#,
            "Click or tap to enter a date.",
        ),
    };
    format!(
        r#"<w:sdt><w:sdtPr><w:id w:val="{id}"/><w:placeholder><w:docPart w:val="DefaultPlaceholder_-1854013437"/></w:placeholder>{state}<w:date{full}><w:dateFormat w:val="{format}"/><w:lid w:val="fr-FR"/><w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date></w:sdtPr><w:sdtEndPr/><w:sdtContent><w:tc><w:tcPr><w:tcW w:w="2250" w:type="dxa"/></w:tcPr><w:p w:rsidR="0057212D" w:rsidRDefault="00C74E9C"><w:r w:rsidRPr="00773720">{rpr}<w:t>{text}</w:t></w:r></w:p></w:tc></w:sdtContent></w:sdt>"#
    )
}

/// A repeating section item holding one row of these cells, as Word 2024 writes it.
fn word_item(id: i32, cells: &str) -> String {
    format!(
        r#"<w:sdt><w:sdtPr><w:id w:val="{id}"/><w:placeholder><w:docPart w:val="DefaultPlaceholder_-1854013435"/></w:placeholder><w15:repeatingSectionItem/></w:sdtPr><w:sdtEndPr/><w:sdtContent><w:tr w:rsidR="0057212D">{cells}</w:tr></w:sdtContent></w:sdt>"#
    )
}

/// A sample row of the repeating version table: version, a date picker in `format`
/// ([`word_date_cell`]), author and changes.
pub fn word_history_item(
    id: i32,
    version: &str,
    format: &str,
    picked: Option<(&str, &str)>,
    changes: &str,
) -> String {
    let cells = [
        word_cell(version),
        word_date_cell(id + 1, format, picked),
        word_cell("Jane Roe"),
        word_cell(changes),
    ];
    word_item(id, &cells.concat())
}

/// The French template of a version table whose rows are the content of a Word repeating
/// section, `below` the header row (TPL-37), before the body marker.
pub fn repeating_history_template(below: &str) -> Vec<u8> {
    let header: String = ["Version", "Date", "Author", "Changes"]
        .iter()
        .map(|h| word_cell(h))
        .collect();
    let table = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid>{}</w:tblGrid><w:tr w:rsidR="0057212D">{header}</w:tr>{below}</w:tbl>"#,
        r#"<w:gridCol w:w="2250"/>"#.repeat(4)
    );
    docx(
        &format!("{}{table}{}{BODY_MARKER}", p(&r("Acme plan")), p("")),
        &p(""),
        &p(""),
    )
}

/// A repeating section holding `items`, as Word 2024 writes it.
pub fn word_section(items: &str) -> String {
    format!(
        r#"<w:sdt><w:sdtPr><w:id w:val="1271509106"/><w15:repeatingSection/></w:sdtPr><w:sdtEndPr/><w:sdtContent>{items}</w:sdtContent></w:sdt>"#
    )
}

/// The usual repeating version table: two sample items, the first date showing its
/// placeholder, the second one picked, the picker in the Word format `d MMMM yyyy`.
pub fn repeating_history() -> Vec<u8> {
    repeating_history_template(&word_section(
        &[
            word_history_item(2133359630, "1.00", "d MMMM yyyy", None, "First issue"),
            word_history_item(
                -517376229,
                "1.01",
                "d MMMM yyyy",
                Some(("15 janvier 2026", "2026-01-15")),
                "Review",
            ),
        ]
        .concat(),
    ))
}

/// The block-level body marker.
pub const BODY_MARKER: &str = r#"<w:sdt><w:sdtPr><w:tag w:val="formwork:body"/><w:id w:val="7009"/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Body goes here</w:t></w:r></w:p></w:sdtContent></w:sdt>"#;

/// The body of the controls template.
#[expect(
    clippy::too_many_lines,
    reason = "mostly the literal content of the fixture"
)]
pub fn controls_body() -> String {
    let cell = |content: &str| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr>{content}</w:tc>"#)
    };
    let table = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid><w:tr>{}{}</w:tr><w:tr>{}<w:sdt><w:sdtPr><w:tag w:val="department"/><w:id w:val="7002"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt></w:tr></w:tbl>"#,
        cell(&p(&r("Approver"))),
        cell(&p(&sdt_run(
            Some("approver"),
            Some("Approver"),
            "<w:text/>",
            "Approver name"
        ))),
        cell(&p(&r("Department"))),
        cell(&p(&r("Department name"))),
    );
    [
        p(&sdt_run(
            Some("title"),
            Some("Title"),
            "<w:text/>",
            "Document title",
        )),
        format!(
            r#"<w:sdt><w:sdtPr><w:alias w:val="Summary"/><w:tag w:val="summary"/><w:id w:val="7001"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
            p(&r("Summary sample"))
        ),
        p(&format!(
            "{}{}",
            r("Issued: "),
            sdt_run(
                Some("issued"),
                Some("Issue date"),
                &date("dd/MM/yyyy", "fr-FR"),
                "15/01/2026"
            )
        )),
        p(&format!(
            "{}{}",
            r("Due: "),
            sdt_run(
                Some("due"),
                Some("Due date"),
                &date("M/d/yyyy", "en-US"),
                "1/15/2026"
            )
        )),
        p(&format!(
            "{}{}",
            r("Day: "),
            sdt_run(
                Some("day"),
                Some("Day"),
                &date("dddd d MMMM yyyy", "fr-FR"),
                "jeudi 15 janvier 2026"
            )
        )),
        p(&format!(
            "{}{}",
            r("Status: "),
            sdt_run(
                Some("status"),
                Some("Status"),
                &list("dropDownList", &["Draft", "Final", "Archived"]),
                "Draft"
            )
        )),
        p(&format!(
            "{}{}",
            r("Audience: "),
            sdt_run(
                Some("audience"),
                Some("Audience"),
                &list("comboBox", &["Internal", "Public"]),
                "Internal"
            )
        )),
        p(&format!(
            "{}{}{}{}{}",
            r("Access: "),
            checkbox("acc-open", true),
            r(" Open "),
            checkbox("acc-restricted", false),
            r(" Restricted")
        )),
        p(&format!(
            "{}{}",
            r("Owner: "),
            sdt_run(None, Some("Owner"), "<w:text/>", "Owner name")
        )),
        p(&format!(
            "{}{}",
            r("Reviewer: "),
            sdt_run(
                Some("reviewer"),
                Some("Reviewer"),
                "<w:showingPlcHdr/><w:text/>",
                "Click to enter the reviewer"
            )
        )),
        p(&format!(
            "{}{}",
            r("Author: "),
            sdt_run(
                Some("formwork:author"),
                Some("Author"),
                "<w:text/>",
                "Author name"
            )
        )),
        p(&r("Project: {{project}}")),
        p(&r("Code: {{formwork:code}}")),
        table,
        REPEATING.to_owned(),
        p(&format!(
            "{}{}",
            r("Client: "),
            sdt_run(Some("ows_Client"), Some("Client"), "<w:text/>", "Client name")
        )),
        BODY_MARKER.to_owned(),
    ]
    .concat()
}

/// The header of the controls template: a tagged control.
pub fn controls_header() -> String {
    p(&format!(
        "{}{}",
        r("Ref: "),
        sdt_run(Some("doc-ref"), Some("Reference"), "<w:text/>", "REF-000")
    ))
}

/// The footer of the controls template: a drop-down list.
pub fn controls_footer() -> String {
    p(&format!(
        "{}{}",
        r("Classification: "),
        sdt_run(
            Some("classification"),
            Some("Classification"),
            &list("dropDownList", &["Open", "Restricted"]),
            "Open"
        )
    ))
}

/// The controls template.
pub fn controls_template() -> Vec<u8> {
    docx(&controls_body(), &controls_header(), &controls_footer())
}

/// A French template with this body, header and footer (paragraphs), each part root
/// with [`NAMESPACES`].
pub fn docx(body: &str, header: &str, footer: &str) -> Vec<u8> {
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let parts = [
        (
            "[Content_Types].xml",
            format!(
                r#"{xml}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{TYPE}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{TYPE}.styles+xml"/><Override PartName="/word/header1.xml" ContentType="{TYPE}.header+xml"/><Override PartName="/word/footer1.xml" ContentType="{TYPE}.footer+xml"/></Types>"#
            ),
        ),
        (
            "_rels/.rels",
            format!(
                r#"{xml}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
        (
            "word/_rels/document.xml.rels",
            format!(
                r#"{xml}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rId3" Type="{REL}/footer" Target="footer1.xml"/></Relationships>"#
            ),
        ),
        (
            "word/styles.xml",
            format!(
                r#"{xml}<w:styles {NAMESPACES}><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="fr-FR"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="character" w:styleId="PlaceholderText"><w:name w:val="Placeholder Text"/><w:uiPriority w:val="99"/><w:semiHidden/><w:rPr><w:color w:val="808080"/></w:rPr></w:style></w:styles>"#
            ),
        ),
        (
            "word/document.xml",
            format!(
                r#"{xml}<w:document {NAMESPACES}><w:body>{body}<w:sectPr><w:headerReference w:type="default" r:id="rId2"/><w:footerReference w:type="default" r:id="rId3"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
            ),
        ),
        (
            "word/header1.xml",
            format!(r#"{xml}<w:hdr {NAMESPACES}>{header}</w:hdr>"#),
        ),
        (
            "word/footer1.xml",
            format!(r#"{xml}<w:ftr {NAMESPACES}>{footer}</w:ftr>"#),
        ),
    ];
    zip_parts(&parts)
}
