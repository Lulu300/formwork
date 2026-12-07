//! The DOCX package: how media is stored, how metadata is read, and whether the IDs of a
//! large document stay valid.

use crate::common;

use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use common::{Sketch, part};
use formwork_docx::{OpenedDocx, docx_to_markdown, markdown_to_docx, read_metadata};
use regex::Regex;
use zip::CompressionMethod;

/// The folder of the fixture with a local PNG image, `pixel.png`.
fn image_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/img/IMG-02-native-size")
}

/// The DOCX of a document showing `pixel.png`.
fn docx_with_image() -> Vec<u8> {
    let markdown = "Before.\n\n![Pixel](pixel.png)\n";
    markdown_to_docx(
        markdown,
        &image_dir(),
        &common::default_package(),
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD to DOCX")
    .value
}

/// `read_metadata` reads only the parts it needs: it gives what the whole package gives,
/// even when a media part is damaged and the package no longer opens.
#[test]
fn read_metadata_matches_the_opened_package_and_skips_media() {
    let docx = docx_with_image();
    let metadata = read_metadata(&docx).expect("metadata");
    assert!(metadata.is_some());
    let opened = OpenedDocx::open(&docx).expect("package");
    assert_eq!(metadata, opened.metadata().expect("metadata"));

    // The PNG is stored as it is, so its bytes show in the archive: damage one.
    let png = std::fs::read(image_dir().join("pixel.png")).expect("pixel.png");
    let at = docx
        .windows(png.len())
        .position(|window| window == png)
        .expect("PNG stored without compression");
    let mut damaged = docx.clone();
    damaged[at + png.len() / 2] ^= 0xFF;
    assert!(OpenedDocx::open(&damaged).is_err(), "the CRC check fails");
    assert_eq!(read_metadata(&damaged).expect("metadata"), metadata);
}

/// Compressed images are stored, since deflating them again gains nothing; XML parts are
/// deflated.
#[test]
fn media_is_stored_and_xml_deflated() {
    let docx = docx_with_image();
    let mut archive = zip::ZipArchive::new(Cursor::new(docx)).expect("zip");
    let mut media = 0;
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).expect("zip entry");
        let name = file.name().expect("entry name").into_owned();
        if name.starts_with("word/media/") && name.ends_with(".png") {
            media += 1;
            assert_eq!(file.compression(), CompressionMethod::Stored, "{name}");
        } else if name.ends_with(".xml") {
            assert_eq!(file.compression(), CompressionMethod::Deflated, "{name}");
        }
    }
    assert_eq!(media, 1);
}

/// The values of `attribute` on the elements `element` of `xml`.
fn values<'x>(xml: &'x str, element: &str, attribute: &str) -> Vec<&'x str> {
    let pattern = format!(r#"<{element}\b[^>]*?\s{attribute}="([^"]*)""#);
    Regex::new(&pattern)
        .expect("pattern")
        .captures_iter(xml)
        .map(|captures| captures.get(1).expect("value").as_str())
        .collect()
}

/// Every relationship ID `xml` uses is declared once in `rels`.
fn assert_relationships_resolve(xml: &str, rels: &str) {
    let declared = values(rels, "Relationship", "Id");
    let unique: HashSet<_> = declared.iter().collect();
    assert_eq!(unique.len(), declared.len(), "duplicate relationship IDs");
    let used = Regex::new(r#"\br:(?:id|embed|link)="([^"]*)""#).expect("pattern");
    for captures in used.captures_iter(xml) {
        let id = &captures[1];
        assert!(unique.contains(&id), "{id} has no relationship");
    }
}

/// A document with 150 lists, 100 links and 30 footnotes, each with a link: every
/// relationship, list instance and footnote ID is unique and resolves, and the document
/// comes back as written.
#[test]
fn many_lists_links_and_footnotes_keep_valid_ids_and_round_trip() {
    let mut markdown = String::new();
    for i in 0..150 {
        let list = if i % 2 == 0 {
            "- one\n- two"
        } else {
            "1. one\n2. two"
        };
        let note = if i < 30 {
            format!(" and a note[^n{i}]")
        } else {
            String::new()
        };
        markdown += &format!(
            "Paragraph {i} with [a link](https://example.com/{}){note}.\n\n{list}\n\n",
            i % 100
        );
    }
    for i in 0..30 {
        markdown += &format!("[^n{i}]: Note {i}, see [the page](https://example.org/{i}).\n\n");
    }
    let package = common::default_package();
    let docx = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD to DOCX");

    let document = part(&docx.value, "word/document.xml");
    let footnotes = part(&docx.value, "word/footnotes.xml");
    assert_relationships_resolve(
        &document,
        &part(&docx.value, "word/_rels/document.xml.rels"),
    );
    assert_relationships_resolve(
        &footnotes,
        &part(&docx.value, "word/_rels/footnotes.xml.rels"),
    );

    let numbering = part(&docx.value, "word/numbering.xml");
    let instances = values(&numbering, "w:num", "w:numId");
    let declared: HashSet<_> = instances.iter().collect();
    assert_eq!(declared.len(), instances.len(), "duplicate list instances");
    let abstracts: HashSet<_> = values(&numbering, "w:abstractNum", "w:abstractNumId")
        .into_iter()
        .collect();
    for id in values(&numbering, "w:abstractNumId", "w:val") {
        assert!(abstracts.contains(id), "abstract list {id} is missing");
    }
    let used = values(&document, "w:numId", "w:val");
    assert!(used.len() >= 300, "every list item is numbered");
    for id in &used {
        assert!(declared.contains(id), "list instance {id} is missing");
    }

    let notes = values(&footnotes, "w:footnote", "w:id");
    let note_ids: HashSet<_> = notes.iter().collect();
    assert_eq!(note_ids.len(), notes.len(), "duplicate footnote IDs");
    let references = values(&document, "w:footnoteReference", "w:id");
    assert_eq!(references.len(), 30);
    for id in &references {
        assert!(note_ids.contains(id), "footnote {id} is missing");
    }

    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX to MD");
    assert_eq!(back.value.markdown, markdown);
}
