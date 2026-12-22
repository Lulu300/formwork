//! A Markdown source rewritten in place without losing an edit made since it was read
//! (SPEC §6.2, ENC-06).

use std::env;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use formwork_core::front_matter::lone_cr_as_lf;
use formwork_core::home::write_keeping_flushed;
use formwork_core::{Error, message};

use super::{Kept, named, read, user_name};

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

    /// Replaces the file with `data`, atomically, when it still holds what was read: what
    /// could not be kept of it (ENC-06). `None`, leaving it alone, when it changed or is
    /// gone. A file that cannot be written, e.g. held by another program, is an error.
    pub(crate) fn replace(&self, data: impl Read) -> Result<Option<Kept>, Error> {
        match self.write_back(data)? {
            Replaced::Done(kept) => Ok(Some(kept)),
            Replaced::Changed => Ok(None),
            Replaced::Refused(error) => Err(refusal(&self.path, &error)),
        }
    }

    /// [`replace`](Self::replace), but a file that cannot be written, because another
    /// program holds it or it is read-only, is left alone and reported (ENC-06).
    ///
    /// Formwork writers take turns. The file is compared with what was read, then again
    /// once the new bytes are ready beside it, just before they replace it: bytes, size,
    /// modification time and, on macOS and Linux, identity. A save by another program in
    /// between leaves the file alone; where the file system can swap two files, so does one
    /// in the instant before the replacement. On macOS and Linux the compared file stays
    /// open, so a save written into it later is still seen once it is replaced, and reported
    /// as overwritten. A file with other hard links is written in place (see
    /// [`write_keeping_flushed`]).
    pub(crate) fn write_back(&self, data: impl Read) -> Result<Replaced, Error> {
        let _turn = writers_turn()?;
        // The file a link points to is rewritten, and the link stays.
        let target = match fs::canonicalize(&self.path) {
            Ok(target) => target,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Replaced::Changed),
            Err(e) => return Err(named(e, &self.path)),
        };
        let attempt = || -> Result<Replaced, Error> {
            let mut compared = match File::open(&target) {
                Ok(file) => file,
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Replaced::Changed),
                Err(e) => return Err(e.into()),
            };
            let stamp = Stamp::of(&compared.metadata()?);
            let mut bytes = Vec::with_capacity(self.bytes.len());
            compared.read_to_end(&mut bytes)?;
            if bytes != self.bytes {
                return Ok(Replaced::Changed);
            }
            // The rename alone would also replace a read-only file.
            OpenOptions::new().write(true).open(&target)?;
            // Windows may refuse to rename over a file that is open.
            let compared = cfg!(unix).then_some(compared);
            let unchanged = |file: &Path| self.holds(file, &stamp);
            let Some(written) = write_keeping_flushed(&target, data, Some(&unchanged))? else {
                return Ok(Replaced::Changed);
            };
            let overwritten = compared.is_some_and(|file| saved_since(&file, &target, &stamp));
            Ok(Replaced::Done(Kept {
                lost: written.lost,
                overwritten,
                weak_flush: !written.full_flush,
                left: written.left,
            }))
        };
        match attempt() {
            Err(Error::Io(error)) if refused(&error) => Ok(Replaced::Refused(error)),
            Err(Error::Io(error)) => Err(named(error, &self.path)),
            other => other,
        }
    }

    /// Whether `file`, the source or the source renamed, still holds what was read,
    /// untouched since `stamp` was taken.
    fn holds(&self, file: &Path, stamp: &Stamp) -> io::Result<bool> {
        match fs::metadata(file) {
            Ok(meta) if Stamp::of(&meta) == *stamp => Ok(fs::read(file)? == self.bytes),
            Ok(_) => Ok(false),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// What tells a save apart without reading the file: size, modification time and, on
/// macOS and Linux, the device and file number.
#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    id: Option<(u64, u64)>,
}

impl Stamp {
    fn of(meta: &Metadata) -> Self {
        #[cfg(unix)]
        let id = {
            use std::os::unix::fs::MetadataExt;
            Some((meta.dev(), meta.ino()))
        };
        #[cfg(not(unix))]
        let id = None;
        Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            id,
        }
    }
}

/// Whether another program wrote into `compared` after `stamp` was taken, once `target`
/// was replaced; never when `target` was written in place, as it then holds the new bytes.
fn saved_since(compared: &File, target: &Path, stamp: &Stamp) -> bool {
    let in_place = fs::metadata(target).is_ok_and(|meta| Stamp::of(&meta).id == stamp.id);
    !in_place
        && compared
            .metadata()
            .is_ok_and(|meta| Stamp::of(&meta) != *stamp)
}

/// What [`Source::write_back`] did.
pub(crate) enum Replaced {
    /// The file holds the new data; what could not be kept of the old one.
    Done(Kept),
    /// The file changed or is gone since it was read: it is left alone.
    Changed,
    /// The file cannot be written: it is left alone.
    Refused(io::Error),
}

