//! Theme commands: what the Profiles tab calls for the theme part of a profile (SPEC §14,
//! V4-D12). Each one forwards to `formwork-ops`; the previews of a theme are compiled by
//! the `formwork` CLI installed with the app, so the app links neither Typst nor the
//! shipped fonts.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use formwork_core::family::FamilyPackage;
use formwork_core::theme::TocShow;
use formwork_ops::{
    BUILT_IN_THEMES, Error, FamilyInfo, Mapping, Output, Preview, ProfileFamily, ProfileStore,
    ThemeId, ThemeLook, ThemeSlot, WordRow, theme_words,
};
use serde::Serialize;
use tauri::State;

use crate::commands::{CommandError, DiagramCli, UiLanguage};
use crate::profiles::FormworkHome;

/// A built-in theme as the gallery shows it: its name and purpose in the UI language, and
/// the look each setting of a theme part takes when left unset.
#[derive(Debug, Serialize)]
pub struct CatalogTheme {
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
pub struct ThemeCatalog {
    themes: Vec<CatalogTheme>,
    /// Sorted by name: those the built-in themes use.
    fonts: Vec<&'static str>,
}

/// The built-in themes and the shipped font families, for the Appearance tab.
#[tauri::command]
pub fn theme_catalog(ui: State<'_, UiLanguage>) -> ThemeCatalog {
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
/// after the shipped ones. Read on each call and dropped after, so the app keeps no font
/// list in memory.
#[tauri::command(async)]
pub fn system_fonts() -> Vec<String> {
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    let families: BTreeSet<String> = database
        .faces()
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .filter(|name| !name.starts_with('.'))
        .collect();
    families.into_iter().collect()
}

/// The family a new theme profile would have (`profile new --theme`), not installed: the
/// editor of a new profile started from a theme edits it before its first save.
#[tauri::command(async)]
pub fn theme_profile_draft(
    ui: State<'_, UiLanguage>,
    base: ThemeId,
    langs: Vec<String>,
) -> Result<ProfileFamily, CommandError> {
    ui.value(draft_family(base, &langs))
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
#[tauri::command(async)]
pub fn save_theme_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    family: serde_json::Value,
    force: Option<bool>,
) -> Result<Output<ProfileFamily>, CommandError> {
    let family = ui.value(crate::profiles::parsed_family(family))?;
    ui.output(install_theme_profile(
        &store,
        family,
        force.unwrap_or(false),
    ))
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
#[tauri::command(async)]
pub fn set_theme(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    base: ThemeId,
) -> Result<Output<ProfileFamily>, CommandError> {
    ui.output(formwork_ops::set_theme(&store, &id, Some(base), None))
}

/// Removes the theme part of an installed profile, refused while a language has no Word
/// template. Saved at once.
#[tauri::command(async)]
pub fn remove_theme(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<Output<ProfileFamily>, CommandError> {
    ui.output(formwork_ops::remove_theme(&store, &id))
}

/// Puts `file` into the theme part of an installed profile as its logo, custom Typst or
/// custom CSS; `None` removes it. Saved at once.
#[tauri::command(async)]
pub fn set_theme_file(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    slot: ThemeSlot,
    file: Option<PathBuf>,
) -> Result<Output<ProfileFamily>, CommandError> {
    ui.output(formwork_ops::set_theme_file(
        &store,
        &id,
        slot,
        file.as_deref(),
    ))
}

/// The built-in theme words of `lang`, each with its source: `built-in`, or `english` when the
/// language has none (SMP-19). The profile's own words are the editor's draft, not read here.
#[tauri::command]
pub fn built_in_words(lang: String) -> Vec<WordRow> {
    theme_words(None, Some(&lang))
}

/// Writes the theme part of an installed profile into `folder`, chosen in the folder
/// dialog: its record, its files and the starter custom Typst and CSS (theme API 1). An
/// existing file is not replaced. Returns the paths written.
#[tauri::command(async)]
pub fn export_theme(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    folder: PathBuf,
) -> Result<Vec<PathBuf>, CommandError> {
    ui.value(formwork_ops::export_theme(&store, &id, &folder, false))
}

/// Adds the language `lang` without a Word template to an installed profile with a theme:
/// a copy of the variant `copy_from` without its Word settings. Saved at once.
#[tauri::command(async)]
pub fn add_theme_variant(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    copy_from: Option<String>,
) -> Result<Output<ProfileFamily>, CommandError> {
    ui.output(formwork_ops::add_theme_variant(
        &store,
        &id,
        &lang,
        copy_from.as_deref(),
    ))
}

/// Renders the theme pages of the variant `lang` of `family`, the profile as edited, or
/// finds them in the cache: PNG images in the Formwork folder. A family not saved yet is
/// rendered from a copy, so the preview follows each edit before Save.
#[tauri::command(async)]
pub fn theme_preview(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    cli: State<'_, DiagramCli>,
    family: serde_json::Value,
    lang: String,
) -> Result<Output<Preview>, CommandError> {
    let family = ui.value(crate::profiles::parsed_family(family))?;
    ui.output(render_draft(
        Some(&store),
        &home.0,
        cli.0.as_deref(),
        family,
        &lang,
    ))
}

/// [`theme_preview`]: `family` installed in a store of its own, with the files of the
/// installed profile of its id, then rendered.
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
) -> Result<Output<Preview>, Error> {
    // A draft has no id until a name is typed: it is never installed.
    let installed = match store {
        Some(store) if !is_draft(&family) => store.is_installed(&family.id)?,
        _ => false,
    };
    let renders = if installed {
        home.to_path_buf()
    } else {
        theme_files(home)
    };
    let work = scratch()?;
    let id = draft_store(store, family, work.path())?;
    formwork_ops::render_theme_preview(
        &ProfileStore::new(work.path()),
        &renders,
        &id,
        Some(lang),
        cli,
    )
}

/// The folder of the theme files the app writes for the window, beside the preview cache
/// (`cache/theme-files/`): the web pages, the logos and the pages of the profiles not
/// installed. A read of the Word previews never clears it.
pub fn theme_files(home: &Path) -> PathBuf {
    home.join("cache").join("theme-files")
}

/// The first theme page of each built-in theme in the language `lang`, by theme id, for
/// the gallery: rendered once, then found in the cache. A theme that cannot be rendered
/// is left out.
#[tauri::command(async)]
pub fn theme_gallery(
    home: State<'_, FormworkHome>,
    cli: State<'_, DiagramCli>,
    lang: String,
) -> Vec<(String, PathBuf)> {
    BUILT_IN_THEMES
        .iter()
        .filter_map(|theme| {
            let base: ThemeId = theme.id.parse().ok()?;
            let mut family = draft_family(base, std::slice::from_ref(&lang)).ok()?;
            family.id = format!("{GALLERY_PREFIX}{}", theme.id);
            let preview = render_draft(None, &home.0, cli.0.as_deref(), family, &lang).ok()?;
            Some((theme.id.to_owned(), preview.value.files.into_iter().next()?))
        })
        .collect()
}

/// The web page of the sample document of the variant `lang` of `family`, the profile as
/// edited, written under `cache/theme-files/<id>/page/` in the Formwork folder for the window's
/// sandboxed frame. The page may load nothing: its fonts and pictures are inside it, and a
/// policy at its top refuses scripts and any other request.
#[tauri::command(async)]
pub fn theme_page(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    cli: State<'_, DiagramCli>,
    family: serde_json::Value,
    lang: String,
) -> Result<Output<PathBuf>, CommandError> {
    let family = ui.value(crate::profiles::parsed_family(family))?;
    ui.output(web_page(&store, &home.0, cli.0.as_deref(), family, &lang))
}

/// [`theme_page`]: the page of `family` installed in a store of its own, written with a
/// closed policy.
fn web_page(
    store: &ProfileStore,
    home: &Path,
    cli: Option<&Path>,
    family: ProfileFamily,
    lang: &str,
) -> Result<Output<PathBuf>, Error> {
    let work = scratch()?;
    let id = draft_store(Some(store), family, work.path())?;
    let drafts = ProfileStore::new(work.path());
    let page = formwork_ops::render_theme_page(&drafts, &id, Some(lang), cli)?;
    // Named after the language the page was made in, never the text the window sent.
    let family = drafts.load(&id)?.family;
    let key = family
        .variant_for(lang)
        .unwrap_or(&family.default_lang)
        .to_owned();
    let out = theme_files(home)
        .join(&id)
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
#[tauri::command(async)]
pub fn theme_logo(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    id: String,
) -> Result<Option<PathBuf>, CommandError> {
    ui.value(logo_file(&store, &home.0, &id))
}

/// [`theme_logo`].
fn logo_file(store: &ProfileStore, home: &Path, id: &str) -> Result<Option<PathBuf>, Error> {
    let package = store.load(id)?;
    let Some(logo) = package
        .family
        .theme
        .as_ref()
        .and_then(|theme| theme.logo.as_ref())
    else {
        return Ok(None);
    };
    let Some(data) = package.theme_files.get(logo.as_str()) else {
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

/// Installs `family` into the store in `folder`, with the Word templates and theme files of
/// the profile of its id installed in `store`, if any, and returns the id it has there: its
/// own, or [`DRAFT_ID`] for a profile that has none yet.
fn draft_store(
    store: Option<&ProfileStore>,
    mut family: ProfileFamily,
    folder: &Path,
) -> Result<String, Error> {
    if is_draft(&family) {
        family.id = DRAFT_ID.to_owned();
    }
    let mut package = match store.map(|store| store.load(&family.id)) {
        Some(Ok(installed)) => installed,
        _ => FamilyPackage {
            family: family.clone(),
            templates: Default::default(),
            previews: Default::default(),
            theme_files: Default::default(),
            unknown_files: Default::default(),
            warnings: Vec::new(),
        },
    };
    // The previews are not read, and the Word templates of the variants count in the hash.
    package.previews.clear();
    package.family = family;
    ProfileStore::new(folder).install(&package)?;
    Ok(package.family.id)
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
    fn a_draft_profile_lists_the_theme_fields() {
        let family = draft_family("report".parse().unwrap(), &["fr".into(), "en".into()]).unwrap();
        assert_eq!(family.variants.keys().collect::<Vec<_>>(), ["fr", "en"]);
        assert!(family.variants["fr"].fields.contains_key("title"));
        assert!(family.variants["fr"].template.is_none());
        assert_eq!(family.theme.unwrap().base.unwrap().as_str(), "report");
    }
}
