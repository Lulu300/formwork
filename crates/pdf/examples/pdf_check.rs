//! Exports DOCX files to PDF with LibreOffice and checks each PDF: it is valid, has text,
//! and each entry of its table of contents has the right page number. Run by
//! `scripts/pdf-check.sh`.
//!
//! Usage: `pdf_check [--toc] <docx>...`. Each PDF is written next to its DOCX. `--toc`
//! makes the next file fail when its PDF has no table of contents entries.

#[path = "../tests/all/common/check.rs"]
mod check;

use std::path::Path;
use std::process::ExitCode;

use formwork_core::profile::PdfEngine;

fn main() -> ExitCode {
    let mut toc = false;
    let (mut count, mut failures) = (0, 0);
    for arg in std::env::args().skip(1) {
        if arg == "--toc" {
            toc = true;
            continue;
        }
        let docx = Path::new(&arg);
        let pdf = docx.with_extension("pdf");
        let name = docx.file_stem().unwrap_or_default().to_string_lossy();
        let result = formwork_pdf::export(docx, &pdf, PdfEngine::Libreoffice)
            .map_err(|e| e.to_string())
            .and_then(|_| check::check(&pdf, toc));
        match result {
            Ok(checked) => println!(
                "ok   {name}: {} pages, {} TOC entries",
                checked.pages, checked.toc_entries
            ),
            Err(problem) => {
                eprintln!("FAIL {name}: {problem}");
                failures += 1;
            }
        }
        count += 1;
        toc = false;
    }
    println!("{} of {count} PDFs passed.", count - failures);
    if failures == 0 && count > 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
