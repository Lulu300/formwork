//! Shared by the engine tests: a synthetic DOCX and the PDF checks.

#![allow(dead_code)] // Each test binary uses part of this module.

pub mod check;

use std::fmt::Write;
use std::path::{Path, PathBuf};

use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult};
use formwork_core::profile::ProfileStore;

/// The headings of [`toc_docx`], each one followed by about one page of text.
pub const HEADINGS: [&str; 4] = ["Alpha", "Bravo", "Charlie", "Delta"];

/// Writes a DOCX made with the built-in default profile into `dir`: a table of contents
/// over several pages, so that each entry has its own page number.
pub fn toc_docx(dir: &Path) -> PathBuf {
    let mut markdown = String::from("---\ntitle: PDF engine test\n---\n\n");
    let paragraph = "Synthetic text for the PDF engine test. ".repeat(40);
    for heading in HEADINGS {
        write!(markdown, "# {heading}\n\n").unwrap();
        for _ in 0..6 {
            write!(markdown, "{paragraph}\n\n").unwrap();
        }
    }
    let store = ProfileStore::new(dir.join("profiles"));
    let profile = store.load("default").unwrap().resolve(None).unwrap().value;
    // The document has no diagram: none is drawn, so no renderer is needed.
    let docx =
        formwork_docx::markdown_to_docx(&markdown, dir, &profile, &[], false, None, &NoDiagrams)
            .unwrap();
    let path = dir.join("toc.docx");
    std::fs::write(&path, docx.value).unwrap();
    path
}

/// Refuses every diagram, for documents that have none.
struct NoDiagrams;

impl DiagramRenderer for NoDiagrams {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        vec![DiagramResult::Refused("no renderer in this test".into()); requests.len()]
    }
}

/// Writes a DOCX into `dir` whose document part is not XML: no engine can open it.
pub fn broken_docx(dir: &Path) -> PathBuf {
    use std::io::Write as _;

    let path = dir.join("broken.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    let parts = [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", "<w:document <<< not XML"),
    ];
    for (name, content) in parts {
        zip.start_file(name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path
}

/// The `formwork-` entries of `folder` (lock files aside), to check that an export leaves
/// none. A missing folder has none.
pub fn formwork_entries(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("formwork-") && !name.ends_with(".lock"))
        .collect()
}
