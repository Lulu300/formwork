//! Tauri commands: thin wrappers over `formwork-ops` and the OS opener.
//!
//! Slow commands run off the main thread (`async`) so the window stays responsive.

use std::io::ErrorKind;
use std::path::PathBuf;

use formwork_ops::{ConvertRequest, Converted, Error, Form, Output, Profile, ProfileStore};
use serde::Serialize;
use tauri::State;

/// A failed command, as the window receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    /// Readable explanation, in English like the engine messages.
    pub message: String,
    /// The output file exists: the window asks before converting again with `force`.
    pub already_exists: bool,
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let already_exists = matches!(&error, Error::Io(e) if e.kind() == ErrorKind::AlreadyExists);
        Self {
            message: error.to_string(),
            already_exists,
        }
    }
}

impl From<tauri_plugin_opener::Error> for CommandError {
    fn from(error: tauri_plugin_opener::Error) -> Self {
        Self {
            message: error.to_string(),
            already_exists: false,
        }
    }
}

/// The OS language as a BCP 47 tag (`fr-FR`), empty when unknown.
#[tauri::command]
pub fn locale() -> String {
    sys_locale::get_locale().unwrap_or_default()
}

/// The installed profiles and the built-in `default`, sorted by id.
#[tauri::command(async)]
pub fn list_profiles(store: State<'_, ProfileStore>) -> Result<Output<Vec<Profile>>, CommandError> {
    Ok(store.list()?)
}

/// Installs a `.formwork-profile` file and returns its profile.
#[tauri::command(async)]
pub fn import_profile(
    store: State<'_, ProfileStore>,
    file: PathBuf,
) -> Result<Profile, CommandError> {
    Ok(formwork_ops::import_profile(&store, &file)?)
}

/// The metadata form of a Markdown file: `profile`, else the document's one.
#[tauri::command(async)]
pub fn form(
    store: State<'_, ProfileStore>,
    input: PathBuf,
    profile: Option<String>,
) -> Result<Form, CommandError> {
    Ok(formwork_ops::form(&store, &input, profile.as_deref())?)
}

/// Converts a file and writes the result.
#[tauri::command(async)]
pub fn convert(
    store: State<'_, ProfileStore>,
    request: ConvertRequest,
) -> Result<Output<Converted>, CommandError> {
    Ok(formwork_ops::convert(&store, &request)?)
}

/// Opens a file with its default app.
#[tauri::command]
pub fn open_path(path: PathBuf) -> Result<(), CommandError> {
    Ok(tauri_plugin_opener::open_path(path, None::<&str>)?)
}

/// Shows a file in the OS file manager.
#[tauri::command]
pub fn reveal_path(path: PathBuf) -> Result<(), CommandError> {
    Ok(tauri_plugin_opener::reveal_item_in_dir(path)?)
}
