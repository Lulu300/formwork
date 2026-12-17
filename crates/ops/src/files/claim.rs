//! Names held for the outputs of a conversion, so that no other conversion takes them
//! before they are written (D17).

use std::collections::HashMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use formwork_core::home::write_keeping_flushed;
use formwork_core::{Error, Warning};
use same_file::Handle;
use sha2::{Digest, Sha256};

use super::{Kept, attributes_warning, create_folder, create_new, named, user_name, write};

/// The output names a conversion holds with empty files until it fills them. Dropping the
/// claim removes the ones left empty, e.g. a PDF that failed, and the folders it made
/// that hold nothing. A process that is killed leaves them behind; the next conversion
/// that targets the name removes the file ([`remove_stale`], ENC-06).
pub(crate) struct Claim {
    /// Existing files are kept, so names are held; otherwise they are replaced.
    exclusive: bool,
    unfilled: HashMap<PathBuf, (Handle, Hold)>,
    /// The folders that holding a name created, the deepest first.
    folders: Vec<PathBuf>,
    /// ENC-06 warnings of the files it replaced.
    warnings: Vec<Warning>,
}

impl Claim {
    /// A claim that holds names when `exclusive`, and nothing when existing files are
    /// replaced.
    pub(crate) fn new(exclusive: bool) -> Self {
        Self {
            exclusive,
            unfilled: HashMap::new(),
            folders: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// The warnings of the replaced files so far.
    pub(crate) fn take_warnings(&mut self) -> Vec<Warning> {
        std::mem::take(&mut self.warnings)
    }

    /// Replaces the existing regular file `path` with `data`, keeping its permissions,
    /// extended attributes and hard links (ENC-06); `false` when `path` is no such file.
    fn replace_existing(&mut self, path: &Path, data: impl Read) -> Result<bool, Error> {
        if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
            return Ok(false);
        }
        // An output replaced on request needs no comparison.
        let written = write_keeping_flushed(path, data, || Ok(true)).map_err(|e| match e {
            Error::Io(e) => named(e, path),
            other => other,
        })?;
        let kept = written.map_or_else(Kept::default, |written| Kept {
            lost: written.lost,
            weak_flush: !written.full_flush,
            ..Kept::default()
        });
        self.warnings
            .extend(attributes_warning(path.display(), &kept));
        Ok(true)
    }

    /// Holds `path`; [`Error::OutputExists`] when a file has taken it.
    pub(crate) fn hold(&mut self, path: &Path) -> Result<(), Error> {
        if self.exclusive && !self.unfilled.contains_key(path) {
            let missing = path
                .ancestors()
                .skip(1)
                .take_while(|dir| !dir.as_os_str().is_empty() && !dir.exists());
            self.folders.extend(missing.map(Path::to_path_buf));
            // A name another live job holds is taken, even before its file exists.
            let mut hold = Hold::take(path)?.ok_or_else(|| Error::OutputExists(path.into()))?;
            let file = create_new(path)?;
            hold.record(&file)?;
            let handle = Handle::from_file(file).map_err(|e| named(e, path))?;
            self.unfilled.insert(path.to_path_buf(), (handle, hold));
        }
        Ok(())
    }

    /// Writes the output `path`, which the claim then leaves in place.
    pub(crate) fn write(&mut self, path: &Path, data: &[u8]) -> Result<(), Error> {
        if self.exclusive {
            self.fill(path, data)
        } else if self.replace_existing(path, data)? {
            Ok(())
        } else {
            write(path, data)
        }
    }

    /// Publishes an engine's temporary PDF without loading it into memory.
    pub(crate) fn deliver(&mut self, path: &Path, exported: &Path) -> Result<(), Error> {
        if self.exclusive {
            return self.fill(path, File::open(exported).map_err(|e| named(e, exported))?);
        }
        // An existing PDF keeps its permissions, Finder tags and hard links (ENC-06); a
        // link is replaced by the new file, as before.
        if self.replace_existing(path, File::open(exported).map_err(|e| named(e, exported))?)? {
            return Ok(());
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
        let (held, _) = self
            .unfilled
            .get_mut(path)
            .expect("an output is held before writing");
        if !untouched(path, held) {
            return Err(Error::OutputExists(path.to_path_buf()));
        }
        io::copy(&mut data, held.as_file_mut()).map_err(|e| named(e, path))?;
        // The name is filled: its record goes.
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
        for (path, (held, _hold)) in self.unfilled.drain() {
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

/// The record that tells a live job from a killed one: a small file in the temporary
/// folder, named after the held name, that the job locks while it holds the name and
/// that holds the time the empty file was last modified. A killed process loses the
/// lock, not the record. The record is removed when dropped.
struct Hold {
    file: File,
    path: PathBuf,
}

impl Hold {
    /// The record of `name`.
    fn path_of(name: &Path) -> PathBuf {
        let name = std::path::absolute(name).unwrap_or_else(|_| name.to_path_buf());
        let digest = Sha256::digest(name.as_os_str().as_encoded_bytes());
        env::temp_dir().join(format!("formwork-hold-{}-{digest:x}", user_name()))
    }

    /// Locks the record of `name`; `None` when a live job holds it.
    fn take(name: &Path) -> Result<Option<Self>, Error> {
        let path = Self::path_of(name);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| named(e, &path))?;
        Ok(file.try_lock().is_ok().then_some(Self { file, path }))
    }

    /// Records the modification time of `held`, the empty file just created.
    fn record(&mut self, held: &File) -> Result<(), Error> {
        let modified = modified_nanos(&held.metadata().map_err(|e| named(e, &self.path))?);
        let mut write = || -> io::Result<()> {
            self.file.rewind()?;
            self.file.set_len(0)?;
            self.file.write_all(modified.to_string().as_bytes())
        };
        write().map_err(|e| named(e, &self.path))
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// The time a file was last modified, in nanoseconds; 0 when unknown.
fn modified_nanos(meta: &fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_nanos())
}

/// Removes `path` when it is an empty reservation that a killed process left (ENC-06):
/// its record exists, no live job holds it, and the file is still empty and unmodified
/// since the reservation. A file somebody wrote or replaced, even an empty one, and a
/// reservation a live job holds are left alone.
pub(crate) fn remove_stale(path: &Path) {
    let record = Hold::path_of(path);
    let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&record) else {
        return;
    };
    if file.try_lock().is_err() {
        return;
    }
    let mut recorded = String::new();
    let _ = file.read_to_string(&mut recorded);
    let stale = path.symlink_metadata().is_ok_and(|meta| {
        meta.is_file()
            && meta.len() == 0
            && recorded
                .parse()
                .is_ok_and(|nanos: u128| nanos == modified_nanos(&meta))
    });
    if stale {
        let _ = fs::remove_file(path);
    }
    // The record is spent either way: the name has no reservation any more.
    let _ = fs::remove_file(record);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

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

    /// What a killed job leaves: an empty file, and its record that no job locks.
    fn leave_reservation(path: &Path) {
        File::create(path).unwrap();
        let modified = modified_nanos(&fs::metadata(path).unwrap());
        fs::write(Hold::path_of(path), modified.to_string()).unwrap();
    }

    fn scratch() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("formwork-")
            .tempdir()
            .unwrap()
    }

    #[test]
    fn enc_06_an_empty_reservation_of_a_killed_job_is_removed_and_free_again() {
        let work = scratch();
        let path = work.path().join("doc.docx");
        leave_reservation(&path);
        assert!(matches!(crate::files::ensure_absent(&path, false), Ok(())));
        assert!(!path.exists());
        assert!(!Hold::path_of(&path).exists());
        Claim::new(true).hold(&path).unwrap();
    }

    #[test]
    fn enc_06_a_reservation_a_live_job_holds_is_never_removed() {
        let work = scratch();
        let path = work.path().join("doc.docx");
        let mut live = Claim::new(true);
        live.hold(&path).unwrap();
        remove_stale(&path);
        assert!(path.exists());
        assert!(matches!(
            crate::files::ensure_absent(&path, false),
            Err(Error::OutputExists(_))
        ));
        assert!(matches!(
            Claim::new(true).hold(&path),
            Err(Error::OutputExists(_))
        ));
        // The live job still owns its name, and filling it ends the record.
        live.write(&path, b"done").unwrap();
        assert!(!Hold::path_of(&path).exists());
        assert_eq!(fs::read(&path).unwrap(), b"done");
    }

    #[test]
    fn enc_06_a_file_a_user_wrote_or_replaced_is_never_removed() {
        let work = scratch();
        let written = work.path().join("written.docx");
        leave_reservation(&written);
        fs::write(&written, b"mine").unwrap();
        let replaced = work.path().join("replaced.docx");
        leave_reservation(&replaced);
        // Another empty file under the same name, made later.
        let file = File::options().write(true).open(&replaced).unwrap();
        file.set_modified(file.metadata().unwrap().modified().unwrap() + Duration::from_secs(1))
            .unwrap();
        let unrecorded = work.path().join("unrecorded.docx");
        File::create(&unrecorded).unwrap();
        for path in [&written, &replaced, &unrecorded] {
            assert!(matches!(
                crate::files::ensure_absent(path, false),
                Err(Error::OutputExists(_))
            ));
            assert!(path.exists());
        }
        assert_eq!(fs::read(&written).unwrap(), b"mine");
        // The records of the first two are spent.
        assert!(!Hold::path_of(&written).exists());
        assert!(!Hold::path_of(&replaced).exists());
    }

    #[cfg(unix)]
    #[test]
    fn enc_06_a_replaced_pdf_keeps_its_mode_and_hard_links() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let work = scratch();
        let exported = work.path().join("export.pdf");
        fs::write(&exported, b"new").unwrap();
        let path = work.path().join("doc.pdf");
        let other = work.path().join("other.pdf");
        fs::write(&path, b"old and longer").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        fs::hard_link(&path, &other).unwrap();
        let inode = fs::metadata(&path).unwrap().ino();

        Claim::new(false).deliver(&path, &exported).unwrap();

        assert_eq!(fs::read(&other).unwrap(), b"new");
        let meta = fs::metadata(&path).unwrap();
        assert_eq!(
            (meta.ino(), meta.permissions().mode() & 0o777),
            (inode, 0o640)
        );
        // Without other names the file is replaced atomically, its mode copied.
        let alone = work.path().join("alone.pdf");
        fs::write(&alone, b"old").unwrap();
        fs::set_permissions(&alone, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&exported, b"newer").unwrap();
        Claim::new(false).deliver(&alone, &exported).unwrap();
        assert_eq!(fs::read(&alone).unwrap(), b"newer");
        assert_eq!(
            fs::metadata(&alone).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // A new name is simply moved into place.
        let fresh = work.path().join("fresh.pdf");
        fs::write(&exported, b"again").unwrap();
        Claim::new(false).deliver(&fresh, &exported).unwrap();
        assert_eq!(fs::read(&fresh).unwrap(), b"again");
    }
}
