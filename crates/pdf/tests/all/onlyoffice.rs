//! ONLYOFFICE exports, opt-in with `FORMWORK_TEST_ONLYOFFICE=1`, where ONLYOFFICE or
//! Euro-Office is installed and was started once. `X2T` picks the suite's converter when
//! both are installed.

use crate::common;

use std::time::Instant;

use formwork_core::profile::PdfEngine;
use formwork_pdf::{Engine, available, export, version};

#[test]
fn onlyoffice_exports_a_pdf_and_warns_that_its_toc_has_no_page_numbers() {
    if std::env::var_os("FORMWORK_TEST_ONLYOFFICE").is_none_or(|v| v != "1") {
        eprintln!("skipped: set FORMWORK_TEST_ONLYOFFICE=1 to run the ONLYOFFICE tests");
        return;
    }
    assert!(
        available().contains(&Engine::OnlyOffice),
        "ONLYOFFICE not found (install it, or set X2T to its x2t program)"
    );
    let dir = tempfile::tempdir().unwrap();
    let docx = common::toc_docx(dir.path());
    let pdf = dir.path().join("toc.pdf");

    let start = Instant::now();
    let output = export(&docx, &pdf, PdfEngine::Onlyoffice).unwrap();
    let elapsed = start.elapsed().as_secs_f64();
    assert_eq!(output.value, Engine::OnlyOffice);
    let ids: Vec<_> = output.warnings.iter().map(|warning| warning.id).collect();
    assert!(ids.contains(&"PDF-15"), "{ids:?}");
    // PDF-15: the TOC page numbers stay empty, so the check reads no TOC entries.
    let checked = common::check::check(&pdf, false).unwrap();
    assert!(checked.pages > common::HEADINGS.len());
    eprintln!(
        "{}: {elapsed:.2} s, {} pages, warnings {ids:?}",
        version(Engine::OnlyOffice).unwrap_or_default(),
        checked.pages
    );
    // PDF-04: the work folder goes.
    let left: Vec<_> = common::formwork_entries(&std::env::temp_dir())
        .into_iter()
        .filter(|name| name.starts_with("formwork-pdf-onlyoffice-"))
        .collect();
    assert_eq!(left, Vec::<String>::new());

    // A file that is no DOCX fails, and writes no PDF. (`x2t` turns a DOCX whose body is
    // not XML into a blank page, without an error.)
    let broken = dir.path().join("broken.docx");
    std::fs::write(&broken, "not a zip").unwrap();
    let failed = export(
        &broken,
        &dir.path().join("broken.pdf"),
        PdfEngine::Onlyoffice,
    );
    let error = failed.unwrap_err().to_string();
    assert!(
        error.starts_with("ONLYOFFICE could not export the PDF"),
        "{error}"
    );
    assert!(!dir.path().join("broken.pdf").exists());
}
