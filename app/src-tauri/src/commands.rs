//! Tauri commands: thin wrappers over `formwork-ops` and the OS opener.
//!
//! Slow commands run off the main thread (`async`) so the window stays responsive.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use formwork_ops::{
    ConvertRequest, Converted, Error, FamilyInfo, Form, Language, Output, Profile, ProfileFamily,
    ProfileStore, message,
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

/// The files the window may open or reveal, so a compromised webview cannot launch
/// arbitrary files: those of the last conversion, and the newest template written to open.
#[derive(Debug, Default)]
pub struct OpenablePaths(Mutex<Openable>);

/// What [`OpenablePaths`] holds.
#[derive(Debug, Default)]
struct Openable {
    conversion: Vec<PathBuf>,
    template: Option<PathBuf>,
}

impl OpenablePaths {
    /// Replaces the openable files of a conversion with its input and outputs; the template
    /// stays.
    fn remember(&self, input: PathBuf, converted: &Converted) {
        let mut paths = vec![input, converted.output.clone()];
        paths.extend(converted.pdf.iter().cloned());
        paths.extend(converted.review.iter().cloned());
        paths.extend(converted.images.iter().cloned());
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .conversion = paths;
    }

    /// Makes a written template the openable one, in place of the previous template.
    fn allow(&self, path: PathBuf) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .template = Some(path);
    }

    /// Accepts a file of the last conversion or the newest template; any other path is an
    /// [`Error::Usage`].
    fn check(&self, path: &Path) -> Result<(), Error> {
        let openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if openable
            .conversion
            .iter()
            .chain(&openable.template)
            .any(|known| known == path)
        {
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

/// The installed profiles and the built-in `default`, sorted by id, each as its default
/// language variant: the screens show and edit that one.
#[tauri::command(async)]
pub fn list_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
) -> Result<Output<Vec<Profile>>, CommandError> {
    let listed = ui.output(store.list())?;
    let profiles = listed
        .value
        .iter()
        .map(ProfileFamily::default_profile)
        .collect::<Result<_, _>>();
    Ok(Output {
        value: ui.value(profiles)?,
        warnings: listed.warnings,
    })
}

/// Installs a `.formwork-profile` file and returns its default variant. An installed
/// profile with the same id is replaced only with `force`.
#[tauri::command(async)]
pub fn import_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    file: PathBuf,
    force: Option<bool>,
) -> Result<Profile, CommandError> {
    // The window takes no warnings here yet (PRF-05 previews left out): WP-40.
    let family = ui.value(formwork_ops::import_profile(
        &store,
        &file,
        force.unwrap_or(false),
    ))?;
    ui.value(family.value.default_profile())
}

/// Whether a profile file is installed; the built-in `default` alone is not.
#[tauri::command(async)]
pub fn is_installed(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<bool, CommandError> {
    ui.value(store.is_installed(&id))
}

/// A readable profile id for a label, e.g. a profile name or a template file name.
#[tauri::command]
pub fn slug(text: String) -> String {
    formwork_ops::slug(&text)
}

/// Detects the fields, version table and body start of a template; the proposed profile
/// has an empty id, name and template.
#[tauri::command(async)]
pub fn inspect_template(
    ui: State<'_, UiLanguage>,
    file: PathBuf,
) -> Result<Output<Profile>, CommandError> {
    ui.output(formwork_ops::inspect_template(&file))
}

/// Installs a copy of the built-in `default` profile under a new id. An empty name is
/// the id, or `Default` for the built-in id. An installed profile with the same id is
/// replaced only with `force`.
#[tauri::command(async)]
pub fn new_blank_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    name: Option<String>,
    force: Option<bool>,
) -> Result<Profile, CommandError> {
    let name = formwork_ops::profile_name(&id, name.filter(|n| !n.trim().is_empty()), &id);
    let family = ui.value(formwork_ops::new_blank_profile(
        &store,
        &id,
        &name,
        force.unwrap_or(false),
    ))?;
    ui.value(family.default_profile())
}

