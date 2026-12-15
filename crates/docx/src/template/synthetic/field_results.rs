//! Tests of the field results Formwork works out (FLD-04), on a made-up template: an
//! access level shown in the header by one `IF { STYLEREF … }` per level, a cover title
//! and a code name the header repeats with `STYLEREF`, a style used twice, a bookmark, a
//! custom property and a field Formwork does not know.

use std::path::Path;

use formwork_core::diagram::NoRenderer;
use formwork_core::{ProfilePackage, Warning};

use super::{NAMESPACES, field, p, part, run, template_with};
use crate::package::Package;
use crate::template::field_results::write_results;
use crate::template::xml::{Element, parse};
use crate::{PdfCopy, add_property_fields, changed_copy, inspect, markdown_to_docx};

/// A paragraph in the paragraph style `style`.
fn styled(style: &str, content: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{content}</w:p>"#)
}

/// A checkbox content control showing its glyph.
fn checkbox(checked: bool) -> String {
    let glyph = if checked { "☒" } else { "☐" };
    format!(
        r#"<w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="{}"/><w14:checkedState w14:val="2612"/><w14:uncheckedState w14:val="2610"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>{glyph}</w:t></w:r></w:sdtContent></w:sdt>"#,
        u8::from(checked)
    )
}

/// A field whose code holds a nested field, with a stale result.
fn nested(before: &str, inner: &str, after: &str, result: &str) -> String {
    let code = |text: &str| {
        format!(r#"<w:r><w:instrText xml:space="preserve">{text}</w:instrText></w:r>"#)
    };
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>{}{}{}<w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        code(before),
        field(inner, &run("stale")),
        code(after),
        run(result)
    )
}

const LEVELS: [&str; 3] = ["Public", "Internal", "Secret"];

fn document() -> String {
    let levels: String = LEVELS
        .iter()
        .map(|level| {
            let content = format!(
                "{}{}",
                checkbox(*level == "Internal"),
                run(&format!(" {level}"))
            );
            styled(&format!("Access{level}"), &content)
        })
        .collect();
    let code_name = format!(
        r#"<w:p>{}<w:r><w:rPr><w:rStyle w:val="CodeName"/></w:rPr><w:t>Falcon</w:t></w:r></w:p>"#,
        run("Project ")
    );
    let bookmark = format!(
        r#"<w:p><w:bookmarkStart w:id="7" w:name="Client"/>{}<w:bookmarkEnd w:id="7"/></w:p>"#,
        run("Northwind")
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{}{levels}{code_name}{}{}{bookmark}{}{}<w:sectPr><w:headerReference w:type="default" r:id="rId2"/></w:sectPr></w:body></w:document>"#,
        styled("CoverTitle", &run("TITRE")),
        styled("Twice", &run("First")),
        styled("Twice", &run("Second")),
        styled("Titre1", &run("Sample heading")),
        p("Sample text"),
    )
}

