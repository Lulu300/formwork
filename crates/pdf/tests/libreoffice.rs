//! LibreOffice exports, where LibreOffice is installed. Alone in its test binary: it
//! points the temp folder at a private one, to see what the export leaves behind.

#[path = "all/common/mod.rs"]
mod common;

use formwork_core::profile::PdfEngine;
use formwork_pdf::{Engine, available, export};

#[test]
fn libreoffice_exports_a_pdf_with_toc_page_numbers_and_leaves_nothing_behind() {
    if !available().contains(&Engine::LibreOffice) {
        eprintln!("skipped: LibreOffice not found (set SOFFICE or install it)");
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    // SAFETY: this binary runs a single test, so no other thread reads the environment.
    unsafe {
        for variable in ["TMPDIR", "TMP", "TEMP"] {
            std::env::set_var(variable, temp.path());
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let docx = common::toc_docx(dir.path());
    let pdf = dir.path().join("toc.pdf");

    let output = export(&docx, &pdf, PdfEngine::Libreoffice).unwrap();
    assert_eq!(output.value, Engine::LibreOffice);
    assert!(output.warnings.is_empty());
    let checked = common::check::check(&pdf, true).unwrap();
    assert_eq!(checked.toc_entries, common::HEADINGS.len());
    assert!(checked.pages > common::HEADINGS.len());
    assert_eq!(
        common::formwork_entries(&std::env::temp_dir()),
        Vec::<String>::new()
    );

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
    assert_eq!(
        common::formwork_entries(&std::env::temp_dir()),
        Vec::<String>::new()
    );
}
