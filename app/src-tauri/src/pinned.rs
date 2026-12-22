//! Pinned folders (SPEC §14, V3 D20): `pinned.json` next to `settings.json`, the folder
//! listings of the home page and the state of each file against the history. Only the app
//! reads them.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use formwork_ops::{DocumentSummary, Error, message};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::open::OpenablePaths;
use crate::commands::{CommandError, UiLanguage};
use crate::history::{self, FileState, Recent, Status};
use crate::json_file;
use crate::memory::blocking;
use crate::settings::SettingsFile;

/// How long a folder may take to answer before it counts as unreachable, e.g. a NAS that
/// is not connected.
const READ_TIMEOUT: Duration = Duration::from_secs(4);

/// A folder pinned to the home page, with its own profile and output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PinnedFolder {
    /// The folder.
    pub path: PathBuf,
    /// The profile its files take when they name none; `None` for the default profile.
    #[serde(default)]
    pub profile: Option<FolderProfile>,
    /// Where the files converted from it go.
    #[serde(default)]
    pub output: FolderOutput,
}

/// The profile of a pinned folder, and the language of its variant; or a built-in theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FolderProfile {
    /// The profile id, or with `theme` the id of a built-in theme.
    pub id: String,
    /// `None`: the document's language, else the profile's default.
    #[serde(default)]
    pub lang: Option<String>,
    /// `id` names a built-in theme, which converts instead of a profile (V4-D12).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub theme: bool,
}

/// Where the files converted from a pinned folder go.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FolderOutput {
    /// Next to the original file.
    #[default]
    Beside,
    /// The output folder of the settings.
    General,
    /// Another folder.
    Folder {
        /// The folder the files go to.
        path: PathBuf,
    },
}

/// Whether a folder can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Access {
    /// It can be read.
    Available,
    /// Missing, or too slow to answer, e.g. an unplugged disk or a NAS that is not connected.
    Unreachable,
    /// The system refused, e.g. the user declined the macOS prompt for Documents.
    Denied,
}

/// A pinned folder as the folder column shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct FolderState {
    /// The pinned folder.
    pub path: PathBuf,
    /// Whether it can be read.
    pub access: Access,
    /// The `.md` and `.docx` files at its top level.
    pub files: usize,
    /// The files under it modified since their last conversion.
    pub modified: usize,
}

/// One level of a pinned folder: its subfolders, then its files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Listing {
    /// Whether the folder could be read; `items` is empty when not.
    pub access: Access,
    /// Its subfolders, then its files.
    pub items: Vec<Item>,
}

/// A subfolder or a `.md` or `.docx` file of a listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Item {
    /// The file or folder name.
    pub name: String,
    /// Its full path.
    pub path: PathBuf,
    /// It is a folder.
    pub folder: bool,
    /// When the file was last modified, in milliseconds since the Unix epoch.
    pub modified: Option<u64>,
    /// The last conversion of the file in the history; `None` if never converted here.
    pub conversion: Option<Recent>,
    /// The file whose last conversion wrote this one, e.g. the Markdown of a DOCX.
    pub source: Option<PathBuf>,
}

/// The pinned folders file of the Formwork folder `home`.
fn path(home: &Path) -> PathBuf {
    home.join("pinned.json")
}

/// The pinned folders, in the order of the column. A missing or unreadable file pins none.
pub(crate) fn read(home: &Path) -> Vec<PinnedFolder> {
    json_file::read(&path(home)).unwrap_or_default()
}

/// Whether `dir` is a pinned folder or lies inside one. A path that steps up (`..`) never
/// does.
fn is_pinned(pinned: &[PinnedFolder], dir: &Path) -> bool {
    !dir.components().any(|part| part == Component::ParentDir)
        && pinned.iter().any(|folder| dir.starts_with(&folder.path))
}

/// A directory entry, read with its metadata.
#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    folder: bool,
    modified: Option<u64>,
    /// What the history compares a file with; `None` for a folder.
    state: Option<FileState>,
}

