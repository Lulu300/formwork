//! Commands of the Settings screen on the app settings and the PDF engines.

use std::path::PathBuf;

use formwork_ops::{Language, ProfileStore};
use serde::Serialize;
use tauri::State;

use crate::commands::{CommandError, UiLanguage};
use crate::memory::blocking;
use crate::settings::{LoadedSettings, Settings, SettingsFile};

/// The app settings, with what loading them found.
#[tauri::command]
pub(crate) async fn settings(
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
) -> Result<LoadedSettings, CommandError> {
    let (file, store) = (file.inner().clone(), store.inner().clone());
    Ok(blocking(move || file.load(&store)).await)
}

/// Saves the app settings, replacing the file.
#[tauri::command]
pub(crate) async fn save_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    settings: Settings,
) -> Result<(), CommandError> {
    let (ui, file) = (ui.inner().clone(), file.inner().clone());
    blocking(move || {
        settings.apply_font_watch();
        ui.value(file.save(&settings))
    })
    .await
}

/// The font folders of this OS that the font watch always includes, for Settings.
#[tauri::command]
pub(crate) fn default_font_folders() -> Vec<PathBuf> {
    formwork_pdf::default_font_folders()
}

/// A PDF engine found on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct FoundEngine {
    /// `word`, `libreoffice` or `onlyoffice`.
    pub engine: &'static str,
    /// Its version, e.g. `16.89`, when its files tell it.
    pub version: Option<String>,
    /// What is wrong with it, in the UI language: ONLYOFFICE with a font file missing from
    /// its font list (PDF-16).
    pub warning: Option<String>,
}

/// The PDF engines found on this computer, and what to do when there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PdfEngines {
    /// The engines found with their versions, in the order `auto` tries them.
    pub found: Vec<FoundEngine>,
    /// With no engine found, how to install LibreOffice (`pdf.no-engine`), in the UI
    /// language.
    pub install_help: Option<String>,
}

impl PdfEngines {
    /// `found`, with the install help in `language` when it is empty.
    pub(super) fn new(found: Vec<FoundEngine>, language: Language) -> Self {
        let install_help = found
            .is_empty()
            .then(|| formwork_pdf::no_engine_help().render(language));
        Self {
            found,
            install_help,
        }
    }
}

/// The PDF engines found on this computer with their versions, in the order `auto` tries
/// them, and the install help when there is none. Looked up on each call, for "Redetect".
#[tauri::command]
pub(crate) async fn detect_pdf_engines(
    ui: State<'_, UiLanguage>,
) -> Result<PdfEngines, CommandError> {
    let language = ui.get();
    let found = blocking(move || {
        formwork_pdf::available()
            .into_iter()
            .map(|engine| FoundEngine {
                engine: engine.id(),
                version: formwork_pdf::version(engine),
                warning: formwork_pdf::engine_warning(engine).map(|text| text.render(language)),
            })
            .collect()
    })
    .await;
    Ok(PdfEngines::new(found, language))
}

/// Writes the settings in effect to `out`. An existing file is replaced only with `force`.
#[tauri::command]
pub(crate) async fn export_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
    out: PathBuf,
    force: Option<bool>,
) -> Result<(), CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    blocking(move || ui.value(file.export(&store, &out, force.unwrap_or(false)))).await
}

/// Replaces the settings with those of an exported file; its folders that do not exist
/// here are kept and named.
#[tauri::command]
pub(crate) async fn import_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
    from: PathBuf,
) -> Result<LoadedSettings, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    blocking(move || ui.value(file.import(&store, &from))).await
}

/// Puts every setting back to its default; the profiles, the profile folder and the
/// history stay.
#[tauri::command]
pub(crate) async fn reset_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
) -> Result<LoadedSettings, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    blocking(move || ui.value(file.reset(&store))).await
}
