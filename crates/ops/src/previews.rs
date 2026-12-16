//! Profile previews (V3 D11): a sample document per variant, rendered once to PDF through
//! Word or LibreOffice, kept as images of its first pages in the profile package, and
//! copied to a cache folder from which the app shows them. The theme part has its own
//! previews and web page, made by the CLI's helpers in a few tens of milliseconds and kept
//! in the cache only, never in the package; the cache is read before anything is made.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use formwork_core::family::{
    PREVIEW_PAGES, PREVIEW_RECORD, PackageSummary, PreviewRecord, Previews, UNDETERMINED,
};
use formwork_core::front_matter::field_date_format;
use formwork_core::message;
use formwork_core::profile::{
    DEFAULT_PROFILE_ID, Field, FieldDefault, PdfEngine, ProfileStore, package_file,
};
use formwork_core::theme::PageSize;
use formwork_core::version::{Bump, bump};
use formwork_core::{
    Error, FamilyPackage, FrontMatter, Output, Profile, ProfileFamily, ProfilePackage, Warning,
};
use formwork_typst_writer::{Render, Rendered, TypstCompiler, TypstJob, compile_warnings};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::convert::{add_once, damaged_template, export_docx, local_time};
use crate::document::today;
use crate::files::{ensure_absent, read, write};
use crate::helper::Cancel;
use crate::profiles::variant_key;
use crate::theme_pdf::CliCompiler;

/// Width of the preview images, in pixels.
pub const PREVIEW_WIDTH: u32 = 800;

/// The cache folder of a profile's theme previews, beside those of its languages: no
/// language key is this word.
const THEME_PREVIEWS: &str = "theme";

/// The engine a theme preview record names.
const THEME_ENGINE: &str = "theme";

