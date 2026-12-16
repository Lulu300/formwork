//! Marks in LibreOffice (TPL-28, STUDY-74 §1.2, §1.3): the marked template prints as the
//! plain one, a LibreOffice save keeps every mark, and a document saved by LibreOffice
//! without the Formwork part reads its fields back through the marks (WRD-09). Runs
//! where LibreOffice (`$SOFFICE`, `soffice` on `PATH` or the macOS app) is installed, with
//! Poppler's `pdftotext` and `pdftoppm` for the pages, as `scripts/libreoffice-check.sh`
//! needs them; skipped elsewhere.

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::marks::{MARKDOWN, marks_profile, template};
use common::{back, convert, plain};
use formwork_docx::{mark, read_metadata, remark};

/// The share of pixels that may differ between the pages of the plain and marked
/// templates: anti-aliasing only (STUDY-74 §1.3 measured 0.045 %).
const MAX_DIFFERENT: f64 = 0.005;

/// `soffice`, found as `scripts/libreoffice-check.sh` finds it, when Poppler is there too.
fn tools() -> Option<PathBuf> {
    let on_path = |name: &str| Command::new(name).arg("-v").output().is_ok();
    if !on_path("pdftotext") || !on_path("pdftoppm") {
        return None;
    }
    libreoffice()
}

/// `soffice`, found as `scripts/libreoffice-check.sh` finds it.
fn libreoffice() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("SOFFICE").map(PathBuf::from),
        Some(PathBuf::from("soffice")),
        Some(PathBuf::from("libreoffice")),
        Some(PathBuf::from(
            "/Applications/LibreOffice.app/Contents/MacOS/soffice",
        )),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|soffice| Command::new(soffice).arg("--version").output().is_ok())
}

/// Converts `docx` with LibreOffice to `format` (`pdf`, `docx`) in `out`, with a private
/// profile in `dir`, and returns the path of the result.
fn soffice(soffice: &Path, dir: &Path, docx: &Path, format: &str, out: &Path) -> PathBuf {
    let profile = format!("file://{}", dir.join("lo-profile").display());
    let status = Command::new(soffice)
        .arg(format!("-env:UserInstallation={profile}"))
        .args(["--headless", "--convert-to", format, "--outdir"])
        .arg(out)
        .arg(docx)
        .output()
        .expect("soffice runs");
    assert!(status.status.success(), "soffice failed: {status:?}");
    let stem = docx.file_stem().expect("a file name");
    let extension = format.split(':').next().expect("a format");
    out.join(stem).with_extension(extension)
}

/// The text of a PDF, laid out as on the page.
fn layout(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .expect("pdftotext runs");
    String::from_utf8(output.stdout).expect("UTF-8 text")
}

/// The pages of a PDF at 60 dpi, in gray.
fn pages(pdf: &Path, prefix: &Path) -> Vec<image::GrayImage> {
    let status = Command::new("pdftoppm")
        .args(["-r", "60", "-png", "-gray"])
        .arg(pdf)
        .arg(prefix)
        .status()
        .expect("pdftoppm runs");
    assert!(status.success());
    let dir = prefix.parent().expect("a folder");
    let name = prefix
        .file_name()
        .expect("a name")
        .to_string_lossy()
        .into_owned();
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .expect("the page folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|f| f.to_string_lossy().starts_with(&format!("{name}-")))
        })
        .collect();
    files.sort();
    files
        .iter()
        .map(|file| image::open(file).expect("a page image").to_luma8())
        .collect()
}

#[test]
fn tpl_28_marks_change_no_page_and_survive_a_libreoffice_save() {
    let Some(soffice_path) = tools() else {
        eprintln!("skipped: LibreOffice or Poppler not found (set SOFFICE or install them)");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("plain.docx");
    let marked_path = dir.path().join("marked.docx");
    let marked = mark(&template(), &marks_profile(), "fr").unwrap().value;
    fs::write(&plain, template()).unwrap();
    fs::write(&marked_path, &marked.template).unwrap();

    let pdf = dir.path().join("pdf");
    let plain_pdf = soffice(&soffice_path, dir.path(), &plain, "pdf", &pdf);
    let marked_pdf = soffice(&soffice_path, dir.path(), &marked_path, "pdf", &pdf);
    assert_eq!(layout(&marked_pdf), layout(&plain_pdf));
    let (before, after) = (
        pages(&plain_pdf, &dir.path().join("plain")),
        pages(&marked_pdf, &dir.path().join("marked")),
    );
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a.dimensions(), b.dimensions());
        let different = a
            .pixels()
            .zip(b.pixels())
            .filter(|(p, q)| p.0[0].abs_diff(q.0[0]) > 16)
            .count();
        let share = different as f64 / f64::from(a.width() * a.height());
        assert!(share < MAX_DIFFERENT, "{share} of the pixels differ");
    }

    // Saved by LibreOffice, every mark is still found where it was.
    let saved = soffice(
        &soffice_path,
        dir.path(),
        &marked_path,
        "docx:MS Word 2007 XML",
        &dir.path().join("saved"),
    );
    let mut profile = marks_profile();
    for (key, target) in &marked.targets {
        profile.fields[key].target = Some(target.clone());
    }
    let output = remark(&fs::read(&saved).unwrap(), &profile, "fr").unwrap();
    assert!(output.warnings.is_empty(), "{:?}", output.warnings);
    assert_eq!(output.value.targets, marked.targets);
}

#[test]
fn wrd_09_a_document_saved_by_libreoffice_reads_its_fields_through_the_marks() {
    let Some(soffice_path) = libreoffice() else {
        eprintln!("skipped: LibreOffice not found (set SOFFICE or install it)");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let marked = mark(&template(), &marks_profile(), "fr").unwrap().value;
    let mut profile = marks_profile();
    for (key, target) in &marked.targets {
        profile.fields[key].target = Some(target.clone());
    }
    let (docx, _) = convert(profile.clone(), marked.template, MARKDOWN);
    let generated = dir.path().join("plan.docx");
    fs::write(&generated, docx).unwrap();
    let saved = soffice(
        &soffice_path,
        dir.path(),
        &generated,
        "docx:MS Word 2007 XML",
        &dir.path().join("saved"),
    );
    // LibreOffice 26.8 keeps the Formwork part, which other saves drop: without it, the
    // fields are read through the marks.
    let saved = plain(&fs::read(saved).unwrap());
    assert_eq!(read_metadata(&saved).unwrap(), None, "plain mode");
    let (markdown, warnings) = back(&saved, &profile);
    for line in [
        "date: 2026-03-04\n",
        "version: \"1.02\"\n",
        "status: Final\n",
        "signed: 2026-06-12\n",
        "approver: Max Bell, directeur\n",
        "access: Groupe\n",
        "diffusion: Externe\n",
        "ref: REF-0042\n",
        "# Plan Acme\n",
    ] {
        assert!(markdown.contains(line), "{line} not in {markdown}");
    }
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["WRD-09.split"], "{warnings:?}");
}
