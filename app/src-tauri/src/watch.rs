//! Live changes (SPEC §14, "Live changes"): the app follows what the CLI, the MCP server
//! or another window writes, without polling. One thread waits on the OS file events
//! (`notify`: FSEvents, inotify, ReadDirectoryChangesW) of the profile folder, the preview
//! cache, the pinned folders, the open file and `config.json`, and sleeps while nothing
//! changes. Once no new event came for [`QUIET`], it emits one Tauri event per kind of
//! change.
//!
//! The app's own writes ([`own_write`]) name what they write ([`Writes`]): profile ids,
//! preview variants, files. Events for those names are dropped while the write runs and for
//! [`GRACE`] after, since the window already reloads after them; events for other names
//! pass. A change of the whole profile folder counts as the app's while it writes a profile,
//! and one of the whole preview cache while it writes a profile or a preview.
//!
//! A change of `profiles_dir` in `config.json` (e.g. `formwork profile dir --set`) moves
//! the profile watch, as "Change…" in Settings does, and emits `watch:profiles` with empty
//! `ids`.
//!
//! On Windows a watched folder stays open, which blocks renaming its parent or ejecting
//! its drive: the watch stops while the window is minimized or hidden, and lets go of a
//! drive that Windows asks to eject (`watch_windows`).
//!
//! # Events
//!
//! The contract the window builds on. Paths are written as the app knows them: the
//! profile folder as `config.json` names it, the pinned folders as `pinned.json` does,
//! the open file as [`watch_open_file`] got it; links are not resolved.
//!
//! - `watch:profiles` ([`PROFILES_EVENT`], [`ProfilesChanged`]): `{ "ids": ["corp"] }`,
//!   the profiles whose package was added, changed or removed. Empty when the whole folder
//!   may have changed, or the profile folder moved: read every profile again.
//! - `watch:previews` ([`PREVIEWS_EVENT`], [`PreviewsChanged`]):
//!   `{ "previews": [{ "id": "corp", "lang": "fr" }] }`, the variants whose cached preview
//!   images changed (Word or theme pages); `lang` is `null` for every language of the
//!   profile. Empty when the whole cache may have changed.
//! - `watch:pinned` ([`PINNED_EVENT`], [`PinnedChanged`]):
//!   `{ "folders": ["/Users/me/Specs"], "dirs": ["/Users/me/Specs/2026"] }`, the pinned
//!   folders where something changed and the folders under them whose listing changed.
//!   `dirs` is empty when more than [`MAX_DIRS`] changed: read every level again. Hidden
//!   files and folders and Word lock files (`~$name.docx`) do not count.
//! - `watch:file` ([`FILE_EVENT`], [`FileChanged`]): `{ "path": "/Users/me/spec.md",
//!   "exists": true }`, the open file was written, replaced or removed.
//! - `watch:resumed` ([`RESUMED_EVENT`], no payload): the watch started again after it
//!   stopped (Windows, the window shown again): read everything again, as on focus. A change
//!   of the open file meanwhile comes as `watch:file` too.
//!
//! A folder that cannot be read when the watch starts (a network share that does not
//! answer, a profile folder that is gone) is not watched; the window reads it again when
//! it gets the focus, and the watch takes it on a focus once it answers, e.g. a drive
//! plugged in again. Network shares give no events for changes made by other computers.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use formwork_core::home::{CONFIG_FILE, default_profiles_dir};
use formwork_core::profile::package_id;
use formwork_ops::ProfileStore;
use notify::event::{MetadataKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

/// How long the files must stay quiet before the changes are emitted.
pub(crate) const QUIET: Duration = Duration::from_millis(300);

/// The longest a change waits while events keep coming, e.g. during a large copy.
const MAX_WAIT: Duration = Duration::from_secs(2);

/// How long after an own write its events still count as the app's: the OS may deliver
/// them a little late.
const GRACE: Duration = Duration::from_millis(500);

/// The longest a stop waits for the OS watch to let go of its folders.
const LET_GO: Duration = Duration::from_secs(1);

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
    /// The file, as given to [`watch_open_file`].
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
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What one event path means to the app.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Hit {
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

/// What an own write writes, by name: the events of these names are the app's.
#[derive(Debug, Clone, Default)]
pub(crate) struct Writes {
    /// Every profile and preview, e.g. an import or a change of the profile folder.
    every_profile: bool,
    /// The profiles whose package is written, with their previews in every language.
    profiles: Vec<String>,
    /// The variants whose cached previews are written.
    previews: Vec<PreviewChange>,
    /// The files written in the user's folders, resolved as the OS reports their events.
    files: Vec<PathBuf>,
}

impl Writes {
    /// The package of the profile `id`, and its previews.
    pub(crate) fn profile(id: &str) -> Self {
        Self {
            profiles: vec![id.to_owned()],
            ..Self::default()
        }
    }

    /// Every profile and preview: the profile folder and the preview cache as a whole.
    pub(crate) fn every_profile() -> Self {
        Self {
            every_profile: true,
            ..Self::default()
        }
    }

    /// The cached previews of the variant `lang` of the profile `id`.
    pub(crate) fn preview(id: &str, lang: &str) -> Self {
        Self {
            previews: vec![PreviewChange {
                id: id.to_owned(),
                lang: Some(lang.to_owned()),
            }],
            ..Self::default()
        }
    }

    /// The files `paths`, and what is under them. A file the write could not name ahead
    /// gives an event, as an outside write does.
    pub(crate) fn files(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            files: paths
                .into_iter()
                .map(|path| resolve(&path).unwrap_or(path))
                .collect(),
            ..Self::default()
        }
    }

    /// Whether `hit` may come from this write.
    fn covers(&self, hit: &Hit) -> bool {
        let any_profile = self.every_profile || !self.profiles.is_empty();
        match hit {
            Hit::Profile(None) => any_profile,
            Hit::Profile(Some(id)) => self.every_profile || self.profiles.contains(id),
            Hit::Preview(None) => any_profile || !self.previews.is_empty(),
            Hit::Preview(Some(change)) => {
                self.every_profile
                    || self.profiles.contains(&change.id)
                    || self.previews.iter().any(|own| {
                        own.id == change.id
                            && (own.lang.is_none()
                                || change.lang.is_none()
                                || own.lang == change.lang)
                    })
            }
            Hit::Pinned { real, .. } | Hit::File { real, .. } => {
                self.files.iter().any(|file| real.starts_with(file))
            }
            Hit::Config | Hit::Resumed => false,
        }
    }
}

/// An own write: what it writes, and when it ended plus [`GRACE`] (`None` while it runs).
struct Own {
    id: u64,
    writes: Writes,
    until: Option<Instant>,
}

/// The own writes running or in their grace, and the id of the next one.
struct OwnWrites {
    next: u64,
    list: Vec<Own>,
}

static OWN: Mutex<OwnWrites> = Mutex::new(OwnWrites {
    next: 0,
    list: Vec::new(),
});

fn own_writes() -> MutexGuard<'static, OwnWrites> {
    OWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An own write in progress: the events of what it writes are the app's until it is
/// dropped, and for [`GRACE`] after. Hold it for the whole command that writes.
#[must_use = "the write counts as the app's only while the guard lives"]
pub(crate) struct OwnWrite(u64);

/// Says that the app writes `writes` until the returned guard is dropped.
pub(crate) fn own_write(writes: Writes) -> OwnWrite {
    let mut own = own_writes();
    own.prune(Instant::now());
    let id = own.next;
    own.next += 1;
    own.list.push(Own {
        id,
        writes,
        until: None,
    });
    OwnWrite(id)
}

impl Drop for OwnWrite {
    fn drop(&mut self) {
        let now = Instant::now();
        let mut own = own_writes();
        own.prune(now);
        if let Some(own) = own.list.iter_mut().find(|own| own.id == self.0) {
            own.until = Some(now + GRACE);
        }
    }
}

impl OwnWrites {
    /// Forgets the writes whose grace ended before `now`: each write and each event
    /// prunes, so the names of a large write (the files of a conversion) do not stay
    /// until the next OS event.
    fn prune(&mut self, now: Instant) {
        self.list
            .retain(|own| own.until.is_none_or(|until| now < until));
    }
}

/// Whether an own write running at `now`, or in its grace, covers `hit`.
fn is_own(hit: &Hit, now: Instant) -> bool {
    let mut own = own_writes();
    own.prune(now);
    own.list.iter().any(|own| own.writes.covers(hit))
}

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
fn resolve(path: &Path) -> Option<PathBuf> {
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
struct Place {
    given: PathBuf,
    real: PathBuf,
}

impl Place {
    /// `given` resolved, if it can be.
    fn new(given: PathBuf) -> Option<Self> {
        let real = resolve(&given)?;
        Some(Self { given, real })
    }

    /// The path under this place's resolved path written under its given one.
    fn given_path(&self, rel: &Path) -> PathBuf {
        if rel.as_os_str().is_empty() {
            self.given.clone()
        } else {
            self.given.join(rel)
        }
    }
}

/// [`Targets`] resolved.
#[derive(Debug, Default)]
struct Places {
    profiles: Option<Place>,
    previews: Option<Place>,
    pinned: Vec<Place>,
    file: Option<Place>,
    config: Option<Place>,
}

/// The paths handed to the OS, each with or without its subfolders.
type WatchList = Vec<(PathBuf, RecursiveMode)>;

impl Places {
    fn new(targets: Targets) -> Self {
        Self {
            profiles: targets.profiles.and_then(Place::new),
            previews: targets.previews.and_then(Place::new),
            pinned: targets.pinned.into_iter().filter_map(Place::new).collect(),
            file: targets.file.and_then(Place::new),
            config: targets.config.and_then(Place::new),
        }
    }

    /// The profile folder, as given.
    fn profile_folder(&self) -> Option<&Path> {
        self.profiles.as_ref().map(|place| place.given.as_path())
    }

    /// The paths to hand to the OS: a path inside a folder watched with its subfolders is
    /// left out, and the open file and `config.json` are watched through their folders,
    /// since editors and atomic writes replace the file.
    fn watch_list(&self) -> WatchList {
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

/// Whether `rel` goes through a hidden file or folder, or names a Word lock file.
fn hidden(rel: &Path) -> bool {
    rel.components().any(|part| {
        matches!(part, Component::Normal(name)
            if name.to_str().is_some_and(|name| name.starts_with('.') || name.starts_with("~$")))
    })
}

/// What the event path `path` means for `places`.
fn hits(places: &Places, path: &Path) -> Vec<Hit> {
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
/// thread follows it ([`Watch::follow_config`]).
fn gather(hits: &[Hit]) -> Changes {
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

/// Whether an event can change what the app shows: reads and access times cannot.
fn changes_files(kind: &EventKind) -> bool {
    !matches!(
        kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime))
    )
}

/// What tells whether a file changed: its modification time and size; `None` when it is
/// gone.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(file: Option<&Path>) -> Stamp {
    let meta = fs::metadata(file?).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// A message to the watch thread.
enum Msg {
    /// An OS file event.
    Event(notify::Result<notify::Event>),
    /// Read the targets again, e.g. after the pinned folders changed; ends a pause.
    Retarget,
    /// Watch this open file instead, or none.
    File(Option<PathBuf>),
    /// Read the targets again and watch them if they changed, e.g. a folder that answers
    /// again.
    Refresh,
    /// Stop watching until the next [`Msg::Retarget`], once the OS let go of every folder,
    /// then answer.
    Pause(Sender<()>),
    /// Stop watching, once the OS let go of every folder, until the same message with
    /// `false`, which reads everything again.
    Suspend(bool),
    /// End the thread.
    Stop,
}

/// The watch thread, which ends when this is dropped.
pub(crate) struct Watcher {
    tx: Sender<Msg>,
}

impl Watcher {
    /// Starts watching what `targets` names (read again on each [`Watcher::retarget`]), and
    /// hands each batch of changes to `emit`; with `suspended`, stopped until
    /// [`Watcher::suspend`] with `false`.
    pub(crate) fn start(
        targets: impl Fn(&[PathBuf]) -> Targets + Send + 'static,
        emit: impl Fn(Changes) + Send + 'static,
        suspended: bool,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let events = tx.clone();
        thread::Builder::new()
            .name("formwork-watch".into())
            .spawn(move || run(&rx, &events, &targets, &emit, suspended))?;
        Ok(Self { tx })
    }

    /// Reads the targets again and watches them.
    pub(crate) fn retarget(&self) {
        let _ = self.tx.send(Msg::Retarget);
    }

    /// Watches the open file `file` instead of the previous one; `None` for none.
    pub(crate) fn watch_file(&self, file: Option<PathBuf>) {
        let _ = self.tx.send(Msg::File(file));
    }

    /// Watches what changed in the targets, e.g. a folder that answers again.
    pub(crate) fn refresh(&self) {
        let _ = self.tx.send(Msg::Refresh);
    }

    /// Stops watching, so that no folder is held open, e.g. before a folder moves; waits
    /// until the OS let go of the folders, at most two seconds. [`Watcher::retarget`]
    /// starts again.
    pub(crate) fn pause(&self) {
        let (done, wait) = mpsc::channel();
        if self.tx.send(Msg::Pause(done)).is_ok() {
            let _ = wait.recv_timeout(LET_GO * 2);
        }
    }

    /// Stops watching with `true`, whatever else asks, until the same call with `false`,
    /// which watches again and emits [`Changes::resumed`], with the open file if it changed
    /// meanwhile.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "only Windows stops the watch; tested on every OS")
    )]
    pub(crate) fn suspend(&self, stopped: bool) {
        let _ = self.tx.send(Msg::Suspend(stopped));
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
    }
}

/// What the watch thread keeps.
struct Watch<'a> {
    targets: &'a dyn Fn(&[PathBuf]) -> Targets,
    events: &'a Sender<Msg>,
    file: Option<PathBuf>,
    places: Places,
    /// What the OS watches, as handed to it; empty while stopped.
    list: WatchList,
    /// The OS watch, and what disconnects once its event handler is gone, which happens
    /// after it closed the folders.
    os: Option<(RecommendedWatcher, Receiver<()>)>,
    /// Stopped until [`Msg::Retarget`].
    paused: bool,
    /// Stopped until [`Msg::Suspend`] with `false`.
    suspended: bool,
    /// The open file when the watch was suspended.
    stamp: Stamp,
}

impl Watch<'_> {
    /// The folders the OS watches now, as given: the targets need not check that they
    /// answer. None while stopped, or when the OS refused the watch.
    fn watched(&self) -> Vec<PathBuf> {
        if self.os.is_none() {
            return Vec::new();
        }
        let places = &self.places;
        (places.profiles.iter().chain(&places.pinned))
            .map(|place| place.given.clone())
            .collect()
    }

    /// The targets, with the open file.
    fn targets(&self) -> Targets {
        let mut targets = (self.targets)(&self.watched());
        targets.file = self.file.clone();
        targets
    }

    /// Reads the targets and hands them to the OS, replacing the previous watch; nothing
    /// while paused or suspended.
    fn start(&mut self) {
        if self.paused || self.suspended {
            self.stop(false);
        } else {
            let places = Places::new(self.targets());
            self.watch(places);
        }
    }

    /// Hands `places` to the OS, replacing the previous watch.
    fn watch(&mut self, places: Places) {
        // Windows hears of the folders held once, below.
        self.os = None;
        self.list.clear();
        self.places = places;
        let list = self.places.watch_list();
        let events = self.events.clone();
        let (alive, gone) = mpsc::channel::<()>();
        if let Ok(mut os) = notify::recommended_watcher(move |event| {
            let _alive = &alive;
            let _ = events.send(Msg::Event(event));
        }) {
            let mut paths = os.paths_mut();
            for (path, mode) in &list {
                // A folder that cannot be watched relies on the reading on focus.
                let _ = paths.add(path, *mode);
            }
            if paths.commit().is_ok() {
                self.os = Some((os, gone));
                self.list = list;
            }
        }
        self.hold();
    }

    /// Stops the OS watch; with `wait`, until it let go of every folder, at most
    /// [`LET_GO`].
    fn stop(&mut self, wait: bool) {
        if let Some((os, gone)) = self.os.take() {
            drop(os);
            if wait {
                let _ = gone.recv_timeout(LET_GO);
            }
        }
        if !self.list.is_empty() {
            self.list.clear();
            self.hold();
        }
    }

    /// Tells Windows which folders the watch holds, so that it lets go of a drive to eject.
    fn hold(&self) {
        #[cfg(windows)]
        crate::watch_windows::holding(self.list.iter().map(|(path, _)| path.as_path()));
    }

    /// Watches the profile folder `config.json` names now; whether it moved.
    fn follow_config(&mut self) -> bool {
        if self.paused || self.suspended {
            return false;
        }
        let places = Places::new(self.targets());
        if places.profile_folder() == self.places.profile_folder() {
            return false;
        }
        self.watch(places);
        true
    }

    /// Handles `msg`; the event paths it brings, once those of own writes are left out,
    /// join `pending`. Returns `false` to end the thread.
    fn handle(&mut self, msg: Msg, pending: &mut Vec<Hit>) -> bool {
        match msg {
            Msg::Event(Ok(event)) if changes_files(&event.kind) => {
                let now = Instant::now();
                for path in &event.paths {
                    let hits = hits(&self.places, path).into_iter();
                    pending.extend(hits.filter(|hit| !is_own(hit, now)));
                }
            }
            Msg::Event(_) => {}
            Msg::Retarget => {
                self.paused = false;
                self.start();
            }
            Msg::File(file) => {
                self.file = file;
                self.start();
            }
            Msg::Refresh if self.paused || self.suspended => {}
            Msg::Refresh => {
                let places = Places::new(self.targets());
                if places.watch_list() != self.list {
                    self.watch(places);
                }
            }
            Msg::Pause(done) => {
                self.paused = true;
                self.stop(true);
                let _ = done.send(());
            }
            Msg::Suspend(true) if !self.suspended => {
                self.suspended = true;
                self.stamp = stamp(self.file.as_deref());
                self.stop(true);
            }
            Msg::Suspend(false) if self.suspended => {
                self.suspended = false;
                self.start();
                if let Some(place) = &self.places.file
                    && stamp(self.file.as_deref()) != self.stamp
                {
                    pending.push(Hit::File {
                        path: place.given.clone(),
                        real: place.real.clone(),
                    });
                }
                pending.push(Hit::Resumed);
            }
            Msg::Suspend(_) => {}
            Msg::Stop => return false,
        }
        true
    }
}

