//! Tauri commands: thin wrappers over `formwork-ops` and the OS opener.
//!
//! Slow commands run off the main thread (`async`) so the window stays responsive.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use formwork_ops::{
    ConvertRequest, Converted, Error, Form, Language, Output, Profile, ProfileStore, message,
};
use serde::Serialize;
use tauri::State;

use crate::settings::{LoadedSettings, Settings, SettingsFile};

/// A failed command, as the window receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    /// Readable explanation, in the UI language.
    pub message: String,
    /// What failed, so the window can ask before trying again.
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
    /// Any other failure: the window shows its message.
    Other,
}

impl CommandError {
    /// `error` with its message in `language`.
    fn new(error: &Error, language: Language) -> Self {
        let (kind, subject) = match error {
            Error::OutputExists(path) => {
                (ErrorKind::OutputExists, Some(path.display().to_string()))
            }
            Error::ProfileExists(id) => (ErrorKind::ProfileExists, Some(id.clone())),
            _ => (ErrorKind::Other, None),
        };
        Self {
            message: error.text().render(language),
            kind,
            subject,
        }
    }

    /// A file that the OS could not open or reveal, with its message in `language`.
    fn open(error: tauri_plugin_opener::Error, language: Language) -> Self {
        Self {
            message: message::error_open(error).render(language),
            kind: ErrorKind::Other,
            subject: None,
        }
    }
}

/// The UI language: the commands return their warnings and errors in it.
#[derive(Debug, Default)]
pub struct UiLanguage(Mutex<Language>);

impl UiLanguage {
    fn get(&self) -> Language {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `result` as the window receives it: its error in the UI language.
    fn value<T>(&self, result: Result<T, Error>) -> Result<T, CommandError> {
        result.map_err(|error| CommandError::new(&error, self.get()))
    }

    /// `result` as the window receives it: its warnings and error in the UI language.
    fn output<T>(&self, result: Result<Output<T>, Error>) -> Result<Output<T>, CommandError> {
        let output = self.value(result)?;
        Ok(output.in_language(self.get()))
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
        paths.extend(converted.pdf.iter().cloned());
        paths.extend(converted.review.iter().cloned());
        paths.extend(converted.images.iter().cloned());
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = paths;
    }

    /// Accepts the path of the last conversion; any other path is an [`Error::Usage`].
    fn check(&self, path: &Path) -> Result<(), Error> {
        let paths = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if paths.iter().any(|known| known == path) {
            return Ok(());
        }
        Err(Error::Usage(message::usage_not_openable(path.display())))
    }
}

/// The OS language as a BCP 47 tag (`fr-FR`), empty when unknown.
#[tauri::command]
pub fn locale() -> String {
    sys_locale::get_locale().unwrap_or_default()
}

/// Sets the language of the messages the commands return.
#[tauri::command]
pub fn set_language(ui: State<'_, UiLanguage>, language: Language) {
    *ui.0.lock().unwrap_or_else(PoisonError::into_inner) = language;
}

/// The installed profiles and the built-in `default`, sorted by id.
#[tauri::command(async)]
pub fn list_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
) -> Result<Output<Vec<Profile>>, CommandError> {
    ui.output(store.list())
}

/// Installs a `.formwork-profile` file and returns its profile. An installed profile with
/// the same id is replaced only with `force`.
#[tauri::command(async)]
pub fn import_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    file: PathBuf,
    force: Option<bool>,
) -> Result<Profile, CommandError> {
    ui.value(formwork_ops::import_profile(
        &store,
        &file,
        force.unwrap_or(false),
    ))
}

/// The metadata form of a Markdown file: `profile`, else the document's one.
#[tauri::command(async)]
pub fn form(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    input: PathBuf,
    profile: Option<String>,
) -> Result<Form, CommandError> {
    ui.value(formwork_ops::form(&store, &input, profile.as_deref()))
}

/// The profile the document names, installed or not; `None` when it names none.
#[tauri::command(async)]
pub fn document_profile(
    ui: State<'_, UiLanguage>,
    input: PathBuf,
) -> Result<Option<String>, CommandError> {
    ui.value(formwork_ops::document_profile(&input))
}

/// The files `convert` would write for `request`: the document, then the PDF.
#[tauri::command(async)]
pub fn output_paths(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    request: ConvertRequest,
) -> Result<Vec<PathBuf>, CommandError> {
    ui.value(formwork_ops::output_paths(&store, &request))
}

/// The PDF engines found on this computer (`word`, `libreoffice`), in the order `auto`
/// tries them. Looked up on each call, so a newly installed engine shows up.
#[tauri::command(async)]
pub fn pdf_engines() -> Vec<&'static str> {
    formwork_pdf::available()
        .into_iter()
        .map(formwork_pdf::Engine::id)
        .collect()
}

/// The app settings, with what loading them found.
#[tauri::command(async)]
pub fn settings(file: State<'_, SettingsFile>, store: State<'_, ProfileStore>) -> LoadedSettings {
    file.load(&store)
}

/// Saves the app settings, replacing the file.
#[tauri::command(async)]
pub fn save_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    settings: Settings,
) -> Result<(), CommandError> {
    ui.value(file.save(&settings))
}

/// Converts a file and writes the result.
#[tauri::command(async)]
pub fn convert(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    openable: State<'_, OpenablePaths>,
    request: ConvertRequest,
) -> Result<Output<Converted>, CommandError> {
    let converted = ui.output(formwork_ops::convert(&store, &request))?;
    openable.remember(request.input, &converted.value);
    Ok(converted)
}

/// Opens a file of the last conversion with its default app.
#[tauri::command]
pub fn open_path(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    path: PathBuf,
) -> Result<(), CommandError> {
    ui.value(openable.check(&path))?;
    tauri_plugin_opener::open_path(path, None::<&str>)
        .map_err(|error| CommandError::open(error, ui.get()))
}

/// Shows a file of the last conversion in the OS file manager.
#[tauri::command]
pub fn reveal_path(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    path: PathBuf,
) -> Result<(), CommandError> {
    ui.value(openable.check(&path))?;
    tauri_plugin_opener::reveal_item_in_dir(path)
        .map_err(|error| CommandError::open(error, ui.get()))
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
            review: Some("/work/a.review.md".into()),
            profile: "default".into(),
            input_updated: false,
            pdf: Some("/work/a.pdf".into()),
            pdf_engine: Some("libreoffice".into()),
        };
        openable.remember("/work/a.md".into(), &converted("/work/a.docx"));
        for path in [
            "/work/a.md",
            "/work/a.docx",
            "/work/a.pdf",
            "/work/a.review.md",
            "/work/img/one.png",
        ] {
            assert!(openable.check(Path::new(path)).is_ok(), "{path}");
        }
        assert!(openable.check(Path::new("/etc/passwd")).is_err());

        openable.remember("/work/b.md".into(), &converted("/work/b.docx"));
        assert!(openable.check(Path::new("/work/a.docx")).is_err());
    }
}
