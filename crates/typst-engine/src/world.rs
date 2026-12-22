//! The in-memory world a job compiles in: its main source and files, its fonts, and
//! nothing else. No file outside the job is read, no package is resolved, and there is
//! no current date, so a job always gives the same output.

use std::collections::HashMap;

use formwork_typst_writer::{CUSTOM_FILE, LOOK_FILE, THEME_FILE, TypstJob};
use typst::diag::{FileError, FileResult, PackageError};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

use crate::fonts::Fonts;

/// The path of the main source.
const MAIN: &str = "main.typ";

/// The files of a job that are Typst sources besides the main one.
const SOURCES: [&str; 3] = [LOOK_FILE, THEME_FILE, CUSTOM_FILE];

/// A job's world.
pub(crate) struct FormworkWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: FileId,
    sources: HashMap<FileId, Source>,
    files: HashMap<FileId, Bytes>,
}

impl FormworkWorld {
    /// The world of `job` with `fonts`. A file path the virtual file system refuses (such
    /// as one leaving the root) is an error.
    pub(crate) fn new(job: &TypstJob, fonts: Fonts) -> Result<Self, String> {
        let main = id(MAIN)?;
        let mut sources = HashMap::from([(main, Source::new(main, job.main.clone()))]);
        let mut files = HashMap::new();
        for (path, data) in &job.files {
            let file = id(path)?;
            // Only Formwork's look, the theme and the profile's custom Typst are sources:
            // every other file, a theme file included, is bytes that no `import` runs.
            if SOURCES.contains(&path.as_str()) {
                let text = String::from_utf8(data.clone())
                    .map_err(|_| format!("the Typst file {path} is not UTF-8"))?;
                sources.insert(file, Source::new(file, text));
            }
            files.insert(file, Bytes::new(data.clone()));
        }
        Ok(Self {
            library: LazyHash::new(Library::builder().build()),
            book: LazyHash::new(fonts.book),
            fonts: fonts.fonts,
            main,
            sources,
            files,
        })
    }
}

/// The id of a job file, at `path` under the root.
fn id(path: &str) -> Result<FileId, String> {
    let path = VirtualPath::new(path).map_err(|e| format!("bad file path {path}: {e:?}"))?;
    Ok(RootedPath::new(VirtualRoot::Project, path).intern())
}

/// Refuses `id` when it lies in a package: nothing is ever downloaded or read from disk.
fn outside_packages(id: FileId) -> FileResult<()> {
    match id.get().root() {
        VirtualRoot::Package(package) => {
            Err(FileError::Package(PackageError::NotFound(package.clone())))
        }
        VirtualRoot::Project => Ok(()),
    }
}

/// The error of a file the job does not hold.
fn not_found(id: FileId) -> FileError {
    FileError::NotFound(id.get().vpath().get_with_slash().into())
}

impl World for FormworkWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        outside_packages(id)?;
        match self.sources.get(&id) {
            Some(source) => Ok(source.clone()),
            None if self.files.contains_key(&id) => Err(FileError::NotSource),
            None => Err(not_found(id)),
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        outside_packages(id)?;
        self.files.get(&id).cloned().ok_or_else(|| not_found(id))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}
