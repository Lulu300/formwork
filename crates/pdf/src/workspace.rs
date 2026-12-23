//! The private folder of one export, emptied or removed when the export ends (PDF-04).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use formwork_core::Error;
use tempfile::TempDir;

use crate::Engine;

/// A folder that holds a copy of the DOCX, the PDF the engine writes, and the engine's
/// own files. The engine never touches the user's folders. It is a new random
/// `formwork-pdf-<engine>-` folder, or one fixed folder that is emptied after use.
pub(crate) struct Workspace {
    dir: Dir,
}

/// Where a [`Workspace`] lives.
enum Dir {
    /// A random folder, removed with its content when dropped.
    Temp(TempDir),
    /// A fixed folder that stays, but is emptied when dropped. Only Word on macOS uses it.
    #[cfg_attr(
        not(any(target_os = "macos", test)),
        allow(dead_code, reason = "only Word on macOS and tests use a fixed folder")
    )]
    Fixed(PathBuf),
}

impl Workspace {
    /// A new, empty folder in `parent`. The caller holds the engine's lock, so the folders
    /// of `engine` already in `parent` belong to a run that was killed: they are removed.
    pub(crate) fn new(parent: &Path, engine: Engine) -> io::Result<Self> {
        remove_killed(parent, engine)?;
        let dir = tempfile::Builder::new()
            .prefix(&prefix(engine))
            .tempdir_in(parent)?;
        Ok(Self {
            dir: Dir::Temp(dir),
        })
    }

    /// The fixed folder `folder`, created if needed and emptied. For Word on macOS, which
    /// asks the user for access to the exact folder it opens, so the folder must not change
    /// between exports (PDF-01). The caller holds the engine's lock, so the content belongs
    /// to a run that was killed: it is removed. Dropping the workspace empties it again.
    #[cfg_attr(
        not(any(target_os = "macos", test)),
        allow(dead_code, reason = "only Word on macOS and tests use a fixed folder")
    )]
    pub(crate) fn fixed(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        // Word reports the resolved path of its documents, so use that one.
        let folder = folder.canonicalize()?;
        empty(&folder);
        Ok(Self {
            dir: Dir::Fixed(folder),
        })
    }

    /// Copies `docx` into the folder, as [`Workspace::input`].
    pub(crate) fn copy_in(&self, docx: &Path) -> io::Result<()> {
        fs::copy(docx, self.input()).map(|_| ())
    }

    /// The folder itself.
    pub(crate) fn path(&self) -> &Path {
        match &self.dir {
            Dir::Temp(dir) => dir.path(),
            Dir::Fixed(path) => path,
        }
    }

    /// The copy of the DOCX the engine opens.
    pub(crate) fn input(&self) -> PathBuf {
        self.path().join("input.docx")
    }

    /// Where the engine writes the PDF.
    pub(crate) fn output(&self) -> PathBuf {
        self.path().join("output.pdf")
    }

    /// Where the engine's console output goes.
    pub(crate) fn log(&self) -> PathBuf {
        self.path().join("log.txt")
    }

    /// Moves the PDF the engine wrote to `pdf`; an engine that wrote none failed.
    pub(crate) fn deliver(&self, pdf: &Path, engine: Engine) -> Result<(), Error> {
        let output = self.output();
        if !fs::metadata(&output).is_ok_and(|m| m.len() > 0) {
            return Err(Error::Pdf(formwork_core::message::pdf_no_output(engine)));
        }
        // A rename fails across volumes, e.g. from the work folder to another disk.
        if fs::rename(&output, pdf).is_err() {
            fs::copy(&output, pdf)?;
        }
        Ok(())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Dir::Fixed(path) = &self.dir {
            empty(path);
        }
    }
}

/// The start of the names of the folders of `engine`.
fn prefix(engine: Engine) -> String {
    format!("formwork-pdf-{}-", engine.id())
}

