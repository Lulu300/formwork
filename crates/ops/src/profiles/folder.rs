//! The profile folder: another one used as it is, or with the profiles copied or moved into it.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use formwork_core::home::{Config, default_profiles_dir, profiles_dir, write_atomic};
use formwork_core::profile::{ProfileStore, package_id};
use formwork_core::{Error, Output, Warning, message};
use serde::{Deserialize, Serialize};

use crate::bundles::ImportChoice;

/// What [`set_profiles_dir`] does with the profiles of the current folder (D12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderMode {
    /// Use the new folder as it is; the current profiles stay where they are.
    #[default]
    UseAsIs,
    /// Copy the current profiles into the new folder.
    Copy,
    /// Copy the current profiles, check each copy, then delete the originals.
    Move,
}

/// What [`set_profiles_dir`] does with a profile id that both folders hold.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnConflict {
    /// Change nothing and report the ids, for the caller to decide.
    #[default]
    Ask,
    /// The current profile replaces the one in the new folder.
    Replace,
    /// The new folder keeps its profile; the current one is not copied, nor deleted.
    Keep,
}

/// The outcome of [`set_profiles_dir`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum FolderChange {
    /// The profile folder is now `dir`; `copied` lists the ids copied or moved there.
    Changed {
        /// The folder in use.
        dir: PathBuf,
        /// Ids of the profiles copied or moved, in file name order.
        copied: Vec<String>,
    },
    /// Both folders hold these profile ids: nothing was changed.
    Conflicts {
        /// The ids, in file name order.
        ids: Vec<String>,
    },
}

/// Changes the profile folder of the Formwork folder `home` to `dir`, or back to the
/// default `profiles/` when `None`, and records it in `config.json` (D12).
///
/// The new folder is created when missing; one that cannot be created or written fails
/// with an [`Error::Usage`] naming it, before anything changes. With [`FolderMode::Copy`] or
/// [`FolderMode::Move`], the profile files of the current folder go there first; a
/// moved file is deleted only after every copy was read back and found identical. When
/// both folders hold a profile id and `on_conflict` is [`OnConflict::Ask`], nothing is
/// changed and the ids are returned.
pub fn set_profiles_dir(
    home: &Path,
    dir: Option<&Path>,
    mode: FolderMode,
    on_conflict: OnConflict,
) -> Result<FolderChange, Error> {
    let target = match dir {
        Some(dir) => std::path::absolute(dir)?,
        None => default_profiles_dir(home),
    };
    let mut config = Config::load(home)?;
    ensure_writable(&target)?;
    let mut copied = Vec::new();
    // Originals to delete once the new folder is recorded (move).
    let mut moved = Vec::new();
    let source = match mode {
        FolderMode::UseAsIs => None,
        FolderMode::Copy | FolderMode::Move => Some(profiles_dir(home)?),
    };
    match source {
        Some(source) if !same_file::is_same_file(&source, &target).unwrap_or(false) => {
            let packages = packages_in(&source)?;
            let conflicts: Vec<String> = packages
                .iter()
                .filter(|(_, file)| target.join(file).exists())
                .map(|(id, _)| id.clone())
                .collect();
            if !conflicts.is_empty() && on_conflict == OnConflict::Ask {
                return Ok(FolderChange::Conflicts { ids: conflicts });
            }
            for (id, file) in &packages {
                if on_conflict == OnConflict::Keep && conflicts.contains(id) {
                    continue;
                }
                copy_checked(&source.join(file), &target.join(file))?;
                copied.push(id.clone());
                if mode == FolderMode::Move {
                    moved.push(source.join(file));
                }
            }
        }
        _ => {}
    }
    config.profiles_dir = (target != default_profiles_dir(home)).then(|| target.clone());
    config.save(home)?;
    // After the switch, a failed delete only leaves a duplicate in the old folder.
    for original in moved {
        fs::remove_file(original)?;
    }
    Ok(FolderChange::Changed {
        dir: target,
        copied,
    })
}

