//! Profile previews (V3 D11): a sample document per variant, rendered once to PDF through
//! Word or LibreOffice, kept as images of its first pages in the profile package, and
//! copied to a cache folder from which the app shows them. The theme part has its own
//! previews, rendered by the CLI's theme helper in a few tens of milliseconds and kept in
//! the cache only, never in the package.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use formwork_core::family::{PREVIEW_PAGES, PREVIEW_RECORD, PreviewRecord, Previews, UNDETERMINED};
use formwork_core::front_matter::field_date_format;
use formwork_core::message;
use formwork_core::profile::{DEFAULT_PROFILE_ID, Field, FieldDefault, PdfEngine, ProfileStore};
use formwork_core::theme::PageSize;
use formwork_core::version::{Bump, bump};
use formwork_core::{Error, FamilyPackage, FrontMatter, Output, Profile, ProfilePackage, Warning};
use formwork_typst_writer::{Render, Rendered, TypstCompiler, compile_warnings};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::convert::local_time;
use crate::document::today;
use crate::files::{ensure_absent, read, write};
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

/// The preview images of one variant, as files to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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
/// (same engines, locks, time limit and Word folder), and its first [`PREVIEW_PAGES`]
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
    let package = store.load(id)?;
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
    let mut warnings = [package.warnings.clone(), docx.warnings].concat();
    let source = work.path().join("sample.docx");
    let pdf = work.path().join("sample.pdf");
    write(&source, &docx.value)?;
    let engine = engine
        .or(variant.profile.options.pdf_engine)
        .unwrap_or(PdfEngine::Auto);
    let exported = formwork_pdf::export(&source, &pdf, engine)?;
    warnings.extend(exported.warnings);
    let pages =
        formwork_pdf::page_images(&read(&pdf)?, exported.value, PREVIEW_PAGES, PREVIEW_WIDTH)?;
    let previews = Previews {
        record: PreviewRecord {
            pages: pages.pages,
            engine: exported.value.id().to_owned(),
            date: local_time(),
            // What the Word pages draw: a theme edit leaves them current.
            hash: Some(package.word_hash()?),
        },
        images: pages.images,
    };

    if is_built_in(store, id)? {
        // An installed copy would stop later releases from updating the built-in profile.
        let folder = built_in_folder(home, &package, &key)?;
        remove_entries(&folder, |_| true)?;
        write(
            &folder.join(PREVIEW_RECORD),
            previews.record_yaml()?.as_bytes(),
        )?;
        for (n, image) in previews.images.iter().enumerate() {
            write(&folder.join(image_name(n + 1)), image)?;
        }
    } else {
        // The render takes seconds: store the images only in the profile they show.
        let mut current = store.load(id)?;
        if current.word_hash()? != package.word_hash()? {
            return Err(Error::Profile(format!(
                "profile {id} changed while its preview was rendered; render it again"
            )));
        }
        current.previews.insert(key.clone(), previews);
        store.install(&current)?;
    }
    let shown = preview_files(store, home, id, Some(&key))?;
    warnings.extend(shown.warnings);
    let preview = shown.value.ok_or_else(|| {
        Error::Profile(format!("profile {id} lost its {key} previews once stored"))
    })?;
    Ok(Output {
        value: preview,
        warnings,
    })
}

/// The preview images of a profile variant (`lang`, else the default one) as files the app
/// can show; `None` when the variant has none. Previews that cannot be read give a PRF-05
/// warning and count as none.
///
/// The files live in `cache/previews/<id>/<lang>/<key>/` in the Formwork folder `home`.
/// The key comes from the profile hash and the images, so new images get new paths; for
/// the uninstalled built-in `default`, it is the hash of the built-in profile, and the
/// folder is where a render of it is kept. Without one, the built-in shows the previews
/// shipped with it, with no render. Each call removes what is stale there: the other
/// images of the variant, the variants the profile no longer has, the theme previews of a
/// language or a theme part it no longer has, and the profiles no longer installed.
pub fn preview_files(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
) -> Result<Output<Option<Preview>>, Error> {
    let package = store.load(id)?;
    let lang = variant_key(&package.family, lang)?;
    let root = cache_root(home);
    remove_stale_profiles(&root, store)?;
    let profile_dir = root.join(id);
    remove_entries(&profile_dir, |name| {
        name != THEME_PREVIEWS && !package.family.variants.contains_key(name)
    })?;
    // Theme previews of a removed theme part, or of a removed language.
    let theme_dir = profile_dir.join(THEME_PREVIEWS);
    match package.family.theme {
        Some(_) => remove_entries(&theme_dir, |name| {
            !package.family.variants.contains_key(name)
        })?,
        None => remove_entries(&profile_dir, |name| name == THEME_PREVIEWS)?,
    }
    let variant_dir = profile_dir.join(&lang);
    let Output {
        value: stored,
        warnings,
    } = stored_previews(store, home, &package, &lang)?;
    let Some(previews) = stored else {
        remove_entries(&variant_dir, |_| true)?;
        return Ok(Output {
            value: None,
            warnings,
        });
    };
    let key = if is_built_in(store, id)? {
        package.hash()?
    } else {
        cache_key(&package, &lang, &previews.images)?
    };
    remove_entries(&variant_dir, |name| name != key)?;
    let folder = variant_dir.join(&key);
    let mut files = Vec::new();
    for (n, image) in previews.images.iter().enumerate() {
        let path = folder.join(image_name(n + 1));
        if fs::read(&path).ok().as_deref() != Some(image.as_slice()) {
            write(&path, image)?;
        }
        files.push(path);
    }
    Ok(Output {
        value: Some(Preview {
            lang,
            record: previews.record,
            files,
        }),
        warnings,
    })
}

