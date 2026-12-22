//! Theme commands: what the Profiles tab calls for the theme part of a profile (SPEC §14,
//! V4-D12). Each one forwards to `formwork-ops`; the previews of a theme are compiled by
//! the `formwork` CLI installed with the app, so the app links neither Typst nor the
//! shipped fonts.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use formwork_core::family::FamilyPackage;
use formwork_core::theme::TocShow;
use formwork_ops::{
    BUILT_IN_THEMES, Cancel, Error, FamilyInfo, Mapping, Output, PREVIEW_PAGES, Preview,
    ProfileFamily, ProfileStore, ThemeId, ThemeLook, ThemeSlot, WordRow, theme_words,
};
use serde::Serialize;
use tauri::State;

use crate::commands::job::DiagramCli;
use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};
use crate::profiles::FormworkHome;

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

/// Renders the theme pages of the variant `lang` of `family`, the profile as edited, or
/// finds them in the cache: PNG images in the Formwork folder. A family not saved yet is
/// rendered from a copy, so the preview follows each edit before Save. A newer request for
/// the same profile and language, with another edit, stops this one.
#[tauri::command]
pub(crate) async fn theme_preview(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    cli: State<'_, DiagramCli>,
    requests: State<'_, ThemeRequests>,
    family: serde_json::Value,
    lang: String,
) -> Result<Output<crate::thumbnails::AppPreview<Preview>>, CommandError> {
    let (ui, store, home, cli, requests) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
        cli.inner().clone(),
        requests.inner().clone(),
    );
    blocking(move || {
        let _job = crate::memory::track_job(false);
        let request = requests.start("preview", &family, &lang);
        let family = ui.value(crate::profiles::parsed_family(family))?;
        let _own = crate::watch::own_write(crate::watch::Writes::preview(&family.id, &lang));
        let rendered = ui.output(render_draft(
            Some(&store),
            &home.0,
            cli.0.as_deref(),
            family,
            &lang,
            PREVIEW_PAGES,
            request.cancel(),
        ))?;
        let files = rendered.value.files.clone();
        Ok(Output {
            value: crate::thumbnails::AppPreview::from_files(rendered.value, &files),
            warnings: rendered.warnings,
        })
    })
    .await
}

/// [`theme_preview`]: `family` installed in a theme-only store of its own, with the theme
/// files of the installed profile of its id, then rendered on its first `max_pages` pages.
///
/// The pages of an installed profile go to its cache folder; those of a profile not
/// installed (a new one, the gallery's) go under [`theme_files`], which stands for the
/// Formwork folder there, so that a read of the Word previews, which clears the cache of
/// the profiles not installed, keeps them.
fn render_draft(
    store: Option<&ProfileStore>,
    home: &Path,
    cli: Option<&Path>,
    family: ProfileFamily,
    lang: &str,
    max_pages: usize,
    cancel: &Cancel,
) -> Result<Output<Preview>, Error> {
    // A draft has no id until a name is typed: it is never installed.
    let installed = match store {
        Some(store) if !is_draft(&family) => store.is_installed(&family.id)?,
        _ => false,
    };
    // An installed profile as it is renders from the store itself, in the cache the CLI and
    // the MCP server share.
    if let Some(store) = store.filter(|_| installed)
        && store.load_family(&family.id)? == family
    {
        return formwork_ops::render_theme_pages(
            store,
            home,
            &family.id,
            Some(lang),
            cli,
            max_pages,
            cancel,
        );
    }
    let renders = if installed {
        home.to_path_buf()
    } else {
        theme_files(home)
    };
    let work = scratch()?;
    let id = draft_store(store, family, work.path())?;
    formwork_ops::render_theme_pages(
        &ProfileStore::new(work.path()),
        &renders,
        &id,
        Some(lang),
        cli,
        max_pages,
        cancel,
    )
}

/// The folder of the theme files the app writes for the window, beside the preview cache
/// (`cache/theme-files/`): the web pages and logos (`<id>/`), and the pages of the profiles
/// not installed (`cache/previews/<id>/`). A read of the Word previews never clears it.
pub(crate) fn theme_files(home: &Path) -> PathBuf {
    home.join("cache").join("theme-files")
}

