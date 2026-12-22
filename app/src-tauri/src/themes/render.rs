//! Rendering a theme profile as edited: its pages, its web page and its logo.

use std::path::{Path, PathBuf};

use formwork_core::family::FamilyPackage;
use formwork_ops::{Cancel, Error, Output, PREVIEW_PAGES, Preview, ProfileFamily, ProfileStore};
use tauri::State;

use crate::commands::job::DiagramCli;
use crate::commands::{CommandError, UiLanguage};
use crate::memory::blocking;
use crate::profiles::FormworkHome;
use crate::themes::gallery::theme_files;
use crate::themes::requests::ThemeRequests;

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
pub(super) const DRAFT_ID: &str = "formwork-draft";

/// A temporary folder for a draft store, removed when dropped.
pub(super) fn scratch() -> Result<tempfile::TempDir, Error> {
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
pub(super) fn closed_page(page: &str) -> String {
    const POLICY: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:\">";
    match page.find("<head>") {
        Some(at) => {
            let end = at + "<head>".len();
            format!("{}{POLICY}{}", &page[..end], &page[end..])
        }
        None => format!("{POLICY}{page}"),
    }
}
