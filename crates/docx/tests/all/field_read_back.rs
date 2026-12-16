//! Field values edited in Word and read back into the front matter (WRD-11), with the
//! built-in default profile, whose fields are content controls.

use crate::common;

use std::io::{Cursor, Read, Write};
use std::path::Path;

use common::Sketch;
use formwork_core::{ProfilePackage, Warning};
use formwork_docx::{docx_to_markdown, markdown_to_docx};

const MARKDOWN: &str = r#"---
title: Rapport
author:
  - Jean Dupont
  - Marie Martin
date: 2026-10-20
version: "1.2"
status: Draft
---

Text.
"#;

/// `docx` with `old` replaced by `new` once in each listed part, as if typed in Word.
fn edited(docx: &[u8], edits: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(docx)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        for (part, old, new) in edits.iter().filter(|(part, ..)| *part == name) {
            let text = String::from_utf8(data).unwrap();
            assert!(text.contains(old), "{old} not in {part}");
            data = text.replacen(old, new, 1).into_bytes();
        }
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The Markdown back from `docx`, and its WRD-11 warnings.
fn back(docx: &[u8], package: &ProfilePackage) -> (String, Vec<Warning>) {
    let output = docx_to_markdown(docx, &package.profile, Path::new("back.md")).unwrap();
    let warnings = output
        .warnings
        .into_iter()
        .filter(|w| w.id == "WRD-11")
        .collect();
    (output.value.markdown, warnings)
}

#[test]
fn wrd_11_content_controls_edited_in_word_go_to_the_front_matter() {
    let package = common::default_package();
    let docx = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &Sketch,
    )
    .unwrap();
    let (unedited, warnings) = back(&docx.value, &package);
    assert_eq!(
        unedited, MARKDOWN,
        "an unedited document reads back as written"
    );
    assert_eq!(warnings, []);

    let main = "word/document.xml";
    let docx = edited(
        &docx.value,
        &[
            // The cover title differs; the header still shows the old one.
            (main, ">Rapport<", ">Rapport final<"),
            (
                main,
                ">Jean Dupont, Marie Martin<",
                ">Jean Dupont, Paul Durand<",
            ),
            (main, ">20/10/2026<", ">12/06/2026<"),
            (main, ">1.2<", ">1.3<"),
            (main, ">Draft<", "><"),
        ],
    );
    let (markdown, warnings) = back(&docx, &package);
    let expected = MARKDOWN
        .replace("title: Rapport\n", "title: Rapport final\n")
        .replace("Marie Martin", "Paul Durand")
        .replace("2026-10-20", "2026-06-12")
        .replace("\"1.2\"", "\"1.3\"")
        .replace("status: Draft\n", "");
    assert_eq!(markdown, expected);
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(
        keys,
        [
            "WRD-11.changed",
            "WRD-11.changed",
            "WRD-11.changed",
            "WRD-11.changed",
            "WRD-11.emptied"
        ]
    );
    assert_eq!(
        warnings[1].message,
        r#"field author was changed in Word: author goes from "Jean Dupont, Marie Martin" to "Jean Dupont, Paul Durand""#
    );
}

#[test]
fn wrd_11_a_deleted_control_is_not_read_back() {
    let package = common::default_package();
    let docx = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &Sketch,
    )
    .unwrap();
    let docx = edited(
        &docx.value,
        &[(
            "word/document.xml",
            r#"<w:alias w:val="status"/><w:tag w:val="status"/>"#,
            r#"<w:alias w:val="gone"/><w:tag w:val="gone"/>"#,
        )],
    );
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(markdown, MARKDOWN);
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings[0].message,
        "field status is not read back: cc:status was not found"
    );
}

#[test]
fn fmt_06_wrd_11_authors_split_with_a_word_separator() {
    let package = common::default_package();
    let markdown = MARKDOWN
        .replace("Jean Dupont", "Alexandre Martin")
        .replace("Marie Martin", "Paul Durand")
        .replace(
            "status: Draft\n",
            "status: Draft\nformwork:\n  author_separator: \" and \"\n",
        );
    let docx = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &Sketch,
    )
    .unwrap();
    let docx = edited(
        &docx.value,
        &[(
            "word/document.xml",
            ">Alexandre Martin and Paul Durand<",
            ">Alexandre Martin and Claire Durand<",
        )],
    );
    let (back, warnings) = back(&docx, &package);
    assert!(
        back.contains("author:\n  - Alexandre Martin\n  - Claire Durand\n"),
        "{back}"
    );
    assert_eq!(warnings.len(), 1);
}

/// A date shown without its day (`MM/yy`) reads back as the first of the month, and an
/// unedited one leaves the front matter date as written.
#[test]
fn wrd_11_a_date_without_a_day_reads_back() {
    let mut package = common::default_package();
    let date = package.profile.fields.get_mut("date").expect("date field");
    date.format = Some("MM/yy".into());
    let docx = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &Sketch,
    )
    .unwrap();
    let (unedited, warnings) = back(&docx.value, &package);
    assert_eq!(unedited, MARKDOWN);
    assert_eq!(warnings, []);
    let docx = edited(&docx.value, &[("word/document.xml", ">10/26<", ">12/26<")]);
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(markdown, MARKDOWN.replace("2026-10-20", "2026-12-01"));
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["WRD-11.changed"]);
}