/// The localized ENC-06 error of a file that cannot be written: why, not the system's text.
fn refusal(path: &Path, error: &io::Error) -> Error {
    let path = path.display();
    Error::Usage(if held(error) {
        message::usage_source_held(path)
    } else {
        message::usage_source_read_only(path)
    })
}

/// On Windows, another program holds the file without sharing writes.
fn held(error: &io::Error) -> bool {
    // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
    const HELD: [i32; 2] = [32, 33];
    cfg!(windows)
        && error
            .raw_os_error()
            .is_some_and(|code| HELD.contains(&code))
}

/// The error says the file cannot be written as it is: no permission (a read-only file
/// or folder) or, on Windows, another program that holds it without sharing writes.
fn refused(error: &io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied || held(error)
}

/// The lock the Formwork processes and threads of a user hold while they compare and
/// replace a source; it is released when the file is dropped.
fn writers_turn() -> Result<File, Error> {
    let path = env::temp_dir().join(format!("formwork-write-{}.lock", user_name()));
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

#[cfg(test)]
mod tests {
    use super::*;

    const SAVED: &[u8] = b"saved by another program";

    /// New bytes that another program saves `path` over the first time they are read,
    /// while Formwork writes them beside the file; `atomic` saves through a rename.
    struct SavedMeanwhile<'a> {
        path: &'a Path,
        data: &'a [u8],
        atomic: bool,
        saved: bool,
    }

    impl Read for SavedMeanwhile<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if !self.saved {
                self.saved = true;
                if self.atomic {
                    let temp = self.path.with_extension("saving");
                    fs::write(&temp, SAVED)?;
                    fs::rename(temp, self.path)?;
                } else {
                    fs::write(self.path, SAVED)?;
                }
            }
            self.data.read(buf)
        }
    }

    /// The comparison just before the replacement sees a save made while the new bytes
    /// were written, in place or through a rename, with or without other hard links.
    #[test]
    fn enc_06_a_save_while_the_new_bytes_are_written_leaves_the_file_alone() {
        for (linked, atomic) in [(false, false), (false, true), (true, false), (true, true)] {
            let dir = tempfile::Builder::new()
                .prefix("formwork-")
                .tempdir()
                .unwrap();
            let path = dir.path().join("doc.md");
            let other = dir.path().join("other.md");
            fs::write(&path, "---\ntitle: Old\n---\n").unwrap();
            if linked {
                fs::hard_link(&path, &other).unwrap();
            }
            let source = Source::read(&path).unwrap();
            let data = SavedMeanwhile {
                path: &path,
                data: b"---\ntitle: New\n---\n",
                atomic,
                saved: false,
            };
            assert!(matches!(source.write_back(data), Ok(Replaced::Changed)));
            assert_eq!(fs::read(&path).unwrap(), SAVED);
            if linked && !atomic {
                assert_eq!(fs::read(&other).unwrap(), SAVED);
            }
            let left = fs::read_dir(dir.path()).unwrap().count();
            assert_eq!(left, if linked { 2 } else { 1 });
        }
    }

    /// A program that still holds the replaced file and writes its save into it after the
    /// last comparison has its save overwritten: that is seen and reported.
    #[cfg(unix)]
    #[test]
    fn enc_06_a_save_into_the_file_after_the_last_comparison_is_reported() {
        use std::io::Write;

        use crate::files::replaced_warnings;

        let dir = tempfile::Builder::new()
            .prefix("formwork-")
            .tempdir()
            .unwrap();
        let target = dir.path().join("doc.md");
        fs::write(&target, "read").unwrap();
        let compared = File::open(&target).unwrap();
        let stamp = Stamp::of(&compared.metadata().unwrap());
        let mut editor = OpenOptions::new().write(true).open(&target).unwrap();
        let new = dir.path().join("new.md");
        fs::write(&new, "new").unwrap();
        fs::rename(&new, &target).unwrap();
        assert!(!saved_since(&compared, &target, &stamp));
        editor.write_all(b"saved late").unwrap();
        assert!(saved_since(&compared, &target, &stamp));

        // A file written in place holds the new bytes: nothing was overwritten.
        let compared = File::open(&target).unwrap();
        let stamp = Stamp::of(&compared.metadata().unwrap());
        fs::write(&target, "written in place").unwrap();
        assert!(!saved_since(&compared, &target, &stamp));

        let kept = Kept {
            lost: vec!["user.tag".into()],
            overwritten: true,
            weak_flush: true,
            left: Some(".formwork-1.tmp".into()),
        };
        let keys: Vec<_> = replaced_warnings("doc.md", &kept)
            .iter()
            .map(|warning| warning.text.key())
            .collect();
        assert_eq!(
            keys,
            [
                "ENC-06.source-overwritten",
                "ENC-06.flush-weakened",
                "ENC-06.replaced-left",
                "ENC-06.attributes-lost"
            ]
        );
    }
}
