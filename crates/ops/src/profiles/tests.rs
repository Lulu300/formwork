//! Tests of the profile rules that need no template.

use formwork_core::family::built_in_default;
use formwork_core::home::profiles_dir;

use super::*;

#[test]
fn an_output_name_needs_closed_keys_with_a_name() {
    for good in ["", "plain", "{title}-V{version}", "{a}{b}"] {
        assert!(malformed_output_name(good).is_none(), "{good}");
    }
    for bad in ["{title", "a-{}", "{ }", "{a}{"] {
        let warning = malformed_output_name(bad).expect(bad);
        assert_eq!(warning.id, "PRF-02", "{bad}");
    }
}

/// A profile `id` named `name`, made from the built-in one.
fn package(id: &str, name: &str) -> FamilyPackage {
    let mut package = built_in_default().unwrap();
    package.family.id = id.into();
    package.family.name = name.into();
    package
}

#[test]
fn a_folder_change_takes_a_choice_per_conflicting_id() {
    let home = tempfile::tempdir().unwrap();
    let store = ProfileStore::in_home(home.path());
    let other = tempfile::tempdir().unwrap();
    let theirs = ProfileStore::new(other.path());
    for id in ["a", "b", "c"] {
        store.install(&package(id, "current")).unwrap();
    }
    for id in ["a", "b"] {
        theirs.install(&package(id, "other")).unwrap();
    }
    let change = |choices: &[(&str, OnConflict)], default| {
        let choices = choices.iter().map(|(id, c)| (id.to_string(), *c)).collect();
        change_profiles_dir(
            home.path(),
            &store,
            Some(other.path()),
            FolderMode::Copy,
            &choices,
            default,
        )
        .unwrap()
        .value
    };
    // A missing choice changes nothing.
    let ask = change(&[("a", OnConflict::Replace)], OnConflict::Ask);
    assert_eq!(
        ask,
        FolderChange::Conflicts {
            ids: vec!["a".into(), "b".into()]
        }
    );
    assert_eq!(
        profiles_dir(home.path()).unwrap(),
        home.path().join("profiles")
    );

    let done = change(
        &[("a", OnConflict::Replace), ("b", OnConflict::Keep)],
        OnConflict::Ask,
    );
    let FolderChange::Changed { copied, .. } = done else {
        panic!("changed");
    };
    assert_eq!(copied, ["a", "c"]);
    let name = |id: &str| store.load(id).unwrap().family.name;
    assert_eq!(
        (name("a"), name("b"), name("c")),
        ("current".into(), "other".into(), "current".into())
    );
    // The old folder keeps its profiles on a copy.
    assert!(home.path().join("profiles/b.formwork-profile").is_file());
}
