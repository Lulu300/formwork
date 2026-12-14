//! The font families installed on this computer, for the theme font menus (SPEC §14,
//! §15). The OS names them from its own family list, without opening a font file in the
//! app: CoreText on macOS, DirectWrite on Windows, `fc-list` on Linux, which runs apart
//! so fontconfig's cache never stays in the app. The list is kept, a few kilobytes, until
//! a font folder changes or the window asks to read it again.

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
pub fn families(refresh: bool) -> Vec<String> {
    let stamp = font_folders_stamp();
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = known
        .as_ref()
        .filter(|known| !refresh && known.stamp == stamp)
    {
        return known.families.clone();
    }
    let families = sorted(os_families());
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
        .filter(|name| !name.is_empty() && !name.starts_with('.'))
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

/// The visible font families of CoreText, sorted for display, with no font file opened.
#[cfg(target_os = "macos")]
fn os_families() -> Vec<String> {
    use objc2_core_foundation::{CFArray, CFRetained, CFString};
    use objc2_core_text::CTFontManagerCopyAvailableFontFamilyNames;

    // SAFETY: the call takes no argument and returns an owned array (CTFontManager.h).
    let names = unsafe { CTFontManagerCopyAvailableFontFamilyNames() };
    // SAFETY: CoreText documents the array as holding CFStrings only.
    let names: CFRetained<CFArray<CFString>> = unsafe { CFRetained::cast_unchecked(names) };
    names.iter().map(|name| name.to_string()).collect()
}

/// The families of DirectWrite's system font collection, by their US English name, else
/// their first one.
#[cfg(windows)]
fn os_families() -> Vec<String> {
    use windows::Win32::Graphics::DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    };
    use windows::core::{BOOL, w};

    // SAFETY: plain DirectWrite COM calls on objects this function owns; each buffer is
    // sized from the length DirectWrite reports, plus its terminating NUL.
    unsafe {
        let Ok(factory) = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) else {
            return Vec::new();
        };
        let mut collection: Option<IDWriteFontCollection> = None;
        if factory
            .GetSystemFontCollection(&mut collection, false)
            .is_err()
        {
            return Vec::new();
        }
        let Some(collection) = collection else {
            return Vec::new();
        };
        let mut families = Vec::new();
        for index in 0..collection.GetFontFamilyCount() {
            let Ok(names) = collection
                .GetFontFamily(index)
                .and_then(|family| family.GetFamilyNames())
            else {
                continue;
            };
            let mut at = 0;
            let mut exists = BOOL::default();
            if names
                .FindLocaleName(w!("en-us"), &mut at, &mut exists)
                .is_err()
                || !exists.as_bool()
            {
                at = 0;
            }
            let Ok(length) = names.GetStringLength(at) else {
                continue;
            };
            let mut buffer = vec![0u16; length as usize + 1];
            if names.GetString(at, &mut buffer).is_ok() {
                families.push(String::from_utf16_lossy(&buffer[..length as usize]));
            }
        }
        families
    }
}

/// The first family name of each font fontconfig knows, from `fc-list` run apart; none
/// when it cannot run, so the menus offer the shipped fonts alone.
#[cfg(target_os = "linux")]
fn os_families() -> Vec<String> {
    use std::process::{Command, Stdio};

    let output = formwork_core::appimage::user_environment(&mut Command::new("fc-list"))
        .args(["--format", "%{family[0]}\\n"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// No family list on other systems: the menus offer the shipped fonts alone.
#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn os_families() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_and_repeated_families_are_left_out_and_the_rest_sorted() {
        let names = ["Zapfino", ".SF NS", "Arial", "", "Arial", "Courier"];
        assert_eq!(
            sorted(names.map(String::from).to_vec()),
            ["Arial", "Courier", "Zapfino"]
        );
    }

    #[test]
    fn the_families_are_kept_until_a_refresh() {
        let first = families(true);
        assert_eq!(families(false), first);
        // On a Mac the OS always has families; elsewhere a test machine may have none.
        if cfg!(target_os = "macos") {
            assert!(first.iter().any(|name| name == "Helvetica"), "{first:?}");
        }
    }
}
