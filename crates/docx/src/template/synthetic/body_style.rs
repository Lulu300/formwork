//! Tests of the body paragraph rules (4.7, LAY-17): the style `Formwork Body` a conversion
//! adds and the body paragraphs take, on variants of the synthetic template. All content
//! is made up.

use base64::Engine;
use formwork_core::profile::StyleRole;

use super::layout_rules::{convert, package, read_back_of, unset};
use super::{part, style_xml};

/// Body text, and blocks whose paragraphs keep their own style: a list, a quote, a table,
/// an alert and a display formula.
const MARKDOWN: &str = "# Introduction\n\nFirst text.\n\n- Item\n\n> Quoted.\n\n\
                        | A | B |\n|---|---|\n| 1 | 2 |\n\n> [!NOTE]\n> Noted.\n\n$$x^2$$\n\n\
                        Last text[^1].\n\n[^1]: A note.\n";
/// The `Normal` style of the synthetic template.
const NORMAL: &str =
    r#"<w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#;

/// A paragraph in the `Formwork Body` style Formwork adds.
const BODY: &str = r#"<w:pStyle w:val="FormworkBody"/>"#;

/// Every body rule.
fn rules() -> serde_json::Value {
    serde_json::json!({ "body": { "first_line_indent": "1cm", "justify": true, "line_spacing": 1.15 } })
}

/// The synthetic template's `Normal` with paragraph properties `ppr`.
fn normal_with(ppr: &'static str) -> impl Fn(String) -> String {
    move |styles: String| {
        styles.replace(
            NORMAL,
            &format!(
                r#"<w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr>{ppr}</w:pPr></w:style>"#
            ),
        )
    }
}

/// The main document and the styles of the output of `layout` for `markdown`, on the
/// synthetic template with `edit` applied to its styles.
fn output(
    edit: impl Fn(String) -> String,
    layout: serde_json::Value,
    markdown: &str,
) -> (String, String) {
    let output = convert(&package(edit, layout), markdown);
    (
        part(&output, "word/document.xml"),
        part(&output, "word/styles.xml"),
    )
}

#[test]
fn lay_17_body_paragraphs_take_formwork_body_and_the_other_roles_keep_theirs() {
    let (document, styles) = output(|s| s, rules(), MARKDOWN);
    assert_eq!(
        style_xml(&styles, "FormworkBody"),
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="FormworkBody"><w:name w:val="Formwork Body"/><w:basedOn w:val="Normal"/><w:next w:val="FormworkBody"/><w:qFormat/><w:pPr><w:spacing w:line="276" w:lineRule="auto"/><w:ind w:firstLine="567"/><w:jc w:val="both"/></w:pPr></w:style>"#
    );
    // The template's styles never change: the cover and the tables inherit `Normal`.
    assert_eq!(style_xml(&styles, "Normal"), NORMAL);
    // The two body paragraphs only; list, quote, table, alert, formula and footnote keep
    // their styles.
    let body = &document[document.find("Introduction").unwrap()..];
    assert_eq!(body.matches(BODY).count(), 2);
    for text in ["First text.", "Last text"] {
        let at = body.find(text).unwrap();
        let paragraph = &body[body[..at].rfind("<w:p>").unwrap()..at];
        assert!(paragraph.contains("FormworkBody"), "{paragraph}");
    }
    // MD → DOCX → MD: a `Formwork Body` paragraph reads as a paragraph.
    let plain = package(|s| s, unset());
    let with_rules = package(|s| s, rules());
    assert_eq!(
        read_back_of(&with_rules, MARKDOWN),
        read_back_of(&plain, MARKDOWN)
    );
}

#[test]
fn lay_17_a_picture_alone_keeps_the_body_style() {
    let png = {
        let mut bytes = Vec::new();
        ::image::RgbImage::new(2, 2)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                ::image::ImageFormat::Png,
            )
            .unwrap();
        base64::engine::general_purpose::STANDARD.encode(bytes)
    };
    let markdown = format!("Text.\n\n![Alt](data:image/png;base64,{png})\n");
    let (document, _) = output(|s| s, rules(), &markdown);
    let drawing = document.find("<w:drawing>").unwrap();
    let paragraph = &document[document[..drawing].rfind("<w:p>").unwrap()..drawing];
    assert!(
        paragraph.contains(r#"<w:pStyle w:val="Normal"/>"#),
        "{paragraph}"
    );
    assert_eq!(document.matches(BODY).count(), 1);
}