/// Removes from the caches of the Formwork folder `home` what belongs to no profile
/// `store` has installed: the previews ([`formwork_ops::prune_stale_previews`]), and in
/// [`theme_files`] the web pages and logos of removed profiles and the pages of drafts.
/// The gallery's pages stay. At the app's start and after a profile is removed; the
/// caches are a convenience, so a failure leaves them as they are.
pub(crate) fn prune_caches(store: &ProfileStore, home: &Path) {
    let _ = formwork_ops::prune_stale_previews(store, home);
    let Ok(installed) = store.list_ids() else {
        return;
    };
    let kept = |name: &str| {
        name == formwork_ops::DEFAULT_PROFILE_ID || installed.iter().any(|id| id == name)
    };
    let root = theme_files(home);
    remove_folders(&root, |name| name != "cache" && !kept(name));
    remove_folders(&root.join("cache").join("previews"), |name| {
        !name.starts_with(GALLERY_PREFIX) && !kept(name)
    });
}

/// Removes the folders in `folder` whose name is `stale`; files and failures stay.
fn remove_folders(folder: &Path, stale: impl Fn(&str) -> bool) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir())
            && stale(&entry.file_name().to_string_lossy())
        {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The first theme page of each built-in theme in the language `lang`, by theme id, for
/// the gallery: rendered once, then found in the cache. A theme that cannot be rendered
/// is left out. The themes not yet in the cache render together in one helper run, and a
/// newer gallery request stops the older one.
#[tauri::command]
pub(crate) async fn theme_gallery(
    home: State<'_, FormworkHome>,
    cli: State<'_, DiagramCli>,
    requests: State<'_, ThemeRequests>,
    lang: String,
) -> Result<Vec<(String, PathBuf)>, CommandError> {
    let (home, cli, requests) = (
        home.inner().clone(),
        cli.inner().clone(),
        requests.inner().clone(),
    );
    Ok(blocking(move || gallery(&home.0, cli.0.as_deref(), &requests, &lang)).await)
}

/// The folder of the gallery tiles of this release, beside the other pages the app keeps
/// for profiles that are not installed ([`prune_caches`] leaves it): the tile of theme `t`
/// in language `l` is `<t>-<l>.png` in it, so a path is known without rendering.
fn gallery_folder(home: &Path) -> PathBuf {
    theme_files(home)
        .join("cache")
        .join("previews")
        .join(format!(
            "{GALLERY_PREFIX}v{}",
            env!("CARGO_PKG_VERSION").replace('.', "-")
        ))
}

/// [`theme_gallery`] for the Formwork folder `home`, with the CLI `cli`.
fn gallery(
    home: &Path,
    cli: Option<&Path>,
    requests: &ThemeRequests,
    lang: &str,
) -> Vec<(String, PathBuf)> {
    let _job = crate::memory::track_job(false);
    let request = requests.start("gallery", &serde_json::Value::Null, lang);
    let folder = gallery_folder(home);
    let tile = |id: &str| folder.join(format!("{id}-{lang}.png"));
    let cold: Vec<ThemeId> = BUILT_IN_THEMES
        .iter()
        .filter(|theme| !std::fs::metadata(tile(theme.id)).is_ok_and(|meta| meta.len() > 0))
        .filter_map(|theme| theme.id.parse().ok())
        .collect();
    if !cold.is_empty() {
        let drawn = formwork_ops::theme_pdf::render_gallery_tiles(
            &cold,
            lang,
            crate::thumbnails::THUMB_WIDTH,
            cli,
            request.cancel(),
        );
        remove_old_gallery_tiles(&folder);
        for (theme, png) in cold.iter().zip(drawn) {
            // A tile that failed stays out of the gallery and is tried at the next open (SMP-21).
            let written = png
                .map_err(|error| error.to_string())
                .and_then(|png| write_tile(&tile(theme.as_str()), &png).map_err(|e| e.to_string()));
            if let Err(error) = written {
                eprintln!(
                    "formwork: SMP-21: the gallery tile of {} ({lang}) is left out: {error}",
                    theme.as_str()
                );
            }
        }
    }
    BUILT_IN_THEMES
        .iter()
        .map(|theme| (theme.id.to_owned(), tile(theme.id)))
        .filter(|(_, path)| path.is_file())
        .collect()
}

/// Writes the tile `png` at `path` atomically, making its folder.
fn write_tile(path: &Path, png: &[u8]) -> std::io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let mut tile = tempfile::Builder::new()
        .prefix("formwork-")
        .tempfile_in(folder)?;
    std::io::Write::write_all(&mut tile, png)?;
    tile.persist(path).map_err(|error| error.error)?;
    Ok(())
}

