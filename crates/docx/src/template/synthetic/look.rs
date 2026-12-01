//! Tests on a synthetic template whose look comes from direct formatting on its samples:
//! plain heading styles with numbered, formatted sample headings, a `Normal` sample with
//! its own font, formatted TOC entries, signature columns under a header row and a version
//! table, both in rows of exact height (TPL-16, TPL-17). All content is made up.

use std::path::Path;

use formwork_core::{Profile, ProfilePackage};

use super::{NAMESPACES, build, cell, p, part, style_xml, table};
use crate::package::Package;
use crate::{inspect, markdown_to_docx};
use formwork_core::diagram::NoRenderer;

/// A row of exact height, or of automatic height without `height`.
fn row(height: Option<u32>, cells: &[&str]) -> String {
    let properties = height.map_or_else(String::new, |h| {
        format!(r#"<w:trPr><w:trHeight w:val="{h}" w:hRule="exact"/></w:trPr>"#)
    });
    let cells: String = cells.iter().map(|c| cell(c)).collect();
    format!("<w:tr>{properties}{cells}</w:tr>")
}

/// A paragraph with raw paragraph properties and one run with raw run properties.
fn formatted(ppr: &str, rpr: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr>{ppr}</w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

/// Paragraph properties of a heading sample numbered at `ilvl` of list `num_id`.
fn numbered(style: &str, ilvl: u8, num_id: &str) -> String {
    format!(
        r#"<w:pStyle w:val="{style}"/><w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="{num_id}"/></w:numPr>"#
    )
}

/// The main document; heading samples use list `num_id`.
fn document(num_id: &str) -> String {
    let name = "Firstname LASTNAME and role";
    let signatures = table(
        3,
        &[
            row(None, &[&p("Document owner"), &p("Approvers"), &p("Visa")]),
            row(Some(567), &[&p(name), &p(name), &p("")]),
            row(Some(400), &[&p("Signed"), &p(""), &p("")]),
        ],
    );
    let versions = table(
        3,
        &[
            row(None, &[&p("Version"), &p("Date"), &p("Changes")]),
            row(Some(300), &[&p("1.00"), &p("01/26"), &p("Created")]),
        ],
    );
    // A TOC entry paragraph; `before` and `after` hold the field characters.
    let entry = |style: &str, tab: u32, text: &str, before: &str, after: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/><w:tabs><w:tab w:val="left" w:pos="{tab}"/></w:tabs></w:pPr>{before}<w:hyperlink w:anchor="_Toc1"><w:r><w:rPr><w:rStyle w:val="Hyperlink"/><w:rFonts w:ascii="Sans" w:hAnsi="Sans"/><w:noProof/></w:rPr><w:t>{text}</w:t></w:r></w:hyperlink>{after}</w:p>"#
        )
    };
    let begin = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-2" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    let end = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let toc = format!(
        r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/></w:docPartObj></w:sdtPr><w:sdtContent>{}{}{}{}</w:sdtContent></w:sdt>"#,
        p("Contents"),
        entry("TOC1", 440, "1. Sample entry", begin, ""),
        entry("TOC2", 880, "1.1. Sample entry", "", ""),
        entry("TOC2", 880, "1.2. Sample entry", "", end),
    );
    let sample = [
        formatted(
            &format!(r#"{}<w:ind w:left="284"/>"#, numbered("Heading1", 0, num_id)),
            r#"<w:rStyle w:val="Strong"/><w:rFonts w:ascii="Sans" w:hAnsi="Sans"/><w:b/><w:noProof/><w:color w:val="112233"/><w:u w:val="single"/>"#,
            "Sample heading",
        ),
        formatted(
            "",
            r#"<w:rFonts w:ascii="Sans" w:hAnsi="Sans"/><w:sz w:val="22"/>"#,
            "Sample text",
        ),
        formatted(
            &numbered("Heading2", 1, num_id),
            r#"<w:color w:val="445566"/>"#,
            "Sample subheading",
        ),
        formatted(
            &numbered("Heading1", 0, num_id),
            r#"<w:color w:val="999999"/>"#,
            "Second sample heading",
        ),
    ]
    .concat();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{signatures}{}{versions}{toc}{sample}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"#,
        p("Firstname LASTNAME"),
    )
}