/// Renders the theme previews of a profile variant (`lang`, else the default one), or
/// finds them in the cache, and returns them as files in the Formwork folder `home`
/// (`profile preview --part theme`, MCP `render_profile_preview` with `part: theme`).
///
/// A sample document made from the variant ([`sample_markdown`], every enabled field
/// filled) goes through the variant's theme into PNG images of its first
/// [`PREVIEW_PAGES`] pages, [`PREVIEW_WIDTH`] pixels wide, compiled by the theme helper of
/// the `formwork` CLI at `cli` ([`crate::theme_pdf`]). They live in
/// `cache/previews/<id>/theme/<lang>/<key>/`, the key a digest of the profile hash, the
/// language and the Formwork version: a profile, logo or release that changes renders
/// afresh, and older keys of that language are removed. Nothing goes into the package.
/// A profile without a theme fails with [`Error::Usage`]; without a CLI, or when the
/// helper fails, with [`Error::Pdf`].
pub fn render_theme_preview(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    cli: Option<&Path>,
) -> Result<Output<Preview>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let variant = package.resolve(Some(&key))?.value;
    if variant.theme.is_none() {
        return Err(Error::Usage(message::usage_no_theme(id)));
    }
    let variant = with_sample_slots(variant, Words::of(&key));
    let mut warnings = package.warnings.clone();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let markdown = sample_markdown(&variant.profile, &key, &today)?;
    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    // The sample has no picture nor diagram to draw.
    let job = formwork_typst_writer::write(
        &markdown,
        work.path(),
        &variant,
        &[],
        true,
        &crate::diagram::NoRenderer,
    )?;
    warnings.extend(job.warnings);
    let lang_dir = cache_root(home).join(id).join(THEME_PREVIEWS).join(&key);
    let folder = lang_dir.join(theme_cache_key(&package, &key)?);
    if let Some(record) = read_if_present(&folder.join(PREVIEW_RECORD))?
        && let Ok(previews) =
            Previews::read(&record, |n| read_if_present(&folder.join(image_name(n))))
        && let Some(notes) = read_if_present(&folder.join(NOTES))?
        && let Ok(notes) = serde_json::from_slice::<RenderNotes>(&notes)
    {
        // The warnings of the render come back with the images.
        warnings.extend(compile_warnings(&job.value, &notes.into()));
        return Ok(Output {
            value: preview_in(&folder, key, previews.record),
            warnings,
        });
    }
    let Some(cli) = cli else {
        return Err(Error::Pdf(message::pdf_failed(
            "Typst",
            "no formwork CLI to run the theme helper",
        )));
    };
    let render = Render::Png {
        ppi: preview_ppi(variant.theme.as_ref().and_then(|theme| theme.page)),
        pages: PREVIEW_PAGES,
    };
    let rendered = CliCompiler::new(cli)
        .compile(&job.value, render)
        .map_err(|reason| Error::Pdf(message::pdf_failed("Typst", reason)))?;
    warnings.extend(compile_warnings(&job.value, &rendered));
    let notes = serde_json::to_vec(&RenderNotes::from(&rendered)).expect("notes serialize");
    let previews = Previews {
        record: PreviewRecord {
            pages: rendered.pages,
            engine: THEME_ENGINE.to_owned(),
            date: local_time(),
            hash: Some(package.hash()?),
        },
        images: rendered.files,
    };
    remove_entries(&lang_dir, |_| true)?;
    for (n, image) in previews.images.iter().enumerate() {
        write(&folder.join(image_name(n + 1)), image)?;
    }
    write(&folder.join(NOTES), &notes)?;
    write(
        &folder.join(PREVIEW_RECORD),
        previews.record_yaml()?.as_bytes(),
    )?;
    Ok(Output {
        value: preview_in(&folder, key, previews.record),
        warnings,
    })
}

