//! Live changes (SPEC §14, "Live changes"): the app follows what the CLI, the MCP server
//! or another window writes, without polling. One thread waits on the OS file events
//! (`notify`: FSEvents, inotify, ReadDirectoryChangesW) of the profile folder, the preview
//! cache, the pinned folders and the open file, and sleeps while nothing changes. Once no
//! new event came for [`QUIET`], it emits one Tauri event per kind of change. Events caused
//! by the app's own writes ([`own_write`]) are dropped: the window already reloads after
//! them.
//!
//! # Events
//!
//! The contract the window builds on. Paths are written as the app knows them: the
//! profile folder as `config.json` names it, the pinned folders as `pinned.json` does,
//! the open file as [`watch_open_file`] got it; links are not resolved.
//!
//! - `watch:profiles` ([`PROFILES_EVENT`], [`ProfilesChanged`]): `{ "ids": ["corp"] }`,
//!   the profiles whose package was added, changed or removed. Empty when the whole folder
//!   may have changed: read every profile again.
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
//!
//! A folder that cannot be read when the watch starts (a network share that does not
//! answer, a profile folder that is gone) is not watched; the window reads it again when
//! it gets the focus. Network shares give no events for changes made by other computers.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use formwork_core::home::default_profiles_dir;
use formwork_core::profile::package_id;
use formwork_ops::ProfileStore;
use notify::event::{MetadataKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

/// How long the files must stay quiet before the changes are emitted.
pub const QUIET: Duration = Duration::from_millis(300);

/// The longest a change waits while events keep coming, e.g. during a large copy.
const MAX_WAIT: Duration = Duration::from_secs(2);

/// How long after an own write its events still count as the app's: the OS may deliver
/// them a little late.
const GRACE: Duration = Duration::from_millis(500);

/// The most folders a [`PinnedChanged`] lists; past that, `dirs` is empty.
pub const MAX_DIRS: usize = 50;

/// The name of the event with a [`ProfilesChanged`].
pub const PROFILES_EVENT: &str = "watch:profiles";
/// The name of the event with a [`PreviewsChanged`].
pub const PREVIEWS_EVENT: &str = "watch:previews";
/// The name of the event with a [`PinnedChanged`].
pub const PINNED_EVENT: &str = "watch:pinned";
/// The name of the event with a [`FileChanged`].
pub const FILE_EVENT: &str = "watch:file";

/// The profiles whose package changed; empty for all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfilesChanged {
    /// The profile ids, sorted.
    pub ids: Vec<String>,
}

/// The variants whose cached preview images changed; empty for all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewsChanged {
    /// The variants, sorted.
    pub previews: Vec<PreviewChange>,
}

/// A variant whose cached preview images changed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct PreviewChange {
    /// The profile id.
    pub id: String,
    /// The language; `None` for every language of the profile.
    pub lang: Option<String>,
}

/// What changed in the pinned folders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PinnedChanged {
    /// The pinned folders where something changed.
    pub folders: Vec<PathBuf>,
    /// The folders whose listing changed, at most [`MAX_DIRS`]; empty for every level.
    pub dirs: Vec<PathBuf>,
}

/// The open file changed on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileChanged {
    /// The file, as given to [`watch_open_file`].
    pub path: PathBuf,
    /// It is still there: it was written or replaced, not removed.
    pub exists: bool,
}

/// One debounced batch of changes, by kind.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// The profile folder changed.
    pub profiles: Option<ProfilesChanged>,
    /// The preview cache changed.
    pub previews: Option<PreviewsChanged>,
    /// A pinned folder changed.
    pub pinned: Option<PinnedChanged>,
    /// The open file changed.
    pub file: Option<FileChanged>,
}

impl Changes {
    /// Nothing changed.
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A kind of change, which an own write may cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The profile folder.
    Profiles,
    /// The preview cache.
    Previews,
    /// The pinned folders.
    Pinned,
    /// The open file.
    File,
}

