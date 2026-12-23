//! Profile previews: a sample document per variant, rendered once to PDF through
//! Word or LibreOffice, kept as images of its first pages in the profile package, and
//! copied to a cache folder from which the app shows them. The theme part has its own
//! previews ([`theme`]).

mod sample;
mod theme;

pub(crate) use sample::{Words, record_first_version, sample_markdown, sample_value};
pub(crate) use theme::gallery_job;
pub use theme::{
    export_theme_previews, render_theme_page, render_theme_page_cached, render_theme_pages,
    render_theme_preview,
};

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use formwork_core::family::{
    PREVIEW_PAGES, PREVIEW_RECORD, PackageSummary, PreviewRecord, Previews,
};
use formwork_core::message;
use formwork_core::profile::{DEFAULT_PROFILE_ID, PdfEngine, ProfileStore, package_file};
use formwork_core::{Error, FamilyPackage, Output, ProfileFamily, Warning};
use serde::{Deserialize, Serialize};

use crate::convert::{add_once, damaged_template, export_docx, local_time};
use crate::document::today;
use crate::files::{ensure_absent, read, write};
use crate::helper::Cancel;
use crate::previews::theme::THEME_PREVIEWS;
use crate::profiles::variant_key;

/// Width of the preview images, in pixels.
pub const PREVIEW_WIDTH: u32 = 800;

/// The preview images of one variant, as files to show. They read back from their JSON,
/// as the app reads the renders its CLI runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preview {
    /// Key of the variant, e.g. `fr`.
    pub lang: String,
    /// What the images show: the sample's page count, the engine and the date.
    #[serde(flatten)]
    pub record: PreviewRecord,
    /// The PNG files, first pages in order, at most [`PREVIEW_PAGES`].
    pub files: Vec<PathBuf>,
}