#[test]
fn lay_05_lay_17_a_rule_the_body_style_gives_writes_nothing_but_the_style_is_added() {
    let justified = normal_with(
        r#"<w:spacing w:after="120" w:line="276" w:lineRule="auto"/><w:jc w:val="both"/>"#,
    );
    let layout = serde_json::json!({ "body": { "justify": true, "line_spacing": 1.15 } });
    let (document, styles) = output(justified, layout, MARKDOWN);
    assert!(!style_xml(&styles, "FormworkBody").contains("<w:pPr>"));
    assert!(document.contains(BODY));
    // Aligned left without a `w:jc`, single spacing without a `w:spacing`.
    let layout = serde_json::json!({ "body": { "justify": false, "line_spacing": 1 } });
    let (_, styles) = output(|s| s, layout, MARKDOWN);
    assert!(!style_xml(&styles, "FormworkBody").contains("<w:pPr>"));

    // A hanging indent in the base is turned off with the first-line indent, and the
    // `Formwork Body` keeps none of the base's other attributes.
    let hanging = normal_with(r#"<w:ind w:left="720" w:hanging="360"/>"#);
    let layout = serde_json::json!({ "body": { "first_line_indent": "0" } });
    let (_, styles) = output(hanging, layout, MARKDOWN);
    assert!(
        style_xml(&styles, "FormworkBody").contains(r#"<w:pPr><w:ind w:firstLine="0"/></w:pPr>"#)
    );
    // The same for a first-line indent, which Word would not read beside `w:hanging="0"`.
    let layout = serde_json::json!({ "body": { "first_line_indent": "1cm" } });
    let (_, styles) = output(
        normal_with(r#"<w:ind w:left="567" w:hanging="567"/>"#),
        layout,
        MARKDOWN,
    );
    let body = style_xml(&styles, "FormworkBody");
    assert!(body.contains(r#"<w:ind w:firstLine="567"/>"#) && !body.contains("w:hanging"));
    // The largest number a file can hold has no opposite.
    let layout = serde_json::json!({ "body": { "first_line_indent": "0" } });
    let hanging = normal_with(r#"<w:ind w:hanging="-9223372036854775808"/>"#);
    let (_, styles) = output(hanging, layout, MARKDOWN);
    assert!(style_xml(&styles, "FormworkBody").contains(r#"<w:ind w:firstLine="0"/>"#));
    // The other way round: no indent to remove.
    let layout = serde_json::json!({ "body": { "first_line_indent": "0cm" } });
    let (_, styles) = output(|s| s, layout, MARKDOWN);
    assert!(!style_xml(&styles, "FormworkBody").contains("<w:pPr>"));
}

#[test]
fn lay_17_a_template_with_formwork_body_uses_it_and_gets_the_rules_on_it() {
    let style = r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="CorpsFormwork"><w:name w:val="Formwork Body"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:before="60" w:line="360" w:lineRule="auto"/><w:jc w:val="both"/></w:pPr></w:style>"#;
    let baked = |styles: String| styles.replace(NORMAL, &format!("{NORMAL}{style}"));
    // Without a rule, the body paragraphs take it and it stays as it is.
    let (document, styles) = output(baked, unset(), MARKDOWN);
    assert_eq!(
        document
            .matches(r#"<w:pStyle w:val="CorpsFormwork"/>"#)
            .count(),
        2
    );
    assert_eq!(style_xml(&styles, "CorpsFormwork"), style);
    assert!(!styles.contains("FormworkBody"));
    // A rule goes on it, keeping the spacing before.
    let layout = serde_json::json!({ "body": { "line_spacing": 1.15, "justify": true } });
    let (_, styles) = output(baked, layout, MARKDOWN);
    assert!(style_xml(&styles, "CorpsFormwork").contains(
        r#"<w:spacing w:before="60" w:line="276" w:lineRule="auto"/><w:jc w:val="both"/>"#
    ));
    // Without a rule and without the style, the body stays in the body style.
    let (document, _) = output(|s| s, unset(), MARKDOWN);
    assert!(!document.contains(BODY));
}

#[test]
fn lay_17_tpl_15_formwork_body_is_based_on_a_body_style_the_template_lacks() {
    let mut package = package(|s| s, rules());
    package
        .profile
        .styles
        .insert(StyleRole::Body, "Body Text".into());
    let output = crate::markdown_to_docx(
        MARKDOWN,
        std::path::Path::new("."),
        &package,
        &[],
        true,
        None,
        &formwork_core::diagram::NoRenderer,
    )
    .unwrap();
    let styles = part(
        &crate::package::Package::open(&output.value).unwrap(),
        "word/styles.xml",
    );
    assert!(style_xml(&styles, "BodyText").contains(r#"<w:basedOn w:val="Normal"/>"#));
    assert!(style_xml(&styles, "FormworkBody").contains(r#"<w:basedOn w:val="BodyText"/>"#));
    let body_text = output
        .warnings
        .iter()
        .filter(|w| w.id == "TPL-15" && w.message.contains("`Body Text`"));
    assert_eq!(body_text.count(), 1);
}
