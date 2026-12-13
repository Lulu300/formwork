//! Names held for the outputs of a conversion, so that no other conversion takes them
//! before they are written (D17).

use std::fs;
use std::path::{Path, PathBuf};

use formwork_core::Error;

use super::{write, write_new};

/// The output names a conversion holds with empty files until it fills them. Dropping the
/// claim removes the ones left empty, e.g. a PDF that failed, and the folders it made
/// that hold nothing; a process that is killed leaves them behind.
pub(crate) struct Claim {
    /// Existing files are kept, so names are held; otherwise they are replaced.
    exclusive: bool,
    unfilled: Vec<PathBuf>,
    /// The folders that holding a name created, the deepest first.
    folders: Vec<PathBuf>,
}

impl Claim {
    /// A claim that holds names when `exclusive`, and nothing when existing files are
    /// replaced.
    pub(crate) fn new(exclusive: bool) -> Self {
        Self {
            exclusive,
            unfilled: Vec::new(),
            folders: Vec::new(),
        }
    }

    /// Holds `path`; [`Error::OutputExists`] when a file has taken it.
    pub(crate) fn hold(&mut self, path: &Path) -> Result<(), Error> {
        if self.exclusive && !self.unfilled.iter().any(|held| held == path) {
            let missing = path
                .ancestors()
                .skip(1)
                .take_while(|dir| !dir.as_os_str().is_empty() && !dir.exists());
            self.folders.extend(missing.map(Path::to_path_buf));
            write_new(path, &[])?;
            self.unfilled.push(path.to_path_buf());
        }
        Ok(())
    }

    /// Writes the output `path`, which the claim then leaves in place.
    pub(crate) fn write(&mut self, path: &Path, data: &[u8]) -> Result<(), Error> {
        write(path, data)?;
        self.filled(path);
        Ok(())
    }

    /// Records that `path` was written by other means.
    pub(crate) fn filled(&mut self, path: &Path) {
        self.unfilled.retain(|held| held != path);
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        for path in &self.unfilled {
            // A file that got content since is someone else's.
            if fs::metadata(path).is_ok_and(|meta| meta.len() == 0) {
                let _ = fs::remove_file(path);
            }
        }
        // Only an empty folder can be removed.
        for folder in &self.folders {
            let _ = fs::remove_dir(folder);
        }
    }
}
