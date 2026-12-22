//! Reading a `.formwork-profile` zip: the whole package, one variant, a listing or one
//! entry, with bounds on what is inflated.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek};

use sha2::{Digest, Sha256};
use zip::ZipArchive;

use super::package::{FamilyPackage, VariantPackage};
use super::previews::{
    PreviewRecord, Previews, VariantPreviews, preview_image, preview_record, read_preview_image,
};
use super::template::{check_template, checked_template, template_lang};
use super::yaml::{Extras, Format, drop_engine_options, newer_format, read_family};
use super::{
    FORMAT_VERSION, MAX_ENTRY_BYTES, MAX_THEME_FILES, MAX_UNKNOWN_BYTES, PREVIEWS, PROFILE_YAML,
    ProfileFamily, TEMPLATES, THEME_FORMAT_VERSION,
};
use crate::archive::MEGABYTE;
use crate::profile::Profile;
use crate::theme::THEME_FOLDER;
use crate::warning::{Output, Warning};
use crate::{Error, message};

/// What `profile.yaml` and the zip directories of a profile package tell without reading
/// its templates, theme files, originals or preview images
/// ([`crate::profile::ProfileStore::load_summary`]): the family, the preview records, and digests
/// that change whenever the content they stand for may change, to find what was made from
/// the package before. A digest covers the size and the CRC-32 of each entry it stands
/// for, as the zip directory declares them, not the bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageSummary {
    /// The family, as in `profile.yaml`.
    pub family: ProfileFamily,
    /// The previews of the languages that have readable ones, by variant key.
    pub previews: BTreeMap<String, PreviewSummary>,
    /// Lowercase hex SHA-256 that stands for [`FamilyPackage::hash`]: of the same
    /// `profile.yaml` text, then of each template and theme file by path, size and CRC-32.
    pub digest: String,
    /// What reading the package gives, as [`FamilyPackage::family_from_reader`] gives them.
    pub warnings: Vec<Warning>,
}

/// The previews of one language in a [`PackageSummary`].
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSummary {
    /// What the images show.
    pub record: PreviewRecord,
    /// Lowercase hex SHA-256 that stands for [`FamilyPackage::word_hash`] and the preview
    /// entries of this language: the `profile.yaml` text of the Word hash, each template
    /// by path, size and CRC-32, the language, then the record and each image by size and
    /// CRC-32.
    pub digest: String,
}

/// Whether a package entry name is a plain relative path: no absolute path, colon, `..`,
/// `.`, empty part or backslash, so that no tool that unpacks the package writes outside it.
fn is_safe_entry(name: &str) -> bool {
    !name.contains(['\\', ':'])
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Whether the package entry `name` is a theme file: under [`THEME_FOLDER`].
fn is_theme_file(name: &str) -> bool {
    name.strip_prefix(THEME_FOLDER)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Reads one named entry of a package, at most [`MAX_ENTRY_BYTES`], or fails with a message
/// naming it.
pub(super) fn read_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>, Error> {
    read_limited(archive, name, MAX_ENTRY_BYTES)?.ok_or_else(|| too_large(name))
}

/// The error of a known entry past [`MAX_ENTRY_BYTES`].
fn too_large(name: &str) -> Error {
    Error::Profile(format!(
        "{name} in the package is larger than {} MB",
        MAX_ENTRY_BYTES / MEGABYTE
    ))
}

/// Fails as [`read_entry`] does when `name` is missing or too large, without reading it.
pub(super) fn check_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Result<(), Error> {
    declared_size(archive, name, MAX_ENTRY_BYTES)?
        .map(drop)
        .ok_or_else(|| too_large(name))
}

/// The size an entry declares, `None` past `limit`, without reading it.
fn declared_size<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    limit: u64,
) -> Result<Option<u64>, Error> {
    let entry = archive.by_name(name).map_err(|_| missing(name))?;
    Ok((entry.size() <= limit).then_some(entry.size()))
}

/// Reads one named entry of a package; `None` when it holds more than `limit` bytes. The
/// size is checked before reading and while reading, so a small entry that unpacks to a
/// huge one never fills the memory.
fn read_limited<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    limit: u64,
) -> Result<Option<Vec<u8>>, Error> {
    let entry = archive.by_name(name).map_err(|_| missing(name))?;
    let size = entry.size();
    Ok(crate::archive::read_limited(entry, size, limit)?)
}

