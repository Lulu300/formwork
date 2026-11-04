//! Tauri commands: thin wrappers over `formwork-ops` and the OS opener.
//!
//! Slow commands run off the main thread (`async`) so the window stays responsive.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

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

/// The files of the last conversion: the only paths the window may open or reveal, so a
/// compromised webview cannot launch arbitrary files.
#[derive(Debug, Default)]
pub struct OpenablePaths(Mutex<Vec<PathBuf>>);

impl OpenablePaths {
    /// Replaces the openable files with the input and the outputs of a conversion.
    fn remember(&self, input: PathBuf, converted: &Converted) {
        let mut paths = vec![input, converted.output.clone()];
        paths.extend(converted.images.iter().cloned());
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = paths;
    }

    /// Accepts the path of the last conversion; any other path is a command error.
    fn check(&self, path: &Path) -> Result<(), CommandError> {
        let paths = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if paths.iter().any(|known| known == path) {
            return Ok(());
        }
        Err(CommandError {
            message: format!("{} is not a file of the last conversion", path.display()),
            kind: ErrorKind::Usage,
            subject: None,
        })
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
    openable: State<'_, OpenablePaths>,
    request: ConvertRequest,
) -> Result<Output<Converted>, CommandError> {
    let converted = formwork_ops::convert(&store, &request)?;
    openable.remember(request.input, &converted.value);
    Ok(converted)
}

/// Opens a file of the last conversion with its default app.
#[tauri::command]
pub fn open_path(openable: State<'_, OpenablePaths>, path: PathBuf) -> Result<(), CommandError> {
    openable.check(&path)?;
    Ok(tauri_plugin_opener::open_path(path, None::<&str>)?)
}

/// Shows a file of the last conversion in the OS file manager.
#[tauri::command]
pub fn reveal_path(openable: State<'_, OpenablePaths>, path: PathBuf) -> Result<(), CommandError> {
    openable.check(&path)?;
    Ok(tauri_plugin_opener::reveal_item_in_dir(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_files_of_the_last_conversion_are_openable() {
        let openable = OpenablePaths::default();
        assert!(openable.check(Path::new("/work/a.md")).is_err());

        let converted = |output: &str| Converted {
            output: output.into(),
            images: vec!["/work/img/one.png".into()],
            profile: "default".into(),
            input_updated: false,
        };
        openable.remember("/work/a.md".into(), &converted("/work/a.docx"));
        for path in ["/work/a.md", "/work/a.docx", "/work/img/one.png"] {
            assert!(openable.check(Path::new(path)).is_ok(), "{path}");
        }
        assert!(openable.check(Path::new("/etc/passwd")).is_err());

        openable.remember("/work/b.md".into(), &converted("/work/b.docx"));
        assert!(openable.check(Path::new("/work/a.docx")).is_err());
    }
}
