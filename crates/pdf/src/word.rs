//! The Microsoft Word engine of this OS: JXA on macOS, COM on Windows, none elsewhere.

use std::path::Path;

use formwork_core::Error;

use crate::found::Found;

/// Whether Word was found by the last search.
static INSTALLED: Found<bool> = Found::new();

/// Whether Word is installed on this computer, as the last search found.
pub(crate) fn is_installed() -> bool {
    INSTALLED.get(scan, |_| true)
}

/// Whether Word is installed on this computer, looked up now.
pub(crate) fn search() -> bool {
    INSTALLED.refresh(scan)
}

/// Looks for Word: its app on macOS, its COM class on Windows.
fn scan() -> bool {
    #[cfg(target_os = "macos")]
    return crate::word_macos::is_installed();
    #[cfg(windows)]
    return crate::word_windows::is_installed();
    #[cfg(not(any(target_os = "macos", windows)))]
    return false;
}

/// Exports `docx` to `pdf` with Word, until `cancelled` says to stop.
pub(crate) fn export(docx: &Path, pdf: &Path, cancelled: &dyn Fn() -> bool) -> Result<(), Error> {
    #[cfg(target_os = "macos")]
    return crate::word_macos::export(docx, pdf, cancelled);
    #[cfg(windows)]
    return crate::word_windows::export(docx, pdf, cancelled);
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (docx, pdf, cancelled);
        Err(Error::Pdf(formwork_core::message::pdf_not_found(
            crate::Engine::Word,
        )))
    }
}