/// Plain styles: a serif `Normal`, unnumbered headings in a theme color, plain TOC styles.
fn styles() -> String {
    let style = |id: &str, name: &str, ppr: &str, rpr: &str| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>"#
        )
    };
    let heading = r#"<w:rFonts w:ascii="Plain" w:hAnsi="Plain"/><w:color w:val="2F5496" w:themeColor="accent1"/><w:sz w:val="32"/>"#;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Serif" w:hAnsi="Serif"/></w:rPr></w:style>{}{}{}{}</w:styles>"#,
        style(
            "Heading1",
            "heading 1",
            r#"<w:keepNext/><w:outlineLvl w:val="0"/>"#,
            heading
        ),
        style(
            "Heading2",
            "heading 2",
            r#"<w:keepNext/><w:outlineLvl w:val="1"/>"#,
            heading
        ),
        style("TOC1", "toc 1", r#"<w:spacing w:before="120"/>"#, "<w:b/>"),
        style("TOC2", "toc 2", r#"<w:ind w:left="240"/>"#, ""),
    )
}

/// List 1: decimal `1.` then `1.1.`.
const NUMBERING: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#;

fn template(num_id: &str) -> Vec<u8> {
    build(&document(num_id), &styles(), Some(NUMBERING))
}

const MARKDOWN: &str = "---
title: Look
date: 2026-10-20
document-owner: Jane Doe, Owner
approvers: John Roe, Approver
name: Max Moe
history:
  - { version: \"1.0\", date: 2026-09-01, changes: Created }
---

# Introduction

Text.

## Scope

More text.

# Results
";

fn profile_package(template: Vec<u8>) -> ProfilePackage {
    let mut profile: Profile = inspect(&template).unwrap().value;
    profile.id = "look".into();
    ProfilePackage::new(profile, template).unwrap()
}

/// The output of [`MARKDOWN`] with `options` as front matter options, and its warnings.
fn convert(package: &ProfilePackage, options: &str) -> Package {
    let markdown = MARKDOWN.replacen("---\n\n", &format!("{options}---\n\n"), 1);
    let output = markdown_to_docx(
        &markdown,
        Path::new("."),
        package,
        &[],
        false,
        None,
        &NoRenderer,
    )
    .unwrap();
    assert_eq!(output.warnings, []);
    Package::open(&output.value).unwrap()
}

#[test]
fn tpl_16_styles_learn_the_sample_formatting_and_numbering() {
    let package = profile_package(template("1"));
    let styles = part(&convert(&package, ""), "word/styles.xml");
    assert_eq!(
        style_xml(&styles, "Heading1"),
        r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:ind w:left="284"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:ascii="Sans" w:hAnsi="Sans"/><w:b/><w:color w:val="112233"/><w:sz w:val="32"/><w:u w:val="single"/></w:rPr></w:style>"#
    );
    assert!(style_xml(&styles, "Heading2").contains(r#"<w:numId w:val="1"/>"#));
    assert!(
        style_xml(&styles, "Normal").contains(
            r#"<w:rPr><w:rFonts w:ascii="Sans" w:hAnsi="Sans"/><w:sz w:val="22"/></w:rPr>"#
        )
    );
    assert!(style_xml(&styles, "TOC1").contains(
        r#"<w:pPr><w:tabs><w:tab w:val="left" w:pos="440"/></w:tabs><w:spacing w:before="120"/></w:pPr><w:rPr><w:rFonts w:ascii="Sans" w:hAnsi="Sans"/><w:b/></w:rPr>"#
    ));
}

#[test]
fn tpl_16_inspect_names_the_styles_it_would_change() {
    let warnings = inspect(&template("1")).unwrap().warnings;
    let ids: Vec<&str> = warnings.iter().map(|w| w.id).collect();
    // Headings 3 to 6 extend the two numbered sample headings (HDG-08).
    assert_eq!(ids, ["TPL-16", "HDG-08", "HDG-08", "HDG-08", "HDG-08"]);
    assert!(
        warnings[0]
            .message
            .contains("toc 1, toc 2, heading 1, Normal, heading 2"),
        "{}",
        warnings[0].message
    );
}

#[test]
fn tpl_16_the_default_style_never_learns_numbering() {
    let list_item = r#"<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>"#;
    let document = document("1").replacen("<w:pPr></w:pPr>", list_item, 1);
    let package = profile_package(build(&document, &styles(), Some(NUMBERING)));
    let styles = part(&convert(&package, ""), "word/styles.xml");
    let normal = style_xml(&styles, "Normal");
    assert!(!normal.contains("w:numPr") && normal.contains(r#"w:ascii="Sans""#));
}

#[test]
fn tpl_16_an_unknown_numbering_is_left_out() {
    let template = template("99");
    let warnings = inspect(&template).unwrap().warnings;
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message.contains("sample numbering 99"));
    let styles = part(&convert(&profile_package(template), ""), "word/styles.xml");
    let heading = style_xml(&styles, "Heading1");
    assert!(!heading.contains("w:numPr") && heading.contains(r#"w:ascii="Sans""#));
}

#[test]
fn tpl_16_the_profile_template_is_unchanged() {
    let package = profile_package(template("1"));
    let before = package.template.clone();
    convert(&package, "");
    assert_eq!(package.template, before);
}

#[test]
fn tpl_16_disabled_learning_keeps_the_template_styles() {
    let package = profile_package(template("1"));
    let output = convert(&package, "formwork:\n  styles_from_samples: false\n");
    let template = Package::open(package.word_template().unwrap()).unwrap();
    assert_eq!(
        part(&output, "word/styles.xml"),
        part(&template, "word/styles.xml")
    );
}

/// The TOC styles learn the left tab stops of the sample entries (440, 880): they place
/// the titles after the numbers, so the entries get no tab stop of their own, as Word
/// writes them.
#[test]
fn tpl_16_toc_entries_show_the_heading_numbers() {
    let output = convert(&profile_package(template("1")), "");
    let document = part(&output, "word/document.xml");
    for (number, text) in [("1.", "Introduction"), ("1.1.", "Scope"), ("2.", "Results")] {
        let entry = format!(
            r#"<w:t xml:space="preserve">{number}</w:t><w:tab/><w:t xml:space="preserve">{text}</w:t>"#
        );
        let at = document
            .find(&entry)
            .unwrap_or_else(|| panic!("{entry} missing"));
        let paragraph = &document[document[..at].rfind("<w:p>").unwrap()..at];
        let tabs = r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9071"/></w:tabs>"#;
        assert!(paragraph.contains(tabs), "{tabs} missing in {paragraph}");
    }
    let styles = part(&output, "word/styles.xml");
    for (id, tab) in [("TOC1", 440), ("TOC2", 880)] {
        let stop = format!(r#"<w:tab w:val="left" w:pos="{tab}"/>"#);
        assert!(
            style_xml(&styles, id).contains(&stop),
            "{stop} missing in {id}"
        );
    }
}

#[test]
fn tpl_17_rows_where_formwork_writes_get_a_minimum_height() {
    let document = part(
        &convert(&profile_package(template("1")), ""),
        "word/document.xml",
    );
    assert!(document.contains("Jane Doe, Owner") && document.contains("John Roe, Approver"));
    for (height, rule) in [("567", "atLeast"), ("400", "exact"), ("300", "atLeast")] {
        let element = format!(r#"<w:trHeight w:val="{height}" w:hRule="{rule}"/>"#);
        assert!(document.contains(&element), "{element} missing");
    }
    assert!(!document.contains(r#"w:val="567" w:hRule="exact""#));
}

#[test]
fn inspect_takes_signature_labels_from_the_cell_above() {
    let profile = inspect(&template("1")).unwrap().value;
    let target = |key: &str| profile.fields[key].target.as_ref().unwrap().to_string();
    assert_eq!(
        target("document-owner"),
        "text:Firstname LASTNAME and role#1"
    );
    assert_eq!(target("approvers"), "text:Firstname LASTNAME and role#2");
    assert_eq!(target("name"), "text:Firstname LASTNAME");
    assert!(!profile.fields.contains_key("field"));
}

#[test]
fn front_matter_options_reach_the_writer() {
    let package = profile_package(template("1"));
    let markdown = MARKDOWN.replacen(
        "---\n\n",
        "formwork:\n  code_theme: No Such Theme\n---\n\n```rust\nfn main() {}\n```\n\n",
        1,
    );
    let output = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &NoRenderer,
    )
    .unwrap();
    assert!(output.warnings.iter().any(|w| w.id == "COD-11"));
}