impl Kind {
    /// The bit of this kind in a mask of kinds.
    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// What a command that saves a profile writes: the package, and the previews it holds.
pub const PROFILE_WRITE: &[Kind] = &[Kind::Profiles, Kind::Previews];
/// What reading or rendering preview images writes: the preview cache.
pub const PREVIEW_WRITE: &[Kind] = &[Kind::Previews];
/// What a conversion or an export writes: files in the user's folders, the open one too.
pub const OUTPUT_WRITE: &[Kind] = &[Kind::Pinned, Kind::File];

/// The own writes of one kind: those running, and when the last one ended plus [`GRACE`].
#[derive(Debug, Clone, Copy)]
struct Own {
    running: usize,
    until: Option<Instant>,
}

impl Own {
    const IDLE: Self = Self {
        running: 0,
        until: None,
    };
}

/// The own writes, by kind.
static OWN: Mutex<[Own; 4]> = Mutex::new([Own::IDLE; 4]);

/// An own write in progress: the events of its kinds are the app's until it is dropped,
/// and for [`GRACE`] after. Hold it for the whole command that writes.
#[must_use = "the write counts as the app's only while the guard lives"]
pub struct OwnWrite(&'static [Kind]);

/// Says that the app writes files of `kinds` until the returned guard is dropped.
pub fn own_write(kinds: &'static [Kind]) -> OwnWrite {
    let mut own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    for kind in kinds {
        own[*kind as usize].running += 1;
    }
    OwnWrite(kinds)
}

impl Drop for OwnWrite {
    fn drop(&mut self) {
        let until = Instant::now() + GRACE;
        let mut own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
        for kind in self.0 {
            let own = &mut own[*kind as usize];
            own.running -= 1;
            own.until = Some(until);
        }
    }
}

/// The kinds an own write covers at `now`, as a mask of [`Kind::bit`].
fn own_kinds(now: Instant) -> u8 {
    let own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    [Kind::Profiles, Kind::Previews, Kind::Pinned, Kind::File]
        .into_iter()
        .filter(|kind| {
            let own = own[*kind as usize];
            own.running > 0 || own.until.is_some_and(|until| now < until)
        })
        .fold(0, |mask, kind| mask | kind.bit())
}

/// The folders and the file to watch.
#[derive(Debug, Clone, Default)]
pub struct Targets {
    /// The profile folder.
    pub profiles: Option<PathBuf>,
    /// The preview cache folder.
    pub previews: Option<PathBuf>,
    /// The pinned folders.
    pub pinned: Vec<PathBuf>,
    /// The open file.
    pub file: Option<PathBuf>,
}

/// A watched path: as the app knows it, and resolved as the OS reports events for it.
#[derive(Debug, Clone)]
struct Place {
    given: PathBuf,
    real: PathBuf,
}

impl Place {
    /// `given` resolved; a missing file is resolved through its folder.
    fn new(given: PathBuf) -> Option<Self> {
        let real = fs::canonicalize(&given)
            .or_else(|_| {
                let name = given.file_name().ok_or(io::ErrorKind::NotFound)?;
                fs::canonicalize(given.parent().ok_or(io::ErrorKind::NotFound)?)
                    .map(|parent| parent.join(name))
            })
            .ok()?;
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
}

impl Places {
    fn new(targets: Targets) -> Self {
        Self {
            profiles: targets.profiles.and_then(Place::new),
            previews: targets.previews.and_then(Place::new),
            pinned: targets.pinned.into_iter().filter_map(Place::new).collect(),
            file: targets.file.and_then(Place::new),
        }
    }

    /// The paths to hand to the OS: a path inside a folder watched with its subfolders is
    /// left out, and the open file is watched through its folder, since editors save by
    /// replacing the file.
    fn watch_list(&self) -> Vec<(PathBuf, RecursiveMode)> {
        let mut list: Vec<(PathBuf, RecursiveMode)> = Vec::new();
        let profiles = self.profiles.iter().map(|place| place.real.clone());
        let file_dir = self
            .file
            .iter()
            .filter_map(|place| place.real.parent().map(Path::to_path_buf));
        for path in profiles.chain(file_dir) {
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
        let mut kept: Vec<(PathBuf, RecursiveMode)> = Vec::new();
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

/// The changes the event `paths` make to `places`. Each path comes with the kinds the
/// app's own writes covered when it came ([`own_kinds`]), which it does not change.
fn classify(places: &Places, paths: &[(PathBuf, u8)]) -> Changes {
    let mut changes = Changes::default();
    let mut ids = BTreeSet::new();
    let (mut all_profiles, mut any_profile) = (false, false);
    let mut previews = BTreeSet::new();
    let (mut all_previews, mut any_preview) = (false, false);
    let mut folders = BTreeSet::new();
    let mut dirs = BTreeSet::new();
    for (path, own) in paths {
        let mine = |kind: Kind| own & kind.bit() != 0;
        if let Some(place) = places.profiles.as_ref().filter(|_| !mine(Kind::Profiles)) {
            if path.parent() == Some(&place.real) {
                if let Some(id) = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(package_id)
                {
                    ids.insert(id.to_owned());
                    any_profile = true;
                }
            } else if place.real.starts_with(path) {
                all_profiles = true;
                any_profile = true;
            }
        }
        if let Some(place) = places.previews.as_ref().filter(|_| !mine(Kind::Previews)) {
            match path.strip_prefix(&place.real) {
                Ok(rel) if hidden(rel) => {}
                Ok(rel) => {
                    let parts: Vec<&str> = rel.iter().filter_map(|part| part.to_str()).collect();
                    let change = |id: &str, lang: Option<&&str>| PreviewChange {
                        id: id.to_owned(),
                        lang: lang.map(|lang| (*lang).to_owned()),
                    };
                    match parts.as_slice() {
                        [] => all_previews = true,
                        [id, "theme", rest @ ..] => _ = previews.insert(change(id, rest.first())),
                        [id, rest @ ..] => _ = previews.insert(change(id, rest.first())),
                    }
                    any_preview = true;
                }
                Err(_) if place.real.starts_with(path) => {
                    all_previews = true;
                    any_preview = true;
                }
                Err(_) => {}
            }
        }
        if !mine(Kind::Pinned) {
            for place in &places.pinned {
                let Ok(rel) = path.strip_prefix(&place.real) else {
                    continue;
                };
                if hidden(rel) {
                    continue;
                }
                folders.insert(place.given.clone());
                dirs.insert(place.given_path(rel.parent().unwrap_or(Path::new(""))));
            }
        }
        if let Some(place) = places.file.as_ref().filter(|_| !mine(Kind::File))
            && *path == place.real
        {
            changes.file = Some(FileChanged {
                path: place.given.clone(),
                exists: place.given.exists(),
            });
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

/// A message to the watch thread.
enum Msg {
    /// An OS file event.
    Event(notify::Result<notify::Event>),
    /// Read the targets again, e.g. after the pinned folders changed.
    Retarget,
    /// Watch this open file instead, or none.
    File(Option<PathBuf>),
    /// Stop watching until the next [`Msg::Retarget`], then answer.
    Pause(Sender<()>),
    /// End the thread.
    Stop,
}

/// The watch thread, which ends when this is dropped.
pub struct Watcher {
    tx: Sender<Msg>,
}

impl Watcher {
    /// Starts watching what `targets` names (read again on each [`Watcher::retarget`]), and
    /// hands each batch of changes to `emit`.
    pub fn start(
        targets: impl Fn() -> Targets + Send + 'static,
        emit: impl Fn(Changes) + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let events = tx.clone();
        thread::Builder::new()
            .name("formwork-watch".into())
            .spawn(move || run(&rx, &events, &targets, &emit))?;
        Ok(Self { tx })
    }

    /// Reads the targets again and watches them.
    pub fn retarget(&self) {
        let _ = self.tx.send(Msg::Retarget);
    }

    /// Watches the open file `file` instead of the previous one; `None` for none.
    pub fn watch_file(&self, file: Option<PathBuf>) {
        let _ = self.tx.send(Msg::File(file));
    }

    /// Stops watching, so that no folder is held open, e.g. before a folder moves; waits
    /// at most a second. [`Watcher::retarget`] starts again.
    pub fn pause(&self) {
        let (done, wait) = mpsc::channel();
        if self.tx.send(Msg::Pause(done)).is_ok() {
            let _ = wait.recv_timeout(Duration::from_secs(1));
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
    }
}

/// What the watch thread keeps.
struct Watch<'a> {
    targets: &'a dyn Fn() -> Targets,
    events: &'a Sender<Msg>,
    file: Option<PathBuf>,
    places: Places,
    os: Option<RecommendedWatcher>,
}

impl Watch<'_> {
    /// Reads the targets and hands them to the OS, replacing the previous watch.
    fn start(&mut self) {
        self.os = None;
        let mut targets = (self.targets)();
        targets.file = self.file.clone();
        self.places = Places::new(targets);
        let events = self.events.clone();
        let Ok(mut os) = notify::recommended_watcher(move |event| {
            let _ = events.send(Msg::Event(event));
        }) else {
            return;
        };
        let mut paths = os.paths_mut();
        for (path, mode) in self.places.watch_list() {
            // A folder that cannot be watched relies on the reading on focus.
            let _ = paths.add(&path, mode);
        }
        if paths.commit().is_ok() {
            self.os = Some(os);
        }
    }

    /// Handles `msg`; its event paths join `pending`. Returns `false` to end the thread.
    fn handle(&mut self, msg: Msg, pending: &mut Vec<(PathBuf, u8)>) -> bool {
        match msg {
            Msg::Event(Ok(event)) if changes_files(&event.kind) => {
                let own = own_kinds(Instant::now());
                pending.extend(event.paths.into_iter().map(|path| (path, own)));
            }
            Msg::Event(_) => {}
            Msg::Retarget => self.start(),
            Msg::File(file) => {
                self.file = file;
                self.start();
            }
            Msg::Pause(done) => {
                self.os = None;
                let _ = done.send(());
            }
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
    targets: &dyn Fn() -> Targets,
    emit: &dyn Fn(Changes),
) {
    let mut watch = Watch {
        targets,
        events,
        file: None,
        places: Places::default(),
        os: None,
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
        let changes = classify(&watch.places, &pending);
        pending.clear();
        if !changes.is_empty() {
            emit(changes);
        }
    }
}

/// The app's watch, once started.
static APP: OnceLock<Watcher> = OnceLock::new();

/// Starts the app's watch of the Formwork folder `home` and its profile folder; each
/// change goes to the window as a Tauri event (see the module docs).
pub fn start<R: Runtime>(app: &AppHandle<R>, home: PathBuf, store: ProfileStore) {
    let app = app.clone();
    let watcher = Watcher::start(
        move || app_targets(&home, &store),
        move |changes| emit(&app, changes),
    );
    if let Ok(watcher) = watcher {
        let _ = APP.set(watcher);
    }
}

/// What the app watches: the profile folder when it answers (the default one is made
/// when missing), the preview cache (made when missing), and the pinned folders that
/// answer.
fn app_targets(home: &Path, store: &ProfileStore) -> Targets {
    let previews = home.join("cache").join("previews");
    let profiles = store.dir().ok().filter(|dir| {
        crate::pinned::answers(dir)
            || (*dir == default_profiles_dir(home) && fs::create_dir_all(dir).is_ok())
    });
    Targets {
        profiles,
        previews: fs::create_dir_all(&previews).is_ok().then_some(previews),
        pinned: crate::pinned::read(home)
            .into_iter()
            .map(|folder| folder.path)
            .filter(|path| crate::pinned::answers(path))
            .collect(),
        file: None,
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
}

/// Reads the app's targets again, e.g. after the pinned folders or the profile folder
/// changed.
pub fn retarget() {
    if let Some(watcher) = APP.get() {
        watcher.retarget();
    }
}

/// Stops the app's watch until [`retarget`], so that no folder is held open while one
/// moves (Windows refuses to move a folder that is watched).
pub fn pause() {
    if let Some(watcher) = APP.get() {
        watcher.pause();
    }
}

/// Watches the file open on the work screen, whose changes come as `watch:file`; `None`
/// when none is open.
#[tauri::command]
pub fn watch_open_file(path: Option<PathBuf>) {
    if let Some(watcher) = APP.get() {
        watcher.watch_file(path);
    }
}

#[cfg(test)]
mod tests {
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
        }
    }

    #[test]
    fn events_map_to_the_changes_of_each_kind() {
        let root = Path::new("/home");
        let places = places(root);
        let paths = |list: &[&str]| -> Vec<(PathBuf, u8)> {
            list.iter().map(|path| (root.join(path), 0)).collect()
        };
        let changes = classify(
            &places,
            &paths(&[
                "profiles/corp.formwork-profile",
                "profiles/.corp.formwork-profile.tmp",
                "cache/previews/corp/fr/abc/1.png",
                "cache/previews/memo/theme/en/1.png",
                "specs/spec.md",
                "specs/2026/notes.md",
                "specs/.git/index",
                "specs/~$spec.docx",
            ]),
        );
        let ids = changes.profiles.expect("profiles").ids;
        assert_eq!(ids, ["corp"]);
        let lang = |id: &str, lang: &str| PreviewChange {
            id: id.into(),
            lang: Some(lang.into()),
        };
        let previews = changes.previews.expect("previews").previews;
        assert_eq!(previews, [lang("corp", "fr"), lang("memo", "en")]);
        let pinned = changes.pinned.expect("pinned");
        assert_eq!(pinned.folders, [root.join("specs")]);
        assert_eq!(pinned.dirs, [root.join("specs"), root.join("specs/2026")]);
        assert_eq!(changes.file.expect("file").path, root.join("specs/spec.md"));

        // The folder itself: every profile; an own write of the kind: nothing.
        let whole = classify(&places, &paths(&["profiles"]));
        assert_eq!(whole.profiles.expect("profiles").ids, Vec::<String>::new());
        let own = vec![(
            root.join("profiles/corp.formwork-profile"),
            Kind::Profiles.bit(),
        )];
        assert!(classify(&places, &own).is_empty());

        // The open file's folder is inside a pinned folder: one watch covers both.
        assert_eq!(
            places.watch_list(),
            [
                (root.join("profiles"), RecursiveMode::NonRecursive),
                (root.join("cache/previews"), RecursiveMode::Recursive),
                (root.join("specs"), RecursiveMode::Recursive),
            ]
        );
    }

    #[test]
    fn a_write_gives_one_debounced_event_and_an_own_write_none() {
        let dir = tempfile::tempdir().expect("temp dir");
        let profiles = dir.path().join("profiles");
        fs::create_dir(&profiles).expect("profile folder");
        let (tx, rx) = mpsc::channel();
        let targets = Targets {
            profiles: Some(profiles.clone()),
            ..Targets::default()
        };
        let _watcher = Watcher::start(
            move || targets.clone(),
            move |changes| {
                let _ = tx.send(changes);
            },
        )
        .expect("watch thread");
        // The OS starts watching in the background; forget what it reports meanwhile.
        while rx.recv_timeout(Duration::from_millis(500)).is_ok() {}

        let package = |id: &str| profiles.join(format!("{id}.formwork-profile"));
        fs::write(package("corp"), "1").expect("write");
        fs::write(package("corp"), "2").expect("write again");
        fs::write(package("memo"), "1").expect("write another");
        let changes = rx.recv_timeout(Duration::from_secs(5)).expect("one event");
        assert_eq!(changes.profiles.expect("profiles").ids, ["corp", "memo"]);
        assert!(rx.recv_timeout(QUIET * 3).is_err(), "a second event");

        {
            let _own = own_write(PROFILE_WRITE);
            fs::write(package("corp"), "3").expect("own write");
        }
        assert!(
            rx.recv_timeout(GRACE + QUIET * 3).is_err(),
            "an event for an own write"
        );
    }
}
