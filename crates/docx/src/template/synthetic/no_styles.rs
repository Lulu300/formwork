//! Tests of a template without a styles part (TPL-15): the synthetic template with
//! `word/styles.xml` and its relationship removed.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use formwork_core::ProfilePackage;

use super::{FRONT_MATTER, part, profile, template};
use crate::diagram::testing::NoDiagrams;
use crate::package::Package;
use crate::{add_missing_styles, docx_to_markdown, markdown_to_docx};

/// The synthetic template without its styles part, as a hand-made file would be.
fn without_styles() -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(template())).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        if name == "word/styles.xml" {
            continue;
        }
        let mut data = String::new();
        file.read_to_string(&mut data).unwrap();
        if name == "word/_rels/document.xml.rels" {
            data = data.replace(
                r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
                "",
            );
        }
        if name == "[Content_Types].xml" {
            data = data.replace(
                r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>"#,
                "",
            );
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(data.as_bytes()).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn tpl_15_a_template_without_styles_gets_the_formwork_defaults_at_conversion() {
    let template = without_styles();
    assert!(
        Package::open(&template)
            .unwrap()
            .main_related(crate::package::REL_STYLES)
            .unwrap()
            .is_none()
    );
    let package = ProfilePackage::new(profile(), template).unwrap();
    let markdown = format!("{FRONT_MATTER}\n# Intro\n\n- item\n\n`code`\n");
    let output = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &NoDiagrams,
    )
    .unwrap();
    let styles: Vec<&str> = output
        .warnings
        .iter()
        .filter(|w| w.message.contains("no styles part"))
        .map(|w| w.id)
        .collect();
    assert_eq!(styles, ["TPL-15"]);

    let docx = Package::open(&output.value).unwrap();
    let styles = part(&docx, "word/styles.xml");
    for id in ["Normal", "Heading1", "ListBullet", "CodeChar"] {
        assert!(styles.contains(&format!(r#"w:styleId="{id}""#)), "{id}");
    }
    assert!(
        part(&docx, "word/document.xml").contains(r#"<w:pStyle w:val="Heading1"/>"#),
        "the heading uses the added style"
    );
    let back = docx_to_markdown(&output.value, &package.profile, Path::new("back.md")).unwrap();
    assert!(back.value.markdown.contains("# Intro"));
    assert!(back.value.markdown.contains("- item"));
}

#[test]
fn tpl_15_add_missing_styles_leaves_a_template_with_styles_alone() {
    let with = template();
    let kept = add_missing_styles(&with, &profile()).unwrap();
    assert_eq!((kept.value, kept.warnings), (with, vec![]));

    let added = add_missing_styles(&without_styles(), &profile()).unwrap();
    assert_eq!(added.warnings.len(), 1);
    let again = add_missing_styles(&added.value, &profile()).unwrap();
    assert_eq!((again.value, again.warnings), (added.value, vec![]));
}
