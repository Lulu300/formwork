//! The note after an update (SPEC §14, Updates): the first start of a newer version brings
//! the window to the front, and the window says which version now runs and what is new
//! since the one that ran before.
//!
//! The version that ran last is kept in `app-state.json` in the Formwork folder, apart from
//! the settings: older versions rewrite `settings.json` without the keys they do not know,
//! and exporting, importing or resetting the settings must not bring the note back.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{Runtime, State, UserAttentionType, WebviewWindow};

use crate::json_file;

/// The app's own state in the Formwork folder: what it remembers between two starts,
/// which the user never sets.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct AppState {
    /// The version that ran last, e.g. `4.8.0`.
    last_version: Option<String>,
    /// What a newer version keeps there, written back as it was.
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

/// This start follows an update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct UpdateNote {
    /// The version now running.
    pub version: String,
    /// The version that ran before; `None` after 4.7.0, which did not record it.
    pub previous: Option<String>,
}

/// What 4.7.0, which recorded no version, leaves in the Formwork folder: its settings, the
/// profile folder setting, the history, the pinned folders and the profiles.
const FILES_OF_4_7: [&str; 5] = [
    "settings.json",
    "config.json",
    "history.json",
    "pinned.json",
    "profiles",
];

/// Whether the Formwork folder `home` holds what an earlier version left: an empty or
/// foreign folder, or none, is a first start. Read before anything writes there.
pub(crate) fn had_home(home: &Path) -> bool {
    FILES_OF_4_7.iter().any(|name| home.join(name).exists())
}

/// Whether this start follows an update: `current` is newer than `last`, the version that
/// ran last, or no version was recorded while the Formwork folder already held files of an
/// earlier version (`had_home`), which is an update from 4.7.0. A first install, the same
/// version and an older one have no note.
pub(crate) fn note(
    last: Option<&Version>,
    current: &Version,
    had_home: bool,
) -> Option<UpdateNote> {
    let updated = match last {
        Some(last) => current > last,
        None => had_home,
    };
    updated.then(|| UpdateNote {
        version: current.to_string(),
        previous: last.map(Version::to_string),
    })
}

/// The note of this start, kept until the window asks for it.
#[derive(Debug, Default)]
pub(crate) struct PendingNote(Mutex<Option<UpdateNote>>);

impl PendingNote {
    /// Reads the version that ran last in the Formwork folder `home`, records `current` in
    /// its place and keeps the note of this start. `had_home` tells whether the folder
    /// held files of an earlier version before the app started. Best effort: a state that
    /// cannot be written only shows the note again at the next start.
    pub(crate) fn at_start(home: &Path, current: &Version, had_home: bool) -> Self {
        let path = state_file(home);
        let mut state: AppState = json_file::read(&path).unwrap_or_default();
        let last = state
            .last_version
            .as_deref()
            .and_then(|text| Version::parse(text).ok());
        let note = note(last.as_ref(), current, had_home);
        state.last_version = Some(current.to_string());
        let _ = json_file::write(&path, &state);
        Self(Mutex::new(note))
    }
}

/// `app-state.json` in the Formwork folder `home`.
fn state_file(home: &Path) -> PathBuf {
    home.join("app-state.json")
}

/// The note of an update, once: the window asks at start and shows it. With a note, the
/// window comes to the front, on macOS with the app. A system that keeps the user in another
/// app (macOS may refuse to switch) shows that Formwork asks for attention: the Dock icon
/// bounces, the Windows taskbar button flashes.
#[tauri::command]
pub(crate) fn update_note<R: Runtime>(
    window: WebviewWindow<R>,
    pending: State<'_, PendingNote>,
) -> Option<UpdateNote> {
    let note = pending
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if note.is_some() {
        // Best effort: the note shows in any case.
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.request_user_attention(Some(UserAttentionType::Informational));
    }
    note
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).expect("version")
    }

    #[test]
    fn only_a_newer_version_or_an_update_from_4_7_has_a_note() {
        let current = version("4.8.0");
        let after = |last: &str| note(Some(&version(last)), &current, true);
        assert_eq!(
            after("4.7.1"),
            Some(UpdateNote {
                version: "4.8.0".into(),
                previous: Some("4.7.1".into()),
            })
        );
        assert!(after("4.8.0-dev.2").is_some());
        assert_eq!(after("4.8.0"), None, "the same version");
        assert_eq!(after("4.9.0"), None, "an older version");
        // 4.7.0 records no version: a Formwork folder already there means an update.
        assert_eq!(
            note(None, &current, true),
            Some(UpdateNote {
                version: "4.8.0".into(),
                previous: None,
            })
        );
        assert_eq!(note(None, &current, false), None, "a first install");
    }

    #[test]
    fn only_a_folder_with_files_of_4_7_had_a_home() {
        let parent = tempfile::tempdir().expect("temp dir");
        let home = parent.path().join("formwork");
        assert!(!had_home(&home), "no folder");
        std::fs::create_dir(&home).expect("folder");
        assert!(!had_home(&home), "an empty folder");
        std::fs::write(home.join("notes.txt"), "").expect("foreign file");
        assert!(!had_home(&home), "a foreign folder");
        std::fs::write(home.join("history.json"), "[]").expect("history");
        assert!(had_home(&home), "a 4.7.0 folder");
    }

    #[test]
    fn the_start_records_the_version_and_keeps_the_note_once() {
        let home = tempfile::tempdir().expect("temp dir");
        let start = |current: &str, had_home: bool| {
            let pending = PendingNote::at_start(home.path(), &version(current), had_home);
            pending.0.into_inner().expect("note")
        };
        assert_eq!(start("4.8.0", false), None, "a first install");
        assert_eq!(start("4.8.0", true), None, "the next start");
        let note = start("4.8.1", true).expect("an update");
        assert_eq!(note.previous.as_deref(), Some("4.8.0"));
        assert_eq!(start("4.8.1", true), None);
        // What a newer version keeps there stays.
        let file = state_file(home.path());
        std::fs::write(&file, r#"{"last_version":"4.8.1","later":1}"#).expect("write");
        assert_eq!(start("4.8.1", true), None);
        assert!(
            std::fs::read_to_string(&file)
                .expect("read")
                .contains("later")
        );
    }
}