/// `variant` with the sample text of each theme text slot its theme leaves unset, in the
/// language of `words`, so that its theme previews show where each slot goes. A slot set
/// to `""` (none in this language) stays empty.
fn with_sample_slots(mut variant: ProfilePackage, words: &Words) -> ProfilePackage {
    if let Some(theme) = variant.theme.as_mut() {
        let slots = [&mut theme.notice, &mut theme.cover_note, &mut theme.closing];
        for (slot, sample) in slots.into_iter().zip(words.slots) {
            slot.get_or_insert_with(|| sample.to_owned());
        }
    }
    variant
}

/// The web page of the sample document of a profile variant (`lang`, else the default
/// one) through its theme: the same sample as [`render_theme_preview`], made into one
/// self-contained page by the web page helper of the `formwork` CLI at `cli`
/// ([`crate::web_page`]). Returns the page's HTML; nothing is written in the Formwork
/// folder. A profile without a theme fails with [`Error::Usage`]; without a CLI, or when
/// the helper fails, with the error of the conversion.
pub fn render_theme_page(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    cli: Option<&Path>,
) -> Result<Output<String>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let variant = package.resolve(Some(&key))?.value;
    if variant.theme.is_none() {
        return Err(Error::Usage(message::usage_no_theme(id)));
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    let input = work.path().join("sample.md");
    write(
        &input,
        sample_markdown(&variant.profile, &key, &today)?.as_bytes(),
    )?;
    let converted = crate::convert(
        store,
        &crate::ConvertRequest {
            input,
            to: vec![crate::Format::Html],
            profile: Some(id.to_owned()),
            lang: Some(key),
            on_existing: crate::OnExisting::Replace,
            diagram_cli: cli.map(Path::to_path_buf),
            ..crate::ConvertRequest::default()
        },
    )?;
    Ok(Output {
        value: crate::files::read_text(&converted.value.output)?,
        warnings: converted.warnings,
    })
}

/// The name of the file beside cached theme previews that keeps what their render
/// reported, so that a cache hit gives the same warnings.
const NOTES: &str = "notes.json";

/// What a theme render reported besides its images ([`Rendered`]).
#[derive(Serialize, Deserialize)]
struct RenderNotes {
    missing_fonts: Vec<String>,
    uncovered: Vec<String>,
    warnings: Vec<String>,
    notices: Vec<String>,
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
    let copies: Vec<PathBuf> = (1..=preview.files.len())
        .map(|n| output_name(folder, id, &lang, n))
        .collect();
    copies
        .iter()
        .try_for_each(|copy| ensure_absent(copy, force))?;
    for (file, copy) in preview.files.iter().zip(&copies) {
        write(copy, &read(file)?)?;
    }
    Ok(copies)
}

/// The preview of `lang` whose record is `record` and whose images are in `folder`.
fn preview_in(folder: &Path, lang: String, record: PreviewRecord) -> Preview {
    let files = (1..=record.pages.min(PREVIEW_PAGES))
        .map(|n| folder.join(image_name(n)))
        .collect();
    Preview {
        lang,
        record,
        files,
    }
}

/// The pixels per inch that make a page of `size` [`PREVIEW_WIDTH`] pixels wide.
fn preview_ppi(size: Option<PageSize>) -> f32 {
    let inches = match size {
        Some(PageSize::Letter) => 8.5,
        _ => 210.0 / 25.4,
    };
    PREVIEW_WIDTH as f32 / inches
}

/// The name of the cache folder of the theme previews of `lang`: a digest of the profile
/// hash, the language and the Formwork version.
fn theme_cache_key(package: &FamilyPackage, lang: &str) -> Result<String, Error> {
    let mut hasher = Sha256::new();
    for part in [package.hash()?.as_str(), lang, VERSION] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    Ok(format!("{:x}", hasher.finalize())[..16].to_owned())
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
    let lang = variant_key(&store.load(id)?.family, lang)?;
    (1..=PREVIEW_PAGES).try_for_each(|n| ensure_absent(&output_name(folder, id, &lang, n), force))
}