/// [`set_profiles_dir`] with a choice per profile id that both folders hold (the app's
/// folder change, CLI `profile dir`, MCP `profile_folder`). Until `choices` gives every such
/// id [`OnConflict::Replace`] (the current profile replaces the other one) or
/// [`OnConflict::Keep`] (the new folder keeps its own), nothing changes and the ids are
/// returned as [`FolderChange::Conflicts`]. `set_profiles_dir` takes one choice for every
/// id, so when the choices differ, the new folder keeps its own profiles first, then the
/// profiles to replace go over through a bundle; an id without an entry in `choices` takes
/// `default` (the app and `Ask` leave it to the caller). Returns the warnings of that bundle.
pub fn change_profiles_dir(
    home: &Path,
    store: &ProfileStore,
    dir: Option<&Path>,
    mode: FolderMode,
    choices: &BTreeMap<String, OnConflict>,
    default: OnConflict,
) -> Result<Output<FolderChange>, Error> {
    let plain = |value| Output {
        value,
        warnings: Vec::new(),
    };
    let current = store.dir();
    let ids = match set_profiles_dir(home, dir, mode, OnConflict::Ask)? {
        FolderChange::Conflicts { ids } => ids,
        changed => return Ok(plain(changed)),
    };
    let choice = |id: &String| choices.get(id).copied().unwrap_or(default);
    if ids.iter().any(|id| choice(id) == OnConflict::Ask) {
        return Ok(plain(FolderChange::Conflicts { ids }));
    }
    let replaced: Vec<String> = ids
        .iter()
        .filter(|id| choice(id) == OnConflict::Replace)
        .cloned()
        .collect();
    if replaced.is_empty() || replaced.len() == ids.len() {
        let all = choice(&ids[0]);
        return set_profiles_dir(home, dir, mode, all).map(plain);
    }
    let current = ProfileStore::new(current?);
    let mut change = set_profiles_dir(home, dir, mode, OnConflict::Keep)?;
    let warnings = replace_profiles(&current, store, &replaced, mode)?;
    if let FolderChange::Changed { copied, .. } = &mut change {
        copied.extend(replaced);
        copied.sort();
    }
    Ok(Output {
        value: change,
        warnings,
    })
}

/// Copies the profiles `ids` of `from` over those of `to` through a temporary bundle, and
/// with [`FolderMode::Move`] deletes them from `from`. Returns the warnings of the bundle.
fn replace_profiles(
    from: &ProfileStore,
    to: &ProfileStore,
    ids: &[String],
    mode: FolderMode,
) -> Result<Vec<Warning>, Error> {
    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    let bundle = work.path().join("profiles.formwork-profiles");
    let mut warnings = crate::bundles::export_profiles(from, Some(ids), &bundle, false)?.warnings;
    let replace = ids
        .iter()
        .map(|id| (id.clone(), ImportChoice::Replace))
        .collect();
    warnings.extend(crate::bundles::import_profiles(to, &bundle, &replace)?.warnings);
    if mode == FolderMode::Move {
        for id in ids {
            from.remove(id)?;
        }
    }
    Ok(warnings)
}

/// Creates the profile folder `dir` when missing and checks that a file can be written
/// there; either failure is an [`Error::Usage`] that names the folder.
fn ensure_writable(dir: &Path) -> Result<(), Error> {
    let unusable =
        |e: std::io::Error| Error::Usage(message::usage_profiles_dir_unusable(dir.display(), e));
    fs::create_dir_all(dir).map_err(unusable)?;
    // A plain file probe: its error is the OS message alone, without the probe's path.
    let probe = dir.join(format!(".formwork-write-probe-{}", std::process::id()));
    fs::File::create_new(&probe).map_err(unusable)?;
    fs::remove_file(&probe).map_err(unusable)?;
    Ok(())
}

/// The profile packages of `dir` as (id, file name), in file name order. A missing folder
/// holds none.
pub(super) fn packages_in(dir: &Path) -> Result<Vec<(String, String)>, Error> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut packages = Vec::new();
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(id) = package_id(&name) {
            packages.push((id.to_owned(), name));
        }
    }
    packages.sort();
    Ok(packages)
}

/// Copies `from` to `to`, then reads the copy back and fails unless it is identical.
fn copy_checked(from: &Path, to: &Path) -> Result<(), Error> {
    let bytes = fs::read(from)?;
    write_atomic(to, &bytes)?;
    if fs::read(to)? != bytes {
        return Err(Error::Io(std::io::Error::other(format!(
            "{}: the copy differs from {}",
            to.display(),
            from.display()
        ))));
    }
    Ok(())
}
