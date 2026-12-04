//! The previous state of a variant whose Word template was replaced, kept until the user
//! accepts the new template or goes back to it (TPL-23, SPEC §6.1 "Profile store").
//!
//! It lives in the profile folder, under `.pending/<id>/<lang>/`, outside every package:
//! `previous.formwork-profile` is the package file as it was before the first replace not
//! yet accepted, byte for byte (absent when the profile was the built-in one, not
//! installed), and `replace.json` is what the front end recorded of the last replace. A
//! store lists only the `*.formwork-profile` files of the folder itself, as every earlier
//! Formwork does, and an export writes the package alone, so neither ever sees them.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::Error;
use crate::home;
use crate::profile::{ProfileStore, plain_name};

/// Folder of the pending templates, in the profile folder.
const PENDING_FOLDER: &str = ".pending";
/// The package file before the replace, in the folder of a pending variant.
const PREVIOUS_FILE: &str = "previous.formwork-profile";
/// The record of the last replace, in the folder of a pending variant: its presence makes
/// the variant pending.
const RECORD_FILE: &str = "replace.json";

/// What is kept of a variant whose new template is not accepted yet.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingTemplate {
    /// The package file before the first replace not yet accepted, byte for byte; `None`
    /// when the profile was the built-in one, not installed.
    pub previous: Option<Vec<u8>>,
    /// What the front end recorded of the last replace.
    pub record: Vec<u8>,
}

impl ProfileStore {
    /// Keeps the state of the variant `lang` of profile `id` before its template is
    /// replaced: the package file as installed now and `record`. While an earlier replace
    /// is still pending, its previous file stays, since that is the state to go back to;
    /// only the record changes.
    pub fn keep_previous(&self, id: &str, lang: &str, record: &[u8]) -> Result<(), Error> {
        let folder = self.pending_folder(id, lang)?;
        if !folder.join(RECORD_FILE).is_file() {
            let previous = folder.join(PREVIOUS_FILE);
            match fs::read(self.path_of(id)?) {
                Ok(bytes) => home::write_atomic(&previous, &bytes)?,
                Err(e) if e.kind() == ErrorKind::NotFound => remove_if_present(previous)?,
                Err(e) => return Err(e.into()),
            }
        }
        home::write_atomic(&folder.join(RECORD_FILE), record)
    }

    /// The pending template of the variant `lang` of profile `id`; `None` when its
    /// template is accepted.
    pub fn pending(&self, id: &str, lang: &str) -> Result<Option<PendingTemplate>, Error> {
        let folder = self.pending_folder(id, lang)?;
        let record = match fs::read(folder.join(RECORD_FILE)) {
            Ok(record) => record,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let previous = match fs::read(folder.join(PREVIOUS_FILE)) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        Ok(Some(PendingTemplate { previous, record }))
    }

    /// The languages of profile `id` whose new template is not accepted yet, sorted.
    pub fn pending_languages(&self, id: &str) -> Result<Vec<String>, Error> {
        let entries = match fs::read_dir(self.pending_root(id)?) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut langs = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.join(RECORD_FILE).is_file()
                && let Some(lang) = path.file_name().and_then(|name| name.to_str())
            {
                langs.push(lang.to_owned());
            }
        }
        langs.sort();
        Ok(langs)
    }

