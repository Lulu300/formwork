//! Tauri commands: thin wrappers over `formwork-ops` and the OS opener.
//!
//! Slow commands run off the main thread (`async`) so the window stays responsive.

use std::path::PathBuf;

use formwork_ops::{ConvertRequest, Converted, Error, Form, Output, Profile, ProfileStore};
use serde::Serialize;
use tauri::State;

/// A failed command, as the window receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    /// Readable explanation, in English like the engine messages.
    pub message: String,
    /// What failed, so the window can ask or explain in its own language.
    pub kind: ErrorKind,
    /// The existing output file (`output_exists`) or profile id (`profile_exists`).
    pub subject: Option<String>,
}

/// The failures the window handles itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// The output file exists: the window asks before converting again with `force`.
    OutputExists,
    /// The profile is installed: the window asks before importing again with `force`.
    ProfileExists,
    /// The request cannot run as asked, e.g. the output is the input file.
    Usage,
    /// Any other failure.
    Other,
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let (kind, subject) = match &error {
            Error::OutputExists(path) => {
                (ErrorKind::OutputExists, Some(path.display().to_string()))
            }
            Error::ProfileExists(id) => (ErrorKind::ProfileExists, Some(id.clone())),
            Error::Usage(_) => (ErrorKind::Usage, None),
            _ => (ErrorKind::Other, None),
        };
        Self {
            message: error.to_string(),
            kind,
            subject,
        }
    }
}

impl From<tauri_plugin_opener::Error> for CommandError {
    fn from(error: tauri_plugin_opener::Error) -> Self {
        Self {
            message: error.to_string(),
            kind: ErrorKind::Other,
            subject: None,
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

/// Installs a `.formwork-profile` file and returns its profile. An installed profile with
/// the same id is replaced only with `force`.
#[tauri::command(async)]
pub fn import_profile(
    store: State<'_, ProfileStore>,
    file: PathBuf,
    force: Option<bool>,
) -> Result<Profile, CommandError> {
    Ok(formwork_ops::import_profile(
        &store,
        &file,
        force.unwrap_or(false),
    )?)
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

/// The path `convert` would write for `request`.
#[tauri::command(async)]
pub fn output_path(
    store: State<'_, ProfileStore>,
    request: ConvertRequest,
) -> Result<PathBuf, CommandError> {
    Ok(formwork_ops::output_path(&store, &request)?)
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
