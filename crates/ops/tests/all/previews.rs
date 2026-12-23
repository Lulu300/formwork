//! Profile previews: render, store, cache, import and export. The renders name
//! LibreOffice and skip without it; Word renders are opt-in with `FORMWORK_TEST_WORD=1`.

use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use common::{
    CORP, Home, header_label_profile, header_label_template, libreoffice_available, template,
};
use formwork_core::FamilyPackage;
use formwork_ops::{
    Cancel, DEFAULT_PROFILE_ID, Error, ImportChoice, Mapping, Output, PdfEngine, Preview,
    PreviewRecord, Previews, ProfileStore, Warning, add_variant, check_preview_outputs,
    current_previews, export_previews, export_profile, export_profiles, import_profiles,
    list_profiles, preview_files, prune_stale_previews, remove_profile, remove_variant,
    replace_template, save_mapping, set_default_lang,
};

/// The first bytes of every PNG file.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// [`formwork_ops::render_preview`], never cancelled.
fn render_preview(
    store: &ProfileStore,
    home: &Path,
    id: &str,
    lang: Option<&str>,
    engine: Option<PdfEngine>,
) -> Result<Output<Preview>, Error> {
    formwork_ops::render_preview(store, home, id, lang, engine, &Cancel::default())
}

/// Fake previews of `pages` pages; `tag` makes the images differ.
fn previews(pages: usize, tag: &str) -> Previews {
    Previews {
        record: PreviewRecord {
            pages,
            engine: "word".into(),
            date: "2026-11-16T10:00:00".into(),
            hash: None,
        },
        images: (1..=pages.min(4))
            .map(|n| [PNG, format!("{tag} {n}").as_bytes()].concat())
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
    fs::read(path).is_ok_and(|bytes| bytes.starts_with(PNG))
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

/// Flips a byte inside the entry `name` of the package file `path`, past the first 8 and
/// away from its end, so that only a read of that whole entry finds the damage: its CRC-32
/// no longer matches, the zip directories stay as they were.
pub(crate) fn damage(path: &Path, name: &str) {
    let mut bytes = fs::read(path).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
    let entry = archive.by_name(name).unwrap();
    let (start, size) = (entry.data_start().unwrap(), entry.compressed_size());
    drop(entry);
    let at = (start + 8 + (size - 8) / 2) as usize;
    bytes[at] ^= 0xff;
    fs::write(path, bytes).unwrap();
}

/// Renders `corp` with `engine` and checks what is stored and what the app gets.
fn render_and_check(engine: PdfEngine, engine_id: &str) {
    let home = Home::new();
    let store = home.store();
    let mut installed = store.load(CORP).unwrap();
    installed.family.modified = Some("2020-01-02T03:04:05Z".into());
    store.install(&installed).unwrap();
    let hash = installed.hash().unwrap();

    let preview = render_preview(&store, home.root(), CORP, None, Some(engine))
        .unwrap()
        .value;
    assert_eq!(preview.lang, "en");
    assert_eq!(preview.record.engine, engine_id);
    let kept = preview.record.pages.min(4);
    assert!(kept >= 1, "{preview:?}");
    assert_eq!(preview.files.len(), kept);
    assert!(preview.files.iter().all(|file| is_png(file)), "{preview:?}");

    let package = store.load(CORP).unwrap();
    assert_eq!(
        package.hash().unwrap(),
        hash,
        "images do not change the hash"
    );
    assert_eq!(package.previews["en"].images.len(), kept);
    // The profile itself did not change, so its modification date stays.
    assert_eq!(package.family.modified, installed.family.modified);
    let shown = preview_files(&store, home.root(), CORP, None)
        .unwrap()
        .value;
    assert_eq!(shown, Some(preview));
}

#[test]
fn current_previews_tell_whether_the_word_pages_still_show_the_profile() {
    let home = Home::new();
    let store = home.store();
    let hash = store.load(CORP).unwrap().word_hash().unwrap();
    let mut shown = previews(1, "a");
    shown.record.hash = Some(hash);
    store_previews(&store, CORP, shown);
    let current = |lang| {
        current_previews(&store, home.root(), CORP, lang)
            .unwrap()
            .value
            .unwrap()
    };
    let fresh = current(None);
    assert!(!fresh.stale);
    assert_eq!(
        Some(fresh.preview),
        preview_files(&store, home.root(), CORP, None)
            .unwrap()
            .value
    );
    // A change to what the pages draw: the record no longer matches.
    let mut package = store.load(CORP).unwrap();
    package.family.variants["en"].layout.widow_control = Some(true);
    store.save(&package).unwrap();
    assert!(current(Some("en")).stale);
}

#[test]
fn previews_shown_before_show_again_without_reading_the_template_or_the_images() {
    let home = Home::new();
    let store = home.store();
    let mut shown = previews(2, "a");
    shown.record.hash = Some(store.load(CORP).unwrap().word_hash().unwrap());
    store_previews(&store, CORP, shown);
    let current = || current_previews(&store, home.root(), CORP, None).unwrap();
    let first = current();
    assert!(!first.value.as_ref().unwrap().stale);
    // Damaged where only a whole read looks: a load fails, a copy shown before still shows.
    let file = store.dir().unwrap().join("corp.formwork-profile");
    let template = store.load_family(CORP).unwrap().variants["en"]
        .template
        .clone()
        .unwrap();
    for entry in [template.as_str(), "previews/en/1.png", "previews/en/2.png"] {
        damage(&file, entry);
    }
    assert!(store.load(CORP).is_err());
    assert_eq!(current(), first);
    let files = preview_files(&store, home.root(), CORP, Some("en")).unwrap();
    assert_eq!(files.value, first.value.map(|current| current.preview));
}

/// A stored template whose bytes are damaged fails a render and a read of previews that
/// are not current with the PRF-13 error, which names the profile, the language and the
/// template.
#[test]
fn prf_13_a_damaged_template_is_named_in_the_preview_errors() {
    let home = Home::new();
    let store = home.store();
    let path = store.load_family(CORP).unwrap().variants["en"]
        .template
        .clone()
        .unwrap();
    // Previews made for other pages than the template draws: the next read checks them.
    store_previews(&store, CORP, previews(2, "a"));
    damage(&store.dir().unwrap().join("corp.formwork-profile"), &path);

    let error = render_preview(&store, home.root(), CORP, None, None).unwrap_err();
    crate::outputs::assert_damaged_template_error(&error, &path);
    let error = preview_files(&store, home.root(), CORP, Some("en")).unwrap_err();
    crate::outputs::assert_damaged_template_error(&error, &path);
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
fn the_built_in_default_keeps_its_previews_in_the_cache_and_stays_uninstalled() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    let store = home.store();
    remove_profile(&store, DEFAULT_PROFILE_ID).unwrap();
    let hash = store.load(DEFAULT_PROFILE_ID).unwrap().hash().unwrap();

    let engine = Some(PdfEngine::Libreoffice);
    let preview = render_preview(&store, home.root(), DEFAULT_PROFILE_ID, None, engine)
        .unwrap()
        .value;
    assert!(!store.is_installed(DEFAULT_PROFILE_ID).unwrap());
    let folder = home.root().join("cache/previews/default/en").join(&hash);
    assert!(folder.join("previews.yaml").is_file());
    assert!(!preview.files.is_empty());
    assert!(
        preview
            .files
            .iter()
            .all(|file| file.starts_with(&folder) && is_png(file))
    );
    let shown = preview_files(&store, home.root(), DEFAULT_PROFILE_ID, None)
        .unwrap()
        .value;
    assert_eq!(shown, Some(preview.clone()));
    let out = home.work().join("out");
    let copied = export_previews(&preview, DEFAULT_PROFILE_ID, &out, false).unwrap();
    assert_eq!(copied.len(), preview.files.len());

    // An installed default is a profile like any other: it shows its own previews, the
    // shipped ones it was installed with, not the render of the cache.
    let mut installed = store.load(DEFAULT_PROFILE_ID).unwrap();
    installed.family.name = "Ours".into();
    store.save(&installed).unwrap();
    let shown = preview_files(&store, home.root(), DEFAULT_PROFILE_ID, None)
        .unwrap()
        .value
        .unwrap();
    assert_eq!(shown.record, shipped().record);
    assert!(!folder.exists());
}

/// The previews shipped with the built-in `default`.
fn shipped() -> Previews {
    formwork_core::family::built_in_default().unwrap().previews["en"].clone()
}

#[test]
fn the_uninstalled_built_in_default_shows_its_shipped_previews_without_a_render() {
    let home = Home::new();
    let store = home.store();
    remove_profile(&store, DEFAULT_PROFILE_ID).unwrap();
    let hash = store.load(DEFAULT_PROFILE_ID).unwrap().hash().unwrap();

    let shown = preview_files(&store, home.root(), DEFAULT_PROFILE_ID, None).unwrap();
    assert!(shown.warnings.is_empty(), "{:?}", shown.warnings);
    let preview = shown.value.unwrap();
    let shipped = shipped();
    assert_eq!(preview.record, shipped.record);
    assert_eq!(preview.record.hash.as_deref(), Some(hash.as_str()));
    let images: Vec<Vec<u8>> = preview.files.iter().map(|f| fs::read(f).unwrap()).collect();
    assert_eq!(images, shipped.images);
    // Nothing was rendered: the cache holds the images only, no record of a render.
    let folder = home.root().join("cache/previews/default/en").join(&hash);
    assert!(!folder.join("previews.yaml").exists());
    assert!(!store.is_installed(DEFAULT_PROFILE_ID).unwrap());

    let out = home.work().join("out");
    let copied = export_previews(&preview, DEFAULT_PROFILE_ID, &out, false).unwrap();
    assert_eq!(copied.len(), shipped.images.len());
}

#[test]
fn prf_05_broken_built_in_previews_give_a_warning_and_the_shipped_ones_show() {
    let home = Home::new();
    let store = home.store();
    remove_profile(&store, DEFAULT_PROFILE_ID).unwrap();
    let hash = store.load(DEFAULT_PROFILE_ID).unwrap().hash().unwrap();
    let folder = home.root().join("cache/previews/default/en").join(&hash);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("previews.yaml"),
        "pages: 1\nengine: word\ndate: d\n",
    )
    .unwrap();
    fs::write(folder.join("1.png"), "not a png").unwrap();

    let shown = preview_files(&store, home.root(), DEFAULT_PROFILE_ID, None).unwrap();
    let ids: Vec<&str> = shown.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["PRF-05"]);
    // The shipped previews show instead.
    assert_eq!(shown.value.unwrap().record, shipped().record);
}

