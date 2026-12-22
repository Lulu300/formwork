//! The profile folder: used as it is, reset, and filled with copied or moved profiles.

use std::fs;

use formwork_core::profile::ProfileStore;
use formwork_ops::{Error, FolderChange, FolderMode, OnConflict, convert, set_profiles_dir};

use crate::common::{self, CORP, Home};
use crate::ops::request;

/// A Formwork folder whose current profile folder holds `corp` and `memo`, and a new
/// folder that already holds another `memo`.
fn two_folders() -> (Home, ProfileStore, std::path::PathBuf) {
    let home = Home::new();
    let store = ProfileStore::in_home(home.root());
    let mut memo = common::corp_profile();
    memo.id = "memo".into();
    store.save(&common::package(memo.clone())).unwrap();
    let target = home.root().join("shared");
    memo.name = "Shared memo".into();
    ProfileStore::new(&target)
        .save(&common::package(memo))
        .unwrap();
    (home, store, target)
}

fn names(store: &ProfileStore) -> Vec<(String, String)> {
    let mut names: Vec<_> = store
        .list()
        .unwrap()
        .value
        .into_iter()
        .map(|family| (family.id, family.name))
        .collect();
    names.retain(|(id, _)| id != "default");
    names
}

#[test]
fn profiles_dir_used_as_is_changes_the_folder_and_reset_brings_back_the_default() {
    let (home, store, target) = two_folders();
    let change = set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::UseAsIs,
        OnConflict::Ask,
    )
    .unwrap();
    assert_eq!(
        change,
        FolderChange::Changed {
            dir: target.clone(),
            copied: vec![],
        }
    );
    assert_eq!(store.dir().unwrap(), target);
    assert_eq!(names(&store), [("memo".into(), "Shared memo".into())]);

    set_profiles_dir(home.root(), None, FolderMode::UseAsIs, OnConflict::Ask).unwrap();
    assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
    assert!(
        !fs::read_to_string(home.root().join("config.json"))
            .unwrap()
            .contains("profiles_dir")
    );
}

#[test]
fn profiles_dir_that_cannot_be_created_is_an_error_naming_it() {
    // D5: a folder under a file can be neither created nor written.
    let (home, store, _) = two_folders();
    let blocker = home.root().join("blocker");
    fs::write(&blocker, "a file").unwrap();
    let wanted = blocker.join("profiles");
    let error = set_profiles_dir(
        home.root(),
        Some(&wanted),
        FolderMode::Copy,
        OnConflict::Ask,
    )
    .unwrap_err();
    assert!(matches!(error, Error::Usage(_)), "{error:?}");
    let message = error.to_string();
    assert!(
        message.contains(&wanted.display().to_string()) && message.contains("choose another"),
        "{message}"
    );
    assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
}

/// A folder that exists but cannot be written: the error names it, and only it.
#[cfg(unix)]
#[test]
fn profiles_dir_that_cannot_be_written_is_an_error_naming_only_it() {
    use std::os::unix::fs::PermissionsExt;
    let (home, store, _) = two_folders();
    let locked = home.root().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    if tempfile::tempfile_in(&locked).is_ok() {
        // Running as root: permissions do not stop a write.
        return;
    }
    let error = set_profiles_dir(
        home.root(),
        Some(&locked),
        FolderMode::UseAsIs,
        OnConflict::Ask,
    )
    .unwrap_err();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let message = error.to_string();
    let path = locked.display().to_string();
    assert!(message.contains(&path), "{message}");
    assert!(!message.contains(&format!("{path}/")), "{message}");
    assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
}

#[test]
fn profiles_dir_conflicts_are_reported_and_nothing_changes() {
    let (home, store, target) = two_folders();
    for mode in [FolderMode::Copy, FolderMode::Move] {
        let change = set_profiles_dir(home.root(), Some(&target), mode, OnConflict::Ask).unwrap();
        assert_eq!(
            change,
            FolderChange::Conflicts {
                ids: vec!["memo".into()]
            }
        );
        assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
        assert!(!target.join("corp.formwork-profile").exists());
    }
}

#[test]
fn profiles_dir_copy_keeps_the_originals() {
    let (home, store, target) = two_folders();
    let before = names(&store);
    let change = set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::Copy,
        OnConflict::Keep,
    )
    .unwrap();
    assert_eq!(
        change,
        FolderChange::Changed {
            dir: target.clone(),
            copied: vec![CORP.into(), "default".into()],
        }
    );
    // The new folder kept its memo; the old folder is untouched.
    assert_eq!(
        names(&store),
        [
            (CORP.into(), "Corporate".into()),
            ("memo".into(), "Shared memo".into())
        ]
    );
    assert_eq!(
        names(&ProfileStore::new(home.root().join("profiles"))),
        before
    );
}

#[test]
fn profiles_dir_move_deletes_the_originals_once_copied() {
    let (home, store, target) = two_folders();
    set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::Move,
        OnConflict::Replace,
    )
    .unwrap();
    assert_eq!(
        names(&store),
        [
            (CORP.into(), "Corporate".into()),
            ("memo".into(), "Corporate".into())
        ]
    );
    let old: Vec<_> = fs::read_dir(home.root().join("profiles"))
        .unwrap()
        .collect();
    assert!(old.is_empty(), "{old:?}");
}

#[test]
fn profiles_dir_move_keeps_the_original_of_a_conflict_it_skips() {
    let (home, store, target) = two_folders();
    let change = set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::Move,
        OnConflict::Keep,
    )
    .unwrap();
    assert_eq!(
        change,
        FolderChange::Changed {
            dir: target.clone(),
            copied: vec![CORP.into(), "default".into()],
        }
    );
    // The new folder kept its memo; the old memo, not moved, is still in the old folder.
    assert_eq!(
        names(&store),
        [
            (CORP.into(), "Corporate".into()),
            ("memo".into(), "Shared memo".into())
        ]
    );
    let old = home.root().join("profiles");
    assert!(old.join("memo.formwork-profile").is_file());
    assert!(!old.join("corp.formwork-profile").exists());
    assert!(!old.join("default.formwork-profile").exists());
}

#[test]
fn an_unreachable_profiles_dir_is_an_error_that_names_it() {
    let (home, store, target) = two_folders();
    set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::UseAsIs,
        OnConflict::Ask,
    )
    .unwrap();
    fs::remove_dir_all(&target).unwrap();
    let input = home.write("doc.md", "---\ntitle: T\n---\nBody\n");
    for error in [
        store.list().map(drop).unwrap_err(),
        convert(&store, &request(&input)).map(drop).unwrap_err(),
    ] {
        assert!(
            error.to_string().contains(&target.display().to_string()),
            "{error}"
        );
    }
}
