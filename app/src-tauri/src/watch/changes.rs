//! What changed: the events the window receives, and what each OS event path means for
//! the watched places (the module docs of [`super`] give the contract).

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use formwork_core::profile::package_id;
use serde::Serialize;

use super::places::Places;

/// The most folders a [`PinnedChanged`] lists; past that, `dirs` is empty.
pub(crate) const MAX_DIRS: usize = 50;

/// The name of the event with a [`ProfilesChanged`].
pub(crate) const PROFILES_EVENT: &str = "watch:profiles";
/// The name of the event with a [`PreviewsChanged`].
pub(crate) const PREVIEWS_EVENT: &str = "watch:previews";
/// The name of the event with a [`PinnedChanged`].
pub(crate) const PINNED_EVENT: &str = "watch:pinned";
/// The name of the event with a [`FileChanged`].
pub(crate) const FILE_EVENT: &str = "watch:file";
/// The name of the event that tells the watch started again after it stopped.
pub(crate) const RESUMED_EVENT: &str = "watch:resumed";

/// The profiles whose package changed; empty for all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ProfilesChanged {
    /// The profile ids, sorted.
    pub ids: Vec<String>,
}

/// The variants whose cached preview images changed; empty for all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PreviewsChanged {
    /// The variants, sorted.
    pub previews: Vec<PreviewChange>,
}

/// A variant whose cached preview images changed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct PreviewChange {
    /// The profile id.
    pub id: String,
    /// The language; `None` for every language of the profile.
    pub lang: Option<String>,
}

/// What changed in the pinned folders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PinnedChanged {
    /// The pinned folders where something changed.
    pub folders: Vec<PathBuf>,
    /// The folders whose listing changed, at most [`MAX_DIRS`]; empty for every level.
    pub dirs: Vec<PathBuf>,
}

/// The open file changed on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct FileChanged {
    /// The file, as given to [`watch_open_file`](super::watch_open_file).
    pub path: PathBuf,
    /// It is still there: it was written or replaced, not removed.
    pub exists: bool,
}

/// One debounced batch of changes, by kind.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    /// The profile folder changed.
    pub profiles: Option<ProfilesChanged>,
    /// The preview cache changed.
    pub previews: Option<PreviewsChanged>,
    /// A pinned folder changed.
    pub pinned: Option<PinnedChanged>,
    /// The open file changed.
    pub file: Option<FileChanged>,
    /// The watch started again after it stopped.
    pub resumed: bool,
}

impl Changes {
    /// Nothing changed.
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What one event path means to the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Hit {
    /// A profile package; `None` for the whole profile folder.
    Profile(Option<String>),
    /// Cached previews; `None` for the whole cache.
    Preview(Option<PreviewChange>),
    /// A path in a pinned folder: the folder and the folder whose listing changed, as
    /// given, and the path as the OS reports it.
    Pinned {
        folder: PathBuf,
        dir: PathBuf,
        real: PathBuf,
    },
    /// The open file: as given, and as the OS reports it.
    File { path: PathBuf, real: PathBuf },
    /// `config.json`, which may name another profile folder.
    Config,
    /// The watch started again after it stopped.
    Resumed,
}

/// Whether `rel` goes through a hidden file or folder, or names a Word lock file.
fn hidden(rel: &Path) -> bool {
    rel.components().any(|part| {
        matches!(part, Component::Normal(name)
            if name.to_str().is_some_and(|name| name.starts_with('.') || name.starts_with("~$")))
    })
}

/// What the event path `path` means for `places`.
pub(super) fn hits(places: &Places, path: &Path) -> Vec<Hit> {
    let mut hits = Vec::new();
    if let Some(place) = &places.profiles {
        if path.parent() == Some(&place.real) {
            if let Some(id) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(package_id)
            {
                hits.push(Hit::Profile(Some(id.to_owned())));
            }
        } else if place.real.starts_with(path) {
            hits.push(Hit::Profile(None));
        }
    }
    if let Some(place) = &places.previews {
        match path.strip_prefix(&place.real) {
            Ok(rel) if hidden(rel) => {}
            Ok(rel) => {
                let parts: Vec<&str> = rel.iter().filter_map(|part| part.to_str()).collect();
                let change = |id: &str, lang: Option<&&str>| PreviewChange {
                    id: id.to_owned(),
                    lang: lang.map(|lang| (*lang).to_owned()),
                };
                hits.push(Hit::Preview(match parts.as_slice() {
                    [] => None,
                    [id, "theme", rest @ ..] | [id, rest @ ..] => Some(change(id, rest.first())),
                }));
            }
            Err(_) if place.real.starts_with(path) => hits.push(Hit::Preview(None)),
            Err(_) => {}
        }
    }
    for place in &places.pinned {
        if let Ok(rel) = path.strip_prefix(&place.real)
            && !hidden(rel)
        {
            hits.push(Hit::Pinned {
                folder: place.given.clone(),
                dir: place.given_path(rel.parent().unwrap_or(Path::new(""))),
                real: path.to_owned(),
            });
        }
    }
    if let Some(place) = &places.file
        && path == place.real
    {
        hits.push(Hit::File {
            path: place.given.clone(),
            real: place.real.clone(),
        });
    }
    if places
        .config
        .as_ref()
        .is_some_and(|place| path == place.real)
    {
        hits.push(Hit::Config);
    }
    hits
}

/// The changes `hits` make, by kind. A [`Hit::Config`] makes none by itself: the watch
/// thread follows it ([`Watch::follow_config`](super::thread::Watch::follow_config)).
pub(super) fn gather(hits: &[Hit]) -> Changes {
    let mut changes = Changes::default();
    let mut ids = BTreeSet::new();
    let (mut all_profiles, mut any_profile) = (false, false);
    let mut previews = BTreeSet::new();
    let (mut all_previews, mut any_preview) = (false, false);
    let mut folders = BTreeSet::new();
    let mut dirs = BTreeSet::new();
    for hit in hits {
        match hit {
            Hit::Profile(id) => {
                any_profile = true;
                match id {
                    Some(id) => _ = ids.insert(id.clone()),
                    None => all_profiles = true,
                }
            }
            Hit::Preview(change) => {
                any_preview = true;
                match change {
                    Some(change) => _ = previews.insert(change.clone()),
                    None => all_previews = true,
                }
            }
            Hit::Pinned { folder, dir, .. } => {
                folders.insert(folder.clone());
                dirs.insert(dir.clone());
            }
            Hit::File { path, .. } => {
                changes.file = Some(FileChanged {
                    path: path.clone(),
                    exists: path.exists(),
                });
            }
            Hit::Config => {}
            Hit::Resumed => changes.resumed = true,
        }
    }
    if any_profile {
        changes.profiles = Some(ProfilesChanged {
            ids: if all_profiles {
                Vec::new()
            } else {
                ids.into_iter().collect()
            },
        });
    }
    if any_preview {
        changes.previews = Some(PreviewsChanged {
            previews: if all_previews {
                Vec::new()
            } else {
                previews.into_iter().collect()
            },
        });
    }
    if !folders.is_empty() {
        changes.pinned = Some(PinnedChanged {
            folders: folders.into_iter().collect(),
            dirs: if dirs.len() > MAX_DIRS {
                Vec::new()
            } else {
                dirs.into_iter().collect()
            },
        });
    }
    changes
}