/// The Formwork version, part of the theme preview cache key: a new release may draw the
/// themes differently.
const VERSION: &str = env!("CARGO_PKG_VERSION");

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
/// with a PRF-05 warning.
pub fn render_preview(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    engine: Option<PdfEngine>,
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
    let exported = export_docx(&source, &pdf, engine, &mut warnings)?;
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

/// Renders the theme previews of a profile variant (`lang`, else the default one), or
/// finds them in the cache, and returns them as files in the Formwork folder `home`
/// (`profile preview --part theme`, MCP `render_profile_preview` with `part: theme`):
/// [`render_theme_pages`] of the first [`PREVIEW_PAGES`] pages.
pub fn render_theme_preview(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    cli: Option<&Path>,
) -> Result<Output<Preview>, Error> {
    render_theme_pages(
        store,
        home,
        id,
        lang,
        cli,
        PREVIEW_PAGES,
        &Cancel::default(),
    )
}

/// [`render_theme_preview`] of the first `max_pages` pages only (1 to [`PREVIEW_PAGES`]),
/// for a caller that shows fewer, such as the theme gallery's first page.
///
/// A sample document made from the variant ([`sample_markdown`], every enabled field
/// filled) goes through the variant's theme into PNG images [`PREVIEW_WIDTH`] pixels
/// wide, compiled by the theme helper of the `formwork` CLI at `cli`
/// ([`crate::theme_pdf`]). They live in `cache/previews/<id>/theme/<lang>/<key>/`, the key
/// a digest of what the profile hash covers ([`formwork_core::family::PackageSummary`]),
/// the language and the Formwork version: a profile, logo or release that changes renders
/// afresh, and older keys of that language are removed. The cache is read first, from
/// `profile.yaml` and the zip directories of the package alone: images of as many pages
/// there come back with no render, with the warnings of their render. Nothing goes into the
/// package. A profile without a theme
/// fails with [`Error::Usage`]; without a CLI, or when the helper fails, with
/// [`Error::Pdf`]. Once `cancel` is cancelled, a render under way kills its helper and
/// fails with the error [`Cancel::caused`] recognises; nothing is cached then.
pub fn render_theme_pages(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    cli: Option<&Path>,
    max_pages: usize,
    cancel: &Cancel,
) -> Result<Output<Preview>, Error> {
    let Output {
        value: sample,
        mut warnings,
    } = ThemeSample::of(store, id, lang)?;
    let folder = sample.folder(home);
    let wanted = max_pages.clamp(1, PREVIEW_PAGES);
    if let Some(cached) = cached_render(&folder)?
        && let Some(files) = cached_images(&folder, &cached, wanted)
    {
        // A warning cannot be read back: a render that warned writes its job again
        // (milliseconds), never compiles it.
        if cached.writer_warned || !cached.notes.is_empty() {
            let job = sample.typst_job(&sample.variant(store)?)?;
            warnings.extend(job.warnings);
            warnings.extend(compile_warnings(&job.value, &cached.notes.into()));
        }
        return Ok(Output {
            value: Preview {
                lang: sample.key,
                record: cached.record,
                files,
            },
            warnings,
        });
    }
    let variant = sample.variant(store)?;
    let job = sample.typst_job(&variant)?;
    let Some(cli) = cli else {
        return Err(Error::Pdf(message::pdf_failed(
            "Typst",
            "no formwork CLI to run the theme helper",
        )));
    };
    let render = Render::Png {
        ppi: preview_ppi(variant.theme.as_ref().and_then(|theme| theme.page)),
        pages: wanted,
    };
    let rendered = CliCompiler::new(cli)
        .with_cancel(cancel.clone())
        .compile(&job.value, render)
        .map_err(|reason| {
            if cancel.is_cancelled() {
                Cancel::error()
            } else {
                Error::Pdf(message::pdf_failed("Typst", reason))
            }
        })?;
    let writer_warned = !job.warnings.is_empty();
    warnings.extend(job.warnings);
    warnings.extend(compile_warnings(&job.value, &rendered));
    let cached = CachedRender {
        record: PreviewRecord {
            pages: rendered.pages,
            engine: THEME_ENGINE.to_owned(),
            date: local_time(),
            hash: Some(variant.hash.clone()),
        },
        drawn: rendered.files.len(),
        writer_warned,
        notes: RenderNotes::from(&rendered),
    };
    clear_other_keys(&folder)?;
    remove_entries(&folder, |name| name != PAGE)?;
    let mut files = Vec::new();
    for (n, image) in rendered.files.iter().enumerate() {
        let path = folder.join(image_name(n + 1));
        write(&path, image)?;
        files.push(path);
    }
    let json = serde_json::to_vec(&cached).expect("a render record serializes to JSON");
    write(&folder.join(RENDER), &json)?;
    files.truncate(cached.record.pages.min(wanted));
    Ok(Output {
        value: Preview {
            lang: sample.key,
            record: cached.record,
            files,
        },
        warnings,
    })
}

/// The web page of the sample document of a profile variant (`lang`, else the default
/// one) through its theme: the same sample as [`render_theme_preview`], made into one
/// self-contained page by the web page helper of the `formwork` CLI at `cli`
/// ([`crate::web_page`]). Returns the page's HTML; nothing is written in the Formwork
/// folder ([`render_theme_page_cached`] keeps it there). A profile without a theme fails
/// with [`Error::Usage`]; without a CLI, or when the helper fails, with the error of the
/// conversion. Once `cancel` is cancelled, it fails with the error [`Cancel::caused`]
/// recognises.
pub fn render_theme_page(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    cli: Option<&Path>,
    cancel: &Cancel,
) -> Result<Output<String>, Error> {
    theme_page(store, &ThemeSample::of(store, id, lang)?.value, cli, cancel)
}

/// [`render_theme_page`], kept in the cache of the Formwork folder `home` beside the
/// theme previews of the same sample (`cache/previews/<id>/theme/<lang>/<key>/page.html`),
/// so that showing the page after the PDF, or again, makes it once. The cache is read
/// first. A page whose conversion warned beyond the profile's own warnings, such as one
/// made without its fonts (SMP-07), is not kept: the next call makes it again.
pub fn render_theme_page_cached(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    cli: Option<&Path>,
    cancel: &Cancel,
) -> Result<Output<String>, Error> {
    let Output {
        value: sample,
        warnings,
    } = ThemeSample::of(store, id, lang)?;
    let folder = sample.folder(home);
    let page = folder.join(PAGE);
    if let Some(html) = read_if_present(&page)? {
        return Ok(Output {
            value: String::from_utf8_lossy(&html).into_owned(),
            warnings,
        });
    }
    let made = theme_page(store, &sample, cli, cancel)?;
    if made.warnings.iter().all(|w| warnings.contains(w)) {
        clear_other_keys(&folder)?;
        write(&page, made.value.as_bytes())?;
    }
    Ok(made)
}

/// The web page of `sample`, of a profile installed in `store` ([`render_theme_page`]).
fn theme_page(
    store: &ProfileStore,
    sample: &ThemeSample,
    cli: Option<&Path>,
    cancel: &Cancel,
) -> Result<Output<String>, Error> {
    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    let input = work.path().join("sample.md");
    write(&input, sample.markdown(&sample.variant(store)?)?.as_bytes())?;
    let converted = crate::convert(
        store,
        &crate::ConvertRequest {
            input,
            to: vec![crate::Format::Html],
            profile: Some(sample.id.clone()),
            lang: Some(sample.key.clone()),
            on_existing: crate::OnExisting::Replace,
            diagram_cli: cli.map(Path::to_path_buf),
            cancel: cancel.clone(),
            ..crate::ConvertRequest::default()
        },
    )?;
    // A cancelled helper leaves a page without its fonts: it is never shown nor cached.
    if cancel.is_cancelled() {
        return Err(Cancel::error());
    }
    Ok(Output {
        value: crate::files::read_text(&converted.value.output)?,
        warnings: converted.warnings,
    })
}

/// The theme sample of a profile variant, from which its theme previews and its web page
/// are made, and the key of the cache folder that keeps them, known from the package's
/// `profile.yaml` and zip directories before anything is read or rendered.
struct ThemeSample {
    /// The profile id.
    id: String,
    /// Key of the variant, e.g. `fr`.
    key: String,
    /// What stands for the profile hash ([`PackageSummary::digest`]).
    digest: String,
}

impl ThemeSample {
    /// The sample of variant `lang` (else the default one) of the profile `id` installed
    /// in `store`, with the warnings of reading its package. A profile without a theme
    /// fails with [`Error::Usage`].
    fn of(store: &ProfileStore, id: &str, lang: Option<&str>) -> Result<Output<Self>, Error> {
        let summary = store.load_summary(id)?;
        let key = variant_key(&summary.family, lang)?;
        if summary.family.theme.is_none() {
            return Err(Error::Usage(message::usage_no_theme(&summary.family.id)));
        }
        Ok(Output {
            value: Self {
                id: summary.family.id,
                key,
                digest: summary.digest,
            },
            warnings: summary.warnings,
        })
    }

    /// The cache folder of the sample in the Formwork folder `home`:
    /// `cache/previews/<id>/theme/<lang>/<key>/`.
    fn folder(&self, home: &Path) -> PathBuf {
        cache_root(home)
            .join(&self.id)
            .join(THEME_PREVIEWS)
            .join(&self.key)
            .join(theme_cache_key(&self.digest, &self.key))
    }

    /// The variant, merged with the family data, read from `store` without the other
    /// languages ([`ProfileStore::load_variant`]): what a render needs.
    fn variant(&self, store: &ProfileStore) -> Result<ProfilePackage, Error> {
        let loaded = store.load_variant(&self.id, Some(&self.key));
        Ok(loaded
            .map_err(|error| damaged_template(store, &self.id, error))?
            .value
            .variant)
    }

    /// The Markdown of the sample of `variant`, dated today.
    fn markdown(&self, variant: &ProfilePackage) -> Result<String, Error> {
        sample_markdown(&variant.profile, &self.key, &today())
    }

    /// The Typst job of the sample of `variant` and the warnings of writing it.
    fn typst_job(&self, variant: &ProfilePackage) -> Result<Output<TypstJob>, Error> {
        let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
        // The sample has no picture nor diagram to draw.
        formwork_typst_writer::write(
            &self.markdown(variant)?,
            work.path(),
            variant,
            &[],
            true,
            &crate::diagram::NoRenderer,
        )
    }
}

/// The record of the theme previews in the cache `folder`, if any.
fn cached_render(folder: &Path) -> Result<Option<CachedRender>, Error> {
    let bytes = read_if_present(&folder.join(RENDER))?;
    Ok(bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
}

/// The files in `folder` of the first `wanted` pages that `cached` drew, at most its page
/// count; `None` when it drew fewer, or one of them is missing or empty. The images are
/// not read: the folder's key names them.
fn cached_images(folder: &Path, cached: &CachedRender, wanted: usize) -> Option<Vec<PathBuf>> {
    let shown = cached.record.pages.min(wanted);
    if cached.drawn < shown {
        return None;
    }
    let files: Vec<PathBuf> = (1..=shown).map(|n| folder.join(image_name(n))).collect();
    let present = |file: &PathBuf| fs::metadata(file).is_ok_and(|m| m.len() > 0);
    files.iter().all(present).then_some(files)
}

/// Removes the other keys of the language of the cache `folder`.
fn clear_other_keys(folder: &Path) -> Result<(), Error> {
    let (Some(lang_dir), Some(key)) = (folder.parent(), folder.file_name()) else {
        return Ok(());
    };
    remove_entries(lang_dir, |name| name != key.to_string_lossy())
}

/// The name of the file beside cached theme previews that records their render
/// ([`CachedRender`]).
const RENDER: &str = "render.json";

/// The name of the cached web page of a theme sample ([`render_theme_page_cached`]).
const PAGE: &str = "page.html";

/// What a theme render left beside its images in the cache, so that a cache hit gives the
/// same preview and the same warnings.
#[derive(Serialize, Deserialize)]
struct CachedRender {
    /// What the images show.
    record: PreviewRecord,
    /// How many pages were drawn, from the first: a render asked for fewer than
    /// [`PREVIEW_PAGES`] serves only as many.
    drawn: usize,
    /// The Typst writer warned about the sample.
    writer_warned: bool,
    /// What the helper reported besides the images.
    notes: RenderNotes,
}

/// What a theme render reported besides its images ([`Rendered`]).
#[derive(Serialize, Deserialize)]
struct RenderNotes {
    missing_fonts: Vec<String>,
    uncovered: Vec<String>,
    warnings: Vec<String>,
    notices: Vec<String>,
}

impl RenderNotes {
    /// Whether the render reported nothing that gives a warning.
    fn is_empty(&self) -> bool {
        self.missing_fonts.is_empty()
            && self.uncovered.is_empty()
            && self.warnings.is_empty()
            && self.notices.is_empty()
    }
}

impl From<&Rendered> for RenderNotes {
    fn from(rendered: &Rendered) -> Self {
        Self {
            missing_fonts: rendered.missing_fonts.clone(),
            uncovered: rendered.uncovered.clone(),
            warnings: rendered.warnings.clone(),
            notices: rendered.notices.clone(),
        }
    }
}

impl From<RenderNotes> for Rendered {
    fn from(notes: RenderNotes) -> Self {
        Self {
            missing_fonts: notes.missing_fonts,
            uncovered: notes.uncovered,
            warnings: notes.warnings,
            notices: notes.notices,
            ..Rendered::default()
        }
    }
}

/// Writes the theme previews `preview` of profile `id` to `folder` as
/// `<id>-<lang>-theme-<n>.png` (`profile preview --part theme -o`), and returns their
/// paths in page order. An existing file fails with [`Error::OutputExists`] unless
/// `force` is set, before anything is written.
pub fn export_theme_previews(
    preview: &Preview,
    id: &str,
    folder: &Path,
    force: bool,
) -> Result<Vec<PathBuf>, Error> {
    let lang = format!("{}-{THEME_PREVIEWS}", preview.lang);
    copy_previews(preview, id, &lang, folder, force)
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

/// The pixels per inch that make a page of `size` [`PREVIEW_WIDTH`] pixels wide.
fn preview_ppi(size: Option<PageSize>) -> f32 {
    ppi_for_width(size, PREVIEW_WIDTH)
}

/// The pixels per inch that make a page of `size` `width` pixels wide.
fn ppi_for_width(size: Option<PageSize>, width: u32) -> f32 {
    let inches = match size {
        Some(PageSize::Letter) => 8.5,
        _ => 210.0 / 25.4,
    };
    width as f32 / inches
}

/// The Typst job of the first page of the sample of the built-in theme `theme` in `lang`,
/// to draw `width` pixels wide: the theme gallery's tile ([`crate::theme_pdf`]). The
/// profile is made in memory, with the fields of a new theme profile, so no package or
/// folder is written.
pub(crate) fn gallery_job(
    theme: &formwork_core::theme::ThemeId,
    lang: &str,
    width: u32,
) -> Result<(TypstJob, Render), Error> {
    let look =
        crate::themes::ThemeLook::from(formwork_core::theme::Theme::from_base(theme.clone()));
    let package = crate::themes::theme_package(
        theme.as_str(),
        "",
        look,
        &crate::profiles::FamilyInfo::default(),
        &[lang.to_owned()],
    )?;
    let variant = package.resolve(Some(lang))?.value;
    let sample = ThemeSample {
        id: package.family.id.clone(),
        key: variant.lang.clone(),
        digest: String::new(),
    };
    let job = sample.typst_job(&variant)?.value;
    let ppi = ppi_for_width(variant.theme.as_ref().and_then(|theme| theme.page), width);
    Ok((job, Render::Png { ppi, pages: 1 }))
}

/// The name of the cache folder of the theme sample of `lang`: a digest of what stands for
/// the profile hash ([`PackageSummary::digest`]), the language and the Formwork version.
fn theme_cache_key(digest: &str, lang: &str) -> String {
    let mut hasher = Sha256::new();
    for part in [digest, lang, VERSION] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())[..16].to_owned()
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

/// The Markdown of the sample document of `profile`, the variant `lang`, on the ISO date
/// `today`.
///
/// Every enabled field has a value (with a place, unless the language has no Word
/// template): today for a date, the default or first option for a
/// choice, the first version of the field's format for the version (with one history
/// entry, so the version table shows), else the field label, else a readable form of
/// its key in the variant's language. Fields that read one source key share its value,
/// which the first of them gives. The body is short, with two heading levels, so the
/// table of contents shows.
pub(crate) fn sample_markdown(profile: &Profile, lang: &str, today: &str) -> Result<String, Error> {
    let words = Words::of(lang);
    let mut front_matter = FrontMatter {
        profile: Some(profile.id.clone()),
        lang: (lang != UNDETERMINED).then(|| lang.to_owned()),
        ..FrontMatter::default()
    };
    let mut version_format = None;
    let mut sources = HashSet::new();
    for (key, field) in &profile.fields {
        // A language without a Word template shows its fields in the theme only.
        if field.disabled || field.target.is_none() && profile.template.is_some() {
            continue;
        }
        let source = field.source_or(key);
        if !sources.insert(source) {
            continue;
        }
        if source == "version" {
            version_format = field.format.clone();
            continue;
        }
        let value = sample_value(profile, key, field, today, words);
        // `toc`, `history` and `formwork` hold no text: such a field shows nothing.
        let _ = front_matter.set(source, &value);
    }
    let author = front_matter.author.first().cloned();
    record_first_version(
        &mut front_matter,
        version_format.as_deref(),
        author,
        today,
        words,
    )?;

    let [first, purpose, scope, details, next] = words.headings;
    let text = words.text;
    Ok(format!(
        "{}\n# {first}\n\n{text}\n\n## {purpose}\n\n{text}\n\n## {scope}\n\n{text}\n\n# {details}\n\n## {next}\n\n{text}\n",
        front_matter.render()
    ))
}

/// The sample value of the field `key` of `profile`, the version aside
/// ([`record_first_version`]): `today` (ISO) for a date, the default or first option for
/// a choice, else the field label, else a readable form of its key in the language of
/// `words` (free-text date fields included).
pub(crate) fn sample_value(
    profile: &Profile,
    key: &str,
    field: &Field,
    today: &str,
    words: &Words,
) -> String {
    let source = field.source_or(key);
    let no_front_matter = FrontMatter::default();
    let date = field_date_format(profile, &no_front_matter, field, source);
    if date.is_some() {
        today.to_owned()
    } else if let Some(first) = field.options.first() {
        match &field.default {
            Some(FieldDefault::Fixed(text)) => text.clone(),
            _ => first.clone(),
        }
    } else {
        field.label.clone().unwrap_or_else(|| words.readable(key))
    }
}

/// Gives `front_matter` the first version of the version `format` (`x.y` when it has
/// none or a malformed one), dated `today`, with one history entry by `author`, else a
/// readable "Author" in the language of `words`.
pub(crate) fn record_first_version(
    front_matter: &mut FrontMatter,
    format: Option<&str>,
    author: Option<String>,
    today: &str,
    words: &Words,
) -> Result<(), Error> {
    let author = author.unwrap_or_else(|| words.readable("author"));
    let first_version = |format: &str| Bump {
        format: format.to_owned(),
        major: false,
        changes: words.first_version.to_owned(),
        author: Some(author.clone()),
        date: today.to_owned(),
    };
    bump(front_matter, &first_version(format.unwrap_or("x.y")))
        .or_else(|_| bump(front_matter, &first_version("x.y")))
}

/// The words of a sample document in one language.
pub(crate) struct Words {
    /// Readable names of the reserved front matter keys.
    names: [(&'static str, &'static str); 7],
    /// Headings: two of level 1, each followed by level 2 ones, in body order.
    headings: [&'static str; 5],
    /// The text of each paragraph.
    text: &'static str,
    /// The changes of the first version, in the version table.
    first_version: &'static str,
}

const ENGLISH: Words = Words {
    names: [
        ("title", "Title"),
        ("subtitle", "Subtitle"),
        ("author", "Author"),
        ("date", "Date"),
        ("version", "Version"),
        ("status", "Status"),
        ("lang", "Language"),
    ],
    headings: ["Introduction", "Purpose", "Scope", "Details", "Next steps"],
    text: "This sample document shows the look of the template: cover page, version table, \
           table of contents, headings and body text.",
    first_version: "First version",
};

const FRENCH: Words = Words {
    names: [
        ("title", "Titre"),
        ("subtitle", "Sous-titre"),
        ("author", "Auteur"),
        ("date", "Date"),
        ("version", "Version"),
        ("status", "Statut"),
        ("lang", "Langue"),
    ],
    headings: [
        "Introduction",
        "Objet",
        "Périmètre",
        "Détails",
        "Prochaines étapes",
    ],
    text: "Ce document d’exemple montre l’aspect du modèle\u{a0}: page de garde, tableau des \
           versions, table des matières, titres et texte courant.",
    first_version: "Première version",
};

const GERMAN: Words = Words {
    names: [
        ("title", "Titel"),
        ("subtitle", "Untertitel"),
        ("author", "Autor"),
        ("date", "Datum"),
        ("version", "Version"),
        ("status", "Status"),
        ("lang", "Sprache"),
    ],
    headings: [
        "Einleitung",
        "Zweck",
        "Umfang",
        "Details",
        "Nächste Schritte",
    ],
    text: "Dieses Beispieldokument zeigt das Aussehen der Vorlage: Deckblatt, \
           Versionstabelle, Inhaltsverzeichnis, Überschriften und Fließtext.",
    first_version: "Erste Version",
};

impl Words {
    /// The words of the language `lang` (a variant key); English for a language without
    /// its own.
    pub(crate) fn of(lang: &str) -> &'static Words {
        match lang {
            "fr" => &FRENCH,
            "de" => &GERMAN,
            _ => &ENGLISH,
        }
    }

    /// The readable name of a front matter key: its name for a reserved key, else the key
    /// with spaces for `_` and `-` and a capital first letter.
    pub(crate) fn readable(&self, key: &str) -> String {
        if let Some((_, name)) = self.names.iter().find(|(reserved, _)| *reserved == key) {
            return (*name).to_owned();
        }
        let spaced = key.replace(['_', '-'], " ");
        let mut chars = spaced.trim().chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    }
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
mod tests {
    use super::*;

    fn field(target: &str) -> Field {
        Field {
            target: Some(target.parse().unwrap()),
            ..Field::default()
        }
    }

    /// A profile with labelled, unlabelled, date, version, choice and disabled fields.
    fn profile() -> Profile {
        let mut profile: Profile = serde_json::from_value(serde_json::json!({
            "id": "corp", "name": "Corp", "template": "t.docx", "body": { "start": "marker" }
        }))
        .unwrap();
        let mut title = field("cc:title");
        title.label = Some("Titre du document".into());
        let mut issued = field("text:JJ/MM/AAAA");
        issued.source = Some("date".into());
        issued.format = Some("dd/MM/yyyy".into());
        let mut version = field("text:x.yz");
        version.format = Some("x.yz".into());
        let mut access = field("choice:Accès");
        access.options = vec!["Libre".into(), "Limitée".into()];
        let mut status = field("cc:status");
        status.disabled = true;
        for (key, field) in [
            ("title", title),
            ("subtitle", field("cc:subtitle")),
            ("approval_owner", field("text:Prénom NOM")),
            ("issued", issued),
            ("version", version),
            ("access", access),
            ("status", status),
        ] {
            profile.fields.insert(key.into(), field);
        }
        profile
    }

    fn front_matter(markdown: &str) -> FrontMatter {
        formwork_core::front_matter::parse(markdown)
            .unwrap()
            .value
            .0
    }

    #[test]
    fn the_sample_fills_every_enabled_field_in_the_variant_language() {
        let markdown = sample_markdown(&profile(), "fr", "2026-11-16").unwrap();
        let fm = front_matter(&markdown);
        assert_eq!(fm.title.as_deref(), Some("Titre du document"));
        assert_eq!(fm.subtitle.as_deref(), Some("Sous-titre"));
        assert_eq!(fm.date.as_deref(), Some("2026-11-16"));
        assert_eq!(fm.version.as_deref(), Some("1.00"));
        assert_eq!(fm.status, None, "a disabled field stays empty");
        assert_eq!(fm.lang.as_deref(), Some("fr"));
        assert_eq!(fm.profile.as_deref(), Some("corp"));
        let custom: Vec<(&str, String)> = fm
            .custom
            .iter()
            .map(|(key, value)| (key.as_str(), format!("{value:?}")))
            .collect();
        assert_eq!(
            custom,
            [
                ("approval_owner", "Scalar(\"Approval owner\")".to_string()),
                ("access", "Scalar(\"Libre\")".to_string()),
            ]
        );
        let entry = &fm.history[0];
        assert_eq!(
            (entry.version.as_str(), entry.date.as_str()),
            ("1.00", "2026-11-16")
        );
        assert_eq!(entry.changes.as_deref(), Some("Première version"));
        assert_eq!(entry.author.as_deref(), Some("Auteur"));
        for heading in [
            "\n# Introduction\n",
            "\n## Objet\n",
            "\n## Prochaines étapes\n",
        ] {
            assert!(markdown.contains(heading), "{heading:?} in {markdown}");
        }
    }

    #[test]
    fn other_languages_get_their_own_words_or_english() {
        let german = sample_markdown(&profile(), "de", "2026-11-16").unwrap();
        assert!(german.contains("subtitle: Untertitel"), "{german}");
        assert!(german.contains("## Nächste Schritte"), "{german}");
        let other = sample_markdown(&profile(), "und", "2026-11-16").unwrap();
        let fm = front_matter(&other);
        assert_eq!(fm.subtitle.as_deref(), Some("Subtitle"));
        assert_eq!(fm.lang, None);
        assert_eq!(fm.history[0].changes.as_deref(), Some("First version"));
    }

    #[test]
    fn a_choice_takes_its_default_and_a_bad_version_format_the_plainest_one() {
        let mut profile = profile();
        profile.fields["access"].default = Some(FieldDefault::Fixed("Limitée".into()));
        profile.fields["version"].format = Some("v1".into());
        let fm = front_matter(&sample_markdown(&profile, "en", "2026-11-16").unwrap());
        assert!(
            fm.custom
                .iter()
                .any(|(key, value)| key == "access" && format!("{value:?}").contains("Limitée"))
        );
        assert_eq!(fm.version.as_deref(), Some("1.0"));
    }

    #[test]
    fn fields_sharing_a_source_take_the_value_of_the_first() {
        // O2: a second field reading `title` does not overwrite its sample value.
        let mut profile = profile();
        let mut footer = field("text:TITRE");
        footer.source = Some("title".into());
        profile.fields.insert("footer_title".into(), footer);
        let fm = front_matter(&sample_markdown(&profile, "fr", "2026-11-16").unwrap());
        assert_eq!(fm.title.as_deref(), Some("Titre du document"));
    }

    #[test]
    fn readable_keys() {
        assert_eq!(ENGLISH.readable("issued-on_date"), "Issued on date");
        assert_eq!(FRENCH.readable("status"), "Statut");
        assert_eq!(ENGLISH.readable(""), "");
    }

    #[test]
    fn a_theme_preview_cache_hit_runs_neither_the_writer_nor_a_helper() {
        let home = tempfile::Builder::new()
            .prefix("formwork-")
            .tempdir()
            .unwrap();
        let store = ProfileStore::new(home.path().join("profiles"));
        // Custom Typst that is not UTF-8: writing the job fails, so only a hit succeeds.
        let mut package = FamilyPackage::of_built_in_theme("report".parse().unwrap(), "en");
        package.family.id = "acme".into();
        let custom = serde_json::json!({ "typst": "theme/custom.typ" });
        package.family.theme.as_mut().unwrap().custom = serde_json::from_value(custom).unwrap();
        (package.theme_files).insert("theme/custom.typ".into(), b"\xff".to_vec());
        store.install(&package).unwrap();
        let render = |pages| {
            render_theme_pages(
                &store,
                home.path(),
                "acme",
                None,
                None,
                pages,
                &Cancel::default(),
            )
        };
        assert!(matches!(render(1), Err(Error::Usage(_))));

        // The cache as a render of the first page of three leaves it.
        let folder = ThemeSample::of(&store, "acme", None)
            .unwrap()
            .value
            .folder(home.path());
        write(&folder.join(image_name(1)), b"\x89PNG").unwrap();
        let cached = CachedRender {
            record: PreviewRecord {
                pages: 3,
                engine: THEME_ENGINE.into(),
                date: "2026-12-07T10:00:00".into(),
                hash: None,
            },
            drawn: 1,
            writer_warned: false,
            notes: RenderNotes::from(&Rendered::default()),
        };
        write(&folder.join(RENDER), &serde_json::to_vec(&cached).unwrap()).unwrap();
        let hit = render(1).unwrap();
        assert_eq!(hit.value.files, [folder.join("1.png")]);
        assert_eq!(hit.value.record, cached.record);
        assert!(hit.warnings.is_empty(), "{:?}", hit.warnings);
        // Two pages were not drawn: a miss, which writes the job.
        assert!(matches!(render(2), Err(Error::Usage(_))));
    }

    /// A preview reads back from its JSON as it was written, its record included.
    #[test]
    fn a_preview_reads_back_from_its_json() {
        let preview = Preview {
            lang: "fr".into(),
            record: PreviewRecord {
                pages: 3,
                engine: "libreoffice".into(),
                date: "2026-12-16T10:00:00".into(),
                hash: Some("abc".into()),
            },
            files: vec!["/home/cache/fr/1.png".into()],
        };
        let json = serde_json::to_string(&preview).unwrap();
        assert_eq!(serde_json::from_str::<Preview>(&json).unwrap(), preview);
    }
}
