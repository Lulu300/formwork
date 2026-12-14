//! Reading and writing files, with errors that name the path.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;

use formwork_core::front_matter::lone_cr_as_lf;
use formwork_core::{Error, message};

use crate::Format;

mod claim;
mod source;

pub(crate) use claim::{Claim, remove_stale};
pub(crate) use source::{Replaced, Source};

/// Reads a whole file.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, Error> {
    fs::read(path).map_err(|e| named(e, path))
}

/// Reads a UTF-8 text file (ENC-01), a lone CR read as LF (ENC-02).
pub(crate) fn read_text(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path)
        .map(lone_cr_as_lf)
        .map_err(|e| named(e, path))
}

/// Writes a file, creating its folder when needed.
pub(crate) fn write(path: &Path, data: &[u8]) -> Result<(), Error> {
    create_folder(path)?;
    fs::write(path, data).map_err(|e| named(e, path))
}

/// Writes a new file, creating its folder when needed. An existing file is never
/// replaced: it fails with [`Error::OutputExists`].
pub(crate) fn write_new(path: &Path, data: &[u8]) -> Result<(), Error> {
    create_new(path)?
        .write_all(data)
        .map_err(|e| named(e, path))
}

/// Replaces the content of the existing file `path` with `data` through the same file, so
/// that its permissions, extended attributes (Finder tags) and hard links stay (ENC-06).
pub(crate) fn overwrite(path: &Path, mut data: impl Read) -> Result<(), Error> {
    let mut file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|e| named(e, path))?;
    let length = io::copy(&mut data, &mut file).map_err(|e| named(e, path))?;
    file.set_len(length).map_err(|e| named(e, path))
}

/// The name of the user, for names in the shared temporary folder.
fn user_name() -> String {
    env::var("USER")
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_default()
}

/// Opens a new file without replacing an existing one.
fn create_new(path: &Path) -> Result<fs::File, Error> {
    create_folder(path)?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => Error::OutputExists(path.to_path_buf()),
            _ => named(e, path),
        })
}

/// Fails with [`Error::OutputExists`] when `path` exists, unless `force` is set.
pub(crate) fn ensure_absent(path: &Path, force: bool) -> Result<(), Error> {
    if force {
        return Ok(());
    }
    // An empty name left by a killed job is free again (ENC-06).
    remove_stale(path);
    if !path.exists() {
        return Ok(());
    }
    Err(Error::OutputExists(path.to_path_buf()))
}

/// The format of a file, from its extension: `.md` or `.markdown` is Markdown, `.docx` or
/// `.docm` is a Word document (WRD-10). Any other file is [`Error::Unsupported`].
pub fn format_of(path: &Path) -> Result<Format, Error> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("md" | "markdown") => Ok(Format::Md),
        Some("docx" | "docm") => Ok(Format::Docx),
        _ => Err(Error::Unsupported(message::unsupported_extension(
            path.display(),
        ))),
    }
}

/// The folder of `path`, `.` for a bare file name.
pub(crate) fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Creates the folder of `path` when needed.
fn create_folder(path: &Path) -> Result<(), Error> {
    match path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        Some(dir) => fs::create_dir_all(dir).map_err(|e| named(e, dir)),
        None => Ok(()),
    }
}

/// Adds the path to an I/O error message; the kind is kept.
fn named(error: io::Error, path: &Path) -> Error {
    Error::Io(io::Error::new(
        error.kind(),
        format!("{}: {error}", path.display()),
    ))
}
