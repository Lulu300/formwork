//! The private folder of one export, removed when the export ends (PDF-04).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use formwork_core::Error;
use tempfile::TempDir;

use crate::Engine;

/// A `formwork-pdf-<engine>-` folder that holds a copy of the DOCX, the PDF the engine
/// writes, and the engine's own files. The engine never touches the user's folders.
pub(crate) struct Workspace {
    dir: TempDir,
}

impl Workspace {
    /// A new, empty folder in `parent`. The caller holds the engine's lock, so the folders
    /// of `engine` already in `parent` belong to a run that was killed: they are removed.
    pub(crate) fn new(parent: &Path, engine: Engine) -> io::Result<Self> {
        let prefix = format!("formwork-pdf-{}-", engine.id());
        for entry in fs::read_dir(parent)?.flatten() {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        let dir = tempfile::Builder::new()
            .prefix(&prefix)
            .tempdir_in(parent)?;
        Ok(Self { dir })
    }

    /// Copies `docx` into the folder, as [`Workspace::input`].
    pub(crate) fn copy_in(&self, docx: &Path) -> io::Result<()> {
        fs::copy(docx, self.input()).map(|_| ())
    }

    /// The folder itself.
    pub(crate) fn path(&self) -> &Path {
        self.dir.path()
    }

    /// The copy of the DOCX the engine opens.
    pub(crate) fn input(&self) -> PathBuf {
        self.dir.path().join("input.docx")
    }

    /// Where the engine writes the PDF.
    pub(crate) fn output(&self) -> PathBuf {
        self.dir.path().join("output.pdf")
    }

    /// Where the engine's console output goes.
    pub(crate) fn log(&self) -> PathBuf {
        self.dir.path().join("log.txt")
    }

    /// Moves the PDF the engine wrote to `pdf`; an engine that wrote none failed.
    pub(crate) fn deliver(&self, pdf: &Path, engine: Engine) -> Result<(), Error> {
        let output = self.output();
        if !fs::metadata(&output).is_ok_and(|m| m.len() > 0) {
            return Err(crate::failed(engine, "no PDF was written"));
        }
        // A rename fails across volumes, e.g. from the work folder to another disk.
        if fs::rename(&output, pdf).is_err() {
            fs::copy(&output, pdf)?;
        }
        Ok(())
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
            "LibreOffice could not export the PDF: no PDF was written"
        );

        fs::write(workspace.output(), "%PDF").unwrap();
        workspace.deliver(&pdf, Engine::LibreOffice).unwrap();
        assert_eq!(fs::read(&pdf).unwrap(), b"%PDF");
        assert!(!workspace.output().exists());
    }
}
