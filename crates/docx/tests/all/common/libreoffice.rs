//! LibreOffice, for the tests that need a file it wrote.

use std::path::{Path, PathBuf};
use std::process::Command;

/// `soffice`, found as `scripts/libreoffice-check.sh` finds it.
pub fn libreoffice() -> Option<PathBuf> {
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
pub fn soffice(soffice: &Path, dir: &Path, docx: &Path, format: &str, out: &Path) -> PathBuf {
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
