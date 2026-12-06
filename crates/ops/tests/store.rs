//! `profile_store` follows `FORMWORK_HOME`. Alone in its test binary: it changes the environment.

#[path = "all/common/mod.rs"]
mod common;

use formwork_ops::{HOME_VARIABLE, profile_store};

#[test]
fn the_store_lives_in_formwork_home() {
    let home = tempfile::tempdir().unwrap();
    // SAFETY: this binary runs a single test, so no other thread reads the environment.
    unsafe { std::env::set_var(HOME_VARIABLE, home.path()) };
    let store = profile_store();
    store
        .save(&common::package(common::corp_profile()))
        .unwrap();
    assert!(home.path().join("profiles/corp.formwork-profile").is_file());
    let listed = profile_store().list().unwrap().value;
    assert!(listed.iter().any(|p| p.id == common::CORP));
}