#[test]
fn prf_05_broken_package_previews_leave_the_profile_usable() {
    let home = Home::new();
    let store = home.store();
    let mut broken = previews(1, "x");
    broken.images[0] = b"GIF89a".to_vec();
    store_previews(&store, CORP, broken);

    assert_eq!(stored(&store, CORP), None);
    let listed = list_profiles(&store, &Default::default()).unwrap();
    assert!(listed.value.iter().any(|family| family.id == CORP));
    let ids: Vec<&str> = listed.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["PRF-05"]);
    let shown = preview_files(&store, home.root(), CORP, None).unwrap();
    assert_eq!(shown.value, None);
    assert_eq!(shown.warnings.len(), 1);
}

#[test]
fn a_failed_render_keeps_the_earlier_images() {
    let home = Home::new();
    let store = home.store();
    store_previews(&store, CORP, previews(3, "old"));
    let before = store.load(CORP).unwrap();

    // A Word preview cannot come from the theme: the render fails before any engine runs.
    let error =
        render_preview(&store, home.root(), CORP, None, Some(PdfEngine::Theme)).unwrap_err();
    assert!(matches!(error, Error::Unsupported(_)), "{error:?}");
    assert_eq!(store.load(CORP).unwrap(), before);
}

#[test]
fn a_language_the_profile_lacks_is_an_error() {
    let home = Home::new();
    let store = home.store();
    for error in [
        render_preview(
            &store,
            home.root(),
            CORP,
            Some("de"),
            Some(PdfEngine::Libreoffice),
        )
        .unwrap_err(),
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
    let files = |lang: Option<&str>| {
        preview_files(&store, home.root(), CORP, lang)
            .unwrap()
            .value
            .map(|preview| preview.files)
            .unwrap_or_default()
    };
    assert!(files(None).is_empty());

    store_previews(&store, CORP, previews(6, "first"));
    let first = files(Some("en-GB"));
    assert_eq!(first.len(), 4);
    assert!(fs::read(&first[3]).unwrap().ends_with(b"first 4"));
    assert!(first[0].starts_with(&variant_dir), "{first:?}");
    assert_eq!(first[0].file_name().unwrap(), "1.png");
    // The same images keep their paths.
    assert_eq!(files(None), first);

    // New images get new paths; the old ones go.
    store_previews(&store, CORP, previews(2, "second"));
    let second = files(None);
    assert_eq!(second.len(), 2);
    assert_ne!(second[0].parent(), first[0].parent());
    assert_eq!(entries(&variant_dir).len(), 1);
    assert!(!first[0].exists());

    // A variant the profile no longer has goes too.
    fs::create_dir_all(variant_dir.with_file_name("xx").join("old")).unwrap();
    files(None);
    assert_eq!(entries(&home.root().join("cache/previews/corp")), ["en"]);
    // A cached image of the right size is not written again, nor read back.
    let image = fs::read(&second[0]).unwrap();
    fs::write(&second[0], vec![b'x'; image.len()]).unwrap();
    assert_eq!(files(None), second);
    assert_eq!(fs::read(&second[0]).unwrap(), vec![b'x'; image.len()]);

    // A profile no longer installed goes when the cache is pruned, not when another
    // profile's previews are shown.
    remove_profile(&store, CORP).unwrap();
    preview_files(&store, home.root(), DEFAULT_PROFILE_ID, None).unwrap();
    assert!(home.root().join("cache/previews/corp").exists());
    fs::create_dir_all(home.root().join("cache/previews/default/en")).unwrap();
    prune_stale_previews(&store, home.root()).unwrap();
    assert_eq!(entries(&home.root().join("cache/previews")), ["default"]);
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
    import_profiles(&store, &file, &BTreeMap::new()).unwrap();
    assert_eq!(store.load(CORP).unwrap(), before);
}

#[test]
fn previews_are_written_to_a_folder_only_over_nothing_unless_forced() {
    let home = Home::new();
    let store = home.store();
    store_previews(&store, CORP, previews(2, "out"));
    let folder = home.work().join("images");

    let preview = preview_files(&store, home.root(), CORP, None)
        .unwrap()
        .value
        .unwrap();
    let paths = export_previews(&preview, CORP, &folder, false).unwrap();
    assert_eq!(entries(&folder), ["corp-en-1.png", "corp-en-2.png"]);
    assert!(fs::read(&paths[1]).unwrap().ends_with(b"out 2"));
    let error = export_previews(&preview, CORP, &folder, false).unwrap_err();
    assert!(matches!(error, Error::OutputExists(_)), "{error:?}");
    export_previews(&preview, CORP, &folder, true).unwrap();

    // Every name a render may give is checked, before any render.
    fs::remove_dir_all(&folder).unwrap();
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("corp-en-4.png"), "kept").unwrap();
    let error = check_preview_outputs(&store, CORP, None, &folder, false).unwrap_err();
    assert!(matches!(error, Error::OutputExists(_)), "{error:?}");
    check_preview_outputs(&store, CORP, None, &folder, true).unwrap();
}