/// Removes the folders of `engine` that killed runs left in `parent`. The caller holds the
/// engine's lock, so no running export uses them.
pub(crate) fn remove_killed(parent: &Path, engine: Engine) -> io::Result<()> {
    let prefix = prefix(engine);
    for entry in fs::read_dir(parent)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    Ok(())
}

/// Removes everything in `folder`, keeping the folder. Best effort.
fn empty(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let _ = if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_holds_a_copy_and_goes_away() {
        let parent = tempfile::tempdir().unwrap();
        let docx = parent.path().join("a.docx");
        fs::write(&docx, "docx").unwrap();
        let workspace = Workspace::new(parent.path(), Engine::LibreOffice).unwrap();
        workspace.copy_in(&docx).unwrap();
        let name = workspace.path().file_name().unwrap().to_string_lossy();
        assert!(name.starts_with("formwork-pdf-libreoffice-"), "{name}");
        assert_eq!(fs::read(workspace.input()).unwrap(), b"docx");

        let folder = workspace.path().to_path_buf();
        drop(workspace);
        assert!(!folder.exists());
    }

    #[test]
    fn a_new_folder_removes_what_a_killed_run_of_the_engine_left() {
        let parent = tempfile::tempdir().unwrap();
        let killed = parent.path().join("formwork-pdf-libreoffice-x1");
        let other_engine = parent.path().join("formwork-pdf-word-x2");
        let lock = parent.path().join("formwork-pdf-libreoffice.lock");
        fs::create_dir_all(killed.join("profile")).unwrap();
        fs::create_dir(&other_engine).unwrap();
        fs::write(&lock, "").unwrap();

        let workspace = Workspace::new(parent.path(), Engine::LibreOffice).unwrap();
        assert!(!killed.exists());
        assert!(other_engine.exists() && lock.exists() && workspace.path().exists());
    }

    #[test]
    fn deliver_moves_the_pdf_or_fails_without_one() {
        let parent = tempfile::tempdir().unwrap();
        let workspace = Workspace::new(parent.path(), Engine::LibreOffice).unwrap();
        let pdf = parent.path().join("a.pdf");

        let error = workspace.deliver(&pdf, Engine::LibreOffice).unwrap_err();
        assert_eq!(
            error.to_string(),
            "LibreOffice could not export the PDF: it wrote no PDF file"
        );

        fs::write(workspace.output(), "%PDF").unwrap();
        workspace.deliver(&pdf, Engine::LibreOffice).unwrap();
        assert_eq!(fs::read(&pdf).unwrap(), b"%PDF");
        assert!(!workspace.output().exists());
    }

    #[test]
    fn a_fixed_folder_is_the_same_each_time_and_empty_after_each_export() {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("word-export");
        let docx = parent.path().join("a.docx");
        fs::write(&docx, "docx").unwrap();
        // What a killed run left.
        fs::create_dir_all(folder.join("old/sub")).unwrap();
        fs::write(folder.join("input.docx"), "old").unwrap();

        let first = Workspace::fixed(&folder).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        first.copy_in(&docx).unwrap();
        fs::write(first.output(), "%PDF").unwrap();
        let pdf = parent.path().join("a.pdf");
        first.deliver(&pdf, Engine::Word).unwrap();
        let path = first.path().to_path_buf();
        drop(first);
        assert!(folder.is_dir());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);

        // A failed export: files were written, none was delivered.
        let second = Workspace::fixed(&folder).unwrap();
        assert_eq!(second.path(), path);
        assert_eq!(path, folder.canonicalize().unwrap());
        second.copy_in(&docx).unwrap();
        fs::write(second.log(), "log").unwrap();
        assert!(second.deliver(&pdf, Engine::Word).is_err());
        drop(second);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    }

    #[test]
    fn libreoffice_folders_are_new_each_time() {
        let parent = tempfile::tempdir().unwrap();
        let first = Workspace::new(parent.path(), Engine::LibreOffice).unwrap();
        let first_path = first.path().to_path_buf();
        drop(first);
        let second = Workspace::new(parent.path(), Engine::LibreOffice).unwrap();
        assert_ne!(second.path(), first_path);
    }
}
