//! `formwork profile preview`, and the cache of the theme previews.

use std::fs;
use std::path::Path;

use crate::cli::formwork;
use crate::common::{CORP, Home, libreoffice_available};

#[test]
fn profile_preview_renders_stores_and_copies_the_images() {
    let home = Home::new();
    let unknown = formwork(&home, &["profile", "preview", "corp", "--lang", "de"]);
    assert_eq!(unknown.code, 1);
    assert!(
        unknown.stderr.contains("profile corp has no de variant"),
        "{}",
        unknown.stderr
    );
    // D3: an existing image is an error whose hint names only the options it has.
    fs::create_dir_all(home.work().join("taken")).unwrap();
    home.write("taken/corp-en-1.png", "");
    let taken = formwork(&home, &["profile", "preview", "corp", "-o", "taken"]);
    assert_eq!(taken.code, 1);
    assert!(
        taken.stderr.contains("(use --force to overwrite)"),
        "{}",
        taken.stderr
    );
    if !libreoffice_available() {
        return;
    }

    let run = formwork(
        &home,
        &[
            "profile",
            "preview",
            "corp",
            "--pdf-engine",
            "libreoffice",
            "--json",
        ],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    let value = &run.json()["value"];
    assert_eq!(value["lang"], "en");
    assert_eq!(value["engine"], "libreoffice");
    let files = value["files"].as_array().unwrap();
    assert!(!files.is_empty() && files.len() <= 4, "{files:?}");
    let cache = home.root().join("cache/previews/corp/en");
    for file in files {
        let file = Path::new(file.as_str().unwrap());
        assert!(file.starts_with(&cache), "{}", file.display());
        assert!(fs::read(file).unwrap().starts_with(b"\x89PNG"));
    }
    let stored = home.store().load("corp").unwrap();
    assert_eq!(stored.previews["en"].images.len(), files.len());

    let copied = formwork(
        &home,
        &[
            "profile",
            "preview",
            "corp",
            "--pdf-engine",
            "libreoffice",
            "-o",
            "images",
        ],
    );
    assert_ne!(copied.code, 1, "{}", copied.stderr);
    let first = home.work().join("images/corp-en-1.png");
    assert!(
        copied
            .stdout
            .lines()
            .next()
            .unwrap()
            .ends_with("corp-en-1.png")
    );
    assert!(fs::read(first).unwrap().starts_with(b"\x89PNG"));
    // An existing image stops the command before anything is rendered.
    let rendered = home.store().load("corp").unwrap().previews["en"].clone();
    let again = formwork(
        &home,
        &[
            "profile",
            "preview",
            "corp",
            "--pdf-engine",
            "libreoffice",
            "-o",
            "images",
        ],
    );
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("--force"), "{}", again.stderr);
    assert_eq!(home.store().load("corp").unwrap().previews["en"], rendered);
}

/// Theme previews and the theme page come from the cache first (WP-96b): a hit runs no
/// helper, so a call without one succeeds, and a page limit draws only that many pages.
#[test]
fn theme_previews_and_page_come_from_the_cache_without_a_helper() {
    let home = Home::new();
    let store = home.store();
    let cli = Path::new(env!("CARGO_BIN_EXE_formwork"));
    let report = Some("report".parse().unwrap());
    formwork_ops::set_theme(&store, CORP, report, None).unwrap();
    let pages = |cli: Option<&Path>, max| {
        formwork_ops::render_theme_pages(
            &store,
            home.root(),
            CORP,
            None,
            cli,
            max,
            &formwork_ops::Cancel::default(),
        )
    };

    let first = pages(Some(cli), 1).unwrap();
    assert_eq!(first.value.files.len(), 1);
    assert!(first.value.record.pages > 1, "{:?}", first.value);
    let folder = first.value.files[0].parent().unwrap().to_path_buf();
    assert!(!folder.join("2.png").exists(), "only page 1 is drawn");
    assert_eq!(pages(None, 1).unwrap(), first, "a hit, without a helper");
    // More pages than were drawn: a render, which needs the helper.
    assert!(pages(None, 4).is_err());
    let all = pages(Some(cli), 4).unwrap();
    assert_eq!(all.value.files.len(), all.value.record.pages.min(4));
    assert_eq!(all.value.files[0], first.value.files[0]);
    assert_eq!(pages(None, 1).unwrap().value.files, first.value.files);

    // The page: made once, then read back beside the images, with no helper to run.
    let page = |cli: Option<&Path>| {
        formwork_ops::render_theme_page_cached(
            &store,
            home.root(),
            CORP,
            None,
            cli,
            &formwork_ops::Cancel::default(),
        )
        .unwrap()
    };
    let made = page(Some(cli));
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    assert!(folder.join("page.html").is_file());
    let missing = home.work().join("no-formwork");
    let hit = page(Some(&missing));
    assert_eq!(hit, made);
    assert!(
        folder.join("1.png").is_file(),
        "the images stay beside the page"
    );
}

/// A cache hit gives the warnings of the render it comes from: the writer's (SMP-19, the
/// Polish words) and the helper's (SMP-03, a font nowhere to be found).
#[test]
fn a_theme_preview_cache_hit_gives_the_warnings_of_its_render() {
    let home = Home::new();
    let store = home.store();
    let cli = Path::new(env!("CARGO_BIN_EXE_formwork"));
    let look = home.write(
        "look.yaml",
        "base: report\nfonts:\n  text: Nosuch Sans Formwork\n",
    );
    let look = formwork_ops::read_theme(&look).unwrap();
    formwork_ops::set_theme(&store, CORP, None, Some(look)).unwrap();
    formwork_ops::add_variant(&store, CORP, "pl", Some("en"), None).unwrap();
    let pages = |cli: Option<&Path>| {
        formwork_ops::render_theme_pages(
            &store,
            home.root(),
            CORP,
            Some("pl"),
            cli,
            1,
            &formwork_ops::Cancel::default(),
        )
        .unwrap()
    };

    let rendered = pages(Some(cli));
    let ids: Vec<&str> = rendered.warnings.iter().map(|w| w.id).collect();
    assert!(
        ids.contains(&"SMP-19") && ids.contains(&"SMP-03"),
        "{ids:?}"
    );
    assert_eq!(
        pages(None),
        rendered,
        "the same images and warnings, no helper"
    );
}

/// `profile remove` removes the preview cache of the profile and keeps the others'.
#[test]
fn profile_remove_removes_its_preview_cache() {
    let home = Home::new();
    let cache = home.root().join("cache/previews");
    for id in [CORP, "default"] {
        fs::create_dir_all(cache.join(id).join("en")).unwrap();
    }
    let removed = formwork(&home, &["profile", "remove", CORP]);
    assert_eq!(removed.code, 0, "{}", removed.stderr);
    assert!(!cache.join(CORP).exists());
    assert!(cache.join("default/en").is_dir());
}
