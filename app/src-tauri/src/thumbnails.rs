//! Compact preview thumbnails for cards, gallery tiles and pager strips.
//!
//! Full preview PNGs are 800 px wide (~3.6 MB decoded RGBA in WebKit). Cards, gallery tiles
//! and 36 px pager thumbnails never need full resolution; caching a sibling `<stem>-thumb.png`
//! at [`THUMB_WIDTH`] px cuts decoded bitmap memory roughly 8× while keeping crisp 2× Retina
//! detail and reusing the existing preview cache directories and cleanup lifecycle.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use image::ImageFormat;
use image::imageops::FilterType;
use serde::Serialize;

/// Target width in pixels for card and strip thumbnails (~440 KB RGBA decoded).
pub(crate) const THUMB_WIDTH: u32 = 280;

/// A preview payload returned to the app window with sibling thumbnail paths alongside the
/// full-resolution `files` (used by `PreviewWindow` and the active editor page).
#[derive(Debug, Serialize)]
pub(crate) struct AppPreview<T> {
    /// The underlying `formwork-ops` preview record and full-resolution `files`.
    #[serde(flatten)]
    pub preview: T,
    /// Compact thumbnail path of the first pages of `files`, in matching page order: only
    /// page 1, which the cards show. The other pages get theirs when a pager opens
    /// ([`page_thumbnails`]).
    pub thumbs: Vec<PathBuf>,
}

impl<T> AppPreview<T> {
    /// Wraps `preview` with the cached thumbnail of the first of `files`.
    pub(crate) fn from_files(preview: T, files: &[PathBuf]) -> Self {
        Self {
            preview,
            thumbs: thumbnails_for(&files[..files.len().min(1)]),
        }
    }
}

/// Returns a cached thumbnail path for each preview image in `files`.
pub(crate) fn thumbnails_for(files: &[PathBuf]) -> Vec<PathBuf> {
    files.iter().map(|path| thumbnail_for(path)).collect()
}

/// The thumbnails of the preview pages `files`, made when a preview opens: those of pages
/// 2 and later, which cards never show. Only images in the preview caches of the Formwork
/// folder are read; any other path comes back as it is.
#[tauri::command]
pub(crate) async fn page_thumbnails(
    home: tauri::State<'_, crate::profiles::FormworkHome>,
    files: Vec<PathBuf>,
) -> Result<Vec<PathBuf>, crate::commands::CommandError> {
    let cache = home.0.join("cache");
    Ok(crate::memory::blocking(move || {
        files
            .iter()
            .map(|file| {
                let inside = !file.components().any(|part| part == Component::ParentDir)
                    && file.starts_with(&cache);
                if inside {
                    thumbnail_for(file)
                } else {
                    file.clone()
                }
            })
            .collect()
    })
    .await)
}

/// Returns the cached sibling `<stem>-thumb.png` for `source`, generating it once if missing
/// or older than `source`. Falls back to `source` if the image is already small or unreadable.
pub(crate) fn thumbnail_for(source: &Path) -> PathBuf {
    let Some(thumb) = thumb_path(source) else {
        return source.to_path_buf();
    };
    if is_fresh(&thumb, source) {
        return thumb;
    }
    match build_thumbnail(source, &thumb) {
        Ok(true) => thumb,
        Ok(false) | Err(_) => source.to_path_buf(),
    }
}

/// Sibling thumbnail path `<stem>-thumb.png` in the same folder as `source`.
fn thumb_path(source: &Path) -> Option<PathBuf> {
    let stem = source.file_stem()?.to_str()?;
    Some(source.with_file_name(format!("{stem}-thumb.png")))
}

/// Whether `thumb` exists, is non-empty, and is at least as recent as `source`.
fn is_fresh(thumb: &Path, source: &Path) -> bool {
    let Ok(thumb_meta) = fs::metadata(thumb) else {
        return false;
    };
    if thumb_meta.len() == 0 {
        return false;
    }
    let Ok(source_meta) = fs::metadata(source) else {
        return false;
    };
    match (thumb_meta.modified(), source_meta.modified()) {
        (Ok(t), Ok(s)) => t >= s,
        _ => true,
    }
}

/// Serializes cold thumbnail resizes so concurrent `profile_previews` / `theme_gallery`
/// calls decode only one 800 px RGBA buffer at a time instead of expanding host malloc
/// arenas across every Tokio worker thread.
static THUMB_LOCK: Mutex<()> = Mutex::new(());

/// Downscales `source` to [`THUMB_WIDTH`] px wide and atomically writes `dest`.
/// Returns `Ok(false)` when `source` is already within [`THUMB_WIDTH`].
fn build_thumbnail(source: &Path, dest: &Path) -> Result<bool, Box<dyn std::error::Error>> {
    let _guard = THUMB_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    if is_fresh(dest, source) {
        return Ok(true);
    }
    let img = image::open(source)?;
    if img.width() <= THUMB_WIDTH {
        return Ok(false);
    }
    let height =
        ((u64::from(img.height()) * u64::from(THUMB_WIDTH)) / u64::from(img.width())).max(1) as u32;
    let resized = img.resize_exact(THUMB_WIDTH, height, FilterType::Triangle);
    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = dest.with_file_name(format!(
        ".{}.{}.{seq}.tmp",
        dest.file_name().and_then(|n| n.to_str()).unwrap_or("thumb"),
        std::process::id()
    ));
    let write_result = resized.save_with_format(&tmp, ImageFormat::Png);
    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    if let Err(err) = fs::rename(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn resizes_large_preview_and_reuses_cached_thumbnail() {
        let dir = tempfile::tempdir().expect("temp dir");
        let src = dir.path().join("1.png");
        let img = RgbaImage::from_pixel(800, 1132, Rgba([255, 255, 255, 255]));
        img.save(&src).expect("save source");

        let thumb = thumbnail_for(&src);
        assert_eq!(thumb, dir.path().join("1-thumb.png"));
        let decoded = image::open(&thumb).expect("open thumb");
        assert_eq!(decoded.width(), THUMB_WIDTH);
        assert_eq!(decoded.height(), 396);

        // Second call reuses the cached file without rewriting it.
        let mtime = fs::metadata(&thumb).unwrap().modified().unwrap();
        let again = thumbnail_for(&src);
        assert_eq!(again, thumb);
        assert_eq!(fs::metadata(&thumb).unwrap().modified().unwrap(), mtime);
    }

    #[test]
    fn a_preview_carries_the_thumbnail_of_its_first_page_only() {
        let dir = tempfile::tempdir().expect("temp dir");
        let pages: Vec<PathBuf> = (1..=3)
            .map(|n| {
                let page = dir.path().join(format!("{n}.png"));
                RgbaImage::from_pixel(800, 1132, Rgba([255, 255, 255, 255]))
                    .save(&page)
                    .expect("save page");
                page
            })
            .collect();

        let preview = AppPreview::from_files((), &pages);
        assert_eq!(preview.thumbs, [dir.path().join("1-thumb.png")]);
        assert!(!dir.path().join("2-thumb.png").exists());
        assert!(AppPreview::from_files((), &[]).thumbs.is_empty());
    }

    #[test]
    fn leaves_small_image_untouched() {
        let dir = tempfile::tempdir().expect("temp dir");
        let src = dir.path().join("small.png");
        let img = RgbaImage::from_pixel(120, 170, Rgba([255, 255, 255, 255]));
        img.save(&src).expect("save small");

        assert_eq!(thumbnail_for(&src), src);
        assert!(!dir.path().join("small-thumb.png").exists());
    }
}