/// Removes the gallery folders of other releases, and the per-theme folders earlier
/// releases left, beside `current`.
fn remove_old_gallery_tiles(current: &Path) {
    let (Some(parent), Some(name)) = (current.parent(), current.file_name()) else {
        return;
    };
    remove_folders(parent, |other| {
        other.starts_with(GALLERY_PREFIX) && other != name.to_string_lossy()
    });
}

/// Entry for one active theme render request, keyed by `(kind, profile_id, lang)`.
#[derive(Debug)]
struct ActiveRequest {
    generation: u64,
    edit: String,
    cancel: Cancel,
    waiters: usize,
}

/// The latest active request of each kind of theme render, so that a newer one stops the
/// older. Entries are removed as soon as their last waiter finishes, so no edited profile
/// JSON stays in memory after rendering. A clone shares the requests.
#[derive(Debug, Clone, Default)]
pub struct ThemeRequests {
    active: Arc<Mutex<BTreeMap<RequestKey, ActiveRequest>>>,
    next_generation: Arc<AtomicU64>,
}

/// The kind of render, the profile id and the language of a request.
type RequestKey = (&'static str, String, String);

/// RAII handle to an active request in [`ThemeRequests`]; drops the stored entry when the
/// last waiter for that generation finishes.
struct RequestGuard {
    active: Arc<Mutex<BTreeMap<RequestKey, ActiveRequest>>>,
    key: RequestKey,
    generation: u64,
    cancel: Cancel,
}

impl RequestGuard {
    fn cancel(&self) -> &Cancel {
        &self.cancel
    }
}

impl Drop for RequestGuard {
    fn drop(&mut self) {
        let mut latest = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = latest.get_mut(&self.key)
            && entry.generation == self.generation
        {
            entry.waiters = entry.waiters.saturating_sub(1);
            if entry.waiters == 0 {
                latest.remove(&self.key);
            }
        }
    }
}

impl ThemeRequests {
    /// Starts a request of `kind` for the profile named by `edit["id"]` in `lang`, and
    /// stops the previous one of that profile and language if it came with another `edit`:
    /// the older render has been superseded, and its helper is killed. The same edit twice
    /// shares one [`Cancel`], e.g. a cover and the editor asking for one profile as saved.
    fn start(&self, kind: &'static str, edit: &serde_json::Value, lang: &str) -> RequestGuard {
        let id = edit["id"].as_str().unwrap_or_default().to_owned();
        let edit = edit.to_string();
        let key = (kind, id, lang.to_owned());
        let mut latest = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = latest.entry(key.clone()).or_insert_with(|| ActiveRequest {
            generation: self.next_generation.fetch_add(1, Ordering::Relaxed),
            edit: edit.clone(),
            cancel: Cancel::default(),
            waiters: 0,
        });
        if entry.edit != edit || entry.cancel.is_cancelled() {
            // Every request of the older edit shares the one cancel.
            entry.cancel.cancel();
            entry.generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
            entry.edit = edit;
            entry.cancel = Cancel::default();
            entry.waiters = 0;
        }
        entry.waiters += 1;
        RequestGuard {
            active: Arc::clone(&self.active),
            key,
            generation: entry.generation,
            cancel: entry.cancel.clone(),
        }
    }
}

/// The web page of the sample document of the variant `lang` of `family`, the profile as
/// edited, written under `cache/theme-files/<id>/page/` in the Formwork folder for the window's
/// sandboxed frame. The page may load nothing: its fonts and pictures are inside it, and a
/// policy at its top refuses scripts and any other request.
#[tauri::command]
pub(crate) async fn theme_page(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    cli: State<'_, DiagramCli>,
    requests: State<'_, ThemeRequests>,
    family: serde_json::Value,
    lang: String,
) -> Result<Output<PathBuf>, CommandError> {
    let (ui, store, home, cli, requests) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
        cli.inner().clone(),
        requests.inner().clone(),
    );
    blocking(move || {
        let _job = crate::memory::track_job(true);
        let request = requests.start("page", &family, &lang);
        let family = ui.value(crate::profiles::parsed_family(family))?;
        ui.output(web_page(
            &store,
            &home.0,
            cli.0.as_deref(),
            family,
            &lang,
            request.cancel(),
        ))
    })
    .await
}

