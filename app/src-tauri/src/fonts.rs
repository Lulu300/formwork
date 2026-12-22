//! The font families installed on this computer, for the theme font menus (SPEC §14,
//! §15). fontdb scans the font folders once per session, off the async workers, and the
//! heap is trimmed after; the list, a few kilobytes, is kept until a font folder changes
//! or the window asks to read it again.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// The families read last and the state of the font folders then.
struct Known {
    stamp: Vec<Stamp>,
    families: Vec<String>,
}

/// A font folder, or a folder in it, and when it last changed; `None` when it is missing.
type Stamp = (PathBuf, Option<SystemTime>);

/// The families read last, if any.
static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

/// The font families of this computer, sorted by name, without hidden system families
/// (named with a leading dot): those read before while no font folder changed, unless
/// `refresh` asks to read them again.
pub(crate) fn families(refresh: bool) -> Vec<String> {
    let stamp = font_folders_stamp();
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = known
        .as_ref()
        .filter(|known| !refresh && known.stamp == stamp)
    {
        return known.families.clone();
    }
    let families = sorted(system_families());
    *known = Some(Known {
        stamp,
        families: families.clone(),
    });
    families
}

/// `names` without hidden families and duplicates, sorted.
fn sorted(names: Vec<String>) -> Vec<String> {
    let unique: BTreeSet<String> = names
        .into_iter()
        .filter(|name| !name.starts_with('.'))
        .collect();
    unique.into_iter().collect()
}

/// When the font folders of this OS and the folders directly in them last changed: a font
/// installed or removed changes the folder that holds it. Missing folders count too.
fn font_folders_stamp() -> Vec<Stamp> {
    let modified = |path: &PathBuf| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
    };
    let mut stamp = Vec::new();
    for folder in formwork_pdf::default_font_folders() {
        let mut inner: Vec<PathBuf> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect();
        inner.sort();
        stamp.push((folder.clone(), modified(&folder)));
        stamp.extend(inner.into_iter().map(|path| {
            let time = modified(&path);
            (path, time)
        }));
    }
    stamp
}

/// The first family name of each font fontdb finds in the system font folders.
fn system_families() -> Vec<String> {
    let names = {
        let mut database = fontdb::Database::new();
        database.load_system_fonts();
        database
            .faces()
            .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
            .collect()
    };
    crate::memory::trim_heap();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_and_repeated_families_are_left_out_and_the_rest_sorted() {
        let names = ["Zapfino", ".SF NS", "Arial", "Arial", "Courier"];
        assert_eq!(
            sorted(names.map(String::from).to_vec()),
            ["Arial", "Courier", "Zapfino"]
        );
    }

    #[test]
    fn the_families_are_kept_until_a_refresh() {
        let first = families(true);
        assert_eq!(families(false), first);
        // A Mac always has system fonts; elsewhere a test machine may have none.
        if cfg!(target_os = "macos") {
            assert!(first.iter().any(|name| name == "Helvetica"), "{first:?}");
        }
    }
}
