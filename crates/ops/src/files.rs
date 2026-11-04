//! Reading and writing files, with errors that name the path.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use formwork_core::Error;

use crate::Format;

/// Reads a whole file.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, Error> {
    fs::read(path).map_err(|e| named(e, path))
}

/// Reads a UTF-8 text file (ENC-01).
pub(crate) fn read_text(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|e| named(e, path))
}

/// Writes a file, creating its folder when needed.
pub(crate) fn write(path: &Path, data: &[u8]) -> Result<(), Error> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| named(e, dir))?;
    }
    fs::write(path, data).map_err(|e| named(e, path))
}

/// Fails with an [`ErrorKind::AlreadyExists`] error naming `path` when it exists,
/// unless `force` is set.
pub(crate) fn ensure_absent(path: &Path, force: bool) -> Result<(), Error> {
    if force || !path.exists() {
        return Ok(());
    }
    Err(Error::Io(io::Error::new(
        ErrorKind::AlreadyExists,
        format!("{} already exists", path.display()),
    )))
}

/// The format of a file, from its extension: `.md` or `.markdown` is Markdown, `.docx` or
/// `.docm` is a Word document (WRD-10). Any other file is [`Error::Unsupported`].
pub(crate) fn format_of(path: &Path) -> Result<Format, Error> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("md" | "markdown") => Ok(Format::Md),
        Some("docx" | "docm") => Ok(Format::Docx),
        _ => Err(Error::Unsupported(format!(
            "{}: expected a .md or .docx file",
            path.display()
        ))),
    }
}

/// The folder of `path`, `.` for a bare file name.
pub(crate) fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Adds the path to an I/O error message; the kind is kept.
fn named(error: io::Error, path: &Path) -> Error {
    Error::Io(io::Error::new(
        error.kind(),
        format!("{}: {error}", path.display()),
    ))
}
