//! What to watch: the targets, resolved as the OS reports their events.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use notify::RecursiveMode;

/// The folders and the files to watch.
#[derive(Debug, Clone, Default)]
pub(crate) struct Targets {
    /// The profile folder.
    pub profiles: Option<PathBuf>,
    /// The preview cache folder.
    pub previews: Option<PathBuf>,
    /// The pinned folders.
    pub pinned: Vec<PathBuf>,
    /// The open file.
    pub file: Option<PathBuf>,
    /// `config.json`, which names the profile folder.
    pub config: Option<PathBuf>,
}

/// `path` resolved as the OS reports its events; a missing file is resolved through its
/// folder.
pub(super) fn resolve(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path)
        .or_else(|_| {
            let name = path.file_name().ok_or(io::ErrorKind::NotFound)?;
            fs::canonicalize(path.parent().ok_or(io::ErrorKind::NotFound)?)
                .map(|parent| parent.join(name))
        })
        .ok()
}

/// A watched path: as the app knows it, and resolved as the OS reports events for it.
#[derive(Debug, Clone)]
pub(super) struct Place {
    pub(super) given: PathBuf,
    pub(super) real: PathBuf,
}

impl Place {
    /// `given` resolved, if it can be.
    fn new(given: PathBuf) -> Option<Self> {
        let real = resolve(&given)?;
        Some(Self { given, real })
    }

    /// The path under this place's resolved path written under its given one.
    pub(super) fn given_path(&self, rel: &Path) -> PathBuf {
        if rel.as_os_str().is_empty() {
            self.given.clone()
        } else {
            self.given.join(rel)
        }
    }
}

/// [`Targets`] resolved.
#[derive(Debug, Default)]
pub(super) struct Places {
    pub(super) profiles: Option<Place>,
    pub(super) previews: Option<Place>,
    pub(super) pinned: Vec<Place>,
    pub(super) file: Option<Place>,
    pub(super) config: Option<Place>,
}

/// The paths handed to the OS, each with or without its subfolders.
pub(super) type WatchList = Vec<(PathBuf, RecursiveMode)>;

impl Places {
    pub(super) fn new(targets: Targets) -> Self {
        Self {
            profiles: targets.profiles.and_then(Place::new),
            previews: targets.previews.and_then(Place::new),
            pinned: targets.pinned.into_iter().filter_map(Place::new).collect(),
            file: targets.file.and_then(Place::new),
            config: targets.config.and_then(Place::new),
        }
    }

    /// The profile folder, as given.
    pub(super) fn profile_folder(&self) -> Option<&Path> {
        self.profiles.as_ref().map(|place| place.given.as_path())
    }

    /// The paths to hand to the OS: a path inside a folder watched with its subfolders is
    /// left out, and the open file and `config.json` are watched through their folders,
    /// since editors and atomic writes replace the file.
    pub(super) fn watch_list(&self) -> WatchList {
        let mut list = WatchList::new();
        let profiles = self.profiles.iter().map(|place| place.real.clone());
        let file_dirs = self
            .file
            .iter()
            .chain(&self.config)
            .filter_map(|place| place.real.parent().map(Path::to_path_buf));
        for path in profiles.chain(file_dirs) {
            list.push((path, RecursiveMode::NonRecursive));
        }
        for place in self.previews.iter().chain(&self.pinned) {
            list.push((place.real.clone(), RecursiveMode::Recursive));
        }
        let covered = |path: &Path, mode: RecursiveMode, list: &[(PathBuf, RecursiveMode)]| {
            list.iter().any(|(other, other_mode)| {
                *other_mode == RecursiveMode::Recursive
                    && path.starts_with(other)
                    && (path != other || mode == RecursiveMode::NonRecursive)
            })
        };
        let mut kept = WatchList::new();
        for (path, mode) in &list {
            if !covered(path, *mode, &list) && !kept.iter().any(|(other, _)| other == path) {
                kept.push((path.clone(), *mode));
            }
        }
        kept
    }
}
