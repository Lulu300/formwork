//! Live changes (SPEC §14, "Live changes"): the app follows what the CLI, the MCP server
//! or another window writes, without polling. One thread waits on the OS file events
//! (`notify`: FSEvents, inotify, ReadDirectoryChangesW) of the profile folder, the preview
//! cache, the pinned folders, the open file and `config.json`, and sleeps while nothing
//! changes. Once no new event came for [`QUIET`](thread::QUIET), it emits one Tauri event per kind of
//! change.
//!
//! The app's own writes ([`own_write`]) name what they write ([`Writes`]): profile ids,
//! preview variants, files. Events for those names are dropped while the write runs and for
//! [`GRACE`](own::GRACE) after, since the window already reloads after them; events for other names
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
//! - `watch:profiles` ([`PROFILES_EVENT`], [`ProfilesChanged`](changes::ProfilesChanged)): `{ "ids": ["corp"] }`,
//!   the profiles whose package was added, changed or removed. Empty when the whole folder
//!   may have changed, or the profile folder moved: read every profile again.
//! - `watch:previews` ([`PREVIEWS_EVENT`], [`PreviewsChanged`](changes::PreviewsChanged)):
//!   `{ "previews": [{ "id": "corp", "lang": "fr" }] }`, the variants whose cached preview
//!   images changed (Word or theme pages); `lang` is `null` for every language of the
//!   profile. Empty when the whole cache may have changed.
//! - `watch:pinned` ([`PINNED_EVENT`], [`PinnedChanged`](changes::PinnedChanged)):
//!   `{ "folders": ["/Users/me/Specs"], "dirs": ["/Users/me/Specs/2026"] }`, the pinned
//!   folders where something changed and the folders under them whose listing changed.
//!   `dirs` is empty when more than [`MAX_DIRS`](changes::MAX_DIRS) changed: read every level again. Hidden
//!   files and folders and Word lock files (`~$name.docx`) do not count.
//! - `watch:file` ([`FILE_EVENT`], [`FileChanged`](changes::FileChanged)): `{ "path": "/Users/me/spec.md",
//!   "exists": true }`, the open file was written, replaced or removed.
//! - `watch:resumed` ([`RESUMED_EVENT`], no payload): the watch started again after it
//!   stopped (Windows, the window shown again): read everything again, as on focus. A change
//!   of the open file meanwhile comes as `watch:file` too.
//!
//! A folder that cannot be read when the watch starts (a network share that does not
//! answer, a profile folder that is gone) is not watched; the window reads it again when
//! it gets the focus, and the watch takes it on a focus once it answers, e.g. a drive
//! plugged in again. Network shares give no events for changes made by other computers.

mod changes;
mod own;
mod places;
#[cfg(test)]
mod tests;
mod thread;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use formwork_core::home::{CONFIG_FILE, default_profiles_dir};
use formwork_ops::ProfileStore;
use tauri::{AppHandle, Emitter, Runtime};

use changes::{Changes, FILE_EVENT, PINNED_EVENT, PREVIEWS_EVENT, PROFILES_EVENT, RESUMED_EVENT};
pub(crate) use own::{Writes, own_write};
use places::Targets;
use thread::Watcher;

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