/// Writes the preview images of a profile variant (`lang`, else the default one) to
/// `folder` as `<id>-<lang>-<n>.png`, and returns their paths in page order. An existing
/// file fails with [`Error::OutputExists`] unless `force` is set, before anything is
/// written ([`check_preview_outputs`]). `home` is the Formwork folder.
pub fn export_previews(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    folder: &Path,
    force: bool,
) -> Result<Output<Vec<PathBuf>>, Error> {
    check_preview_outputs(store, id, lang, folder, force)?;
    let package = store.load(id)?;
    let lang = variant_key(&package.family, lang)?;
    let Output { value, warnings } = stored_previews(store, home, &package, &lang)?;
    let images = value.map(|previews| previews.images).unwrap_or_default();
    let mut paths = Vec::new();
    for (n, image) in images.iter().enumerate() {
        let path = output_name(folder, id, &lang, n + 1);
        write(&path, image)?;
        paths.push(path);
    }
    Ok(Output {
        value: paths,
        warnings,
    })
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
    /// The sample notice, cover note and closing text a theme preview shows where the
    /// theme leaves them unset.
    slots: [&'static str; 3],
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
    slots: ["Notice", "Cover note", "Closing text"],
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
    slots: ["Mention", "Note de garde", "Texte de fin"],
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
    slots: ["Vermerk", "Deckblattnotiz", "Schlusstext"],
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

/// The stored previews of variant `lang` of `package`: in the package. For the
/// uninstalled built-in `default`, a render kept in the cache comes first, else the
/// previews shipped with it. Previews of the cache that cannot be read give a PRF-05
/// warning, and the shipped ones show; those of the package already have theirs in
/// `package.warnings`.
fn stored_previews(
    store: &ProfileStore,
    home: &Path,
    package: &FamilyPackage,
    lang: &str,
) -> Result<Output<Option<Previews>>, Error> {
    let mut warnings = package.warnings.clone();
    let id = &package.family.id;
    if !is_built_in(store, id)? {
        return Ok(Output {
            value: package.previews.get(lang).cloned(),
            warnings,
        });
    }
    let folder = built_in_folder(home, package, lang)?;
    let Some(record) = read_if_present(&folder.join(PREVIEW_RECORD))? else {
        return Ok(Output {
            value: package.previews.get(lang).cloned(),
            warnings,
        });
    };
    let value = match Previews::read(&record, |n| read_if_present(&folder.join(image_name(n)))) {
        Ok(previews) => Some(previews),
        Err(reason) => {
            warnings.push(Warning::new(message::prf_05_previews(id, lang, reason)));
            package.previews.get(lang).cloned()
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
/// the hash of the built-in profile, so a release with a new built-in starts afresh.
fn built_in_folder(home: &Path, package: &FamilyPackage, lang: &str) -> Result<PathBuf, Error> {
    Ok(cache_root(home)
        .join(DEFAULT_PROFILE_ID)
        .join(lang)
        .join(package.hash()?))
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

/// The name of the cache folder of the images of variant `lang`: a digest of the hash of
/// what the Word pages draw, the language and the images.
fn cache_key(package: &FamilyPackage, lang: &str, images: &[Vec<u8>]) -> Result<String, Error> {
    let mut hasher = Sha256::new();
    hasher.update(package.word_hash()?.as_bytes());
    hasher.update([0]);
    hasher.update(lang.as_bytes());
    for image in images {
        hasher.update((image.len() as u64).to_le_bytes());
        hasher.update(image);
    }
    Ok(format!("{:x}", hasher.finalize())[..16].to_owned())
}

/// Removes the cache folders of the profiles `store` no longer has. The built-in
/// `default` is always there.
fn remove_stale_profiles(root: &Path, store: &ProfileStore) -> Result<(), Error> {
    remove_entries(root, |id| {
        id != DEFAULT_PROFILE_ID && !store.is_installed(id).unwrap_or(false)
    })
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
    fn a_theme_preview_shows_every_unset_slot_with_its_sample_text() {
        let mut variant = FamilyPackage::of_built_in_theme("report".parse().unwrap(), "fr")
            .resolve(None)
            .unwrap()
            .value;
        let theme = variant.theme.as_mut().unwrap();
        theme.notice = Some("DIFFUSION INTERNE".into());
        theme.closing = Some(String::new());
        let theme = with_sample_slots(variant, Words::of("fr")).theme.unwrap();
        assert_eq!(theme.notice.as_deref(), Some("DIFFUSION INTERNE"));
        assert_eq!(theme.cover_note.as_deref(), Some("Note de garde"));
        // None in this language stays none.
        assert_eq!(theme.closing.as_deref(), Some(""));
    }

    #[test]
    fn readable_keys() {
        assert_eq!(ENGLISH.readable("issued-on_date"), "Issued on date");
        assert_eq!(FRENCH.readable("status"), "Statut");
        assert_eq!(ENGLISH.readable(""), "");
    }
}