/// Whether the home page lists a file: a Markdown or Word file, not hidden and not a Word
/// lock file (`~$name.docx`).
fn is_listed(name: &str) -> bool {
    !name.starts_with('.')
        && !name.starts_with("~$")
        && formwork_ops::format_of(Path::new(name)).is_ok()
}

/// The folders of `dirs` that open within the timeout of the folder column, e.g. before
/// watching them (`watch`). They open at the same time, so unreachable ones cost one
/// timeout in all, and only open: no entry is read.
pub(crate) fn reachable(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let openings: Vec<_> = dirs.iter().map(|dir| begin(dir, open_only)).collect();
    let deadline = Instant::now() + READ_TIMEOUT;
    dirs.iter()
        .zip(openings)
        .filter(|(_, opening)| {
            let left = deadline.saturating_duration_since(Instant::now());
            wait(opening, left).is_ok()
        })
        .map(|(dir, _)| dir.clone())
        .collect()
}

/// What reading a folder gave: its entries, or why it cannot be read.
type Reading = Result<Vec<Entry>, Access>;

/// A folder reading in progress, shared by every call waiting for it.
#[derive(Default)]
struct Probe {
    reading: Mutex<Option<Reading>>,
    done: Condvar,
}

/// The folder readings still running, by folder and by the function that reads it (its
/// address), so that an opening never answers for a full reading. A folder that hangs (a
/// NAS that went away) keeps its one reading: later calls wait on it instead of starting
/// another thread.
static RUNNING: Mutex<BTreeMap<(PathBuf, usize), Arc<Probe>>> = Mutex::new(BTreeMap::new());

/// The entries of `dir`, read on another thread: a folder that does not answer within
/// `timeout` is unreachable, and its reading goes on in the background.
fn read_entries(dir: &Path, timeout: Duration) -> Reading {
    probe(dir, timeout, read_now)
}

/// Reads `dir` with `read` on another thread, or joins the reading of `dir` still running,
/// and waits for it at most `timeout`.
fn probe(dir: &Path, timeout: Duration, read: fn(&Path) -> io::Result<Vec<Entry>>) -> Reading {
    wait(&begin(dir, read), timeout)
}

/// The reading of `dir`: the one still running, else a new one on its own thread.
fn begin(dir: &Path, read: fn(&Path) -> io::Result<Vec<Entry>>) -> Arc<Probe> {
    let key = (dir.to_path_buf(), read as usize);
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    match running.get(&key) {
        Some(probe) => Arc::clone(probe),
        None => {
            let probe = Arc::new(Probe::default());
            running.insert(key, Arc::clone(&probe));
            start(dir.to_path_buf(), Arc::clone(&probe), read);
            probe
        }
    }
}

/// What `probe` read, waiting at most `timeout` for it.
fn wait(probe: &Probe, timeout: Duration) -> Reading {
    let reading = probe.reading.lock().unwrap_or_else(PoisonError::into_inner);
    let (reading, _) = probe
        .done
        .wait_timeout_while(reading, timeout, |reading| reading.is_none())
        .unwrap_or_else(PoisonError::into_inner);
    reading.clone().unwrap_or(Err(Access::Unreachable))
}

/// Runs the reading of `probe` on its own thread, then wakes its callers and forgets it.
fn start(dir: PathBuf, probe: Arc<Probe>, read: fn(&Path) -> io::Result<Vec<Entry>>) {
    let key = (dir.clone(), read as usize);
    thread::spawn(move || {
        let reading = read(&dir).map_err(|error| match error.kind() {
            io::ErrorKind::PermissionDenied => Access::Denied,
            _ => Access::Unreachable,
        });
        // Forget the reading before publishing it: a caller that finds it in `RUNNING` then
        // always gets one still to come, never one already published (and stale by the time
        // it is used). A caller that already holds the probe still receives the reading.
        {
            let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
            if running
                .get(&key)
                .is_some_and(|known| Arc::ptr_eq(known, &probe))
            {
                running.remove(&key);
            }
        }
        *probe.reading.lock().unwrap_or_else(PoisonError::into_inner) = Some(reading);
        probe.done.notify_all();
    });
}

/// Opens `dir` and reads nothing: enough to tell that it answers.
fn open_only(dir: &Path) -> io::Result<Vec<Entry>> {
    fs::read_dir(dir).map(|_| Vec::new())
}