/// A document made from `markdown` with the default profile.
fn generated(markdown: &str, package: &ProfilePackage) -> Vec<u8> {
    markdown_to_docx(markdown, Path::new("."), package, &[], false, None, &Sketch)
        .unwrap()
        .value
}

#[test]
fn wrd_11_a_deleted_table_of_contents_drops_toc() {
    let package = common::default_package();
    let markdown = MARKDOWN.replace("status: Draft\n", "status: Draft\ntoc: true\n");
    let docx = generated(&markdown, &package);
    let (unedited, warnings) = back(&docx, &package);
    assert_eq!(unedited, markdown);
    assert_eq!(warnings, []);

    // Without its TOC field, the document no longer has a table of contents.
    let no_toc = edited(&docx, &[("word/document.xml", "TOC \\", "XX \\")]);
    let (back_markdown, warnings) = back(&no_toc, &package);
    assert!(!back_markdown.contains("toc:"), "{back_markdown}");
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["WRD-11.toc-removed"]);
    assert_eq!(
        warnings[0].message,
        "the table of contents was deleted in Word: toc is removed"
    );
}

#[test]
fn wrd_11_a_table_of_contents_held_by_the_template_keeps_toc() {
    let package = common::default_package();
    let markdown = MARKDOWN.replace("status: Draft\n", "status: Draft\ntoc: true\n");
    let docx = generated(&markdown, &package);
    // The TOC is the template's: the body holds none, yet the document has one.
    let (unedited, warnings) = back(&docx, &package);
    assert_eq!(unedited, markdown);
    assert!(!unedited.contains("<!-- toc -->"), "{unedited}");
    assert_eq!(warnings, []);

    // Other edits leave `toc` alone too.
    let edited = edited(&docx, &[("word/document.xml", ">1.2<", ">1.3<")]);
    let (back_markdown, warnings) = back(&edited, &package);
    assert!(back_markdown.contains("toc: true\n"), "{back_markdown}");
    assert!(
        warnings
            .iter()
            .all(|w| w.text.key() != "WRD-11.toc-removed")
    );
}

/// The Markdown and the warnings back from `docx` without its Formwork part (WRD-09).
fn plain_back(docx: &[u8], package: &ProfilePackage) -> (String, Vec<&'static str>) {
    let plain = common::plain(docx);
    let output = docx_to_markdown(&plain, &package.profile, Path::new("back.md")).unwrap();
    let keys = output.warnings.iter().map(|w| w.text.key()).collect();
    (output.value.markdown, keys)
}

#[test]
fn wrd_09_plain_mode_reads_the_content_controls_and_the_version_table() {
    let package = common::default_package();
    let markdown = MARKDOWN.replace(
        "status: Draft\n",
        "status: Draft\nhistory:\n  - { version: \"1.1\", date: 2026-09-01, author: Jean Dupont, changes: First }\n  - { version: \"1.2\", date: 2026-10-20, changes: Second }\n",
    );
    let (back, warnings) = plain_back(&generated(&markdown, &package), &package);
    // The title heads the body; `version` is the highest of `history` (FMT-10).
    assert_eq!(
        back,
        "---
author:
  - Jean Dupont
  - Marie Martin
date: 2026-10-20
status: Draft
history:
  - version: \"1.1\"
    date: 2026-09-01
    author: Jean Dupont
    changes: First
  - version: \"1.2\"
    date: 2026-10-20
    changes: Second
---

# Rapport

Text.
"
    );
    // Two authors joined with `, ` could be one author holding a comma.
    assert_eq!(warnings, ["WRD-09.split"]);
}

#[test]
fn wrd_09_plain_mode_leaves_out_defaults_and_values_it_cannot_read() {
    let mut package = common::default_package();
    let status = package
        .profile
        .fields
        .get_mut("status")
        .expect("status field");
    status.default = Some(formwork_core::profile::FieldDefault::Fixed("Draft".into()));
    let docx = generated(MARKDOWN, &package);
    let (back, warnings) = plain_back(&docx, &package);
    assert!(back.contains("version: \"1.2\"\n"), "{back}");
    assert!(
        !back.contains("status:"),
        "the default is not written: {back}"
    );
    assert_eq!(warnings, ["WRD-09.split"]);

    // A date that does not parse is left out, with a warning.
    let docx = edited(&docx, &[("word/document.xml", ">20/10/2026<", ">soon<")]);
    let (back, warnings) = plain_back(&docx, &package);
    assert!(!back.contains("date:"), "{back}");
    assert_eq!(warnings, ["WRD-09.split", "WRD-09.bad-date"]);
}
