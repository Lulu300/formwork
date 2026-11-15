//! Profile previews (V3 D11): a sample document per variant, rendered once to PDF through
//! Word or LibreOffice, kept as images of its first pages in the profile package, and
//! copied to a cache folder from which the app shows them.

use std::fs;
use std::path::{Path, PathBuf};

use formwork_core::family::{Previews, UNDETERMINED};
use formwork_core::front_matter::field_date_format;
use formwork_core::profile::{PdfEngine, ProfileStore};
use formwork_core::version::{Bump, bump};
use formwork_core::{Error, FamilyPackage, FrontMatter, Output, Profile};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::convert::local_time;
use crate::files::{ensure_absent, read, write};
use crate::profiles::variant_key;

/// Most pages of the sample document kept as images.
pub const PREVIEW_PAGES: usize = 4;

/// Width of the preview images, in pixels.
pub const PREVIEW_WIDTH: u32 = 800;

/// What [`render_preview`] stored for one variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewInfo {
    /// Key of the variant, e.g. `fr`.
    pub lang: String,
    /// Number of pages of the sample document; the images show the first ones, at most
    /// [`PREVIEW_PAGES`].
    pub pages: usize,
    /// Engine that exported the sample: `word` or `libreoffice`.
    pub engine: String,
    /// When the images were made, local time `YYYY-MM-DDTHH:MM:SS`.
    pub date: String,
}

/// Renders the preview images of a profile variant and stores them in its package.
///
/// The variant is `lang`, else the default one; a language the family lacks is an error.
/// A sample document made from the variant ([`sample_markdown`]) is exported to PDF by
/// `engine`, else the variant's `pdf_engine` option, else `auto`, as a conversion would
/// (same engines, locks, time limit and Word folder), and its first [`PREVIEW_PAGES`]
/// pages become PNG images [`PREVIEW_WIDTH`] pixels wide. The work files are removed. The
/// profile hash does not change.
///
/// A failure changes nothing: the package keeps its earlier images, if any, and the
/// error is the engine's. A retry is a new call. Rendering the built-in `default`
/// installs it, as its first edit does.
pub fn render_preview(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    engine: Option<PdfEngine>,
) -> Result<Output<PreviewInfo>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let variant = package.resolve(Some(&key))?.value;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let markdown = sample_markdown(&variant.profile, &key, &today)?;

    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    let docx = formwork_docx::markdown_to_docx(&markdown, work.path(), &variant, &[], true)?;
    let mut warnings = docx.warnings;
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
        pages: pages.pages,
        engine: exported.value.id().to_owned(),
        date: local_time(),
        images: pages.images,
    };
    let info = PreviewInfo {
        lang: key.clone(),
        pages: previews.pages,
        engine: previews.engine.clone(),
        date: previews.date.clone(),
    };
    // The render takes seconds: store the images only in the profile they were made from.
    let mut current = store.load(id)?;
    if current.hash()? != package.hash()? {
        return Err(Error::Profile(format!(
            "profile {id} changed while its preview was rendered; render it again"
        )));
    }
    current.previews.insert(key, previews);
    store.save(&current)?;
    Ok(Output {
        value: info,
        warnings,
    })
}

/// The preview images of a profile variant (`lang`, else the default one) as files the app
/// can show, in page order; none when the variant has no previews.
///
/// The files live in `cache/previews/<id>/<lang>/<key>/` in the Formwork folder `home`,
/// where the key comes from the profile hash and the images, so new images get new paths.
/// Each call removes what is stale there: the other images of the variant, the variants
/// the profile no longer has, and the profiles no longer installed.
pub fn preview_files(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
) -> Result<Vec<PathBuf>, Error> {
    let package = store.load(id)?;
    let lang = variant_key(&package.family, lang)?;
    let root = home.join("cache").join("previews");
    remove_stale_profiles(&root, store)?;
    let profile_dir = root.join(id);
    remove_entries(&profile_dir, |name| {
        !package.family.variants.contains_key(name)
    })?;
    let images = stored_images(&package, &lang);
    let variant_dir = profile_dir.join(&lang);
    if images.is_empty() {
        remove_entries(&variant_dir, |_| true)?;
        return Ok(Vec::new());
    }
    let key = cache_key(&package, &lang, images)?;
    remove_entries(&variant_dir, |name| name != key)?;
    let folder = variant_dir.join(&key);
    let mut paths = Vec::new();
    for (n, image) in images.iter().enumerate() {
        let path = folder.join(format!("{}.png", n + 1));
        if fs::read(&path).ok().as_deref() != Some(image.as_slice()) {
            write(&path, image)?;
        }
        paths.push(path);
    }
    Ok(paths)
}