    /// Forgets the pending template of the variant `lang` of profile `id`: its previous
    /// state is deleted. Nothing pending is no error.
    pub fn drop_pending(&self, id: &str, lang: &str) -> Result<(), Error> {
        self.remove_pending(self.pending_folder(id, lang)?)?;
        let root = self.pending_root(id)?;
        // The folders of the profile and of the store go once empty.
        for folder in [root.as_path(), root.parent().unwrap_or(&root)] {
            if fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none()) {
                let _ = fs::remove_dir(folder);
            }
        }
        Ok(())
    }

    /// Forgets every pending template of profile `id`, e.g. when it is removed or
    /// replaced by another profile with the same id.
    pub fn drop_all_pending(&self, id: &str) -> Result<(), Error> {
        for lang in self.pending_languages(id)? {
            self.drop_pending(id, &lang)?;
        }
        self.remove_pending(self.pending_root(id)?)
    }

    /// Installs the package file `bytes` of profile `id` as it is, byte for byte, e.g. a
    /// previous one kept by [`ProfileStore::keep_previous`]. Atomic, as a save.
    pub fn install_file(&self, id: &str, bytes: &[u8]) -> Result<(), Error> {
        home::write_atomic(&self.path_of(id)?, bytes)
    }

    /// The folder of the pending templates of profile `id`.
    fn pending_root(&self, id: &str) -> Result<PathBuf, Error> {
        let id = plain_name(id, "profile id")?;
        Ok(self.dir()?.join(PENDING_FOLDER).join(id))
    }

    /// The folder of the pending template of the variant `lang` of profile `id`.
    fn pending_folder(&self, id: &str, lang: &str) -> Result<PathBuf, Error> {
        Ok(self.pending_root(id)?.join(plain_name(lang, "language")?))
    }

    /// Removes the folder `path` of pending templates with its content; a missing one is
    /// no error. A path outside the folder of the pending templates is refused, so that a
    /// name that slipped through never deletes anything else.
    fn remove_pending(&self, path: PathBuf) -> Result<(), Error> {
        let root = self.dir()?.join(PENDING_FOLDER);
        if path == root || !path.starts_with(&root) {
            return Err(Error::Profile(format!(
                "{} is not a pending template folder",
                path.display()
            )));
        }
        remove_folder(path)
    }
}

/// Removes the file `path`; a missing one is no error.
fn remove_if_present(path: PathBuf) -> Result<(), Error> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Removes the folder `path` with its content; a missing one is no error.
fn remove_folder(path: PathBuf) -> Result<(), Error> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::tests::package;

    #[test]
    fn tpl_23_a_previous_package_is_kept_until_dropped_and_the_first_one_stays() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.save(&package("acme")).unwrap();
        let first = fs::read(dir.path().join("acme.formwork-profile")).unwrap();
        assert_eq!(store.pending("acme", "en").unwrap(), None);

        store.keep_previous("acme", "en", b"one").unwrap();
        // A second replace keeps the state before the first one.
        let mut changed = package("acme");
        changed.family.name = "Changed".into();
        store.save(&changed).unwrap();
        store.keep_previous("acme", "en", b"two").unwrap();
        let pending = store.pending("acme", "en").unwrap().unwrap();
        assert_eq!(pending.previous, Some(first));
        assert_eq!(pending.record, b"two");
        assert_eq!(store.pending_languages("acme").unwrap(), ["en"]);
        // The store lists the installed profile only.
        let ids: Vec<String> = store
            .list()
            .unwrap()
            .value
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, ["acme", "default"]);

        store.drop_pending("acme", "en").unwrap();
        assert_eq!(store.pending("acme", "en").unwrap(), None);
        assert!(!dir.path().join(PENDING_FOLDER).exists());
    }

    #[test]
    fn tpl_23_removing_a_profile_forgets_its_pending_templates_and_unsafe_names_fail() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.save(&package("acme")).unwrap();
        store.keep_previous("acme", "fr", b"{}").unwrap();
        store.remove("acme").unwrap();
        assert!(store.pending_languages("acme").unwrap().is_empty());
        assert!(store.keep_previous("acme", "../x", b"{}").is_err());
        assert!(store.pending("..", "fr").is_err());
    }

    #[test]
    fn tpl_23_a_built_in_profile_has_no_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.keep_previous("default", "en", b"{}").unwrap();
        let pending = store.pending("default", "en").unwrap().unwrap();
        assert_eq!(pending.previous, None);
    }
}