/// Renders the preview images of a profile variant, stores them, and returns them as
/// files ([`preview_files`]) in the Formwork folder `home`.
///
/// The variant is `lang`, else the default one; a language the family lacks is an error.
/// A sample document made from the variant ([`sample_markdown`]) is exported to PDF by
/// `engine`, else the variant's `pdf_engine` option, else `auto`, as a conversion would
/// (same engines, copies, locks, time limit and Word folder), and its first [`PREVIEW_PAGES`]
/// pages become PNG images [`PREVIEW_WIDTH`] pixels wide. The work files are removed.
///
/// The images go into the profile package; its hash and its `modified` date do not
/// change, since the profile itself did not; the record names that hash. The built-in
/// `default`, when no profile replaces it, stays uninstalled: its images go to the cache,
/// under the hash of the built-in profile, and show in place of the shipped ones
/// (`scripts/default-previews.sh` copies them into the repository). A failure changes
/// nothing: the earlier images, if any, stay, and the error is the engine's. A retry is a
/// new call. Previews of the package that cannot be read are left out at the save, each
/// with a PRF-05 warning. Once `cancel` is cancelled, the engine is stopped, and the render
/// fails with the error [`Cancel::caused`] tells apart.
pub fn render_preview(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    engine: Option<PdfEngine>,
    cancel: &Cancel,
) -> Result<Output<Preview>, Error> {
    let built_in = is_built_in(store, id)?;
    // The bytes as read, to tell after the render whether the profile changed meanwhile.
    let original = match built_in {
        true => None,
        false => Some(package_bytes(store, id)?),
    };
    let mut package = match &original {
        Some(bytes) => {
            FamilyPackage::from_bytes(bytes).map_err(|error| damaged_template(store, id, error))?
        }
        None => store.load(id)?,
    };
    let key = variant_key(&package.family, lang)?;
    let variant = package.resolve(Some(&key))?.value;
    let markdown = sample_markdown(&variant.profile, &key, &today())?;

    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    // The sample has no diagram to draw.
    let docx = formwork_docx::markdown_to_docx(
        &markdown,
        work.path(),
        &variant,
        &[],
        true,
        None,
        &crate::diagram::NoRenderer,
    )?;
    // Previews of the package that cannot be read go at the save: say so (PRF-05).
    let mut warnings = [std::mem::take(&mut package.warnings), docx.warnings].concat();
    let source = work.path().join("sample.docx");
    let pdf = work.path().join("sample.pdf");
    write(&source, &docx.value)?;
    let engine = engine
        .or(variant.profile.options.pdf_engine)
        .unwrap_or(PdfEngine::Auto);
    // As a conversion exports a document: the same copies for the engines.
    let exported = export_docx(&source, &pdf, engine, &mut warnings, cancel)?;
    for warning in exported.warnings {
        add_once(&mut warnings, warning);
    }
    let pages =
        formwork_pdf::page_images_owned(read(&pdf)?, exported.value, PREVIEW_PAGES, PREVIEW_WIDTH)?;
    // What the Word pages draw: a theme edit leaves them current.
    let word_hash = package.word_hash()?;
    let previews = Previews {
        record: PreviewRecord {
            pages: pages.pages,
            engine: exported.value.id().to_owned(),
            date: local_time(),
            hash: Some(word_hash.clone()),
        },
        images: pages.images,
    };

    if let Some(before) = original {
        // The render takes seconds: store the images only in the profile they show.
        let now = package_bytes(store, id)?;
        if now != before {
            let current = FamilyPackage::from_bytes(&now)
                .map_err(|error| damaged_template(store, id, error))?;
            if current.word_hash()? != word_hash {
                return Err(Error::Profile(format!(
                    "profile {id} changed while its preview was rendered; render it again"
                )));
            }
            package = current;
        }
        package.previews.insert(key.clone(), previews);
        store.install(&package)?;
    } else {
        // An installed copy would stop later releases from updating the built-in profile.
        let folder = built_in_folder(home, &variant.hash, &key);
        remove_entries(&folder, |_| true)?;
        write(
            &folder.join(PREVIEW_RECORD),
            previews.record_yaml()?.as_bytes(),
        )?;
        for (n, image) in previews.images.iter().enumerate() {
            write(&folder.join(image_name(n + 1)), image)?;
        }
    }
    let shown = match built_in {
        true => {
            let shown = built_in_previews(home, &package, &key)?;
            warnings.extend(shown.warnings);
            shown.value
        }
        // The package's warnings are in `warnings` already.
        false => installed_previews(store, home, store.load_summary(id)?, &key)?
            .value
            .map(|shown| shown.preview),
    };
    let preview = shown.ok_or_else(|| {
        Error::Profile(format!("profile {id} lost its {key} previews once stored"))
    })?;
    Ok(Output {
        value: preview,
        warnings,
    })
}

/// The bytes of the package of the installed profile `id`.
fn package_bytes(store: &ProfileStore, id: &str) -> Result<Vec<u8>, Error> {
    match fs::read(store.dir()?.join(package_file(id)?)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Err(Error::ProfileNotFound(id.to_owned())),
        other => Ok(other?),
    }
}

/// The preview images of a profile variant (`lang`, else the default one) as files the app
/// can show; `None` when the variant has none. Previews that cannot be read give a PRF-05
/// warning and count as none.
///
/// The files live in `cache/previews/<id>/<lang>/<key>/` in the Formwork folder `home`.
/// The key is a digest of what the Word pages draw and of the preview entries, as the
/// package's zip directory declares them ([`formwork_core::family::PreviewSummary`]), so
/// new images get new paths, and images copied before show again with no read of the
/// package's templates or images: only `profile.yaml`, its zip directories and the
/// preview record. For the uninstalled built-in `default`, the key is the hash of the
/// built-in profile, and the folder is where a render of it is kept. Without one, the
/// built-in shows the previews shipped with it, with no render. Each call removes what is
/// stale in the folder of the profile: the other images of the variant, the variants the
/// profile no longer has, and the theme previews of a language or a theme part it no
/// longer has. The profiles no longer installed go with [`prune_stale_previews`].
pub fn preview_files(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
) -> Result<Output<Option<Preview>>, Error> {
    let shown = shown_files(store, home, id, lang)?;
    Ok(Output {
        value: shown.value.map(|shown| shown.preview),
        warnings: shown.warnings,
    })
}

/// A variant's previews with whether they are stale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CurrentPreview {
    /// The images and their record.
    #[serde(flatten)]
    pub preview: Preview,
    /// The images were rendered before a change counted in the hash of what the Word pages
    /// draw (template, styles, typography, layout; not the theme), or their record names no
    /// hash: they should be rendered again.
    pub stale: bool,
}

