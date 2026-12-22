//! Commands that tell what a template holds: fields, places, links, layout and suggestions.

use std::path::PathBuf;

use formwork_ops::{
    LayoutReport, LinkQuery, Output, Profile, ProfilePlace, ProfileStore, PropertyLink,
};
use indexmap::IndexMap;
use tauri::State;

use crate::commands::open::OpenablePaths;
use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};
use crate::profiles::Fields;

/// Detects the fields, version table and body start of a template; the proposed profile
/// has an empty id, name and template. The window may then open the file in Word.
#[tauri::command]
pub(crate) async fn inspect_template(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    file: PathBuf,
) -> Result<Output<Profile>, CommandError> {
    let (ui, openable) = (ui.inner().clone(), openable.inner().clone());
    heavy(move || {
        let inspected = ui.output(formwork_ops::inspect_template(&file))?;
        openable.allow(file);
        Ok(inspected)
    })
    .await
}

/// The language a variant made from a template file gets, e.g. `fr`; `und` when the
/// template states none.
#[tauri::command]
pub(crate) async fn template_language(
    ui: State<'_, UiLanguage>,
    file: PathBuf,
) -> Result<String, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || ui.value(formwork_ops::template_language(&file))).await
}

/// The places of a template file that a field can target, each with the keys of `fields`
/// that write there: for a profile not installed yet.
#[tauri::command]
pub(crate) async fn template_places(
    ui: State<'_, UiLanguage>,
    file: PathBuf,
    fields: Fields,
) -> Result<Vec<ProfilePlace>, CommandError> {
    let ui = ui.inner().clone();
    heavy(move || {
        let places = ui.value(formwork_ops::template_places(&file))?;
        Ok(formwork_ops::places_used_by(places, &fields))
    })
    .await
}

/// The places of the template of a variant of an installed profile, each with the keys
/// of `fields`, the fields being edited, that write there.
#[tauri::command]
pub(crate) async fn profile_places(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    fields: Fields,
) -> Result<Vec<ProfilePlace>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let places = ui.value(formwork_ops::profile_places(&store, &id, Some(&lang)))?;
        let places = places.into_iter().map(|place| place.place).collect();
        Ok(formwork_ops::places_used_by(places, &fields))
    })
    .await
}

/// Whether each property `query` names can be linked to the places that show it in the
/// template of a variant of an installed profile, with the fields being edited, and the
/// TPL-40 reason when it cannot: the Fields tab shows it next to each property.
#[tauri::command]
pub(crate) async fn profile_links(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    query: LinkQuery,
) -> Result<Vec<PropertyLink>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::profile_links(&store, &id, Some(&lang), query))).await
}

/// [`profile_links`] for a template file: for a profile not installed yet.
#[tauri::command]
pub(crate) async fn template_links(
    ui: State<'_, UiLanguage>,
    file: PathBuf,
    query: LinkQuery,
) -> Result<Vec<PropertyLink>, CommandError> {
    let ui = ui.inner().clone();
    heavy(move || ui.value(formwork_ops::template_links(&file, query))).await
}

/// What the template of the variant `lang` of an installed profile already does for each
/// layout rule, as a conversion sees it: the editor's Layout tab shows it next to the rules.
#[tauri::command]
pub(crate) async fn template_layout(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<LayoutReport, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::template_layout(&store, &id, Some(&lang)))).await
}

/// The fields each variant's template suggests that no field uses yet, by language.
#[tauri::command]
pub(crate) async fn profile_suggestions(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<IndexMap<String, Fields>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::profile_suggestions(&store, &id))).await
}
