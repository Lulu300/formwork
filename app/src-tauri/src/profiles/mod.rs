//! Profile commands: what the Profiles tab and the profile data layer of the window call
//! over `formwork-ops` (SPEC §10, §14). This file holds the profile list and what the
//! command groups share.

pub(crate) mod inspect;
pub(crate) mod install;
pub(crate) mod preview;
pub(crate) mod template;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use formwork_core::profile::Field;
use formwork_ops::{Error, Output, ProfileFamily, ProfileStore};
use indexmap::IndexMap;
use tauri::State;

use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};

/// The Formwork folder: previews and template copies live in its `cache/` folder.
#[derive(Debug, Clone)]
pub struct FormworkHome(pub PathBuf);

/// The fields of a variant, by key, in mapping order.
type Fields = IndexMap<String, Field>;

/// What the profile folder held when its list was last read: each package's name,
/// modification time and size, so a change shows without opening a package.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FolderSignature {
    dir: PathBuf,
    files: Vec<(String, Option<SystemTime>, u64)>,
}

impl FolderSignature {
    /// The signature of `dir`; `None` when it cannot be read, then nothing is reused.
    fn of(dir: PathBuf) -> Option<Self> {
        let mut files = Vec::new();
        for entry in fs::read_dir(&dir).ok()? {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".formwork-profile") {
                continue;
            }
            let meta = entry.metadata().ok()?;
            files.push((name, meta.modified().ok(), meta.len()));
        }
        files.sort();
        Some(Self { dir, files })
    }
}

/// The last profile list read and the folder it came from: a read of an unchanged folder
/// (window focus, most events) answers from it and opens no package.
#[derive(Debug, Clone, Default)]
pub struct ProfileListCache(Arc<Mutex<Option<ListedFolder>>>);

/// A profile list with the signature of the folder it was read from.
type ListedFolder = (FolderSignature, Output<Vec<ProfileFamily>>);

impl ProfileListCache {
    /// The list of `store`, read again only when its folder changed since the last read.
    fn list(&self, store: &ProfileStore) -> Result<Output<Vec<ProfileFamily>>, Error> {
        let signature = store.dir().ok().and_then(FolderSignature::of);
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(signature), Some((known, output))) = (&signature, &*last)
            && signature == known
        {
            return Ok(output.clone());
        }
        let output = store.list()?;
        *last = signature.map(|signature| (signature, output.clone()));
        Ok(output)
    }
}

/// The installed profile families and the built-in `default`, sorted by id, with the
/// PRF-01 warnings of the files that cannot be read.
#[tauri::command]
pub(crate) async fn list_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    cache: State<'_, ProfileListCache>,
) -> Result<Output<Vec<ProfileFamily>>, CommandError> {
    let (ui, store, cache) = (
        ui.inner().clone(),
        store.inner().clone(),
        cache.inner().clone(),
    );
    heavy(move || ui.output(cache.list(&store))).await
}

/// Whether a profile file is installed; the built-in `default` alone is not.
#[tauri::command]
pub(crate) async fn is_installed(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<bool, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || ui.value(store.is_installed(&id))).await
}

/// A readable id or field key for a label (SPEC §10), e.g. from a profile name.
#[tauri::command]
pub(crate) fn slug(text: String) -> String {
    formwork_ops::slug(&text)
}

/// A family edited in the window; an empty name becomes the id (`Default` for the
/// built-in id).
pub(crate) fn parsed_family(value: serde_json::Value) -> Result<ProfileFamily, Error> {
    let mut family: ProfileFamily = parsed(value)?;
    if family.name.trim().is_empty() {
        family.name = formwork_ops::profile_name(&family.id, None, &family.id);
    }
    Ok(family)
}

/// A profile or family sent by the window, parsed here so a bad target is an ops error in
/// the UI language.
fn parsed<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T, Error> {
    serde_json::from_value(value).map_err(|e| Error::Profile(e.to_string()))
}
