//! Tests of `body.start: first-heading` (TPL-09) on a template without marker and TOC,
//! with a cover followed by sample content that starts at a `Heading 1`. All content is
//! made up.

use std::path::Path;

use formwork_core::profile::{BodyStart, StyleRole};
use formwork_core::{Profile, ProfilePackage};

use super::{NAMESPACES, build, p, part, styles};
use crate::diagram::testing::NoDiagrams;
use crate::package::Package;
use crate::{docx_to_markdown, inspect, markdown_to_docx};

const MARKDOWN: &str = "## Generated\n\nGenerated text.\n";

/// A paragraph in style `style`.
fn styled(style: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

/// A cover paragraph, then sample content from a heading in `style`.
fn document(style: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{}{}{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"#,
        p("Cover text"),
        styled(style, "Sample heading"),
        p("Sample text"),
    )
}

/// The template with a custom heading style `Societe1`, named `Titre société 1`.
fn template(style: &str) -> Vec<u8> {
    let custom = r#"<w:style w:type="paragraph" w:styleId="Societe1"><w:name w:val="Titre société 1"/></w:style></w:styles>"#;
    build(
        &document(style),
        &styles().replace("</w:styles>", custom),
        None,
    )
}

fn package(style: &str, mapped: bool) -> ProfilePackage {
    let template = template(style);
    let mut profile: Profile = inspect(&template).unwrap().value;
    profile.id = "first-heading".into();
    profile.body.start = BodyStart::FirstHeading;
    if mapped {
        profile
            .styles
            .insert(StyleRole::Heading1, "Titre société 1".into());
    }
    ProfilePackage::new(profile, template).unwrap()
}

fn convert(package: &ProfilePackage) -> Vec<u8> {
    markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        package,
        &[],
        true,
        None,
        &NoDiagrams,
    )
    .unwrap()
    .value
}

#[test]
fn tpl_09_inspect_proposes_first_heading_without_marker_or_toc() {
    let found = inspect(&template("Titre1")).unwrap();
    assert_eq!(found.value.body.start, BodyStart::FirstHeading);
    assert!(found.warnings.iter().all(|w| w.id != "TPL-09"));
    // No Heading 1 paragraph: nothing marks the start.
    let found = inspect(&template("Normal")).unwrap();
    assert_eq!(found.value.body.start, BodyStart::ReplaceAll);
}

#[test]
fn tpl_09_first_heading_keeps_the_cover_and_replaces_the_sample_content() {
    let output = convert(&package("Titre1", false));
    let document = part(&Package::open(&output).unwrap(), "word/document.xml");
    assert!(document.contains("Cover text") && document.contains("Generated text"));
    assert!(!document.contains("Sample heading") && !document.contains("Sample text"));
    assert!(document.find("Cover text") < document.find("Generated text"));
}

#[test]
fn tpl_09_first_heading_follows_the_profile_mapping() {
    let mapped = package("Societe1", true);
    let output = convert(&mapped);
    let document = part(&Package::open(&output).unwrap(), "word/document.xml");
    assert!(document.contains("Cover text") && !document.contains("Sample text"));
    // Without the mapping, that style is no Heading 1: the template has none.
    let unmapped = package("Societe1", false);
    assert!(
        markdown_to_docx(
            MARKDOWN,
            Path::new("."),
            &unmapped,
            &[],
            true,
            None,
            &NoDiagrams
        )
        .is_err()
    );
}

#[test]
fn tpl_09_first_heading_is_read_back_and_warns_in_a_plain_file() {
    let package = package("Titre1", false);
    let read =
        docx_to_markdown(&convert(&package), &package.profile, Path::new("back.md")).unwrap();
    assert_eq!(read.value.markdown, MARKDOWN);
    assert!(read.warnings.is_empty());
    // A Word file with no Heading 1: the whole body is read, WRD-09.
    let plain = build(&document("Normal"), &styles(), None);
    let read = docx_to_markdown(&plain, &package.profile, Path::new("plain.md")).unwrap();
    assert!(read.value.markdown.contains("Cover text"));
    assert_eq!(read.warnings[0].id, "WRD-09");
}
