//! Profile previews (V3 D11): render, store, cache, import and export. The renders name
//! LibreOffice and skip without it; Word renders are opt-in with `FORMWORK_TEST_WORD=1`.

mod common;

use std::fs;
use std::path::Path;

use common::{CORP, Home, libreoffice_available, template};
use formwork_ops::{
    Error, PdfEngine, Previews, ProfileStore, export_previews, export_profile, import_profile,
    preview_files, remove_profile, render_preview, update_profile,
};

/// Fake previews of `pages` pages; `tag` makes the images differ.
fn previews(pages: usize, tag: &str) -> Previews {
    Previews {
        pages,
        engine: "word".into(),
        date: "2026-11-16T10:00:00".into(),
        images: (1..=pages.min(4))
            .map(|n| format!("{tag} {n}").into_bytes())
            .collect(),
    }
}

/// Stores `previews` for the `en` variant of the installed profile `id`.
fn store_previews(store: &ProfileStore, id: &str, previews: Previews) {
    let mut package = store.load(id).unwrap();
    package.previews.insert("en".into(), previews);
    store.save(&package).unwrap();
}

fn stored(store: &ProfileStore, id: &str) -> Option<Previews> {
    store.load(id).unwrap().previews.get("en").cloned()
}

fn is_png(path: &Path) -> bool {
    fs::read(path).is_ok_and(|bytes| bytes.starts_with(b"\x89PNG"))
}

/// The entries of `folder`, sorted; none when it is missing.
fn entries(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Renders `corp` with `engine` and checks what is stored and what the app gets.
fn render_and_check(engine: PdfEngine, engine_id: &str) {
    let home = Home::new();
    let store = home.store();
    let hash = store.load(CORP).unwrap().hash().unwrap();

    let info = render_preview(&store, CORP, None, engine).unwrap().value;
    assert_eq!(info.lang, "en");
    assert_eq!(info.engine, engine_id);
    assert!(
        info.pages >= 1 && info.images == info.pages.min(4),
        "{info:?}"
    );

    let package = store.load(CORP).unwrap();
    assert_eq!(
        package.hash().unwrap(),
        hash,
        "images do not change the hash"
    );
    assert_eq!(package.previews["en"].images.len(), info.images);
    let files = preview_files(&store, home.root(), CORP, None).unwrap();
    assert_eq!(files.len(), info.images);
    assert!(files.iter().all(|file| is_png(file)), "{files:?}");
}

#[test]
fn libreoffice_renders_and_stores_the_previews() {
    if libreoffice_available() {
        render_and_check(PdfEngine::Libreoffice, "libreoffice");
    }
}

#[test]
fn word_renders_and_stores_the_previews() {
    if std::env::var_os("FORMWORK_TEST_WORD").is_none_or(|v| v != "1") {
        eprintln!("skipped: set FORMWORK_TEST_WORD=1 to run the Word tests (they open Word)");
        return;
    }
    render_and_check(PdfEngine::Word, "word");
}

#[test]
fn a_failed_render_keeps_the_earlier_images() {
    let home = Home::new();
    let store = home.store();
    store_previews(&store, CORP, previews(3, "old"));
    let before = store.load(CORP).unwrap();

    // The Typst engine is not available yet: the render fails before any engine runs.
    let error = render_preview(&store, CORP, None, PdfEngine::Typst).unwrap_err();
    assert!(matches!(error, Error::Unsupported(_)), "{error:?}");
    assert_eq!(store.load(CORP).unwrap(), before);
}

#[test]
fn a_language_the_profile_lacks_is_an_error() {
    let home = Home::new();
    let store = home.store();
    for error in [
        render_preview(&store, CORP, Some("de"), PdfEngine::Typst).unwrap_err(),
        preview_files(&store, home.root(), CORP, Some("de")).unwrap_err(),
    ] {
        assert_eq!(
            error.to_string(),
            "invalid profile: profile corp has no de variant"
        );
    }
}

#[test]
fn the_cache_is_keyed_by_hash_language_and_images_and_cleaned() {
    let home = Home::new();
    let store = home.store();
    let variant_dir = home.root().join("cache/previews/corp/en");
    assert!(
        preview_files(&store, home.root(), CORP, None)
            .unwrap()
            .is_empty()
    );

    store_previews(&store, CORP, previews(6, "first"));
    let first = preview_files(&store, home.root(), CORP, Some("en-GB")).unwrap();
    assert_eq!(first.len(), 4);
    assert_eq!(fs::read(&first[3]).unwrap(), b"first 4");
    assert!(first[0].starts_with(&variant_dir), "{first:?}");
    assert_eq!(first[0].file_name().unwrap(), "1.png");
    // The same images keep their paths.
    assert_eq!(
        preview_files(&store, home.root(), CORP, None).unwrap(),
        first
    );

    // New images get new paths; the old ones go.
    store_previews(&store, CORP, previews(2, "second"));
    let second = preview_files(&store, home.root(), CORP, None).unwrap();
    assert_eq!(second.len(), 2);
    assert_ne!(second[0].parent(), first[0].parent());
    assert_eq!(entries(&variant_dir).len(), 1);
    assert!(!first[0].exists());

    // A variant the profile no longer has, and a profile no longer installed, go too.
    fs::create_dir_all(variant_dir.with_file_name("xx").join("old")).unwrap();
    preview_files(&store, home.root(), CORP, None).unwrap();
    assert_eq!(entries(&home.root().join("cache/previews/corp")), ["en"]);
    remove_profile(&store, CORP).unwrap();
    preview_files(&store, home.root(), "default", None).unwrap();
    assert!(!home.root().join("cache/previews/corp").exists());
}

#[test]
fn export_and_import_keep_the_images() {
    let home = Home::new();
    let store = home.store();
    store_previews(&store, CORP, previews(5, "kept"));
    let before = store.load(CORP).unwrap();
    let file = home.work().join("corp.formwork-profile");

    export_profile(&store, CORP, &file, false).unwrap();
    remove_profile(&store, CORP).unwrap();
    import_profile(&store, &file, false).unwrap();
    assert_eq!(store.load(CORP).unwrap(), before);
}

#[test]
fn previews_are_written_to_a_folder_only_over_nothing_unless_forced() {
    let home = Home::new();
    let store = home.store();
    store_previews(&store, CORP, previews(2, "out"));
    let folder = home.work().join("images");

    let paths = export_previews(&store, CORP, None, &folder, false).unwrap();
    assert_eq!(entries(&folder), ["corp-en-1.png", "corp-en-2.png"]);
    assert_eq!(fs::read(&paths[1]).unwrap(), b"out 2");
    let error = export_previews(&store, CORP, None, &folder, false).unwrap_err();
    assert!(matches!(error, Error::OutputExists(_)), "{error:?}");
    export_previews(&store, CORP, None, &folder, true).unwrap();
}

#[test]
fn a_new_template_drops_the_images_of_the_old_one() {
    let home = Home::new();
    let store = home.store();
    store_previews(&store, CORP, previews(2, "old"));
    let profile = store
        .load(CORP)
        .unwrap()
        .resolve(None)
        .unwrap()
        .value
        .profile;

    update_profile(&store, profile.clone(), None, None).unwrap();
    assert!(stored(&store, CORP).is_some(), "a mapping edit keeps them");
    let new_template = home.write("new.docx", template());
    update_profile(&store, profile, None, Some(&new_template)).unwrap();
    assert_eq!(stored(&store, CORP), None);
}