#[test]
fn a_new_template_drops_the_images_of_the_old_one() {
    let home = Home::new();
    let store = home.store();
    store_previews(&store, CORP, previews(2, "old"));
    let family = store.load(CORP).unwrap().family;
    let mapping = Mapping::Variant(family.variants[&family.default_lang].clone().into());

    save_mapping(&store, CORP, mapping, None).unwrap();
    assert!(stored(&store, CORP).is_some(), "a mapping edit keeps them");
    let new_template = home.write("new.docx", template());
    replace_template(&store, CORP, None, &new_template, true).unwrap();
    assert!(stored(&store, CORP).is_some(), "a dry run keeps them");
    replace_template(&store, CORP, None, &new_template, false).unwrap();
    assert_eq!(stored(&store, CORP), None);
}

/// Previews whose image is not a PNG: reading them gives PRF-05.
fn broken() -> Previews {
    let mut broken = previews(1, "x");
    broken.images[0] = b"GIF89a".to_vec();
    broken
}

/// Stores [`broken`] previews for `corp`.
fn store_broken(store: &ProfileStore) {
    store_previews(store, CORP, broken());
}

/// Writes `corp` with [`broken`] previews to the package `file`.
fn write_broken(store: &ProfileStore, file: &Path) {
    let mut package = store.load(CORP).unwrap();
    package.previews.insert("en".into(), broken());
    fs::write(file, package.to_bytes().unwrap()).unwrap();
}

