//! Commands that create, save, remove, export and import profiles and their languages.

use std::collections::BTreeMap;
use std::path::PathBuf;

use formwork_ops::{
    AddedVariant, BundleEntry, FamilyInfo, ImportChoice, ImportedProfile, Mapping, Output, Profile,
    ProfileFamily, ProfileStore,
};
use tauri::State;

use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};
use crate::profiles::{FormworkHome, parsed, parsed_family};

/// Installs a new profile started from the blank template and edited before its first
/// save, its variants in the languages the window chose, in one write: nothing is
/// installed when it fails. An empty name is the id, or `Default` for the built-in id. An
/// installed profile with the same id is replaced only with `force`.
#[tauri::command]
pub(crate) async fn save_blank_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    family: serde_json::Value,
    force: Option<bool>,
) -> Result<ProfileFamily, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let family = ui.value(parsed_family(family))?;
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&family.id));
        ui.value(formwork_ops::save_blank_profile(
            &store,
            family,
            force.unwrap_or(false),
        ))
    })
    .await
}

/// Installs a new profile: the variant edited after `inspect_template`, with the template
/// file it inspected, and the family data of `info` (its language detected from the
/// template when unset). An installed profile with the same id is replaced only with
/// `force`. Returns the saved family and the warnings of installing the template.
#[tauri::command]
pub(crate) async fn save_new_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    profile: serde_json::Value,
    file: PathBuf,
    info: Option<FamilyInfo>,
    force: Option<bool>,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let mut profile: Profile = ui.value(parsed(profile))?;
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&profile.id));
        if profile.name.trim().is_empty() {
            profile.name = formwork_ops::profile_name(&profile.id, None, &profile.id);
        }
        ui.output(formwork_ops::save_profile(
            &store,
            &file,
            profile,
            &info.unwrap_or_default(),
            force.unwrap_or(false),
        ))
    })
    .await
}

/// Saves an edited installed family: its data and the settings of each of its variants,
/// which keep their templates. An empty name becomes the id (`Default` for the built-in
/// id). Returns the saved family with the PRF-05 warnings of previews that cannot be read.
#[tauri::command]
pub(crate) async fn save_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    family: serde_json::Value,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let family = ui.value(parsed_family(family))?;
        let id = family.id.clone();
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::save_mapping(
            &store,
            &id,
            Mapping::Family(family),
            None,
        ))
    })
    .await
}

/// Adds the language `lang` to an installed profile: a copy of the variant `copy_from`
/// (else the default one), with the template `template` when given, and then the report
/// of what became of its fields (TPL-22, TPL-20).
#[tauri::command]
pub(crate) async fn add_variant(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    copy_from: Option<String>,
    template: Option<PathBuf>,
) -> Result<Output<AddedVariant>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::add_variant(
            &store,
            &id,
            &lang,
            copy_from.as_deref(),
            template.as_deref(),
        ))
    })
    .await
}

/// Removes a language from an installed profile; the last one cannot be removed.
#[tauri::command]
pub(crate) async fn remove_variant(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::remove_variant(&store, &id, &lang))
    })
    .await
}

/// Writes an installed profile to a `.formwork-profile` file. An existing file is replaced
/// only with `force`. The warnings name the previews left out (PRF-05).
#[tauri::command]
pub(crate) async fn export_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    out: PathBuf,
    force: Option<bool>,
) -> Result<Output<()>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        ui.output(formwork_ops::export_profile(
            &store,
            &id,
            &out,
            force.unwrap_or(false),
        ))
    })
    .await
}

/// Deletes an installed profile; removing `default` brings back the built-in one.
#[tauri::command]
pub(crate) async fn remove_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    id: String,
) -> Result<(), CommandError> {
    let (ui, store, home) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
    );
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.value(formwork_ops::remove_profile(&store, &id))?;
        // The previews of a profile are a convenience: they never fail the removal.
        crate::themes::gallery::prune_caches(&store, &home.0);
        Ok(())
    })
    .await
}

/// The profiles of a `.formwork-profiles` bundle or a `.formwork-profile` file, each new
/// or already installed, with both modification dates, and a warning for each package left
/// out.
#[tauri::command]
pub(crate) async fn read_bundle(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    file: PathBuf,
) -> Result<Output<Vec<BundleEntry>>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.output(formwork_ops::read_bundle(&store, &file))).await
}

/// Installs the profiles of a bundle or a single package; an installed id follows its
/// choice (replace, keep both, skip) and, without one, is left out.
#[tauri::command]
pub(crate) async fn import_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    file: PathBuf,
    choices: BTreeMap<String, ImportChoice>,
) -> Result<Output<Vec<ImportedProfile>>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::every_profile());
        ui.output(formwork_ops::import_profiles(&store, &file, &choices))
    })
    .await
}
