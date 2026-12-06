//! Word exports, opt-in with `FORMWORK_TEST_WORD=1`: they open Word, and on macOS the
//! first run shows the Automation prompt. CI never sets it. Alone in its test binary: it
//! points the temp folder at a private one, to see what the export leaves behind.

use crate::common;

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use formwork_core::profile::PdfEngine;
use formwork_pdf::{Engine, available, export};

// On Windows Word needs a user session, which CI does not have: run it by hand with
// `$env:FORMWORK_TEST_WORD=1; cargo test -p formwork-pdf --test all word_exports -- --ignored`.
#[test]
#[cfg_attr(windows, ignore = "opens Word: needs a user session")]
fn word_exports_a_pdf_with_toc_page_numbers_and_leaves_word_as_it_was() {
    if std::env::var_os("FORMWORK_TEST_WORD").is_none_or(|v| v != "1") {
        eprintln!("skipped: set FORMWORK_TEST_WORD=1 to run the Word tests (they open Word)");
        return;
    }
    if !available().contains(&Engine::Word) {
        eprintln!("skipped: Microsoft Word not found");
        return;
    }
    // A PDF that fails the check is kept here, outside the private temp folder below.
    let kept = std::env::temp_dir().join("formwork-word-test.pdf");
    let temp = tempfile::tempdir().unwrap();
    // SAFETY: this binary runs a single test, so no other thread reads the environment.
    // FORMWORK_HOME stays as it is: Word keeps its file access grant for the real folder.
    unsafe {
        for variable in ["TMPDIR", "TMP", "TEMP"] {
            std::env::set_var(variable, temp.path());
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let docx = common::toc_docx(dir.path());
    let pdf = dir.path().join("toc.pdf");
    let was_running = word_running();

    let start = Instant::now();
    let output = export(&docx, &pdf, PdfEngine::Word);
    eprintln!("Word export took {:.1} s", start.elapsed().as_secs_f64());
    if !was_running {
        // Word quits on its own after the export; give it a moment.
        let deadline = Instant::now() + Duration::from_secs(15);
        while word_running() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(200));
        }
    }
    let running = word_running();
    eprintln!("Word was running before: {was_running}; running after: {running}");
    let work_folder = formwork_core::home::formwork_home().join("word-export");
    let left = common::formwork_entries(&work_folder);
    eprintln!("left in {}: {left:?}", work_folder.display());

    let output = output.unwrap();
    assert_eq!(output.value, Engine::Word);
    let checked = match common::check::check(&pdf, true) {
        Ok(checked) => {
            let _ = std::fs::remove_file(&kept);
            checked
        }
        Err(problem) => {
            std::fs::copy(&pdf, &kept).unwrap();
            eprintln!("PDF kept for a look: {}", kept.display());
            eprintln!("TOC page text: {:?}", toc_page_text(&pdf));
            panic!("{problem}");
        }
    };
    assert_eq!(checked.toc_entries, common::HEADINGS.len());
    assert_eq!(left, Vec::<String>::new());
    assert_eq!(
        common::formwork_entries(&std::env::temp_dir()),
        Vec::<String>::new()
    );
    assert!(
        was_running || !running,
        "Word is still running after the export"
    );
}

/// The text that the check reads on the page holding the table of contents, to see why it failed.
fn toc_page_text(pdf: &std::path::Path) -> Option<String> {
    let document = lopdf::Document::load(pdf).ok()?;
    document
        .get_pages()
        .keys()
        .filter_map(|&number| document.extract_text(&[number]).ok())
        .find(|text| text.contains("Table of Contents"))
}

/// Whether a Word process runs now.
fn word_running() -> bool {
    if cfg!(windows) {
        let output = Command::new("tasklist")
            .args(["/NH", "/FI", "IMAGENAME eq WINWORD.EXE"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).contains("WINWORD.EXE")
    } else {
        let output = Command::new("pgrep")
            .args(["-x", "Microsoft Word"])
            .output()
            .unwrap();
        output.status.success()
    }
}