/// Checks that `warnings` hold one PRF-05 warning, about the `en` previews of `corp`.
fn assert_prf_05(warnings: &[Warning], path: &str) {
    let found: Vec<&Warning> = warnings.iter().filter(|w| w.id == "PRF-05").collect();
    assert_eq!(found.len(), 1, "{path}: {warnings:?}");
    assert!(
        found[0].message.contains("profile corp"),
        "{path}: {}",
        found[0].message
    );
}

#[test]
fn prf_05_every_path_that_saves_or_writes_a_package_says_what_it_leaves_out() {
    let home = Home::new();
    let store = home.store();
    let file = home.work().join("corp.formwork-profile");
    let saving: [(&str, &dyn Fn() -> Vec<Warning>); 5] = [
        ("save_mapping", &|| {
            let family = store.load(CORP).unwrap().family;
            let mapping = Mapping::Variant(family.variants[&family.default_lang].clone().into());
            save_mapping(&store, CORP, mapping, None).unwrap().warnings
        }),
        ("set_default_lang", &|| {
            set_default_lang(&store, CORP, "en").unwrap().warnings
        }),
        ("add_variant", &|| {
            add_variant(&store, CORP, "fr", None, None)
                .unwrap()
                .warnings
        }),
        ("remove_variant", &|| {
            remove_variant(&store, CORP, "fr").unwrap().warnings
        }),
        ("replace_template", &|| {
            let new_template = home.write("new.docx", template());
            replace_template(&store, CORP, None, &new_template, false)
                .unwrap()
                .warnings
        }),
    ];
    // In this order: `remove_variant` removes the variant `add_variant` adds.
    for (path, run) in saving {
        store_broken(&store);
        assert_prf_05(&run(), path);
        assert_eq!(stored(&store, CORP), None, "{path}: the save left them out");
    }

    store_broken(&store);
    let bundle = home.work().join("corp.formwork-profiles");
    let ids = [CORP.to_string()];
    let exported = export_profiles(&store, Some(&ids), &bundle, true).unwrap();
    assert_prf_05(&exported.warnings, "export_profiles");
    let exported = export_profile(&store, CORP, &file, true).unwrap();
    assert_prf_05(&exported.warnings, "export_profile");
    write_broken(&store, &file);
    let choices = BTreeMap::from([(CORP.to_string(), ImportChoice::Replace)]);
    let imported = import_profiles(&store, &file, &choices).unwrap();
    assert_prf_05(&imported.warnings, "import_profiles");

    if libreoffice_available() {
        store_broken(&store);
        let engine = Some(PdfEngine::Libreoffice);
        let rendered = render_preview(&store, home.root(), CORP, None, engine).unwrap();
        assert_prf_05(&rendered.warnings, "render_preview");
    }
}

/// FLD-04: a preview goes through the copy a PDF conversion hands LibreOffice, so a
/// header whose nested `IF` LibreOffice shows wrong looks like the same label as text.
#[test]
fn fld_04_a_libreoffice_preview_shows_a_nested_if_header_once() {
    if !libreoffice_available() {
        return;
    }
    let first_page = |nested: bool| {
        let home = Home::new();
        let store = home.store();
        let template = header_label_template(nested);
        let package = FamilyPackage::single(header_label_profile(), "en".into(), template);
        store.save(&package).unwrap();
        let engine = Some(PdfEngine::Libreoffice);
        let preview = render_preview(&store, home.root(), "labels", None, engine)
            .unwrap()
            .value;
        fs::read(&preview.files[0]).unwrap()
    };
    assert!(first_page(true) == first_page(false), "the pages differ");
}
