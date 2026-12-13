//! Names held for the outputs of a conversion, so that no other conversion takes them
//! before they are written (D17).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use formwork_core::Error;
use same_file::Handle;

use super::{create_folder, create_new, named, write};

/// The output names a conversion holds with empty files until it fills them. Dropping the
/// claim removes the ones left empty, e.g. a PDF that failed, and the folders it made
/// that hold nothing; a process that is killed leaves them behind.
pub(crate) struct Claim {
    /// Existing files are kept, so names are held; otherwise they are replaced.
    exclusive: bool,
    unfilled: HashMap<PathBuf, Handle>,
    /// The folders that holding a name created, the deepest first.
    folders: Vec<PathBuf>,
}

impl Claim {
    /// A claim that holds names when `exclusive`, and nothing when existing files are
    /// replaced.
    pub(crate) fn new(exclusive: bool) -> Self {
        Self {
            exclusive,
            unfilled: HashMap::new(),
            folders: Vec::new(),
        }
    }

    /// Holds `path`; [`Error::OutputExists`] when a file has taken it.
    pub(crate) fn hold(&mut self, path: &Path) -> Result<(), Error> {
        if self.exclusive && !self.unfilled.contains_key(path) {
            let missing = path
                .ancestors()
                .skip(1)
                .take_while(|dir| !dir.as_os_str().is_empty() && !dir.exists());
            self.folders.extend(missing.map(Path::to_path_buf));
            let handle = Handle::from_file(create_new(path)?).map_err(|e| named(e, path))?;
            self.unfilled.insert(path.to_path_buf(), handle);
        }
        Ok(())
    }

    /// Writes the output `path`, which the claim then leaves in place.
    pub(crate) fn write(&mut self, path: &Path, data: &[u8]) -> Result<(), Error> {
        if self.exclusive {
            self.fill(path, data)
        } else {
            write(path, data)
        }
    }

    /// Publishes an engine's temporary PDF without loading it into memory.
    pub(crate) fn deliver(&mut self, path: &Path, exported: &Path) -> Result<(), Error> {
        if self.exclusive {
            return self.fill(path, File::open(exported).map_err(|e| named(e, exported))?);
        }
        if fs::rename(exported, path).is_err() {
            create_folder(path)?;
            fs::copy(exported, path).map_err(|e| named(e, path))?;
        }
        Ok(())
    }

    /// Writes through the original handle so that even a last-moment replacement
    /// cannot redirect the write to another file.
    fn fill(&mut self, path: &Path, mut data: impl Read) -> Result<(), Error> {
        let held = self
            .unfilled
            .get_mut(path)
            .expect("an output is held before writing");
        if !untouched(path, held) {
            return Err(Error::OutputExists(path.to_path_buf()));
        }
        io::copy(&mut data, held.as_file_mut()).map_err(|e| named(e, path))?;
        self.unfilled.remove(path);
        Ok(())
    }
}

/// A replaced file, even an empty one, belongs to someone else.
fn untouched(path: &Path, held: &Handle) -> bool {
    path.symlink_metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() == 0)
        && Handle::from_path(path).is_ok_and(|current| &current == held)
}

impl Drop for Claim {
    fn drop(&mut self) {
        for (path, held) in self.unfilled.drain() {
            if untouched(&path, &held) {
                let _ = fs::remove_file(path);
            }
        }
        // Only an empty folder can be removed.
        for folder in &self.folders {
            let _ = fs::remove_dir(folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d17_replaced_or_edited_reservations_survive_writes_and_cleanup() {
        for expected in [b"".as_slice(), b"edited"] {
            for external_pdf in [false, true] {
                let work = tempfile::Builder::new()
                    .prefix("formwork-")
                    .tempdir()
                    .unwrap();
                let exported = work.path().join("export.pdf");
                fs::write(&exported, b"rendered").unwrap();
                let path = work.path().join("doc.pdf");
                let mut claim = Claim::new(true);
                claim.hold(&path).unwrap();
                if expected.is_empty() {
                    fs::rename(&path, work.path().join("moved")).unwrap();
                }
                fs::write(&path, expected).unwrap();
                let result = if external_pdf {
                    claim.deliver(&path, &exported)
                } else {
                    claim.write(&path, b"rendered")
                };
                assert!(matches!(result, Err(Error::OutputExists(taken)) if taken == path));
                drop(claim);
                assert_eq!(fs::read(path).unwrap(), expected);
            }
        }
    }
}
