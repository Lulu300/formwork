//! The theme gallery tiles, and the caches of theme files and previews.

use std::path::{Path, PathBuf};

use formwork_ops::{BUILT_IN_THEMES, ProfileStore, ThemeId};
use tauri::State;

use crate::commands::CommandError;
use crate::commands::job::DiagramCli;
use crate::memory::blocking;
use crate::profiles::FormworkHome;
use crate::themes::requests::ThemeRequests;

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
pub(super) fn gallery(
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

/// The start of the ids the gallery's themes are previewed under.
const GALLERY_PREFIX: &str = "formwork-gallery-";