fn header() -> String {
    let levels: String = LEVELS
        .iter()
        .map(|level| {
            nested(
                " IF \"",
                &format!(" STYLEREF \"Access {level}\" "),
                &format!("\" = \"☒ {level}\" \"Access: {level}\" \"\" "),
                &format!("☐ {level}"),
            )
        })
        .collect();
    let unknown = nested(
        " IF \"",
        " MERGEFIELD Level ",
        "\" = \"A\" \"B\" \"C\" ",
        "C",
    );
    let fields: String = [
        (r#" STYLEREF "Cover Title" \* MERGEFORMAT "#, "old title"),
        (r#" STYLEREF "Code Name" "#, "Error"),
        (" STYLEREF Twice ", "Kept result"),
        (r#" REF Client \h "#, "old client"),
        (r#" DOCPROPERTY "Client" "#, "old property"),
        (" STYLEREF \"heading 1\" ", "stale heading"),
    ]
    .iter()
    .map(|(code, result)| format!("<w:p>{}</w:p>", field(code, &run(result))))
    .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr {NAMESPACES}><w:p>{levels}</w:p>{fields}<w:p>{unknown}{unknown}</w:p></w:hdr>"#
    )
}

fn styles() -> String {
    let style = |kind: &str, id: &str, name: &str| {
        format!(r#"<w:style w:type="{kind}" w:styleId="{id}"><w:name w:val="{name}"/></w:style>"#)
    };
    let levels: String = LEVELS
        .iter()
        .map(|level| {
            style(
                "paragraph",
                &format!("Access{level}"),
                &format!("Access {level}"),
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}>{}{}{}{}{}{levels}</w:styles>"#,
        style("paragraph", "Normal", "Normal"),
        style("paragraph", "Titre1", "heading 1"),
        style("paragraph", "CoverTitle", "Cover Title"),
        style("paragraph", "Twice", "Twice"),
        style("character", "CodeName", "Code Name"),
    )
}

fn template() -> Vec<u8> {
    let mut package = Package::open(&template_with(&document())).unwrap();
    package.set_part("word/styles.xml", styles().into_bytes());
    package.set_part("word/header1.xml", header().into_bytes());
    package.save().unwrap()
}

/// The template converted with the title "Access test".
fn convert() -> (Vec<u8>, Vec<Warning>) {
    let template = template();
    let profile = inspect(&template).unwrap().value;
    let package = ProfilePackage::new(profile, template).unwrap();
    let markdown = "---\ntitle: Access test\n---\n\n# Intro\n\nText.\n";
    let output = markdown_to_docx(
        markdown,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .unwrap();
    (output.value, output.warnings)
}

/// The text each header paragraph shows: field results, not field codes.
fn header_texts(docx: &[u8]) -> (String, Vec<String>) {
    let xml = part(&Package::open(docx).unwrap(), "word/header1.xml");
    let root = parse(&xml).unwrap();
    let shown = |p: &Element| {
        // For each open field, whether its result has started.
        let mut open: Vec<bool> = Vec::new();
        let mut text = String::new();
        for e in p.descendants() {
            match e.attr(&xml, "w:fldCharType").as_deref() {
                Some("begin") => open.push(false),
                Some("separate") => *open.last_mut().unwrap() = true,
                Some("end") => drop(open.pop()),
                _ if e.name == "w:t" && open.iter().all(|&result| result) => {
                    text.push_str(&e.text(&xml));
                }
                _ => {}
            }
        }
        text
    };
    let texts = root
        .find("w:hdr")
        .unwrap()
        .children_named("w:p")
        .map(shown)
        .collect();
    (xml, texts)
}

#[test]
fn fld_04_results_are_stored_and_an_unknown_field_warns_once() {
    let (docx, warnings) = convert();
    let (_, texts) = header_texts(&docx);
    assert_eq!(
        texts,
        [
            "Access: Internal",
            "Access test",
            "Falcon",
            // The style occurs twice: the result depends on the page.
            "Kept result",
            "Northwind",
            "Client name",
            // The style occurs once, in the Markdown body.
            "Intro",
            "CC",
        ]
    );
    let fld: Vec<&Warning> = warnings.iter().filter(|w| w.id == "FLD-04").collect();
    assert_eq!(fld.len(), 1, "{warnings:?}");
    assert!(
        fld[0]
            .message
            .contains(r#"`IF "{ MERGEFIELD Level }" = "A" "B" "C"`"#)
    );
}

#[test]
fn fld_04_libreoffice_gets_the_nested_if_and_character_style_as_text() {
    let (docx, _) = convert();
    let copy = changed_copy(&docx, PdfCopy::for_libreoffice).unwrap();
    // The IF Formwork cannot work out stays, with its warning.
    assert_eq!(copy.warnings.len(), 1);
    let copy = copy.value.expect("fields were flattened");
    let (xml, texts) = header_texts(&copy);
    assert_eq!(texts[..3], ["Access: Internal", "Access test", "Falcon"]);
    assert_eq!(
        xml.matches("STYLEREF").count(),
        3,
        "paragraph styles stay fields"
    );
    assert_eq!(xml.matches(" IF ").count(), 2, "only the unknown IF stays");
    assert!(!xml.contains("Code Name"));
}

#[test]
fn fld_04_onlyoffice_gets_the_results_of_a_docx_edited_elsewhere() {
    // A DOCX that Formwork did not make, e.g. saved by another editor: every stored result
    // is stale.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edited.docx");
    std::fs::write(&path, template()).unwrap();
    let on_disk = std::fs::read(&path).unwrap();
    let copy = changed_copy(&on_disk, PdfCopy::for_onlyoffice).unwrap();
    let fld: Vec<&Warning> = copy.warnings.iter().filter(|w| w.id == "FLD-04").collect();
    assert_eq!(fld.len(), 1, "{:?}", copy.warnings);
    let (_, texts) = header_texts(&copy.value.expect("stale results were stored"));
    assert_eq!(
        texts,
        [
            "Access: Internal",
            "TITRE",
            "Falcon",
            "Kept result",
            "Northwind",
            "Client name",
            "Sample heading",
            "CC",
        ]
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        on_disk,
        "the file is unchanged"
    );

    // A DOCX made from Markdown stores the right results already: no copy.
    let (docx, _) = convert();
    let copy = changed_copy(&docx, PdfCopy::for_onlyoffice).unwrap();
    assert!(copy.value.is_none());
    assert_eq!(copy.warnings.len(), 1, "the unknown IF still warns");
}

#[test]
fn fld_04_tpl_40_a_property_field_shows_the_value_the_linked_property_ends_with() {
    // The cover shows the company in a control linked to the property; the header
    // compares the property with a value.
    let control = r#"<w:p><w:sdt><w:sdtPr><w:alias w:val="Company"/><w:tag w:val="company"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Company name</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
    let document = document().replace(&p("Sample text"), &format!("{control}{}", p("Sample text")));
    let header = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr {NAMESPACES}><w:p>{}</w:p></w:hdr>"#,
        nested(
            " IF \"",
            " DOCPROPERTY Company ",
            "\" = \"Contoso\" \"Ours\" \"Other\" ",
            "Other"
        )
    );
    let mut package = Package::open(&template_with(&document)).unwrap();
    package.set_part("word/styles.xml", styles().into_bytes());
    package.set_part("word/header1.xml", header.into_bytes());
    let template = package.save().unwrap();
    let mut profile = inspect(&template).unwrap().value;
    add_property_fields(&mut profile, &template).unwrap();
    profile.linked_properties = vec!["Company".into()];
    let package = ProfilePackage::new(profile, template).unwrap();
    let markdown = "---\ntitle: Access test\ncompany: Contoso\n---\n\n# Intro\n";
    let output = markdown_to_docx(
        markdown,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .unwrap();
    let (_, texts) = header_texts(&output.value);
    assert_eq!(texts, ["Ours"]);
}

/// FLD-04: a conversion's body is read only for a field that may look into it (a `REF`, a
/// `STYLEREF` to a style it uses), and the results are those of the whole document.
#[test]
fn fld_04_the_body_is_read_for_the_fields_that_look_into_it() {
    let body = format!(
        r#"{}{}{}"#,
        styled(
            "Titre1",
            &format!(
                r#"<w:bookmarkStart w:id="9" w:name="_Heading"/>{}<w:bookmarkEnd w:id="9"/>"#,
                run("Body heading")
            )
        ),
        styled("CoverTitle", &run("Body title")),
        p("Body text"),
    );
    // The result each field stores, reading the body or not: `None` keeps the old one.
    let cases = [
        (r#" REF _Heading \h "#, Some("Body heading")),
        // The style occurs in the cover and in the body: the result depends on the page.
        (r#" STYLEREF "Cover Title" "#, None),
        (r#" IF "a" = "a" "yes" "no" "#, Some("yes")),
    ];
    for (code, expected) in cases {
        let document = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{}<w:p>{}</w:p>{body}<w:sectPr/></w:body></w:document>"#,
            styled("CoverTitle", &run("Cover")),
            field(code, &run("old")),
        );
        let start = document.find(&body).unwrap();
        let results = |body: Option<std::ops::Range<usize>>| {
            let mut package = Package::open(&template_with(&document)).unwrap();
            package.set_part("word/styles.xml", styles().into_bytes());
            let warnings = write_results(&mut package, body).unwrap();
            (part(&package, "word/document.xml"), warnings)
        };
        let (whole, warnings) = results(None);
        assert_eq!(
            results(Some(start..start + body.len())),
            (whole.clone(), warnings)
        );
        let shown = format!(
            "<w:t xml:space=\"preserve\">{}</w:t>",
            expected.unwrap_or("old")
        );
        assert!(whole.contains(&shown), "{code}: {whole}");
    }
}