/// The watch thread: waits for an event without a timeout, so it costs nothing while
/// nothing changes, then gathers events until [`QUIET`] passes without one.
fn run(
    rx: &Receiver<Msg>,
    events: &Sender<Msg>,
    targets: &dyn Fn(&[PathBuf]) -> Targets,
    emit: &dyn Fn(Changes),
    suspended: bool,
) {
    let mut watch = Watch {
        targets,
        events,
        file: None,
        places: Places::default(),
        list: WatchList::new(),
        os: None,
        paused: false,
        suspended,
        stamp: None,
    };
    watch.start();
    let mut pending = Vec::new();
    while let Ok(msg) = rx.recv() {
        if !watch.handle(msg, &mut pending) {
            return;
        }
        if pending.is_empty() {
            continue;
        }
        let deadline = Instant::now() + MAX_WAIT;
        loop {
            let wait = QUIET.min(deadline.saturating_duration_since(Instant::now()));
            match rx.recv_timeout(wait) {
                Ok(msg) => {
                    if !watch.handle(msg, &mut pending) {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        let moved = pending.contains(&Hit::Config) && watch.follow_config();
        let mut changes = gather(&pending);
        pending.clear();
        if moved {
            changes.profiles = Some(ProfilesChanged { ids: Vec::new() });
        }
        if !changes.is_empty() {
            emit(changes);
        }
    }
}

/// The app's watch, once started.
static APP: OnceLock<Watcher> = OnceLock::new();

/// The main window is minimized or hidden (Windows), so the app's watch stays stopped. Kept
/// apart from the watch, so that a change before it starts is not lost; the lock also keeps
/// a change from slipping between the start and [`APP`].
static WINDOW_HIDDEN: Mutex<bool> = Mutex::new(false);

fn window_hidden() -> MutexGuard<'static, bool> {
    WINDOW_HIDDEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts the app's watch of the Formwork folder `home` and its profile folder; each
/// change goes to the window as a Tauri event (see the module docs). It starts stopped
/// while the window is minimized or hidden.
pub(crate) fn start<R: Runtime>(app: &AppHandle<R>, home: PathBuf, store: ProfileStore) {
    let hidden = window_hidden();
    let app = app.clone();
    let watcher = Watcher::start(
        move |watched| app_targets(&home, &store, watched),
        move |changes| emit(&app, changes),
        *hidden,
    );
    if let Ok(watcher) = watcher {
        let _ = APP.set(watcher);
    }
}

/// What the app watches: the profile folder when it answers (the default one is made
/// when missing), the preview cache (made when missing), the pinned folders that answer,
/// and `config.json`. A folder in `watched` is already watched: it is kept without being
/// probed, and the others are probed at the same time.
fn app_targets(home: &Path, store: &ProfileStore, watched: &[PathBuf]) -> Targets {
    let previews = home.join("cache").join("previews");
    let profile_dir = store.dir().ok();
    let pinned: Vec<PathBuf> = crate::pinned::read(home)
        .into_iter()
        .map(|folder| folder.path)
        .collect();
    let new = |dir: &&PathBuf| !watched.contains(dir);
    let probed: Vec<PathBuf> = profile_dir
        .iter()
        .chain(&pinned)
        .filter(new)
        .cloned()
        .collect();
    let answering = crate::pinned::reachable(&probed);
    let answers = |dir: &PathBuf| watched.contains(dir) || answering.contains(dir);
    let profiles = profile_dir.filter(|dir| {
        answers(dir) || (*dir == default_profiles_dir(home) && fs::create_dir_all(dir).is_ok())
    });
    Targets {
        profiles,
        previews: fs::create_dir_all(&previews).is_ok().then_some(previews),
        pinned: pinned.into_iter().filter(answers).collect(),
        file: None,
        config: Some(home.join(CONFIG_FILE)),
    }
}

/// Sends each kind of change to the window as its own event.
fn emit<R: Runtime>(app: &AppHandle<R>, changes: Changes) {
    if let Some(change) = changes.profiles {
        let _ = app.emit(PROFILES_EVENT, change);
    }
    if let Some(change) = changes.previews {
        let _ = app.emit(PREVIEWS_EVENT, change);
    }
    if let Some(change) = changes.pinned {
        let _ = app.emit(PINNED_EVENT, change);
    }
    if let Some(change) = changes.file {
        let _ = app.emit(FILE_EVENT, change);
    }
    if changes.resumed {
        let _ = app.emit(RESUMED_EVENT, ());
    }
}

/// Reads the app's targets again, e.g. after the pinned folders or the profile folder
/// changed.
pub(crate) fn retarget() {
    if let Some(watcher) = APP.get() {
        watcher.retarget();
    }
}

/// Watches what changed in the app's targets: called when the window gets the focus, so
/// that a folder that answers again, e.g. on a drive plugged in again, is watched.
pub(crate) fn refresh() {
    if let Some(watcher) = APP.get() {
        watcher.refresh();
    }
}

/// Stops the app's watch until [`retarget`], so that no folder is held open while one
/// moves or its drive is ejected (Windows refuses both while a folder is watched).
pub(crate) fn pause() {
    if let Some(watcher) = APP.get() {
        watcher.pause();
    }
}

/// Keeps the app's watch stopped while the window is minimized or hidden (`true`), and
/// starts it again when it shows (`false`); before the watch starts, it starts that way.
#[cfg(windows)]
pub(crate) fn suspend(stopped: bool) {
    let mut hidden = window_hidden();
    if *hidden == stopped {
        return;
    }
    *hidden = stopped;
    if let Some(watcher) = APP.get() {
        watcher.suspend(stopped);
    }
}

/// Watches the file open on the work screen, whose changes come as `watch:file`; `None`
/// when none is open.
#[tauri::command]
pub(crate) fn watch_open_file(path: Option<PathBuf>) {
    if let Some(watcher) = APP.get() {
        watcher.watch_file(path);
    }
}

#[cfg(test)]
mod tests {
    use formwork_core::home::{Config, profiles_dir};

    use super::*;

    /// Places whose paths are already resolved.
    fn places(root: &Path) -> Places {
        let place = |path: PathBuf| Place {
            given: path.clone(),
            real: path,
        };
        Places {
            profiles: Some(place(root.join("profiles"))),
            previews: Some(place(root.join("cache/previews"))),
            pinned: vec![place(root.join("specs"))],
            file: Some(place(root.join("specs/spec.md"))),
            config: Some(place(root.join("config.json"))),
        }
    }

    #[test]
    fn a_folder_already_watched_is_kept_without_a_probe_and_the_others_must_answer() {
        let home = tempfile::tempdir().expect("home");
        let (kept, gone, open) = (
            home.path().join("kept"),
            home.path().join("gone"),
            home.path().join("open"),
        );
        fs::create_dir(&open).expect("open folder");
        let pinned = [&kept, &gone, &open].map(|path| crate::pinned::PinnedFolder {
            path: path.clone(),
            profile: None,
            output: Default::default(),
        });
        fs::write(
            home.path().join("pinned.json"),
            serde_json::to_vec(&pinned).expect("json"),
        )
        .expect("pinned.json");
        let store = ProfileStore::new(home.path().join("profiles"));

        // `kept` does not exist: only the watch's word keeps it.
        let targets = app_targets(home.path(), &store, std::slice::from_ref(&kept));
        assert_eq!(targets.pinned, [kept, open]);
    }

    /// A watch thread on `targets`, stopped with `suspended`, whose changes come out of the
    /// returned receiver, once what the OS reports while it starts is forgotten.
    fn watcher(
        targets: impl Fn(&[PathBuf]) -> Targets + Send + 'static,
        suspended: bool,
    ) -> (Watcher, Receiver<Changes>) {
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(
            targets,
            move |changes| {
                let _ = tx.send(changes);
            },
            suspended,
        )
        .expect("watch thread");
        while rx.recv_timeout(Duration::from_millis(500)).is_ok() {}
        (watcher, rx)
    }

    /// The file of the profile package `id` in `folder`.
    fn package(folder: &Path, id: &str) -> PathBuf {
        folder.join(format!("{id}.formwork-profile"))
    }

    #[test]
    fn events_map_to_the_changes_of_each_kind() {
        let root = Path::new("/home");
        let places = places(root);
        let changes = |list: &[&str]| {
            let hits: Vec<Hit> = list
                .iter()
                .flat_map(|path| hits(&places, &root.join(path)))
                .collect();
            gather(&hits)
        };
        let all = changes(&[
            "profiles/corp.formwork-profile",
            "profiles/.corp.formwork-profile.tmp",
            "cache/previews/corp/fr/abc/1.png",
            "cache/previews/memo/theme/en/1.png",
            "specs/spec.md",
            "specs/2026/notes.md",
            "specs/.git/index",
            "specs/~$spec.docx",
            "config.json",
        ]);
        let ids = all.profiles.expect("profiles").ids;
        assert_eq!(ids, ["corp"]);
        let lang = |id: &str, lang: &str| PreviewChange {
            id: id.into(),
            lang: Some(lang.into()),
        };
        let previews = all.previews.expect("previews").previews;
        assert_eq!(previews, [lang("corp", "fr"), lang("memo", "en")]);
        let pinned = all.pinned.expect("pinned");
        assert_eq!(pinned.folders, [root.join("specs")]);
        assert_eq!(pinned.dirs, [root.join("specs"), root.join("specs/2026")]);
        assert_eq!(all.file.expect("file").path, root.join("specs/spec.md"));
        assert!(!all.resumed);

        // The folder itself: every profile.
        let whole = changes(&["profiles"]);
        assert_eq!(whole.profiles.expect("profiles").ids, Vec::<String>::new());
        assert_eq!(hits(&places, &root.join("config.json")), [Hit::Config]);

        // The open file's folder is inside a pinned folder: one watch covers both.
        assert_eq!(
            places.watch_list(),
            [
                (root.join("profiles"), RecursiveMode::NonRecursive),
                (root.to_path_buf(), RecursiveMode::NonRecursive),
                (root.join("cache/previews"), RecursiveMode::Recursive),
                (root.join("specs"), RecursiveMode::Recursive),
            ]
        );
    }

    #[test]
    fn ended_own_writes_are_forgotten_once_their_grace_is_over() {
        let now = Instant::now();
        let own = |id, until| Own {
            id,
            writes: Writes::files([PathBuf::from("/work/out.docx")]),
            until,
        };
        let mut writes = OwnWrites {
            next: 3,
            list: vec![own(0, None), own(1, Some(now)), own(2, Some(now + GRACE))],
        };
        writes.prune(now + GRACE / 2);
        let ids: Vec<u64> = writes.list.iter().map(|own| own.id).collect();
        assert_eq!(ids, [0, 2], "running and in grace stay");
        writes.prune(now + GRACE * 2);
        assert_eq!(writes.list.len(), 1, "only the running write stays");
    }

    #[test]
    fn an_own_write_covers_only_what_it_names() {
        let root = Path::new("/home");
        let places = places(root);
        let hit = |path: &str| hits(&places, &root.join(path)).remove(0);
        let corp = Writes::profile("corp");
        assert!(corp.covers(&hit("profiles/corp.formwork-profile")));
        assert!(corp.covers(&hit("cache/previews/corp/fr/abc/1.png")));
        assert!(corp.covers(&hit("profiles")));
        assert!(!corp.covers(&hit("profiles/memo.formwork-profile")));
        assert!(!corp.covers(&hit("cache/previews/memo/fr/abc/1.png")));
        assert!(!corp.covers(&hit("specs/spec.md")));

        let preview = Writes::preview("corp", "fr");
        assert!(preview.covers(&hit("cache/previews/corp/fr/abc/1.png")));
        assert!(preview.covers(&hit("cache/previews/corp")));
        assert!(!preview.covers(&hit("cache/previews/corp/en/abc/1.png")));
        assert!(!preview.covers(&hit("profiles/corp.formwork-profile")));

        let every = Writes::every_profile();
        assert!(every.covers(&hit("profiles/memo.formwork-profile")));
        assert!(every.covers(&hit("cache/previews")));
        assert!(!every.covers(&hit("specs/notes.md")));

        let files = Writes::files([root.join("specs/out.docx")]);
        assert!(files.covers(&hit("specs/out.docx")));
        assert!(!files.covers(&hit("specs/spec.md")));
        assert!(!files.covers(&hit("config.json")));
    }

    #[test]
    fn a_write_gives_one_debounced_event_and_an_own_write_only_hides_its_own() {
        let dir = tempfile::tempdir().expect("temp dir");
        let profiles = dir.path().join("profiles");
        fs::create_dir(&profiles).expect("profile folder");
        let targets = Targets {
            profiles: Some(profiles.clone()),
            ..Targets::default()
        };
        let (_watcher, rx) = watcher(move |_: &[PathBuf]| targets.clone(), false);
        let ids = |rx: &Receiver<Changes>| {
            let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
            changes.profiles.expect("profiles").ids
        };

        fs::write(package(&profiles, "own-a"), "1").expect("write");
        fs::write(package(&profiles, "own-a"), "2").expect("write again");
        fs::write(package(&profiles, "own-b"), "1").expect("write another");
        assert_eq!(ids(&rx), ["own-a", "own-b"]);
        assert!(rx.recv_timeout(QUIET * 3).is_err(), "a second event");

        // An outside write of another profile while the app writes one: only it shows.
        {
            let _own = own_write(Writes::profile("own-a"));
            fs::write(package(&profiles, "own-a"), "3").expect("own write");
            fs::write(package(&profiles, "own-b"), "2").expect("outside write");
            assert_eq!(ids(&rx), ["own-b"]);
        }
        // Once the grace is over, the written profile's events pass again.
        thread::sleep(GRACE);
        fs::write(package(&profiles, "own-a"), "4").expect("outside write after");
        assert_eq!(ids(&rx), ["own-a"]);
    }

    #[test]
    fn a_new_profile_folder_in_config_json_moves_the_watch() {
        let home = tempfile::tempdir().expect("temp dir");
        let home = home.path().to_path_buf();
        let (old, new) = (default_profiles_dir(&home), home.join("shared"));
        fs::create_dir(&old).expect("old folder");
        fs::create_dir(&new).expect("new folder");
        let targets = {
            let home = home.clone();
            move |_: &[PathBuf]| Targets {
                profiles: profiles_dir(&home).ok(),
                config: Some(home.join(CONFIG_FILE)),
                ..Targets::default()
            }
        };
        let (_watcher, rx) = watcher(targets, false);

        let config = Config {
            profiles_dir: Some(new.clone()),
            ..Config::default()
        };
        config.save(&home).expect("config");
        let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
        assert_eq!(
            changes.profiles.expect("profiles").ids,
            Vec::<String>::new()
        );

        fs::write(package(&old, "cfg-old"), "1").expect("write in the old folder");
        fs::write(package(&new, "cfg-new"), "1").expect("write in the new folder");
        let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
        assert_eq!(changes.profiles.expect("profiles").ids, ["cfg-new"]);
    }

    #[test]
    fn a_suspended_or_paused_watch_holds_no_folder_until_it_starts_again() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("spec.md");
        fs::write(&file, "1").expect("open file");
        let config = dir.path().join(CONFIG_FILE);
        let targets = {
            let (profiles, config) = (dir.path().to_path_buf(), config.clone());
            move |_: &[PathBuf]| Targets {
                profiles: Some(profiles.clone()),
                config: Some(config.clone()),
                ..Targets::default()
            }
        };
        let (events, _rx) = mpsc::channel();
        // The window was minimized before the watch started.
        let mut watch = Watch {
            targets: &targets,
            events: &events,
            file: Some(file.clone()),
            places: Places::default(),
            list: WatchList::new(),
            os: None,
            paused: false,
            suspended: true,
            stamp: stamp(Some(&file)),
        };
        let mut pending = Vec::new();
        let watching = |watch: &Watch| watch.os.is_some() || !watch.list.is_empty();
        watch.start();
        assert!(!watching(&watch));

        // Suspended: nothing asks it to watch again, not a new target, a pause that ends, a
        // late event or a change of `config.json`.
        let (done, _answered) = mpsc::channel();
        let late = notify::Event::new(EventKind::Any).add_path(config.clone());
        for msg in [
            Msg::Retarget,
            Msg::Refresh,
            Msg::File(Some(file.clone())),
            Msg::Pause(done),
            Msg::Retarget,
            Msg::Event(Ok(late)),
            Msg::Suspend(true),
        ] {
            watch.handle(msg, &mut pending);
            assert!(!watching(&watch));
        }
        assert!(!watch.follow_config());
        assert!(!watching(&watch));
        pending.clear();

        // Shown: it watches and reads everything again.
        watch.handle(Msg::Suspend(false), &mut pending);
        assert!(watching(&watch));
        assert_eq!(
            gather(&pending),
            Changes {
                resumed: true,
                ..Changes::default()
            }
        );
        pending.clear();

        // Minimized again: the open file changed meanwhile comes with the resume.
        watch.handle(Msg::Suspend(true), &mut pending);
        assert!(!watching(&watch));
        fs::write(&file, "changed").expect("change meanwhile");
        watch.handle(Msg::Suspend(false), &mut pending);
        assert!(watching(&watch));
        let changes = gather(&pending);
        assert!(changes.resumed);
        assert_eq!(changes.file.expect("file").path, file);

        // Paused: stopped until a retarget.
        let (done, answered) = mpsc::channel();
        watch.handle(Msg::Pause(done), &mut pending);
        answered.try_recv().expect("an answer");
        assert!(!watching(&watch));
        watch.handle(Msg::Refresh, &mut pending);
        assert!(!watching(&watch));
        watch.handle(Msg::Retarget, &mut pending);
        assert!(watching(&watch));
    }

    #[test]
    fn a_watch_started_suspended_gives_no_event_until_resumed() {
        let dir = tempfile::tempdir().expect("temp dir");
        let profiles = dir.path().to_path_buf();
        let targets = {
            let profiles = profiles.clone();
            move |_: &[PathBuf]| Targets {
                profiles: Some(profiles.clone()),
                ..Targets::default()
            }
        };
        let (watcher, rx) = watcher(targets, true);
        fs::write(package(&profiles, "hidden"), "1").expect("write while suspended");
        assert!(
            rx.recv_timeout(QUIET * 3).is_err(),
            "an event while suspended"
        );

        watcher.suspend(false);
        let changes = rx.recv_timeout(Duration::from_secs(5)).expect("resumed");
        assert!(changes.resumed);
        fs::write(package(&profiles, "shown"), "1").expect("write once shown");
        let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
        assert_eq!(changes.profiles.expect("profiles").ids, ["shown"]);
    }
}