/// The error of a package without the entry `name`.
pub(super) fn missing(name: &str) -> Error {
    Error::Profile(format!("package has no {name}"))
}

/// Opens a package as a zip.
fn open_archive<R: Read + Seek>(reader: R) -> Result<ZipArchive<R>, Error> {
    ZipArchive::new(reader).map_err(|e| Error::Profile(format!("not a zip file: {e}")))
}

/// Feeds `hasher` what comes before the bytes of a package entry in the profile hashes:
/// its path and its size.
pub(super) fn hash_header(hasher: &mut Sha256, path: &str, size: u64) {
    hasher.update(path.as_bytes());
    hasher.update([0]);
    hasher.update(size.to_le_bytes());
}

/// Feeds `hasher` the entry `name` of `archive` as its zip directory declares it: its path,
/// its size and its CRC-32, without reading it.
fn hash_declared<R: Read + Seek>(
    hasher: &mut Sha256,
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Result<(), Error> {
    let entry = archive.by_name(name).map_err(|_| missing(name))?;
    hash_header(hasher, name, entry.size());
    hasher.update(entry.crc32().to_le_bytes());
    Ok(())
}

/// What a read of a package keeps whole besides `profile.yaml`. The templates and files
/// it does not are checked from the zip directories, without being inflated, and kept
/// empty; the preview images are read as far as their PNG signature.
#[derive(Debug, Clone, Copy)]
enum Payloads<'a> {
    /// Every entry: a load.
    All,
    /// None: a listing.
    None,
    /// The previews of this variant and the theme files; its template is read apart.
    Variant(&'a str),
    /// The previews of this variant only.
    Previews(&'a str),
}

/// Which of the profile hashes a read computes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Hash {
    /// [`FamilyPackage::hash`].
    Profile,
    /// [`FamilyPackage::word_hash`].
    Word,
}

impl Payloads<'_> {
    /// Whether the templates are read whole.
    pub(super) fn templates(self) -> bool {
        matches!(self, Self::All)
    }

    /// Whether the preview images of the variant `lang` are read whole.
    pub(super) fn previews(self, lang: &str) -> bool {
        match self {
            Self::All => true,
            Self::None => false,
            Self::Variant(key) | Self::Previews(key) => key == lang,
        }
    }

    /// Whether the theme files are read whole.
    pub(super) fn theme_files(self) -> bool {
        matches!(self, Self::All | Self::Variant(_))
    }

    /// Whether the entries this Formwork does not know, the originals included, are read
    /// whole.
    pub(super) fn unknown_files(self) -> bool {
        matches!(self, Self::All)
    }
}