/// [`theme_page`]: the page of `family`, written with a closed policy. A profile installed
/// as it is gives its page from the cache the CLI and the MCP server share
/// ([`formwork_ops::render_theme_page_cached`]); any other family is installed in a store
/// of its own and rendered there.
fn web_page(
    store: &ProfileStore,
    home: &Path,
    cli: Option<&Path>,
    family: ProfileFamily,
    lang: &str,
    cancel: &Cancel,
) -> Result<Output<PathBuf>, Error> {
    let installed = !is_draft(&family) && store.is_installed(&family.id)?;
    if installed && store.load_family(&family.id)? == family {
        let page = formwork_ops::render_theme_page_cached(
            store,
            home,
            &family.id,
            Some(lang),
            cli,
            cancel,
        )?;
        return write_web_page(home, &family, lang, page);
    }
    let work = scratch()?;
    let id = draft_store(Some(store), family, work.path())?;
    let drafts = ProfileStore::new(work.path());
    let page = formwork_ops::render_theme_page(&drafts, &id, Some(lang), cli, cancel)?;
    write_web_page(home, &drafts.load_family(&id)?, lang, page)
}

/// Writes `page`, the web page of the variant of `family` for `lang`, under
/// `cache/theme-files/<id>/page/` and returns its path. It is named after the language the
/// page was made in, never the text the window sent.
fn write_web_page(
    home: &Path,
    family: &ProfileFamily,
    lang: &str,
    page: Output<String>,
) -> Result<Output<PathBuf>, Error> {
    let key = family
        .variant_for(lang)
        .unwrap_or(&family.default_lang)
        .to_owned();
    let out = theme_files(home)
        .join(&family.id)
        .join("page")
        .join(format!("{key}.html"));
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(&out, closed_page(&page.value))?;
    Ok(Output {
        value: out,
        warnings: page.warnings,
    })
}

/// The logo of the theme of the installed profile `id`, written under
/// `cache/theme-files/<id>/logo/` in the Formwork folder for the window to show; `None` when
/// the theme has no logo.
#[tauri::command]
pub(crate) async fn theme_logo(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    id: String,
) -> Result<Option<PathBuf>, CommandError> {
    let (ui, store, home) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
    );
    blocking(move || ui.value(logo_file(&store, &home.0, &id))).await
}

/// [`theme_logo`], streaming only the family metadata and the logo entry from the package.
fn logo_file(store: &ProfileStore, home: &Path, id: &str) -> Result<Option<PathBuf>, Error> {
    let family = store.load_family(id)?;
    let Some(logo) = family.theme.as_ref().and_then(|theme| theme.logo.as_ref()) else {
        return Ok(None);
    };
    let Some(data) = store.read_entry(id, logo.as_str())? else {
        return Ok(None);
    };
    let folder = theme_files(home).join(id).join("logo");
    // One logo at a time: a replaced one goes.
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder)?;
    let name = Path::new(logo.as_str()).file_name().unwrap_or_default();
    let out = folder.join(name);
    std::fs::write(&out, data)?;
    Ok(Some(out))
}

/// The id a profile not installed yet is previewed under.
const DRAFT_ID: &str = "formwork-draft";

/// The start of the ids the gallery's themes are previewed under.
const GALLERY_PREFIX: &str = "formwork-gallery-";

/// A temporary folder for a draft store, removed when dropped.
fn scratch() -> Result<tempfile::TempDir, Error> {
    Ok(tempfile::Builder::new().prefix("formwork-").tempdir()?)
}

/// Installs `family` into the store in `folder` as a theme-only package, with the theme
/// files of the profile of its id installed in `store`, if any, and returns the id it has
/// there: its own, or [`DRAFT_ID`] for a profile that has none yet. The Word templates stay
/// behind: a theme render never reads them, and copying them would cost each preview.
fn draft_store(
    store: Option<&ProfileStore>,
    mut family: ProfileFamily,
    folder: &Path,
) -> Result<String, Error> {
    if is_draft(&family) {
        family.id = DRAFT_ID.to_owned();
    }
    let theme_files = match store.map(|store| store.load_theme_files(&family.id)) {
        Some(Ok(files)) => files,
        _ => Default::default(),
    };
    for variant in family.variants.values_mut() {
        variant.template = None;
        variant.original = None;
    }
    let id = family.id.clone();
    let package = FamilyPackage {
        family,
        templates: Default::default(),
        previews: Default::default(),
        theme_files,
        unknown_files: Default::default(),
        warnings: Vec::new(),
    };
    ProfileStore::new(folder).install(&package)?;
    Ok(id)
}

