//! `formwork profile import`, `profile export` and `profile dir`: profiles in files and folders.

use std::fs;

use crate::cli::formwork;
use crate::common::{Home, template};

#[test]
fn profile_dir_prints_sets_and_resets_the_profile_folder() {
    let home = Home::new();
    let default = home.root().join("profiles");
    let dir = formwork(&home, &["profile", "dir"]);
    assert_eq!(
        (dir.code, dir.stdout.trim_end()),
        (0, default.to_str().unwrap())
    );

    let shared = home.root().join("shared");
    let set = formwork(
        &home,
        &["profile", "dir", "--set", shared.to_str().unwrap()],
    );
    assert_eq!(
        (set.code, set.stdout.trim_end()),
        (0, shared.to_str().unwrap()),
        "{}",
        set.stderr
    );
    assert!(shared.is_dir());
    // The new folder is used as it is: only the built-in default is there.
    let list = formwork(&home, &["profile", "list"]);
    assert_eq!(list.stdout, "default\tDefault\t-\t-\ten\tword\n");

    std::fs::remove_dir(&shared).unwrap();
    let offline = formwork(&home, &["profile", "list"]);
    assert_eq!(offline.code, 1);
    assert!(
        offline.stderr.contains(shared.to_str().unwrap()),
        "{}",
        offline.stderr
    );

    let reset = formwork(&home, &["profile", "dir", "--reset", "--json"]);
    assert_eq!(reset.code, 0, "{}", reset.stderr);
    assert_eq!(reset.json()["value"], default.to_str().unwrap());
    assert_eq!(
        formwork(&home, &["profile", "list"]).stdout.lines().count(),
        2
    );
}

#[test]
fn profile_export_and_import_bundles_with_a_choice_for_installed_ids() {
    let home = Home::new();
    let export = formwork(&home, &["profile", "export", "--all"]);
    assert_eq!(
        (export.code, export.stdout.as_str()),
        (0, "profiles.formwork-profiles\n"),
        "{}",
        export.stderr
    );
    let two = formwork(
        &home,
        &["profile", "export", "corp", "default", "-o", "two.zip"],
    );
    assert_eq!(two.code, 0, "{}", two.stderr);

    let import = |extra: &[&str]| {
        let args = [&["profile", "import", "profiles.formwork-profiles"], extra].concat();
        formwork(&home, &args)
    };
    let refused = import(&[]);
    assert_eq!(refused.code, 1);
    for hint in [
        "already installed: corp, default",
        "--force",
        "--keep-both",
        "--skip-existing",
    ] {
        assert!(refused.stderr.contains(hint), "{hint}: {}", refused.stderr);
    }
    assert_eq!(import(&["--skip-existing"]).stdout, "");
    assert_eq!(import(&["--keep-both"]).stdout, "corp-2\ndefault-2\n");
    assert_eq!(import(&["--force"]).stdout, "corp\ndefault\n");
    assert_eq!(import(&["--force", "--keep-both"]).code, 1);

    let removed = formwork(&home, &["profile", "remove", "--all"]);
    assert_eq!(removed.code, 1, "--all needs --yes");
    let removed = formwork(&home, &["profile", "remove", "--all", "--yes"]);
    assert_eq!(
        (removed.code, removed.stdout.as_str()),
        (0, "corp\ncorp-2\ndefault\ndefault-2\n")
    );
    let listed = formwork(&home, &["profile", "list"]).stdout.clone();
    assert!(listed.starts_with("default\tDefault\t"), "{listed}");
    assert_eq!(listed.lines().count(), 1);

    // Nothing installed: nothing to export.
    let empty = formwork(
        &home,
        &["profile", "export", "--all", "-o", "none.formwork-profiles"],
    );
    assert_eq!(empty.code, 1);
    assert!(
        empty.stderr.contains("no installed profile"),
        "{}",
        empty.stderr
    );
    assert!(!home.work().join("none.formwork-profiles").exists());
}

#[test]
fn profile_import_flags_decide_only_for_installed_profiles() {
    // A bundle of `corp`, installed here, and `extra`, new here.
    let other = Home::new();
    other.write("model.docx", template());
    let args = ["profile", "new", "--from", "model.docx", "--id", "extra"];
    assert_eq!(formwork(&other, &args).code, 0);
    let args = [
        "profile",
        "export",
        "corp",
        "extra",
        "-o",
        "mixed.formwork-profiles",
    ];
    assert_eq!(formwork(&other, &args).code, 0);
    let home = Home::new();
    fs::copy(
        other.work().join("mixed.formwork-profiles"),
        home.work().join("mixed.formwork-profiles"),
    )
    .unwrap();
    let import = |flag: &str| {
        formwork(
            &home,
            &["profile", "import", "mixed.formwork-profiles", flag],
        )
    };

    let skipped = import("--skip-existing");
    assert_eq!(
        (skipped.code, skipped.stdout.as_str()),
        (0, "extra\n"),
        "{}",
        skipped.stderr
    );
    assert_eq!(formwork(&home, &["profile", "remove", "extra"]).code, 0);
    assert_eq!(import("--keep-both").stdout, "corp-2\nextra\n");
    assert_eq!(formwork(&home, &["profile", "remove", "extra"]).code, 0);
    assert_eq!(import("--force").stdout, "corp\nextra\n");
}