/// [`preview_files`] with whether the previews are stale, from one read of the profile.
pub fn current_previews(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
) -> Result<Output<Option<CurrentPreview>>, Error> {
    let shown = shown_files(store, home, id, lang)?;
    Ok(Output {
        value: shown.value.map(|shown| CurrentPreview {
            stale: shown.preview.record.hash.as_deref() != Some(shown.word_hash.as_str()),
            preview: shown.preview,
        }),
        warnings: shown.warnings,
    })
}

/// A variant's previews as files to show, with the Word hash of the profile they belong to
/// ([`formwork_core::FamilyPackage::word_hash`]).
struct Shown {
    preview: Preview,
    word_hash: String,
}

/// [`preview_files`] with the Word hash of the profile, and the warnings of reading it.
fn shown_files(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
) -> Result<Output<Option<Shown>>, Error> {
    if is_built_in(store, id)? {
        let package = store.load(id)?;
        let lang = variant_key(&package.family, lang)?;
        clear_removed(home, &package.family)?;
        let word_hash = package.word_hash()?;
        let shown = built_in_previews(home, &package, &lang)?;
        return Ok(Output {
            value: (shown.value).map(|preview| Shown { preview, word_hash }),
            warnings: [package.warnings, shown.warnings].concat(),
        });
    }
    let summary = store.load_summary(id)?;
    let lang = variant_key(&summary.family, lang)?;
    clear_removed(home, &summary.family)?;
    installed_previews(store, home, summary, &lang)
}

/// Removes from the preview cache of `family` in the Formwork folder `home` the variants it
/// no longer has, and the theme previews of a removed language or theme part.
fn clear_removed(home: &Path, family: &ProfileFamily) -> Result<(), Error> {
    let profile_dir = cache_root(home).join(&family.id);
    let variants = &family.variants;
    remove_entries(&profile_dir, |name| {
        name != THEME_PREVIEWS && !variants.contains_key(name)
    })?;
    match family.theme {
        Some(_) => remove_entries(&profile_dir.join(THEME_PREVIEWS), |name| {
            !variants.contains_key(name)
        }),
        None => remove_entries(&profile_dir, |name| name == THEME_PREVIEWS),
    }
}

/// Removes from the preview cache of the Formwork folder `home` the folders of every
/// profile `store` no longer has installed: at the app's start and after a profile is
/// removed. The built-in `default` is always there.
pub fn prune_stale_previews(store: &ProfileStore, home: &Path) -> Result<(), Error> {
    let installed: HashSet<String> = store.list_ids()?.into_iter().collect();
    remove_entries(&cache_root(home), |id| {
        id != DEFAULT_PROFILE_ID && !installed.contains(id)
    })
}

/// The previews of variant `lang` of the uninstalled built-in `default`, `package`, as
/// files in the cache of the Formwork folder `home` ([`preview_files`]), under the hash of
/// the built-in profile. The warnings are those of a cache that cannot be read, not those
/// of `package`.
fn built_in_previews(
    home: &Path,
    package: &FamilyPackage,
    lang: &str,
) -> Result<Output<Option<Preview>>, Error> {
    let variant_dir = cache_root(home).join(&package.family.id).join(lang);
    let hash = package.hash()?;
    let Output {
        value: stored,
        warnings,
    } = built_in_stored(home, package, lang, &hash)?;
    let Some(previews) = stored else {
        remove_entries(&variant_dir, |_| true)?;
        return Ok(Output {
            value: None,
            warnings,
        });
    };
    remove_entries(&variant_dir, |name| name != hash)?;
    let files = copy_images(&variant_dir.join(&hash), &previews.images)?;
    Ok(Output {
        value: Some(Preview {
            lang: lang.to_owned(),
            record: previews.record,
            files,
        }),
        warnings,
    })
}

