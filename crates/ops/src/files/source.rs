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
    /// `false`, leaving it alone, when it changed or is gone. Formwork writers take turns;
    /// another program that saves between the comparison and the rename is not seen.
    pub(crate) fn replace(&self, data: &[u8]) -> Result<bool, Error> {
        let _turn = writers_turn()?;
        // The file a link points to is rewritten, and the link stays.
        let target = match fs::canonicalize(&self.path) {
            Ok(target) => target,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(named(e, &self.path)),
        };
        if read(&target)? != self.bytes {
            return Ok(false);
        }
        // The rename alone would also replace a read-only file.
        OpenOptions::new()
            .write(true)
            .open(&target)
            .map_err(|e| named(e, &self.path))?;
        write_atomic(&target, data)?;
        Ok(true)
    }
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
