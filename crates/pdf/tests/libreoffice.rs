//! LibreOffice exports, where LibreOffice is installed. Alone in its test binary: it
//! points the temp folder at a private one, to see what the export leaves behind.

#[path = "all/common/mod.rs"]
mod common;

use formwork_core::profile::PdfEngine;
use formwork_pdf::{Engine, available, export};

#[test]
fn libreoffice_exports_a_pdf_with_toc_page_numbers_and_leaves_only_its_skeleton() {
    if !available().contains(&Engine::LibreOffice) {
        eprintln!("skipped: LibreOffice not found (set SOFFICE or install it)");
        return;
    }
    let private_temp = tempfile::tempdir().unwrap();
    // SAFETY: this binary runs a single test, so no other thread reads the environment.
    unsafe {
        for variable in ["TMPDIR", "TMP", "TEMP"] {
            std::env::set_var(variable, private_temp.path());
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let docx = common::toc_docx(dir.path());
    let temp = std::env::temp_dir();
    let skeleton = temp.join("formwork-libreoffice-profile");
    let key = skeleton.join("key.txt");
    // Kept in the skeleton folder: a new skeleton removes it.
    let marker = skeleton.join("marker");
    let export_toc = |name: &str| {
        let pdf = dir.path().join(name);
        let output = export(&docx, &pdf, PdfEngine::Libreoffice).unwrap();
        assert_eq!(output.value, Engine::LibreOffice);
        assert!(output.warnings.is_empty());
        let checked = common::check::check(&pdf, true).unwrap();
        assert_eq!(checked.toc_entries, common::HEADINGS.len());
        assert!(checked.pages > common::HEADINGS.len());
        // PDF-04: only the skeleton stays, besides the lock.
        assert_eq!(
            common::formwork_entries(&temp),
            ["formwork-libreoffice-profile"]
        );
    };

    // Without a skeleton: soffice fills a new profile, kept as the skeleton.
    export_toc("first.pdf");
    let saved = std::fs::read_to_string(&key).unwrap();
    std::fs::write(&marker, "").unwrap();

    // With the skeleton: the export copies it.
    export_toc("second.pdf");
    assert!(marker.exists(), "the skeleton was made again");

    // A skeleton of another soffice is made again; the broken document still fails cleanly.
    std::fs::write(&key, "another soffice").unwrap();
    let broken = common::broken_docx(dir.path());
    let error = export(
        &broken,
        &dir.path().join("broken.pdf"),
        PdfEngine::Libreoffice,
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        error,
        "LibreOffice could not open the document to export the PDF"
    );
    assert!(!dir.path().join("broken.pdf").exists());
    assert!(!marker.exists());
    assert_eq!(std::fs::read_to_string(&key).unwrap(), saved);
    assert_eq!(
        common::formwork_entries(&temp),
        ["formwork-libreoffice-profile"]
    );
}