/// The previews of variant `lang` of the installed profile `summary` stands for, as files
/// in the cache of the Formwork folder `home` ([`preview_files`]), with the warnings of
/// reading the package. A copy made before, which the folder's key names, shows with
/// nothing more read; else its previews are read ([`ProfileStore::load_previews`]) and
/// copied, with a record of the copy ([`SHOWN`]).
fn installed_previews(
    store: &ProfileStore,
    home: &Path,
    summary: PackageSummary,
    lang: &str,
) -> Result<Output<Option<Shown>>, Error> {
    let id = &summary.family.id;
    let variant_dir = cache_root(home).join(id).join(lang);
    let Some(entries) = summary.previews.get(lang) else {
        remove_entries(&variant_dir, |_| true)?;
        return Ok(Output {
            value: None,
            warnings: summary.warnings,
        });
    };
    let key = &entries.digest[..16];
    remove_entries(&variant_dir, |name| name != key)?;
    let folder = variant_dir.join(key);
    if let Some((record, files)) = shown_copy(&folder) {
        return Ok(Output {
            value: Some(Shown {
                preview: Preview {
                    lang: lang.to_owned(),
                    record: entries.record.clone(),
                    files,
                },
                word_hash: record.word_hash,
            }),
            warnings: summary.warnings,
        });
    }
    // The whole images may tell what their signatures did not (PRF-05).
    let read = (store.load_previews(id, Some(lang)))
        .map_err(|error| damaged_template(store, id, error))?
        .value;
    let Some(previews) = read.previews else {
        remove_entries(&variant_dir, |_| true)?;
        return Ok(Output {
            value: None,
            warnings: read.warnings,
        });
    };
    let files = copy_images(&folder, &previews.images)?;
    let record = ShownCopy {
        word_hash: read.word_hash,
        sizes: previews
            .images
            .iter()
            .map(|image| image.len() as u64)
            .collect(),
    };
    let json = serde_json::to_vec(&record).expect("a copy record serializes to JSON");
    write(&folder.join(SHOWN), &json)?;
    Ok(Output {
        value: Some(Shown {
            preview: Preview {
                lang: lang.to_owned(),
                record: previews.record,
                files,
            },
            word_hash: record.word_hash,
        }),
        warnings: read.warnings,
    })
}

/// The name of the file beside the images of an installed profile's previews in the cache
/// that records their copy ([`ShownCopy`]), written after them.
const SHOWN: &str = "shown.json";

/// What a copy of the previews of an installed profile's variant left in the cache, so that
/// showing them again reads nothing more from the package.
#[derive(Serialize, Deserialize)]
struct ShownCopy {
    /// The Word hash of the profile the images were copied from.
    word_hash: String,
    /// The size of each image, in page order.
    sizes: Vec<u64>,
}

/// The record of the copy in the cache `folder` and its images, when the record can be
/// read and each image has the size it records; else `None`.
fn shown_copy(folder: &Path) -> Option<(ShownCopy, Vec<PathBuf>)> {
    let bytes = read_if_present(&folder.join(SHOWN)).ok()??;
    let record: ShownCopy = serde_json::from_slice(&bytes).ok()?;
    let files: Vec<PathBuf> = (1..=record.sizes.len())
        .map(|n| folder.join(image_name(n)))
        .collect();
    let whole = |(file, size): (&PathBuf, &u64)| fs::metadata(file).is_ok_and(|m| m.len() == *size);
    files
        .iter()
        .zip(&record.sizes)
        .all(whole)
        .then_some((record, files))
}

/// Writes `images` in the cache `folder` as `1.png`, `2.png`… and returns their paths. A
/// file of the same size is left as it is: the folder's key names the images.
fn copy_images(folder: &Path, images: &[Vec<u8>]) -> Result<Vec<PathBuf>, Error> {
    let mut files = Vec::new();
    for (n, image) in images.iter().enumerate() {
        let path = folder.join(image_name(n + 1));
        if fs::metadata(&path).map(|m| m.len()).ok() != Some(image.len() as u64) {
            write(&path, image)?;
        }
        files.push(path);
    }
    Ok(files)
}

/// Writes the Word previews `preview` of profile `id`, as [`render_preview`] or
/// [`preview_files`] give them, to `folder` as `<id>-<lang>-<n>.png` (`profile preview
/// -o`), and returns their paths in page order. An existing file fails with
/// [`Error::OutputExists`] unless `force` is set, before anything is written
/// ([`check_preview_outputs`] checks before a render).
pub fn export_previews(
    preview: &Preview,
    id: &str,
    folder: &Path,
    force: bool,
) -> Result<Vec<PathBuf>, Error> {
    copy_previews(preview, id, &preview.lang, folder, force)
}