#[test]
fn profile_import_dry_run_lists_the_outcomes_and_writes_nothing() {
    let other = Home::new();
    other.write("model.docx", template());
    let args = ["profile", "new", "--from", "model.docx", "--id", "extra"];
    assert_eq!(formwork(&other, &args).code, 0);
    let args = [
        "profile",
        "export",
        "corp",
        "extra",
        "-o",
        "mixed.formwork-profiles",
    ];
    assert_eq!(formwork(&other, &args).code, 0);
    let home = Home::new();
    fs::copy(
        other.work().join("mixed.formwork-profiles"),
        home.work().join("mixed.formwork-profiles"),
    )
    .unwrap();
    let listed = |extra: &[&str]| {
        let args = [
            &["profile", "import", "mixed.formwork-profiles", "--dry-run"],
            extra,
        ]
        .concat();
        formwork(&home, &args).stdout.clone()
    };
    // No flag: the installed profile is a conflict, the new one would be added.
    assert_eq!(
        listed(&[]),
        "corp\tconflict\t-\t-\nextra\tadded\textra\t-\n"
    );
    assert_eq!(
        listed(&["--force"]),
        "corp\treplaced\tcorp\t-\nextra\tadded\textra\t-\n"
    );
    assert_eq!(
        listed(&["--keep-both"]),
        "corp\tkept_both\tcorp-2\t-\nextra\tadded\textra\t-\n"
    );
    assert_eq!(
        listed(&["--skip-existing"]),
        "corp\tskipped\t-\t-\nextra\tadded\textra\t-\n"
    );
    let json = formwork(
        &home,
        &[
            "profile",
            "import",
            "mixed.formwork-profiles",
            "--dry-run",
            "--json",
        ],
    )
    .json();
    assert_eq!(json["value"][1]["installed_as"], "extra");

    // Nothing was installed or changed.
    assert_eq!(
        formwork(&home, &["profile", "list"]).stdout.lines().count(),
        2
    );
    assert!(!home.root().join("profiles/extra.formwork-profile").exists());
}

#[test]
fn profile_dir_copies_or_moves_the_profiles_with_a_conflict_choice() {
    let home = Home::new();
    let old = home.root().join("profiles");
    let shared = home.root().join("shared");
    let shared_arg = shared.to_str().unwrap();
    let copy = formwork(&home, &["profile", "dir", "--set", shared_arg, "--copy"]);
    assert_eq!(copy.code, 0, "{}", copy.stderr);
    assert!(shared.join("corp.formwork-profile").is_file());
    assert!(old.join("corp.formwork-profile").is_file());
    assert_eq!(
        formwork(&home, &["profile", "list"]).stdout.lines().count(),
        2
    );

    // Both folders hold the ids: nothing changes without a choice.
    let ask = formwork(&home, &["profile", "dir", "--reset", "--move"]);
    assert_eq!(ask.code, 1);
    assert!(ask.stderr.contains("corp, default"), "{}", ask.stderr);
    assert_eq!(
        formwork(&home, &["profile", "dir"]).stdout.trim_end(),
        shared_arg
    );
    let moved = formwork(
        &home,
        &[
            "profile",
            "dir",
            "--reset",
            "--move",
            "--conflict",
            "corp=replace",
            "--conflict",
            "default=keep",
        ],
    );
    assert_eq!(moved.code, 0, "{}", moved.stderr);
    // One choice per id: corp moved over, default stayed where it was.
    assert!(old.join("corp.formwork-profile").is_file());
    assert!(!shared.join("corp.formwork-profile").exists());
    assert!(shared.join("default.formwork-profile").is_file());
    let bad = formwork(
        &home,
        &[
            "profile",
            "dir",
            "--set",
            shared_arg,
            "--copy",
            "--conflict",
            "corp",
        ],
    );
    assert_eq!(bad.code, 1);

    for args in [
        &["profile", "dir", "--copy"][..],
        &[
            "profile",
            "dir",
            "--set",
            shared_arg,
            "--on-conflict",
            "keep",
        ][..],
        &["profile", "dir", "--set", shared_arg, "--copy", "--move"][..],
    ] {
        assert_eq!(formwork(&home, args).code, 1, "{args:?}");
    }
}