fn read_now(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        let path = item.path();
        // Follows links, so a linked folder or file shows like the others.
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        let folder = metadata.is_dir();
        if (folder && name.starts_with('.')) || (!folder && !is_listed(&name)) {
            continue;
        }
        let state = FileState::from_metadata(&metadata);
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX));
        entries.push(Entry {
            name,
            path,
            folder,
            modified,
            state,
        });
    }
    Ok(entries)
}

/// One level of `dir`: subfolders first, then files, each by name ignoring case, with the
/// last conversion of each file from `entries` (the history).
pub(crate) fn list(dir: &Path, entries: &[history::Entry], timeout: Duration) -> Listing {
    let found = match read_entries(dir, timeout) {
        Ok(found) => found,
        Err(access) => {
            return Listing {
                access,
                items: Vec::new(),
            };
        }
    };
    let latest = history::latest_by_input(entries);
    let last: HashMap<&Path, &history::Entry> = latest
        .iter()
        .map(|conversion| (conversion.input.as_path(), *conversion))
        .collect();
    // The file each written file comes from, so an output does not look never converted.
    // `latest` is newest first: the first input to name an output is the latest writer.
    let mut sources: BTreeMap<&Path, &Path> = BTreeMap::new();
    for conversion in &latest {
        for written in [Some(&conversion.output), conversion.pdf.as_ref()]
            .into_iter()
            .flatten()
        {
            sources
                .entry(written.as_path())
                .or_insert(conversion.input.as_path());
        }
    }
    let mut items: Vec<Item> = found
        .into_iter()
        .map(|entry| Item {
            conversion: last
                .get(entry.path.as_path())
                .map(|conversion| Recent::from((*conversion).clone())),
            source: sources
                .get(entry.path.as_path())
                .map(|input| input.to_path_buf()),
            name: entry.name,
            path: entry.path,
            folder: entry.folder,
            modified: entry.modified,
        })
        .collect();
    items.sort_by_cached_key(|item| (!item.folder, item.name.to_lowercase()));
    Listing {
        access: Access::Available,
        items,
    }
}

/// The state of a pinned folder whose reading is `reading`: whether it can be read, its
/// files at the top level, and the files under it that the history says changed since
/// their conversion (`latest` is [`history::latest_by_input`]). The files at its top level
/// are compared with what the reading found; a deeper file is read from the disk only
/// until `deadline`, so a slow subfolder does not stall the page.
fn state(
    folder: &Path,
    reading: Reading,
    latest: &[&history::Entry],
    deadline: Instant,
) -> FolderState {
    let (access, found) = match reading {
        Ok(found) => (Access::Available, found),
        Err(access) => (access, Vec::new()),
    };
    let files = found.iter().filter(|entry| !entry.folder).count();
    let modified = if access == Access::Available {
        let top: HashMap<&Path, Option<FileState>> = found
            .iter()
            .map(|entry| (entry.path.as_path(), entry.state))
            .collect();
        latest
            .iter()
            .filter(|entry| entry.input.starts_with(folder))
            .filter(|entry| match top.get(entry.input.as_path()) {
                Some(state) => entry.status_of(*state) == Status::Modified,
                None => Instant::now() < deadline && entry.status() == Status::Modified,
            })
            .count()
    } else {
        0
    };
    FolderState {
        path: folder.to_path_buf(),
        access,
        files,
        modified,
    }
}

/// The pinned folders, in the order of the column.
#[tauri::command]
pub(crate) async fn pinned_folders(
    file: State<'_, SettingsFile>,
) -> Result<Vec<PinnedFolder>, CommandError> {
    let file = file.inner().clone();
    Ok(blocking(move || read(file.home())).await)
}

/// Replaces the pinned folders, e.g. after pinning, editing or removing one.
#[tauri::command]
pub(crate) async fn save_pinned_folders(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    folders: Vec<PinnedFolder>,
) -> Result<(), CommandError> {
    let (ui, file) = (ui.inner().clone(), file.inner().clone());
    blocking(move || {
        ui.value(json_file::write(&path(file.home()), &folders))?;
        crate::watch::retarget();
        Ok(())
    })
    .await
}

