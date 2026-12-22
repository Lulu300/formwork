//! The hashes of a package, which tell whether a profile changed: of everything it holds, or
//! of its Word part alone.

use std::io::{Read, Seek};

use sha2::{Digest, Sha256};
use zip::ZipArchive;

use super::package::FamilyPackage;
use super::read::{Hash, hash_header, missing};
use super::yaml::yaml_of;
use super::{PROFILE_YAML, ProfileFamily};
use crate::Error;

impl FamilyPackage {
    /// Lowercase hex SHA-256 of `profile.yaml`, as [`FamilyPackage::to_bytes`] writes it
    /// but without `modified`, of each template with its path, then of each theme file
    /// with its path, so that a new logo changes it. Other package entries, such as the
    /// previews, do not count, so saving an unchanged family, or a format 1 package in
    /// format 2, keeps its hash, and a package without theme files hashes as before 4.1.
    pub fn hash(&self) -> Result<String, Error> {
        let theme_files = self
            .theme_files
            .iter()
            .map(|(path, data)| (path.as_str(), data.as_slice()));
        self.digest(&self.hash_yaml()?, theme_files)
    }

    /// `profile.yaml` as [`FamilyPackage::hash`] reads it: without `modified`.
    pub(super) fn hash_yaml(&self) -> Result<String, Error> {
        yaml_of(&ProfileFamily {
            modified: None,
            ..self.family.clone()
        })
    }

    /// The hash of what the Word previews draw: [`FamilyPackage::hash`] of the package
    /// without its theme part (the family `theme`, each language's override, the theme
    /// files) and without the languages that have no Word template. A theme edit leaves it
    /// as it was, so the Word previews stay current; a package without a theme part has
    /// the same value as [`FamilyPackage::hash`], as before 4.1.
    pub fn word_hash(&self) -> Result<String, Error> {
        self.digest(&self.word_yaml()?, std::iter::empty())
    }

    /// `profile.yaml` as [`FamilyPackage::word_hash`] reads it: without `modified`, the
    /// theme part and the languages without a Word template.
    pub(super) fn word_yaml(&self) -> Result<String, Error> {
        let mut family = ProfileFamily {
            modified: None,
            theme: None,
            ..self.family.clone()
        };
        family
            .variants
            .retain(|_, variant| variant.template.is_some());
        for variant in family.variants.values_mut() {
            variant.theme = None;
        }
        // Not `yaml_of`: without its theme-only languages the family may name a default
        // language it no longer has, which only a save must refuse.
        let body = serde_saphyr::to_string(&family)
            .map_err(|e| Error::Profile(format!("{PROFILE_YAML}: {e}")))?;
        Ok(format!(
            "format_version: {}\n{body}",
            family.format_version()
        ))
    }

    /// SHA-256 of `yaml`, then of each template the family uses and each of `files`, with
    /// its path.
    fn digest<'a>(
        &'a self,
        yaml: &str,
        files: impl Iterator<Item = (&'a str, &'a [u8])>,
    ) -> Result<String, Error> {
        let mut hasher = Sha256::new();
        hasher.update(yaml.as_bytes());
        for (path, data) in self.used_templates()?.into_iter().chain(files) {
            hash_header(&mut hasher, path, data.len() as u64);
            hasher.update(data);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }

    /// [`FamilyPackage::hash`] or [`FamilyPackage::word_hash`] of a package read from
    /// `archive` with some of its templates left empty: those go through the hash from
    /// `archive` a piece at a time, without being kept. The profile hash needs the theme
    /// files whole.
    pub(super) fn streamed_hash<R: Read + Seek>(
        &self,
        archive: &mut ZipArchive<R>,
        which: Hash,
    ) -> Result<String, Error> {
        let mut hasher = Sha256::new();
        let yaml = match which {
            Hash::Profile => self.hash_yaml()?,
            Hash::Word => self.word_yaml()?,
        };
        hasher.update(yaml.as_bytes());
        let mut buffer = vec![0; 64 * 1024];
        for path in self.used_template_paths() {
            let data = self.template_of(path)?;
            if !data.is_empty() {
                hash_header(&mut hasher, path, data.len() as u64);
                hasher.update(data);
                continue;
            }
            let mut entry = archive.by_name(path).map_err(|_| missing(path))?;
            let size = entry.size();
            hash_header(&mut hasher, path, size);
            let mut read = 0;
            loop {
                let n = entry.read(&mut buffer)?;
                read += n as u64;
                if n == 0 || read > size {
                    break;
                }
                hasher.update(&buffer[..n]);
            }
            if read != size {
                return Err(Error::Profile(format!(
                    "template {path} in the package is damaged"
                )));
            }
        }
        if let Hash::Profile = which {
            for (path, data) in &self.theme_files {
                hash_header(&mut hasher, path, data.len() as u64);
                hasher.update(data);
            }
        }
        Ok(format!("{:x}", hasher.finalize()))
    }
}