/// Whether `family` is a new profile with no id yet, before a name is typed: it is made
/// under [`DRAFT_ID`].
fn is_draft(family: &ProfileFamily) -> bool {
    family.id.trim().is_empty()
}

/// `page` with a policy at the top of its head that refuses scripts and every request: the
/// page carries its own fonts, styles and pictures.
fn closed_page(page: &str) -> String {
    const POLICY: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:\">";
    match page.find("<head>") {
        Some(at) => {
            let end = at + "<head>".len();
            format!("{}{POLICY}{}", &page[..end], &page[end..])
        }
        None => format!("{POLICY}{page}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_policy_opens_its_head() {
        let page = closed_page("<!doctype html><html><head><title>x</title></head></html>");
        assert!(page.contains("<head><meta http-equiv=\"Content-Security-Policy\""));
        assert!(page.contains("default-src 'none'"));
    }

    #[test]
    fn a_newer_edit_of_the_same_profile_and_language_cancels_the_older_request() {
        let requests = ThemeRequests::default();
        let edit = |accent: &str| serde_json::json!({ "id": "acme", "accent": accent });
        let first = requests.start("preview", &edit("#111111"), "fr");
        let other_language = requests.start("preview", &edit("#111111"), "en");
        let other_kind = requests.start("page", &edit("#111111"), "fr");
        let same_edit = requests.start("preview", &edit("#111111"), "fr");
        assert!(
            !first.cancel().is_cancelled(),
            "the same edit is left to run"
        );
        let newer = requests.start("preview", &edit("#222222"), "fr");
        assert!(
            first.cancel().is_cancelled() && same_edit.cancel().is_cancelled(),
            "all of the older edit"
        );
        assert!(
            !newer.cancel().is_cancelled()
                && !other_language.cancel().is_cancelled()
                && !other_kind.cancel().is_cancelled()
        );
        // Dropping every guard clears the map so no profile JSON stays retained.
        drop((first, same_edit, newer, other_language, other_kind));
        assert!(requests.active.lock().unwrap().is_empty());
    }

    #[test]
    fn the_caches_of_removed_profiles_and_drafts_go_and_the_gallery_stays() {
        let home = tempfile::tempdir().unwrap();
        let profiles = home.path().join("profiles");
        std::fs::create_dir_all(&profiles).unwrap();
        std::fs::write(profiles.join("corp.formwork-profile"), b"").unwrap();
        let store = ProfileStore::new(&profiles);
        let root = theme_files(home.path());
        let folders = [
            "corp/page",
            "gone/logo",
            "formwork-draft/page",
            "cache/previews/formwork-gallery-paper/en",
            "cache/previews/formwork-draft/en",
            "cache/previews/gone/en",
        ];
        for folder in folders {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let previews = home.path().join("cache/previews");
        std::fs::create_dir_all(previews.join("corp/en")).unwrap();
        std::fs::create_dir_all(previews.join("gone/en")).unwrap();

        prune_caches(&store, home.path());

        let left = |folder: &str| root.join(folder).is_dir();
        assert!(left("corp/page") && left("cache/previews/formwork-gallery-paper/en"));
        assert!(!left("gone") && !left("formwork-draft") && !left("cache/previews/gone"));
        assert!(!left("cache/previews/formwork-draft"));
        assert!(previews.join("corp").is_dir() && !previews.join("gone").exists());
    }

    #[test]
    fn a_draft_profile_lists_the_theme_fields() {
        let family = draft_family("report".parse().unwrap(), &["fr".into(), "en".into()]).unwrap();
        assert_eq!(family.variants.keys().collect::<Vec<_>>(), ["fr", "en"]);
        assert!(family.variants["fr"].fields.contains_key("title"));
        assert!(family.variants["fr"].template.is_none());
        assert_eq!(family.theme.unwrap().base.unwrap().as_str(), "report");
    }
}