/// The state of each pinned folder, for the badges of the folder column. The folders are
/// read at the same time, so unreachable ones cost one timeout in all.
#[tauri::command]
pub(crate) async fn pinned_states(
    file: State<'_, SettingsFile>,
) -> Result<Vec<FolderState>, CommandError> {
    let file = file.inner().clone();
    Ok(blocking(move || {
        let entries = history::read(file.home());
        states(
            &read(file.home()),
            &history::latest_by_input(&entries),
            READ_TIMEOUT,
        )
    })
    .await)
}

/// The state of each of `folders`: one reading thread per folder, all started before the
/// first wait, which share the one `timeout`. `latest` is [`history::latest_by_input`].
fn states(
    folders: &[PinnedFolder],
    latest: &[&history::Entry],
    timeout: Duration,
) -> Vec<FolderState> {
    let readings: Vec<_> = folders
        .iter()
        .map(|folder| begin(&folder.path, read_now))
        .collect();
    let deadline = Instant::now() + timeout;
    folders
        .iter()
        .zip(readings)
        .map(|(folder, reading)| {
            let left = deadline.saturating_duration_since(Instant::now());
            state(&folder.path, wait(&reading, left), latest, deadline)
        })
        .collect()
}

/// What the home page shows, read at once when the window gets the focus.
#[derive(Debug, Serialize)]
pub(crate) struct HomeSnapshot {
    /// [`history::recent_files`].
    recents: Vec<Recent>,
    /// [`history::most_used_profiles`].
    uses: Vec<history::ProfileUse>,
    /// [`pinned_folders`].
    folders: Vec<PinnedFolder>,
    /// [`pinned_states`].
    states: Vec<FolderState>,
}

/// The recent files, the most used profiles, the pinned folders and their states, from one
/// read of `history.json` and `pinned.json`: the same data as the four commands apart.
#[tauri::command]
pub(crate) async fn home_snapshot(
    file: State<'_, SettingsFile>,
    openable: State<'_, OpenablePaths>,
    limit: usize,
) -> Result<HomeSnapshot, CommandError> {
    let (file, openable) = (file.inner().clone(), openable.inner().clone());
    Ok(blocking(move || {
        let entries = history::read(file.home());
        let folders = read(file.home());
        let latest = history::latest_by_input(&entries);
        HomeSnapshot {
            recents: history::shown_recents(&openable, &entries, &latest, limit),
            uses: history::profile_uses(&entries),
            states: states(&folders, &latest, READ_TIMEOUT),
            folders,
        }
    })
    .await)
}

/// One level of a pinned folder or of a folder inside one. Its files can then be opened.
#[tauri::command]
pub(crate) async fn list_folder(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    openable: State<'_, OpenablePaths>,
    dir: PathBuf,
) -> Result<Listing, CommandError> {
    let (ui, file, openable) = (
        ui.inner().clone(),
        file.inner().clone(),
        openable.inner().clone(),
    );
    blocking(move || {
        if !is_pinned(&read(file.home()), &dir) {
            return ui.value(Err(Error::Usage(message::usage_not_openable(
                dir.display(),
            ))));
        }
        let entries = history::read(file.home());
        let listing = list(&dir, &entries, READ_TIMEOUT);
        openable.allow_listed(
            listing
                .items
                .iter()
                .filter(|item| !item.folder)
                .map(|item| item.path.clone()),
        );
        Ok(listing)
    })
    .await
}

/// What a Markdown or Word file says about itself (title, author, date, profile,
/// language), for the file detail of the home page.
#[tauri::command]
pub(crate) async fn document_summary(
    ui: State<'_, UiLanguage>,
    path: PathBuf,
) -> Result<DocumentSummary, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || ui.value(formwork_ops::document_summary(&path))).await
}

/// Whether `path` is a folder, e.g. one dropped on the home page to pin it.
#[tauri::command]
pub(crate) async fn is_folder(path: PathBuf) -> bool {
    blocking(move || path.is_dir()).await
}

#[cfg(test)]
mod tests;
