//! Theme commands: what the Profiles tab calls for the theme part of a profile (SPEC §14,
//! "Appearance"): the catalog, a new theme profile and the edits of an installed one.

pub(crate) mod gallery;
pub(crate) mod render;
pub(crate) mod requests;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::PathBuf;

use formwork_core::theme::TocShow;
use formwork_ops::{
    BUILT_IN_THEMES, Error, FamilyInfo, Mapping, Output, ProfileFamily, ProfileStore, ThemeId,
    ThemeLook, ThemeSlot, WordRow, theme_words,
};
use serde::Serialize;
use tauri::State;

use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};
use crate::themes::render::{DRAFT_ID, scratch};

/// A built-in theme as the gallery shows it: its name and purpose in the UI language, and
/// the look each setting of a theme part takes when left unset.
#[derive(Debug, Serialize)]
pub(crate) struct CatalogTheme {
    id: &'static str,
    name: &'static str,
    purpose: &'static str,
    accent: &'static str,
    text_font: &'static str,
    headings_font: &'static str,
    code_font: &'static str,
    cover: bool,
    numbering: bool,
    toc: TocShow,
    toc_depth: u8,
}

/// The built-in themes, the default first, and the font families shipped with Formwork.
#[derive(Debug, Serialize)]
pub(crate) struct ThemeCatalog {
    themes: Vec<CatalogTheme>,
    /// Sorted by name: those the built-in themes use.
    fonts: Vec<&'static str>,
}

/// The built-in themes and the shipped font families, for the Appearance tab.
#[tauri::command]
pub(crate) fn theme_catalog(ui: State<'_, UiLanguage>) -> ThemeCatalog {
    let language = ui.get();
    let mut fonts = BTreeSet::new();
    let themes = BUILT_IN_THEMES
        .iter()
        .map(|theme| {
            let look = formwork_docx::theme::look::manifest(theme.id);
            fonts.extend([look.text_font, look.headings_font, look.code_font]);
            CatalogTheme {
                id: theme.id,
                name: theme.name(language),
                purpose: theme.purpose(language),
                accent: look.accent,
                text_font: look.text_font,
                headings_font: look.headings_font,
                code_font: look.code_font,
                cover: look.cover,
                numbering: look.numbering,
                toc: look.toc,
                toc_depth: look.toc_depth,
            }
        })
        .collect();
    ThemeCatalog {
        themes,
        fonts: fonts.into_iter().collect(),
    }
}

/// The font families installed on this computer, sorted by name: the font menus list them
/// after the shipped ones, scanned once per session ([`crate::fonts`]) and read again
/// once a font folder changes, or with `refresh`.
#[tauri::command]
pub(crate) async fn system_fonts(refresh: Option<bool>) -> Vec<String> {
    blocking(move || crate::fonts::families(refresh.unwrap_or(false))).await
}

/// The family a new theme profile would have (`profile new --theme`), not installed: the
/// editor of a new profile started from a theme edits it before its first save.
#[tauri::command]
pub(crate) async fn theme_profile_draft(
    ui: State<'_, UiLanguage>,
    base: ThemeId,
    langs: Vec<String>,
) -> Result<ProfileFamily, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || ui.value(draft_family(base, &langs))).await
}

/// [`theme_profile_draft`], made in a store of its own that is removed after.
fn draft_family(base: ThemeId, langs: &[String]) -> Result<ProfileFamily, Error> {
    let work = scratch()?;
    let store = ProfileStore::new(work.path());
    let look = ThemeLook::from(formwork_ops::Theme::from_base(base));
    let made = formwork_ops::new_theme_profile(
        &store,
        DRAFT_ID,
        "",
        look,
        &FamilyInfo::default(),
        langs,
        true,
    )?;
    Ok(made.value)
}

/// Installs a new profile started from a theme, as edited in the window: its theme record,
/// its languages and their fields. An installed profile with the same id is replaced only
/// with `force`. Returns the saved family with the warnings of the theme (SMP-04, SMP-16).
#[tauri::command]
pub(crate) async fn save_theme_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    family: serde_json::Value,
    force: Option<bool>,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let family = ui.value(crate::profiles::parsed_family(family))?;
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&family.id));
        ui.output(install_theme_profile(
            &store,
            family,
            force.unwrap_or(false),
        ))
    })
    .await
}

/// [`save_theme_profile`] in one write: the profile is made and edited in a store of its
/// own, then installed, so a failure leaves the user's profiles as they were.
fn install_theme_profile(
    store: &ProfileStore,
    family: ProfileFamily,
    force: bool,
) -> Result<Output<ProfileFamily>, Error> {
    let id = family.id.clone();
    if !force && store.is_installed(&id)? {
        return Err(Error::ProfileExists(id));
    }
    let info = FamilyInfo {
        organization: family.organization.clone(),
        kind: family.kind.clone(),
        lang: None,
    };
    let look = ThemeLook::from(family.theme.clone().unwrap_or_default());
    let langs: Vec<String> = family.variants.keys().cloned().collect();
    let work = scratch()?;
    let draft = ProfileStore::new(work.path());
    let made =
        formwork_ops::new_theme_profile(&draft, &id, &family.name, look, &info, &langs, true)?;
    let mut saved = formwork_ops::save_mapping(&draft, &id, Mapping::Family(family), None)?;
    store.install(&draft.load(&id)?)?;
    saved.warnings.splice(0..0, made.warnings);
    Ok(saved)
}

/// Adds a theme part that starts from the built-in theme `base` to an installed profile, or
/// gives its theme part that base. Saved at once.
#[tauri::command]
pub(crate) async fn set_theme(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    base: ThemeId,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::set_theme(&store, &id, Some(base), None))
    })
    .await
}

/// Removes the theme part of an installed profile, refused while a language has no Word
/// template. Saved at once.
#[tauri::command]
pub(crate) async fn remove_theme(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::remove_theme(&store, &id))
    })
    .await
}

/// Puts `file` into the theme part of an installed profile as its logo, custom Typst or
/// custom CSS; `None` removes it. Saved at once.
#[tauri::command]
pub(crate) async fn set_theme_file(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    slot: ThemeSlot,
    file: Option<PathBuf>,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::set_theme_file(
            &store,
            &id,
            slot,
            file.as_deref(),
        ))
    })
    .await
}

/// The built-in theme words of `lang`, each with its source: `built-in`, or `english` when the
/// language has none (SMP-19). The profile's own words are the editor's draft, not read here.
#[tauri::command]
pub(crate) fn built_in_words(lang: String) -> Vec<WordRow> {
    theme_words(None, Some(&lang))
}

/// Writes the theme part of an installed profile into `folder`, chosen in the folder
/// dialog: its record, its files and the starter custom Typst and CSS (theme API 1). An
/// existing file is not replaced. Returns the paths written.
#[tauri::command]
pub(crate) async fn export_theme(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    folder: PathBuf,
) -> Result<Vec<PathBuf>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::export_theme(&store, &id, &folder, false))).await
}

/// Adds the language `lang` without a Word template to an installed profile with a theme:
/// a copy of the variant `copy_from` without its Word settings. Saved at once.
#[tauri::command]
pub(crate) async fn add_theme_variant(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    copy_from: Option<String>,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::add_theme_variant(
            &store,
            &id,
            &lang,
            copy_from.as_deref(),
        ))
    })
    .await
}
