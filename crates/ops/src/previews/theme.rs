//! The previews and the web page of a theme, made by the CLI's helpers in a few tens of
//! milliseconds and kept in the cache only, never in the package. The cache is read before
//! anything is made.

use std::fs;
use std::path::{Path, PathBuf};

use formwork_core::family::{PREVIEW_PAGES, PreviewRecord};
use formwork_core::message;
use formwork_core::profile::ProfileStore;
use formwork_core::theme::PageSize;
use formwork_core::{Error, Output, ProfilePackage};
use formwork_typst_writer::{Render, Rendered, TypstCompiler, TypstJob, compile_warnings};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::convert::{damaged_template, local_time};
use crate::document::today;
use crate::files::write;
use crate::helper::Cancel;
use crate::previews::sample::sample_markdown;
use crate::previews::{
    PREVIEW_WIDTH, Preview, cache_root, copy_previews, image_name, read_if_present, remove_entries,
};
use crate::profiles::variant_key;
use crate::theme_pdf::CliCompiler;

/// The cache folder of a profile's theme previews, beside those of its languages: no
/// language key is this word.
pub(super) const THEME_PREVIEWS: &str = "theme";

/// The engine a theme preview record names.
pub(super) const THEME_ENGINE: &str = "theme";

/// The Formwork version, part of the theme preview cache key: a new release may draw the
/// themes differently.
const VERSION: &str = env!("CARGO_PKG_VERSION");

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
    /// What stands for the profile hash ([`PackageSummary::digest`](formwork_core::family::PackageSummary::digest)).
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
/// the profile hash ([`PackageSummary::digest`](formwork_core::family::PackageSummary::digest)), the language and the Formwork version.
fn theme_cache_key(digest: &str, lang: &str) -> String {
    let mut hasher = Sha256::new();
    for part in [digest, lang, VERSION] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())[..16].to_owned()
}

#[cfg(test)]
mod tests;
