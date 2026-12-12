//! ONLYOFFICE exports, opt-in with `FORMWORK_TEST_ONLYOFFICE=1`, where ONLYOFFICE or
//! Euro-Office is installed and was started once. `X2T` picks the suite's converter when
//! both are installed.

use crate::common;

use std::time::Instant;

use formwork_core::profile::PdfEngine;
use formwork_pdf::{Engine, available, export, version};

/// Whether the ONLYOFFICE tests run here; says how to run them when they do not.
fn enabled() -> bool {
    if std::env::var_os("FORMWORK_TEST_ONLYOFFICE").is_none_or(|v| v != "1") {
        eprintln!("skipped: set FORMWORK_TEST_ONLYOFFICE=1 to run the ONLYOFFICE tests");
        return false;
    }
    assert!(
        available().contains(&Engine::OnlyOffice),
        "ONLYOFFICE not found (install it, or set X2T to its x2t program)"
    );
    true
}

#[test]
fn onlyoffice_exports_a_pdf_with_toc_page_numbers() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let docx = common::toc_docx(dir.path());
    let pdf = dir.path().join("toc.pdf");

    let start = Instant::now();
    let output = export(&docx, &pdf, PdfEngine::Onlyoffice).unwrap();
    let elapsed = start.elapsed().as_secs_f64();
    assert_eq!(output.value, Engine::OnlyOffice);
    let ids: Vec<_> = output.warnings.iter().map(|warning| warning.id).collect();
    assert!(
        !ids.contains(&"PDF-15") && !ids.contains(&"PDF-17"),
        "{ids:?}"
    );
    // PDF-15: each TOC entry shows the page of its heading.
    let prefixes: Vec<_> = (1..=common::HEADINGS.len())
        .map(|n| format!("{n}."))
        .collect();
    let wrong = common::wrong_toc_numbers(&pdf, &prefixes, false).unwrap();
    assert_eq!(wrong, Vec::<String>::new());
    let checked = common::check::check(&pdf, false).unwrap();
    eprintln!(
        "{}: {elapsed:.2} s, {} pages, warnings {ids:?}",
        version(Engine::OnlyOffice).unwrap_or_default(),
        checked.pages
    );
    // PDF-04: the work folder goes. Holding the engine's lock, as an export does, keeps
    // the other ONLYOFFICE test from having its own work folder there meanwhile.
    let lock = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(std::env::temp_dir().join("formwork-pdf-onlyoffice.lock"))
        .unwrap();
    lock.lock().unwrap();
    let left: Vec<_> = common::formwork_entries(&std::env::temp_dir())
        .into_iter()
        .filter(|name| name.starts_with("formwork-pdf-onlyoffice-"))
        .collect();
    drop(lock);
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

/// PDF-15, PDF-17: on a long document whose TOC spans pages, whose headings repeat, whose
/// page numbers can wrap an entry, and whose body restarts the numbering after a front
/// matter in Roman numerals, every TOC entry shows the number its heading's page prints.
#[test]
fn onlyoffice_toc_numbers_match_the_pages_of_a_long_document() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    for extra in [0, 12, 24] {
        let (docx, prefixes) = common::long_toc_docx(dir.path(), extra);
        let pdf = dir.path().join(format!("long-{extra}.pdf"));
        let start = Instant::now();
        let output = export(&docx, &pdf, PdfEngine::Onlyoffice).unwrap();
        let elapsed = start.elapsed().as_secs_f64();
        let ids: Vec<_> = output.warnings.iter().map(|warning| warning.id).collect();
        assert!(
            !ids.contains(&"PDF-15") && !ids.contains(&"PDF-17"),
            "{ids:?}"
        );
        let wrong = common::wrong_toc_numbers(&pdf, &prefixes, true).unwrap();
        eprintln!(
            "{} extra {extra}: {elapsed:.2} s, {} entries, {} wrong {wrong:?}",
            version(Engine::OnlyOffice).unwrap_or_default(),
            prefixes.len(),
            wrong.len()
        );
        assert_eq!(wrong, Vec::<String>::new());
    }
}
