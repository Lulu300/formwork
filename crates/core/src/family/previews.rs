//! The preview images of a variant, and the record of how they were rendered.

use std::io::{Read, Seek};

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use super::package::FamilyPackage;
use super::read::{check_entry, read_entry};
use super::{PNG_SIGNATURE, PREVIEW_PAGES, PREVIEW_RECORD, PREVIEWS, ProfileFamily};
use crate::Error;
use crate::warning::{Output, Warning};

/// Images of the first pages of a variant's sample document, rendered once through Word
/// or LibreOffice. In a package, the images are `previews/<lang>/<n>.png` and
/// the record is `previews/<lang>/previews.yaml`. None of it counts in the profile hash.
#[derive(Debug, Clone, PartialEq)]
pub struct Previews {
    /// What the images show.
    pub record: PreviewRecord,
    /// PNG image of each of the first pages, in page order, at most [`PREVIEW_PAGES`].
    pub images: Vec<Vec<u8>>,
}

/// The record of a variant's previews ([`PREVIEW_RECORD`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewRecord {
    /// Number of pages of the sample document.
    pub pages: usize,
    /// Engine that exported the sample document: `word` or `libreoffice`.
    pub engine: String,
    /// When the images were made, local time `YYYY-MM-DDTHH:MM:SS`.
    pub date: String,
    /// Hash of the profile the images were rendered from ([`FamilyPackage::word_hash`]
    /// for the Word pages, [`FamilyPackage::hash`] for the theme pages), so stale images
    /// can be told apart. Absent in records written before it existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

/// The previews of one language of a profile family and whether they are current:
/// [`FamilyPackage::variant_previews`] of a whole package, or what
/// [`crate::profile::ProfileStore::load_previews`] reads of one: its `profile.yaml`, that
/// language's previews, and its templates through the Word hash only.
#[derive(Debug, Clone, PartialEq)]
pub struct VariantPreviews {
    /// The family, as in `profile.yaml`.
    pub family: ProfileFamily,
    /// Key of the language, e.g. `fr`.
    pub lang: String,
    /// Its previews; `None` when it has none or they cannot be read.
    pub previews: Option<Previews>,
    /// [`FamilyPackage::word_hash`] of the package, which current previews record.
    pub word_hash: String,
    /// What reading the package left out, as [`FamilyPackage::warnings`] holds it.
    pub warnings: Vec<Warning>,
}

impl Previews {
    /// Reads previews from their record and their images: `image(n)` gives the bytes of
    /// image `n` (from 1), `None` when it is missing. There must be one PNG image per page,
    /// up to [`PREVIEW_PAGES`]; otherwise the error says what is wrong.
    pub fn read(
        record: &[u8],
        mut image: impl FnMut(usize) -> Result<Option<Vec<u8>>, Error>,
    ) -> Result<Self, String> {
        let record: PreviewRecord =
            serde_saphyr::from_slice(record).map_err(|e| format!("{PREVIEW_RECORD}: {e}"))?;
        let expected = record.pages.min(PREVIEW_PAGES);
        let mut images = Vec::new();
        for n in 1..=expected {
            match image(n).map_err(|e| e.to_string())? {
                Some(data) if data.starts_with(PNG_SIGNATURE) => images.push(data),
                Some(_) => return Err(format!("image {n} is not a PNG file")),
                None => return Err(format!("image {n} of {expected} is missing")),
            }
        }
        Ok(Self { record, images })
    }

    /// The record as YAML, for [`PREVIEW_RECORD`].
    pub fn record_yaml(&self) -> Result<String, Error> {
        serde_saphyr::to_string(&self.record)
            .map_err(|e| Error::Profile(format!("{PREVIEW_RECORD}: {e}")))
    }
}

/// A preview image as [`read_entry`] reads it, or, without `whole`, only its first bytes:
/// the PNG signature that tells it from another file.
pub(super) fn read_preview_image<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    whole: bool,
) -> Result<Vec<u8>, Error> {
    if whole {
        return read_entry(archive, name);
    }
    check_entry(archive, name)?;
    let mut head = Vec::new();
    let entry = archive.by_name(name).expect("the entry was just checked");
    entry
        .take(PNG_SIGNATURE.len() as u64)
        .read_to_end(&mut head)?;
    Ok(head)
}

/// Path of the preview record of variant `lang` inside a package.
pub(super) fn preview_record(lang: &str) -> String {
    format!("{PREVIEWS}/{lang}/{PREVIEW_RECORD}")
}

/// Path of the preview image of page `n` (from 1) of variant `lang` inside a package.
pub(super) fn preview_image(lang: &str, n: usize) -> String {
    format!("{PREVIEWS}/{lang}/{n}.png")
}

impl FamilyPackage {
    /// The previews of the language `lang` of this package (else the default one, with a
    /// PRF-03 warning) and the Word hash they are current with: what
    /// [`crate::profile::ProfileStore::load_previews`] reads of an installed profile.
    pub fn variant_previews(&self, lang: Option<&str>) -> Result<Output<VariantPreviews>, Error> {
        let Output {
            value: key,
            warnings,
        } = self.family.chosen_key(lang);
        Ok(Output {
            value: VariantPreviews {
                family: self.family.clone(),
                previews: self.previews.get(&key).cloned(),
                word_hash: self.word_hash()?,
                warnings: self.warnings.clone(),
                lang: key,
            },
            warnings,
        })
    }

    /// The package entries of the previews of the family's variants: each record, then its
    /// images.
    pub(super) fn preview_entries(&self) -> Result<Vec<(String, Vec<u8>)>, Error> {
        let mut entries = Vec::new();
        for (lang, previews) in &self.previews {
            if !self.family.variants.contains_key(lang) {
                continue;
            }
            let record = previews.record_yaml()?;
            entries.push((preview_record(lang), record.into_bytes()));
            for (n, image) in previews.images.iter().enumerate() {
                entries.push((preview_image(lang, n + 1), image.clone()));
            }
        }
        Ok(entries)
    }
}