/// Copies the files of `preview` to `folder` as `<id>-<label>-<n>.png`, each name checked
/// before anything is written ([`ensure_absent`]).
fn copy_previews(
    preview: &Preview,
    id: &str,
    label: &str,
    folder: &Path,
    force: bool,
) -> Result<Vec<PathBuf>, Error> {
    let copies: Vec<PathBuf> = (1..=preview.files.len())
        .map(|n| output_name(folder, id, label, n))
        .collect();
    copies
        .iter()
        .try_for_each(|copy| ensure_absent(copy, force))?;
    for (file, copy) in preview.files.iter().zip(&copies) {
        write(copy, &read(file)?)?;
    }
    Ok(copies)
}

/// Fails with [`Error::OutputExists`] when `folder` holds a file that [`export_previews`]
/// may write for this variant (`lang`, else the default one), unless `force` is set. It
/// checks every name up to [`PREVIEW_PAGES`], so it can run before the images exist.
pub fn check_preview_outputs(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    folder: &Path,
    force: bool,
) -> Result<(), Error> {
    let lang = variant_key(&store.load_family(id)?, lang)?;
    (1..=PREVIEW_PAGES).try_for_each(|n| ensure_absent(&output_name(folder, id, &lang, n), force))
}

/// The stored previews of variant `lang` of the uninstalled built-in `default`, `package`,
/// whose hash is `hash`: a render kept in the cache comes first, else the previews shipped
/// with it. Previews of the cache that cannot be read give a PRF-05 warning, and the
/// shipped ones show; those of the package have theirs in `package.warnings`, which are not
/// repeated here.
fn built_in_stored(
    home: &Path,
    package: &FamilyPackage,
    lang: &str,
    hash: &str,
) -> Result<Output<Option<Previews>>, Error> {
    let mut warnings = Vec::new();
    let in_package = || package.previews.get(lang).cloned();
    let folder = built_in_folder(home, hash, lang);
    let Some(record) = read_if_present(&folder.join(PREVIEW_RECORD))? else {
        return Ok(Output {
            value: in_package(),
            warnings,
        });
    };
    let value = match Previews::read(&record, |n| read_if_present(&folder.join(image_name(n)))) {
        Ok(previews) => Some(previews),
        Err(reason) => {
            let id = &package.family.id;
            warnings.push(Warning::new(message::prf_05_previews(id, lang, reason)));
            in_package()
        }
    };
    Ok(Output { value, warnings })
}

/// Whether `id` names the built-in `default` while no installed profile replaces it.
fn is_built_in(store: &ProfileStore, id: &str) -> Result<bool, Error> {
    Ok(id == DEFAULT_PROFILE_ID && !store.is_installed(id)?)
}

/// The cache folder of the previews, in the Formwork folder `home`.
fn cache_root(home: &Path) -> PathBuf {
    home.join("cache").join("previews")
}

/// Where the images of variant `lang` of the uninstalled built-in `default` live: under
/// `hash`, the hash of the built-in profile, so a release with a new built-in starts
/// afresh.
fn built_in_folder(home: &Path, hash: &str, lang: &str) -> PathBuf {
    cache_root(home)
        .join(DEFAULT_PROFILE_ID)
        .join(lang)
        .join(hash)
}

/// The file name of preview image `n` (from 1).
fn image_name(n: usize) -> String {
    format!("{n}.png")
}

/// The file [`export_previews`] writes for image `n` (from 1) of variant `lang` of `id`.
fn output_name(folder: &Path, id: &str, lang: &str, n: usize) -> PathBuf {
    folder.join(format!("{id}-{lang}-{n}.png"))
}

/// The bytes of a file, `None` when it does not exist.
fn read_if_present(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Removes the entries of `folder` whose name `stale` accepts. A missing folder has none.
fn remove_entries(folder: &Path, stale: impl Fn(&str) -> bool) -> Result<(), Error> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let entry = entry?;
        if !stale(&entry.file_name().to_string_lossy()) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
