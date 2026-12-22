//! Commands on the profile folder as a whole: showing, moving, exporting and emptying it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use formwork_core::home::{Config, default_profiles_dir};
use formwork_ops::{Error, FolderChange, FolderMode, OnConflict, Output, ProfileStore};
use serde::Serialize;
use tauri::State;

use crate::FormworkHome;
use crate::commands::open::open_with_default_app;
use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};
use crate::settings::SettingsFile;

/// The profile folder, as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ProfilesFolder {
    /// The folder in use, or the one `config.json` names when it cannot be reached.
    pub dir: PathBuf,
    /// `FORMWORK_HOME` is set: the folder is shown, not changed.
    pub fixed: bool,
    /// Why the folder cannot be used, in the UI language.
    pub problem: Option<String>,
}

/// The profile folder in use, and whether it can be changed here.
#[tauri::command]
pub(crate) async fn profiles_folder(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
) -> Result<ProfilesFolder, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    Ok(blocking(move || profiles_folder_of(&ui, &file, &store)).await)
}

/// [`profiles_folder`] of these states.
fn profiles_folder_of(
    ui: &UiLanguage,
    file: &SettingsFile,
    store: &ProfileStore,
) -> ProfilesFolder {
    let fixed = std::env::var_os(formwork_ops::HOME_VARIABLE).is_some_and(|home| !home.is_empty());
    match store.dir() {
        Ok(dir) => ProfilesFolder {
            dir,
            fixed,
            problem: None,
        },
        Err(error) => {
            let home = file.home();
            let dir = Config::load(home)
                .ok()
                .and_then(|config| config.profiles_dir)
                .unwrap_or_else(|| default_profiles_dir(home));
            ProfilesFolder {
                dir,
                fixed,
                problem: Some(CommandError::new(&error, ui.get()).message),
            }
        }
    }
}

/// The ids of the profiles installed in `dir`, or in the profile folder in use when `None`.
#[tauri::command]
pub(crate) async fn installed_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    dir: Option<PathBuf>,
) -> Result<Vec<String>, CommandError> {
    let ui = ui.inner().clone();
    let store = dir.map_or_else(|| store.inner().clone(), ProfileStore::new);
    blocking(move || ui.value(store.list_ids())).await
}

/// Changes the profile folder to `dir` (`None`: the default one) and copies or moves the
/// current profiles there with `mode` (D12). When both folders hold a profile id, nothing
/// changes until `choices` says, for each such id, whether the current profile replaces
/// the other one or the new folder keeps its own.
#[tauri::command]
pub(crate) async fn change_profiles_dir(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
    dir: Option<PathBuf>,
    mode: FolderMode,
    choices: BTreeMap<String, OnConflict>,
) -> Result<Output<FolderChange>, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::every_profile());
        // Nothing holds the old folder open while it moves; the new one is watched after.
        crate::watch::pause();
        let changed = ui.output(formwork_ops::change_profiles_dir(
            file.home(),
            &store,
            dir.as_deref(),
            mode,
            &choices,
            OnConflict::Ask,
        ));
        crate::watch::retarget();
        changed
    })
    .await
}

/// Shows the profile folder in the OS file manager, creating it when missing.
#[tauri::command]
pub(crate) async fn open_profiles_dir(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
) -> Result<(), CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        let dir = ui.value(store.dir())?;
        ui.value(std::fs::create_dir_all(&dir).map_err(Error::from))?;
        open_with_default_app(&dir).map_err(|error| CommandError::open(error, ui.get()))
    })
    .await
}

/// Writes every installed profile to `out`, a bundle (D13). An existing file is replaced
/// only with `force`. Returns the ids written.
#[tauri::command]
pub(crate) async fn export_all_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    out: PathBuf,
    force: Option<bool>,
) -> Result<Output<Vec<String>>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        ui.output(formwork_ops::export_profiles(
            &store,
            None,
            &out,
            force.unwrap_or(false),
        ))
    })
    .await
}

/// Deletes every installed profile; the built-in `default` stays. Returns the ids deleted.
#[tauri::command]
pub(crate) async fn remove_all_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
) -> Result<Vec<String>, CommandError> {
    let (ui, store, home) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
    );
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::every_profile());
        let removed = ui.value(formwork_ops::remove_all_profiles(&store))?;
        // The previews of a profile are a convenience: they never fail the removal.
        crate::themes::gallery::prune_caches(&store, &home.0);
        Ok(removed)
    })
    .await
}
