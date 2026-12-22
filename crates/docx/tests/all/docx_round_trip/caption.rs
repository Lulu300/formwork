//! Captions of pictures through Word (LAY-19).

use super::*;

/// The fixture of LAY-19, its pictures in the body, a quote, an alert and a list item.
fn captions_fixture() -> Fixture {
    common::fixtures()
        .into_iter()
        .find(|fixture| fixture.name == "LAY-19-captions")
        .expect("LAY-19 fixture")
}

/// The LAY-19 fixture converted with captions on in a variant of the language `lang`,
/// edited with `edit` as Word would save it, and read back with and without the metadata, as Markdown and warnings. Without
/// the metadata, the pictures are extracted and the diagram is a picture (MER-01): their
/// source is put back.
fn captions_edited(
    lang: &str,
    edit: impl Fn(String) -> String,
) -> [(String, Vec<&'static str>); 2] {
    let fixture = captions_fixture();
    let mut package = layout_package(serde_json::json!({ "images": { "captions": true } }));
    package.lang = lang.into();
    let source = fs::read_to_string(fixture.input()).unwrap();
    let docx = markdown_to_docx(&source, &fixture.dir, &package, &[], true, None, &Sketch)
        .expect("MD → DOCX")
        .value;
    let changed = edit_parts(&docx, |name, xml| {
        if name == "word/document.xml" {
            edit(xml)
        } else {
            xml
        }
    });
    let back = |docx: &[u8]| {
        let back = docx_to_markdown(docx, &package.profile, &fixture.dir.join("back.md"))
            .expect("DOCX → MD");
        let markdown = back
            .value
            .markdown
            .replace("back_assets/image-001.png", "images/pic.png")
            .replace(
                "![Order flow](back_assets/image-002.svg \"Order flow\")",
                "```mermaid\nflowchart LR\n  accTitle: Order flow\n  A --> B\n```",
            );
        (markdown, back.warnings.iter().map(|w| w.id).collect())
    };
    [back(&changed), back(&plain(&changed))]
}

/// LAY-19: a caption Formwork wrote is no block on the way back, so Markdown → DOCX →
/// Markdown gives the source, in a quote, an alert and a list item too, and whatever the
/// typography did to the caption (TYP-01).
#[test]
fn lay_19_captions_read_back_as_the_titles_they_show() {
    let fixture = captions_fixture();
    let package = layout_package(serde_json::json!({ "images": { "captions": true } }));
    round_trip(&fixture, &package).unwrap();
    let source = fs::read_to_string(fixture.input()).unwrap();
    for lang in ["en", "fr"] {
        for (markdown, warnings) in captions_edited(lang, |xml| xml) {
            assert_eq!(markdown, source, "{lang}");
            assert!(warnings.is_empty(), "{lang}: {warnings:?}");
        }
    }
}

/// LAY-19: a caption edited in Word changes the title, a diagram's `accTitle` included;
/// one that lost its number gives its whole text, and one whose picture was deleted reads
/// as a paragraph, each with a warning.
#[test]
fn lay_19_an_edited_caption_changes_the_title_and_a_lone_one_is_a_paragraph() {
    let source = fs::read_to_string(captions_fixture().input()).unwrap();
    let edited = |xml: String| {
        xml.replace(">: Sales by quarter<", ">: Sales per month<")
            .replace(">: Order flow<", ">: Delivery flow<")
    };
    let [with, _] = captions_edited("en", edited);
    let expected = source
        .replace("Sales by quarter", "Sales per month")
        .replace("accTitle: Order flow", "accTitle: Delivery flow");
    assert_eq!(with.0, expected);
    // The picture of the first caption deleted in Word.
    let without_picture = |xml: String| {
        let at = xml.find(r#"title="Sales by quarter""#).unwrap();
        let start = xml[..at].rfind("<w:drawing>").unwrap();
        let end = at + xml[at..].find("</w:drawing>").unwrap() + "</w:drawing>".len();
        format!("{}{}", &xml[..start], &xml[end..])
    };
    let alone = source.replace(
        "![A chart](images/pic.png \"Sales by quarter\")",
        "Figure 1: Sales by quarter",
    );
    for (markdown, warnings) in captions_edited("en", without_picture) {
        assert_eq!(markdown, alone);
        assert_eq!(warnings, ["LAY-19"]);
    }
    // A caption whose number was deleted in Word gives its whole text, with a warning.
    let without_number = |xml: String| {
        let at = xml.find("_FormworkCaption1").unwrap();
        let start = at
            + xml[at..]
                .find(r#"<w:r><w:fldChar w:fldCharType="begin"/>"#)
                .unwrap();
        let end_tag = r#"<w:fldChar w:fldCharType="end"/></w:r>"#;
        let end = start + xml[start..].find(end_tag).unwrap() + end_tag.len();
        let xml = format!("{}{}", &xml[..start], &xml[end..]);
        xml.replace(">: Sales by quarter<", ">: Report 2024<")
    };
    let reshaped = source.replace("Sales by quarter", "Figure : Report 2024");
    for (markdown, warnings) in captions_edited("en", without_number) {
        assert_eq!(markdown, reshaped);
        assert_eq!(warnings, ["LAY-19"]);
    }
    // A caption made in Word, without the bookmark, is a paragraph, as before 4.7.
    let typed = "\"Sales by quarter\")\n\nFigure 1: Sales by quarter\n\n";
    for (markdown, _) in captions_edited("en", |xml| xml.replace("_FormworkCaption1", "_Ref123")) {
        assert!(markdown.contains(typed), "{markdown}");
    }
}