/// Installs the profile the mapping screen edited after `inspect_template`, with the
/// template file it inspected, as a profile of one variant in the template's language. An
/// installed profile with the same id is replaced only with `force`. Returns the saved
/// profile and the warnings of installing the template.
#[tauri::command(async)]
pub fn save_new_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    profile: serde_json::Value,
    file: PathBuf,
    force: Option<bool>,
) -> Result<Output<Profile>, CommandError> {
    let profile = ui.value(edited_profile(profile))?;
    let saved = ui.output(formwork_ops::save_profile(
        &store,
        &file,
        profile,
        &FamilyInfo::default(),
        force.unwrap_or(false),
    ))?;
    Ok(Output {
        value: ui.value(saved.value.default_profile())?,
        warnings: saved.warnings,
    })
}

/// Saves the default variant the mapping screen edited, with the template it already has.
#[tauri::command(async)]
pub fn update_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    profile: serde_json::Value,
) -> Result<Profile, CommandError> {
    let profile = ui.value(edited_profile(profile))?;
    // The window takes no warnings here yet (PRF-05 previews left out): WP-40.
    ui.value(formwork_ops::update_profile(&store, profile, None))
        .map(|saved| saved.value)
}

/// Gives the default variant of an installed profile another template file and keeps its
/// mapping; fields whose place is gone become disabled. Returns the saved variant and the
/// warnings of inspecting and installing the new template.
#[tauri::command(async)]
pub fn replace_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    file: PathBuf,
) -> Result<Output<Profile>, CommandError> {
    let replaced = ui.output(formwork_ops::replace_template(
        &store, &id, None, &file, false,
    ))?;
    Ok(Output {
        value: ui.value(store.load(&id).and_then(|p| p.family.default_profile()))?,
        warnings: replaced.warnings,
    })
}

/// Writes an installed profile to a `.formwork-profile` file. An existing file is replaced
/// only with `force`.
#[tauri::command(async)]
pub fn export_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    out: PathBuf,
    force: Option<bool>,
) -> Result<(), CommandError> {
    // The window takes no warnings here yet (PRF-05 previews left out): WP-40.
    ui.value(formwork_ops::export_profile(
        &store,
        &id,
        &out,
        force.unwrap_or(false),
    ))
    .map(drop)
}

/// Writes the template of a profile to open it in Word, and allows the window to open that
/// file. An existing file is replaced only with `force`.
#[tauri::command(async)]
pub fn export_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    openable: State<'_, OpenablePaths>,
    id: String,
    out: PathBuf,
    force: Option<bool>,
) -> Result<(), CommandError> {
    ui.value(formwork_ops::export_template(
        &store,
        &id,
        &out,
        force.unwrap_or(false),
    ))?;
    openable.allow(out);
    Ok(())
}

/// Deletes an installed profile; removing `default` brings back the built-in one.
#[tauri::command(async)]
pub fn remove_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<(), CommandError> {
    ui.value(formwork_ops::remove_profile(&store, &id))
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

/// The profile the window sends: parsed here, so a bad target is an ops error in the UI
/// language. An empty name becomes the id (or `Default` for the built-in id).
fn edited_profile(value: serde_json::Value) -> Result<Profile, Error> {
    let mut profile: Profile =
        serde_json::from_value(value).map_err(|e| Error::Profile(e.to_string()))?;
    if profile.name.trim().is_empty() {
        profile.name = formwork_ops::profile_name(&profile.id, None, &profile.id);
    }
    Ok(profile)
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
            lang: "en".into(),
            input_updated: false,
            pdf: Some("/work/a.pdf".into()),
            pdf_engine: Some("libreoffice".into()),
            pdf_error: None,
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

    #[test]
    fn only_the_newest_written_template_is_openable_next_to_the_conversion_files() {
        let openable = OpenablePaths::default();
        openable.allow("/work/corp.docx".into());
        assert!(openable.check(Path::new("/work/corp.docx")).is_ok());
        assert!(openable.check(Path::new("/work/other.docx")).is_err());

        // A new template replaces the previous one; a conversion keeps the template.
        openable.allow("/work/memo.dotx".into());
        assert!(openable.check(Path::new("/work/corp.docx")).is_err());
        let converted = Converted {
            output: "/work/a.docx".into(),
            images: vec![],
            review: None,
            profile: "default".into(),
            lang: "en".into(),
            input_updated: false,
            pdf: None,
            pdf_engine: None,
            pdf_error: None,
        };
        openable.remember("/work/a.md".into(), &converted);
        assert!(openable.check(Path::new("/work/memo.dotx")).is_ok());
        assert!(openable.check(Path::new("/work/a.docx")).is_ok());
    }
}
