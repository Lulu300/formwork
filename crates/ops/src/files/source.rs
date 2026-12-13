//! A Markdown source rewritten in place without losing an edit made since it was read
//! (SPEC §6.2, ENC-06).

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use formwork_core::Error;
use formwork_core::front_matter::lone_cr_as_lf;
use formwork_core::home::write_atomic;

use super::{named, read};

/// A Markdown file as it was read.
pub(crate) struct Source {
    path: PathBuf,
    bytes: Vec<u8>,
    /// Its text, as [`read_text`](super::read_text) gives it.
    pub(crate) text: String,
}

impl Source {
    /// Reads the file, which must be UTF-8 text.
    pub(crate) fn read(path: &Path) -> Result<Self, Error> {
        let bytes = read(path)?;
        let text = io::read_to_string(bytes.as_slice()).map_err(|e| named(e, path))?;
        Ok(Self {
            path: path.to_path_buf(),
            bytes,
            text: lone_cr_as_lf(text),
        })
    }

    /// Replaces the file with `data`, atomically, when it still holds what was read;
    /// `false`, leaving it alone, when it changed or is gone. A file that cannot be
    /// written, e.g. held by another program, is an error.
    pub(crate) fn replace(&self, data: &[u8]) -> Result<bool, Error> {
        match self.write_back(data)? {
            Replaced::Done => Ok(true),
            Replaced::Changed => Ok(false),
            Replaced::Refused(error) => Err(named(error, &self.path)),
        }
    }

    /// [`replace`](Self::replace), but a file that cannot be written, because another
    /// program holds it or it is read-only, is left alone and reported (ENC-06). Formwork
    /// writers take turns; another program that saves between the comparison and the
    /// rename is not seen.
    pub(crate) fn write_back(&self, data: &[u8]) -> Result<Replaced, Error> {
        let _turn = writers_turn()?;
        // The file a link points to is rewritten, and the link stays.
        let target = match fs::canonicalize(&self.path) {
            Ok(target) => target,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Replaced::Changed),
            Err(e) => return Err(named(e, &self.path)),
        };
        let attempt = || -> Result<Replaced, Error> {
            if fs::read(&target)? != self.bytes {
                return Ok(Replaced::Changed);
            }
            // The rename alone would also replace a read-only file.
            OpenOptions::new().write(true).open(&target)?;
            write_atomic(&target, data)?;
            Ok(Replaced::Done)
        };
        match attempt() {
            Err(Error::Io(error)) if refused(&error) => Ok(Replaced::Refused(error)),
            Err(Error::Io(error)) => Err(named(error, &self.path)),
            other => other,
        }
    }
}

/// What [`Source::write_back`] did.
pub(crate) enum Replaced {
    /// The file holds the new data.
    Done,
    /// The file changed or is gone since it was read: it is left alone.
    Changed,
    /// The file cannot be written: it is left alone.
    Refused(io::Error),
}

/// The error says the file cannot be written as it is: no permission (a read-only file
/// or folder) or, on Windows, another program that holds it without sharing writes.
fn refused(error: &io::Error) -> bool {
    // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
    const HELD: [i32; 2] = [32, 33];
    error.kind() == ErrorKind::PermissionDenied
        || (cfg!(windows)
            && error
                .raw_os_error()
                .is_some_and(|code| HELD.contains(&code)))
}

/// The lock the Formwork processes and threads of a user hold while they compare and
/// replace a source; it is released when the file is dropped.
fn writers_turn() -> Result<File, Error> {
    let user = env::var("USER")
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_default();
    let path = env::temp_dir().join(format!("formwork-write-{user}.lock"));
    // Windows cannot lock a file opened for appending only.
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(&path)
        .map_err(|e| named(e, &path))?;
    file.lock().map_err(|e| named(e, &path))?;
    Ok(file)
}