impl FamilyPackage {
    /// Reads a `.formwork-profile` zip, format 1, 2 or 3. A format 1 package becomes a
    /// family with one variant, in the language of its template ([`template_lang`]).
    /// Previews that cannot be read are left out, each with a PRF-05 warning in
    /// `warnings`, and each theme setting this Formwork does not know adds an SMP-04
    /// warning. The entries under `theme/` go to `theme_files`, and those this Formwork
    /// does not know to `unknown_files`, except those with an unsafe path or past
    /// [`MAX_UNKNOWN_BYTES`] in all, left out with a PRF-07 warning; a file the theme names
    /// that the package lacks adds an SMP-16 warning. A known entry over
    /// [`MAX_ENTRY_BYTES`] is an error. A later format fails with [`Error::Unsupported`]
    /// ([`needs_later_formwork`](super::needs_later_formwork), PRF-06).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        Self::read_archive(&mut open_archive(Cursor::new(bytes))?, Payloads::All)
    }

    /// The family of the `.formwork-profile` zip in `reader` and the warnings reading it
    /// gives, without loading the templates, the originals, the preview images and the
    /// theme files into memory: what a listing needs. Same checks and warnings as
    /// [`FamilyPackage::from_bytes`] (PRF-01, PRF-05, PRF-06, PRF-07, PRF-09, SMP-04,
    /// SMP-16), except that a preview image is checked only for its size and PNG signature,
    /// and a template stored as Formwork writes it only from the zip directories: its own,
    /// read in place, says it is a zip without inflating it, so damaged bytes inside it fail
    /// only a load.
    pub fn family_from_reader<R: Read + Seek>(reader: R) -> Result<Output<ProfileFamily>, Error> {
        let package = Self::read_archive(&mut open_archive(reader)?, Payloads::None)?;
        Ok(Output {
            value: package.family,
            warnings: package.warnings,
        })
    }

    /// [`FamilyPackage::variant`] of the `.formwork-profile` zip in `reader`, reading only
    /// `profile.yaml`, the zip directories and the entries this language needs whole: its
    /// template and previews and the theme files. The other entries are checked as by
    /// [`FamilyPackage::family_from_reader`], with the same warnings, and never kept. The
    /// other templates go through the hash a piece at a time, without being kept: the hash
    /// of the whole package is recorded in each DOCX.
    pub(crate) fn variant_from_reader<R: Read + Seek>(
        reader: R,
        lang: Option<&str>,
    ) -> Result<Output<VariantPackage>, Error> {
        let mut archive = open_archive(reader)?;
        let (mut package, chosen) = Self::read_language(&mut archive, lang)?;
        let key = &chosen.value;
        let path = (package.family.variants.get(key)).and_then(|v| v.template.clone());
        // A format 1 template is read whole already, for its language.
        if let Some(path) =
            path.filter(|path| package.template_of(path).is_ok_and(<[u8]>::is_empty))
        {
            let data = checked_template(&path, read_entry(&mut archive, &path)?)?;
            package.templates.insert(path, data);
        }
        package.read_entries(&mut archive, Payloads::Variant(key))?;
        let hash = package.streamed_hash(&mut archive, Hash::Profile)?;
        let variant = package.resolved(key, || Ok(hash))?;
        Ok(Output {
            value: VariantPackage {
                previews: package.previews.remove(key),
                family: package.family,
                variant,
                warnings: package.warnings,
            },
            warnings: chosen.warnings,
        })
    }

    /// [`FamilyPackage::variant_previews`] of the `.formwork-profile` zip in `reader`,
    /// reading only `profile.yaml`, the zip directories and this language's previews whole.
    /// The other entries are checked as by [`FamilyPackage::family_from_reader`], with the
    /// same warnings, and never kept; the templates go through the Word hash a piece at a
    /// time.
    pub(crate) fn previews_from_reader<R: Read + Seek>(
        reader: R,
        lang: Option<&str>,
    ) -> Result<Output<VariantPreviews>, Error> {
        let mut archive = open_archive(reader)?;
        let (mut package, chosen) = Self::read_language(&mut archive, lang)?;
        let key = chosen.value;
        package.read_entries(&mut archive, Payloads::Previews(&key))?;
        Ok(Output {
            value: VariantPreviews {
                word_hash: package.streamed_hash(&mut archive, Hash::Word)?,
                previews: package.previews.remove(&key),
                family: package.family,
                lang: key,
                warnings: package.warnings,
            },
            warnings: chosen.warnings,
        })
    }

    /// Reads `profile.yaml`, checks the templates in place and picks the language `lang`,
    /// else the default one with a PRF-03 warning, as [`FamilyPackage::resolve`] does.
    fn read_language<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        lang: Option<&str>,
    ) -> Result<(Self, Output<String>), Error> {
        let package = Self::read_settings(archive, false)?;
        let chosen = package.family.chosen_key(lang);
        Ok((package, chosen))
    }

    /// The [`PackageSummary`] of the `.formwork-profile` zip in `reader`, read as
    /// [`FamilyPackage::family_from_reader`] reads it.
    pub(crate) fn summary_from_reader<R: Read + Seek>(reader: R) -> Result<PackageSummary, Error> {
        let mut archive = open_archive(reader)?;
        let package = Self::read_archive(&mut archive, Payloads::None)?;
        let templates = package.used_template_paths();
        let mut hasher = Sha256::new();
        hasher.update(package.hash_yaml()?.as_bytes());
        let theme_files = package.theme_files.keys().map(String::as_str);
        for path in templates.iter().copied().chain(theme_files) {
            hash_declared(&mut hasher, &mut archive, path)?;
        }
        let mut word = Sha256::new();
        word.update(package.word_yaml()?.as_bytes());
        for path in &templates {
            hash_declared(&mut word, &mut archive, path)?;
        }
        let mut previews = BTreeMap::new();
        for (lang, shown) in &package.previews {
            let mut entries = word.clone();
            entries.update(lang.as_bytes());
            entries.update([0]);
            let images = (1..=shown.images.len()).map(|n| preview_image(lang, n));
            for name in std::iter::once(preview_record(lang)).chain(images) {
                hash_declared(&mut entries, &mut archive, &name)?;
            }
            previews.insert(
                lang.clone(),
                PreviewSummary {
                    record: shown.record.clone(),
                    digest: format!("{:x}", entries.finalize()),
                },
            );
        }
        Ok(PackageSummary {
            family: package.family,
            previews,
            digest: format!("{:x}", hasher.finalize()),
            warnings: package.warnings,
        })
    }

    /// Reads one named entry from a `.formwork-profile` zip in `reader` without unpacking
    /// the rest of the archive; `None` when the entry is absent. Rejects entries larger
    /// than [`MAX_ENTRY_BYTES`].
    pub fn read_entry_from_reader<R: Read + Seek>(
        reader: R,
        entry: &str,
    ) -> Result<Option<Vec<u8>>, Error> {
        let mut archive = open_archive(reader)?;
        if archive.index_for_name(entry).is_none() {
            return Ok(None);
        }
        read_entry(&mut archive, entry).map(Some)
    }

    /// Reads only the `theme/` entries from a `.formwork-profile` zip in `reader` without
    /// unpacking templates, originals or preview images. Applies the same safety and size
    /// limits (`is_safe_entry`, [`MAX_THEME_FILES`], [`MAX_UNKNOWN_BYTES`]) as
    /// [`FamilyPackage::from_bytes`].
    pub fn theme_files_from_reader<R: Read + Seek>(
        reader: R,
    ) -> Result<BTreeMap<String, Vec<u8>>, Error> {
        let mut archive = open_archive(reader)?;
        let names: Vec<String> = archive
            .file_names()
            .filter_map(|name| name.ok().map(|n| n.into_owned()))
            .filter(|name| !name.ends_with('/') && is_safe_entry(name) && is_theme_file(name))
            .collect();
        let mut files = BTreeMap::new();
        let mut kept = 0u64;
        for name in names {
            if files.len() >= MAX_THEME_FILES {
                break;
            }
            let room = MAX_UNKNOWN_BYTES - kept;
            if let Some(data) = read_limited(&mut archive, &name, room)? {
                kept += data.len() as u64;
                files.insert(name, data);
            }
        }
        Ok(files)
    }

    /// Reads a package, keeping whole what `payloads` asks for; the other entries it keeps
    /// are left empty ([`FamilyPackage::family_from_reader`]).
    fn read_archive<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        payloads: Payloads,
    ) -> Result<Self, Error> {
        let mut package = Self::read_settings(archive, payloads.templates())?;
        package.read_entries(archive, payloads)?;
        Ok(package)
    }

    /// Reads `profile.yaml` and checks the templates it names, kept whole only with
    /// `whole`, else checked in place ([`check_template`]).
    fn read_settings<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        whole: bool,
    ) -> Result<Self, Error> {
        let yaml = read_entry(archive, PROFILE_YAML)?;
        Self::from_yaml(&yaml, whole, |path, whole| match whole {
            true => checked_template(path, read_entry(archive, path)?),
            false => check_template(archive, path).map(|()| Vec::new()),
        })
    }

    /// Reads the entries besides `profile.yaml` and the templates, keeping whole what
    /// `payloads` asks for, and adds the warnings of the theme settings.
    fn read_entries<R: Read + Seek>(
        &mut self,
        archive: &mut ZipArchive<R>,
        payloads: Payloads,
    ) -> Result<(), Error> {
        self.warnings.extend(self.family.theme_warnings());
        self.read_previews(archive, payloads);
        self.read_unknown_files(archive, payloads)?;
        self.drop_lost_originals();
        self.warnings.extend(self.missing_theme_files());
        Ok(())
    }

    /// Reads `profile.yaml` in either format; `template(path, whole)` gives the bytes of a
    /// template checked to be a zip, or with `whole` false checks it and gives none. Each
    /// template is read whole only with `payloads`, except a format 1 template, whose
    /// language names its variant.
    pub(super) fn from_yaml(
        yaml: &[u8],
        payloads: bool,
        mut template: impl FnMut(&str, bool) -> Result<Vec<u8>, Error>,
    ) -> Result<Self, Error> {
        let parse_error = |e: serde_saphyr::Error| Error::Profile(format!("{PROFILE_YAML}: {e}"));
        // One pass reads the format and the keys this Formwork does not know; the format
        // alone is read again only when that pass fails, so that the error is the typed one.
        let extras = serde_saphyr::from_slice::<Extras>(yaml);
        let version = match &extras {
            Ok(extras) => extras.nested.format_version,
            Err(_) => {
                serde_saphyr::from_slice::<Format>(yaml)
                    .map_err(parse_error)?
                    .format_version
            }
        };
        match version {
            None | Some(1) => {
                let profile: Profile = serde_saphyr::from_slice(yaml).map_err(parse_error)?;
                let path = profile.template.clone().ok_or_else(|| {
                    Error::Profile(format!("{PROFILE_YAML} of format 1 has no template"))
                })?;
                let data = template(&path, true)?;
                let lang = template_lang(&data);
                let mut package = Self::single(profile, lang, data);
                package.warnings = drop_engine_options(&mut package.family);
                Ok(package)
            }
            Some(FORMAT_VERSION | THEME_FORMAT_VERSION) => {
                let mut family = read_family(yaml, extras).map_err(parse_error)?;
                let warnings = drop_engine_options(&mut family);
                family.check()?;
                let mut templates = BTreeMap::new();
                for path in family.variants.values().filter_map(|v| v.template.as_ref()) {
                    if !templates.contains_key(path) {
                        templates.insert(path.clone(), template(path, payloads)?);
                    }
                }
                Ok(Self {
                    family,
                    templates,
                    previews: BTreeMap::new(),
                    theme_files: BTreeMap::new(),
                    unknown_files: BTreeMap::new(),
                    warnings,
                })
            }
            Some(other) => Err(newer_format(other)),
        }
    }

    /// Reads the previews of the family's variants from `archive`. Those that cannot be
    /// read are left out with a PRF-05 warning: the profile stays usable without them.
    /// An image that `payloads` does not ask for is read only as far as its PNG signature.
    fn read_previews<R: Read + Seek>(&mut self, archive: &mut ZipArchive<R>, payloads: Payloads) {
        for lang in self.family.variants.keys() {
            let whole = payloads.previews(lang);
            let name = preview_record(lang);
            if archive.index_for_name(&name).is_none() {
                continue;
            }
            let read = read_entry(archive, &name)
                .map_err(|e| e.to_string())
                .and_then(|record| {
                    Previews::read(&record, |n| {
                        let image = preview_image(lang, n);
                        match archive.index_for_name(&image) {
                            Some(_) => read_preview_image(archive, &image, whole).map(Some),
                            None => Ok(None),
                        }
                    })
                });
            match read {
                Ok(previews) => {
                    self.previews.insert(lang.clone(), previews);
                }
                Err(reason) => self.warnings.push(Warning::new(message::prf_05_previews(
                    &self.family.id,
                    lang,
                    reason,
                ))),
            }
        }
    }

    /// Keeps the theme files of `archive` (under `theme/`) and the entries this Formwork
    /// does not know: all but `profile.yaml`, the templates read, the `templates/` and
    /// `previews/` folders and the folder entries. One with an unsafe path, or one that
    /// would take the kept entries past [`MAX_UNKNOWN_BYTES`] in all, is left out with a
    /// PRF-07 warning: Formwork 4.0 keeps the theme files within the same bound. Past
    /// [`MAX_THEME_FILES`] theme files, the others are left out with one PRF-07 warning
    /// that counts them. The files `payloads` does not ask for are kept empty, by the
    /// sizes their entries declare.
    fn read_unknown_files<R: Read + Seek>(
        &mut self,
        archive: &mut ZipArchive<R>,
        payloads: Payloads,
    ) -> Result<(), Error> {
        let names: Vec<_> = archive
            .file_names()
            .zip(archive.file_names_raw())
            .map(|(name, raw)| {
                name.map(|name| name.into_owned())
                    .map_err(|_| String::from_utf8_lossy(raw).into_owned())
            })
            .collect();
        let mut kept = 0;
        let mut too_many = 0;
        for name in names {
            let managed = |name: &str| {
                name == PROFILE_YAML
                    || name.ends_with('/')
                    || self.templates.contains_key(name)
                    || [TEMPLATES, PREVIEWS]
                        .iter()
                        .any(|folder| name.starts_with(&format!("{folder}/")))
            };
            let name = match name {
                Ok(name) if managed(&name) => continue,
                Ok(name) if is_safe_entry(&name) => name,
                // A name that cannot be decoded is unsafe too.
                Ok(name) | Err(name) => {
                    let warning = message::prf_07_unsafe_entry(&self.family.id, name);
                    self.warnings.push(Warning::new(warning));
                    continue;
                }
            };
            if is_theme_file(&name) && self.theme_files.len() >= MAX_THEME_FILES {
                too_many += 1;
                continue;
            }
            let room = MAX_UNKNOWN_BYTES - kept;
            let whole = match is_theme_file(&name) {
                true => payloads.theme_files(),
                false => payloads.unknown_files(),
            };
            let read = match whole {
                true => read_limited(archive, &name, room)?.map(|data| (data.len() as u64, data)),
                false => declared_size(archive, &name, room)?.map(|size| (size, Vec::new())),
            };
            match read {
                Some((size, data)) => {
                    kept += size;
                    let files = match is_theme_file(&name) {
                        true => &mut self.theme_files,
                        false => &mut self.unknown_files,
                    };
                    files.insert(name, data);
                }
                None => {
                    let warning = message::prf_07_too_large(
                        &self.family.id,
                        name,
                        MAX_UNKNOWN_BYTES / MEGABYTE,
                    );
                    self.warnings.push(Warning::new(warning));
                }
            }
        }
        if too_many > 0 {
            let warning = message::prf_07_too_many(&self.family.id, too_many, MAX_THEME_FILES);
            self.warnings.push(Warning::new(warning));
        }
        Ok(())
    }
}