/// Writes the preview images of a profile variant (`lang`, else the default one) to
/// `folder` as `<id>-<lang>-<n>.png`, and returns their paths in page order. An existing
/// file fails with [`Error::OutputExists`] unless `force` is set, before anything is
/// written.
pub fn export_previews(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    folder: &Path,
    force: bool,
) -> Result<Vec<PathBuf>, Error> {
    let package = store.load(id)?;
    let lang = variant_key(&package.family, lang)?;
    let images = stored_images(&package, &lang);
    let paths: Vec<PathBuf> = (1..=images.len())
        .map(|n| folder.join(format!("{id}-{lang}-{n}.png")))
        .collect();
    for path in &paths {
        ensure_absent(path, force)?;
    }
    for (path, image) in paths.iter().zip(images) {
        write(path, image)?;
    }
    Ok(paths)
}

/// The Markdown of the sample document of `profile`, the variant `lang`, on the ISO date
/// `today`.
///
/// Every enabled field has a value: today for a date, the default or first option for a
/// choice, the first version of the field's format for the version (with one history
/// entry, so the version table shows), else the field label, else a readable form of
/// its key in the variant's language. The body is short, with two heading levels, so the
/// table of contents shows.
pub(crate) fn sample_markdown(profile: &Profile, lang: &str, today: &str) -> Result<String, Error> {
    let words = Words::of(lang);
    let mut front_matter = FrontMatter {
        profile: Some(profile.id.clone()),
        lang: (lang != UNDETERMINED).then(|| lang.to_owned()),
        ..FrontMatter::default()
    };
    let mut version_format = None;
    for (key, field) in &profile.fields {
        if field.disabled || field.target.is_none() {
            continue;
        }
        let source = field.source.as_deref().unwrap_or(key);
        if source == "version" {
            version_format = field.format.clone();
            continue;
        }
        let value = if field_date_format(profile, &front_matter, field, source).is_some() {
            today.to_owned()
        } else if let Some(first) = field.options.first() {
            field.default.clone().unwrap_or_else(|| first.clone())
        } else {
            field.label.clone().unwrap_or_else(|| words.readable(key))
        };
        // `toc`, `history` and `formwork` hold no text: such a field shows nothing.
        let _ = front_matter.set(source, &value);
    }
    let author = front_matter
        .author
        .first()
        .cloned()
        .unwrap_or_else(|| words.readable("author"));
    let first_version = |format: &str| Bump {
        format: format.to_owned(),
        major: false,
        changes: words.first_version.to_owned(),
        author: Some(author.clone()),
        date: today.to_owned(),
    };
    // A malformed version format still gives a sample: the plainest one.
    bump(
        &mut front_matter,
        &first_version(version_format.as_deref().unwrap_or("x.y")),
    )
    .or_else(|_| bump(&mut front_matter, &first_version("x.y")))?;

    let [first, purpose, scope, details, next] = words.headings;
    let text = words.text;
    Ok(format!(
        "{}\n# {first}\n\n{text}\n\n## {purpose}\n\n{text}\n\n## {scope}\n\n{text}\n\n# {details}\n\n## {next}\n\n{text}\n",
        front_matter.render()
    ))
}

/// The words of a sample document in one language.
struct Words {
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
    fn of(lang: &str) -> &'static Words {
        match lang {
            "fr" => &FRENCH,
            "de" => &GERMAN,
            _ => &ENGLISH,
        }
    }

    /// The readable name of a front matter key: its name for a reserved key, else the key
    /// with spaces for `_` and `-` and a capital first letter.
    fn readable(&self, key: &str) -> String {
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

/// The stored preview images of variant `lang` of `package`; none without previews.
fn stored_images<'a>(package: &'a FamilyPackage, lang: &str) -> &'a [Vec<u8>] {
    package
        .previews
        .get(lang)
        .map(|previews| previews.images.as_slice())
        .unwrap_or_default()
}

/// The name of the cache folder of the images of variant `lang`: a digest of the profile
/// hash, the language and the images.
fn cache_key(package: &FamilyPackage, lang: &str, images: &[Vec<u8>]) -> Result<String, Error> {
    let mut hasher = Sha256::new();
    hasher.update(package.hash()?.as_bytes());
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
        id != formwork_core::profile::DEFAULT_PROFILE_ID && !store.is_installed(id).unwrap_or(false)
    })
}

/// Removes the entries of `folder` whose name `stale` accepts. A missing folder has none.
fn remove_entries(folder: &Path, stale: impl Fn(&str) -> bool) -> Result<(), Error> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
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
    use formwork_core::profile::Field;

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
        profile.fields["access"].default = Some("Limitée".into());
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
    fn readable_keys() {
        assert_eq!(ENGLISH.readable("issued-on_date"), "Issued on date");
        assert_eq!(FRENCH.readable("status"), "Statut");
        assert_eq!(ENGLISH.readable(""), "");
    }
}
