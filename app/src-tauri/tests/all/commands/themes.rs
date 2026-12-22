//! The theme part of a profile: catalog, drafts, logo, previews and gallery.

use super::{TestApp, built_cli, message, warning_ids};
#[cfg(unix)]
use crate::common::Home;
use crate::common::{CORP, pixel_png};
use formwork_core::family::{PreviewRecord, Previews};
use serde_json::json;
use std::fs;
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;

#[test]
fn the_catalog_lists_the_built_in_themes_and_the_shipped_fonts() {
    let app = TestApp::new();
    app.invoke("set_language", json!({ "language": "fr" }))
        .expect("set language");
    let catalog = app.invoke("theme_catalog", json!({})).expect("catalog");
    let themes = catalog["themes"].as_array().expect("themes");
    assert_eq!(themes.len(), 7);
    assert_eq!(themes[0]["id"], "paper");
    assert_eq!(themes[2]["name"], "Rapport");
    assert_eq!(themes[2]["cover"], true);
    assert!(
        catalog["fonts"]
            .as_array()
            .expect("fonts")
            .contains(&json!("Inter"))
    );
}

#[test]
fn a_profile_started_from_a_theme_is_saved_as_edited() {
    let app = TestApp::new();
    let mut family = app
        .invoke(
            "theme_profile_draft",
            json!({ "base": "report", "langs": ["fr", "en"] }),
        )
        .expect("draft");
    assert!(family["variants"]["fr"]["template"].is_null());
    family["id"] = json!("acme-notes");
    family["name"] = json!("Acme notes");
    family["organization"] = json!("Acme");
    family["theme"]["accent"] = json!("#7A1F3D");
    family["variants"]["en"]["theme"] = json!({ "footer": "Internal" });

    let saved = app
        .invoke("save_theme_profile", json!({ "family": family }))
        .expect("saved");
    assert_eq!(saved["value"]["id"], "acme-notes");
    let stored = app.home.store().load("acme-notes").expect("installed");
    let theme = stored.family.theme.expect("theme part");
    assert_eq!(theme.base.expect("base").as_str(), "report");
    assert_eq!(theme.accent.as_ref().expect("accent").as_str(), "#7A1F3D");
    assert_eq!(stored.family.organization.as_deref(), Some("Acme"));
    let en = stored.family.variants["en"]
        .theme
        .clone()
        .expect("override");
    assert_eq!(en.footer.as_deref(), Some("Internal"));

    let again = app
        .invoke("save_theme_profile", json!({ "family": family }))
        .expect_err("installed already");
    assert_eq!(again["kind"], "profile_exists");
}

#[test]
fn a_word_profile_gets_a_theme_and_a_language_without_a_template() {
    let app = TestApp::new();
    let added = app
        .invoke("set_theme", json!({ "id": CORP, "base": "memo" }))
        .expect("theme added");
    assert_eq!(added["value"]["theme"]["base"], "memo");
    let spanish = app
        .invoke(
            "add_theme_variant",
            json!({ "id": CORP, "lang": "es", "copyFrom": null }),
        )
        .expect("language added");
    assert!(spanish["value"]["variants"]["es"]["template"].is_null());

    let refused = app
        .invoke("remove_theme", json!({ "id": CORP }))
        .expect_err("a language needs the theme");
    assert!(message(&refused).contains("es"), "{refused}");
    app.invoke("remove_variant", json!({ "id": CORP, "lang": "es" }))
        .expect("language removed");
    let removed = app
        .invoke("remove_theme", json!({ "id": CORP }))
        .expect("theme removed");
    assert!(removed["value"]["theme"].is_null());
}

#[test]
fn a_logo_goes_into_the_theme_and_comes_out_again() {
    let app = TestApp::new();
    app.invoke("set_theme", json!({ "id": CORP, "base": "report" }))
        .expect("theme added");
    let logo = app.home.write("logo.png", pixel_png());
    let set = app
        .invoke(
            "set_theme_file",
            json!({ "id": CORP, "slot": "logo", "file": logo }),
        )
        .expect("logo set");
    assert_eq!(set["value"]["theme"]["logo"], "theme/logo.png");
    let text = app.home.write("logo.txt", "not a picture");
    app.invoke(
        "set_theme_file",
        json!({ "id": CORP, "slot": "logo", "file": text }),
    )
    .expect_err("not a picture");
    let removed = app
        .invoke(
            "set_theme_file",
            json!({ "id": CORP, "slot": "logo", "file": null }),
        )
        .expect("logo removed");
    assert!(removed["value"]["theme"]["logo"].is_null());
}

#[test]
fn without_its_cli_a_theme_preview_fails_with_a_message() {
    let app = TestApp::new();
    let family = app
        .invoke(
            "theme_profile_draft",
            json!({ "base": "paper", "langs": ["en"] }),
        )
        .expect("draft");
    let failed = app
        .invoke("theme_preview", json!({ "family": family, "lang": "en" }))
        .expect_err("no CLI");
    assert!(message(&failed).contains("Typst"), "{failed}");
    // Before a name is typed, a new profile has no id: it renders as a draft all the same.
    let mut unnamed = family;
    unnamed["id"] = json!("");
    let failed = app
        .invoke("theme_preview", json!({ "family": unnamed, "lang": "en" }))
        .expect_err("no CLI");
    assert!(message(&failed).contains("Typst"), "{failed}");
}

#[test]
fn the_cli_renders_the_theme_of_a_draft_and_its_closed_web_page() {
    let Some(cli) = built_cli() else {
        return;
    };
    let app = TestApp::with_cli(|_| Some(cli));
    let mut family = app
        .invoke(
            "theme_profile_draft",
            json!({ "base": "report", "langs": ["fr"] }),
        )
        .expect("draft");
    family["name"] = json!("Acme");
    let preview = app
        .invoke("theme_preview", json!({ "family": family, "lang": "fr" }))
        .expect("pages");
    let first = PathBuf::from(preview["value"]["files"][0].as_str().expect("a page"));
    // A profile not installed renders beside the preview cache, which a Word preview
    // read clears of the profiles not installed.
    let theme_files = app.home.root().join("cache").join("theme-files");
    assert!(first.starts_with(&theme_files), "{first:?}");
    assert!(fs::read(&first).expect("PNG").starts_with(b"\x89PNG"));

    let page = app
        .invoke("theme_page", json!({ "family": family, "lang": "fr" }))
        .expect("web page");
    let html = fs::read_to_string(page["value"].as_str().expect("path")).expect("page");
    assert!(html.contains("Content-Security-Policy"), "{html:.300}");
    // The sample of the theme pages, in French: its headings in the table of contents.
    assert!(html.contains("Objet"), "{html:.300}");

    let gallery = app
        .invoke("theme_gallery", json!({ "lang": "en" }))
        .expect("gallery");
    assert_eq!(gallery.as_array().expect("pages").len(), 7);

    // A Word preview read keeps the theme files.
    app.invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
        .expect("Word previews");
    assert!(first.is_file());
    let thumb = PathBuf::from(gallery[0][1].as_str().expect("a page"));
    assert!(thumb.is_file());

    // A language the window crafted names no file outside the cache: the page is named
    // after the variant it resolves to.
    let crafted = "fr-/../../../../../probe-escaped";
    let page = app
        .invoke("theme_page", json!({ "family": family, "lang": crafted }))
        .expect("web page");
    let path = PathBuf::from(page["value"].as_str().expect("path"));
    assert!(path.starts_with(&theme_files), "{path:?}");
    assert_eq!(path.file_name().expect("name"), "fr.html");
    assert!(!app.home.root().join("probe-escaped.html").exists());
}

/// A stand-in for the CLI `cli` that logs each helper it is run with, one line a run, in
/// `log`, then does what `cli` does.
#[cfg(unix)]
fn counting_cli(home: &Home, cli: &Path, log: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = format!(
        "#!/bin/sh\necho \"$1\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        cli.display()
    );
    let path = home.root().join("formwork-counting");
    fs::write(&path, script).expect("script");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("executable");
    path
}

#[cfg(unix)]
#[test]
fn the_gallery_renders_page_one_in_one_helper_run_and_then_makes_nothing() {
    let Some(cli) = built_cli() else {
        return;
    };
    let log = std::env::temp_dir().join(format!("formwork-gallery-{}.log", std::process::id()));
    let _ = fs::remove_file(&log);
    let app = TestApp::with_cli(|home| Some(counting_cli(home, &cli, &log)));
    let runs = || fs::read_to_string(&log).map_or(0, |text| text.lines().count());
    let gallery = || {
        app.invoke("theme_gallery", json!({ "lang": "en" }))
            .expect("gallery")
    };
    let first = gallery();
    let themes = first.as_array().expect("pages").len();
    assert_eq!(themes, 7);
    assert_eq!(runs(), 1, "one helper run for the tiles of every theme");
    assert!(
        first[0][1]
            .as_str()
            .is_some_and(|page| page.ends_with("-en.png") && !page.contains("-thumb"))
    );
    assert_eq!(gallery(), first);
    assert_eq!(runs(), 1, "the second call is a cache hit");
    let _ = fs::remove_file(&log);
}

#[cfg(unix)]
#[test]
fn the_web_page_of_an_installed_theme_profile_is_made_once() {
    let Some(cli) = built_cli() else {
        return;
    };
    let log = std::env::temp_dir().join(format!("formwork-page-{}.log", std::process::id()));
    let _ = fs::remove_file(&log);
    let app = TestApp::with_cli(|home| Some(counting_cli(home, &cli, &log)));
    let runs = || fs::read_to_string(&log).map_or(0, |text| text.lines().count());
    let mut family = app
        .invoke(
            "theme_profile_draft",
            json!({ "base": "report", "langs": ["en"] }),
        )
        .expect("draft");
    family["id"] = json!("acme-notes");
    family["name"] = json!("Acme notes");
    app.invoke("save_theme_profile", json!({ "family": family }))
        .expect("saved");
    let installed = app.home.store().load_family("acme-notes").expect("family");
    let family = serde_json::to_value(installed).expect("family as the window sends it");
    let page = || {
        app.invoke("theme_page", json!({ "family": family, "lang": "en" }))
            .expect("web page")
    };

    let first = page();
    let made = runs();
    assert_eq!(made, 1, "the page is made by one helper run");
    assert_eq!(page(), first);
    assert_eq!(
        runs(),
        made,
        "the installed profile's page comes from the cache"
    );
    let _ = fs::remove_file(&log);
}

#[test]
fn a_save_from_the_window_keeps_unknown_theme_keys_and_clears_an_emptied_override() {
    let app = TestApp::new();
    let store = app.home.store();
    let theme = formwork_ops::theme_from_yaml(
        "base: report\nwatermark: draft\nhtml: { color_scheme: dark, future_html: 3 }\n",
    )
    .expect("theme");
    formwork_ops::set_theme(&store, CORP, None, Some(theme.into())).expect("theme set");
    let mut package = store.load(CORP).expect("installed");
    package.family.variants["en"].theme =
        Some(serde_json::from_value(json!({ "footer": "Acme" })).expect("override"));
    store.save(&package).expect("saved");

    // The window reads the family as JSON, edits the accent and clears the footer.
    let mut family = app.invoke("list_profiles", json!({})).expect("list")["value"]
        .as_array()
        .expect("profiles")
        .iter()
        .find(|profile| profile["id"] == CORP)
        .expect("corp")
        .clone();
    family["theme"]["accent"] = json!("#7A1F3D");
    family["variants"]["en"]["theme"] = json!({});
    let saved = app
        .invoke("save_profile", json!({ "family": family }))
        .expect("saved");
    assert!(
        warning_ids(&saved["warnings"]).contains(&"SMP-04"),
        "{saved}"
    );

    let stored = store.load(CORP).expect("installed").family;
    let theme = stored.theme.expect("theme");
    assert_eq!(theme.accent.as_ref().expect("accent").as_str(), "#7A1F3D");
    assert!(theme.unknown.contains_key("watermark"));
    // A key nested in a record survives too (SMP-04).
    assert_eq!(theme.unknown_keys(), ["watermark", "html.future_html"]);
    assert_eq!(stored.variants["en"].theme, None);
}

#[test]
fn a_theme_edit_leaves_the_word_previews_current() {
    let app = TestApp::new();
    let store = app.home.store();
    let mut package = store.load(CORP).expect("installed");
    let hash = package.word_hash().expect("hash");
    package.previews.insert(
        "en".into(),
        Previews {
            record: PreviewRecord {
                pages: 1,
                engine: "libreoffice".into(),
                date: "2026-12-02T10:00:00".into(),
                hash: Some(hash),
            },
            images: vec![pixel_png()],
        },
    );
    store.install(&package).expect("previews");
    app.invoke("set_theme", json!({ "id": CORP, "base": "memo" }))
        .expect("theme added");
    let shown = app
        .invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
        .expect("previews");
    assert_eq!(shown["value"]["stale"], false, "{shown}");
}

#[test]
fn the_logo_of_a_theme_is_a_file_the_window_shows() {
    let app = TestApp::new();
    app.invoke("set_theme", json!({ "id": CORP, "base": "report" }))
        .expect("theme added");
    assert!(
        app.invoke("theme_logo", json!({ "id": CORP }))
            .expect("none")
            .is_null()
    );
    let logo = app.home.write("logo.png", pixel_png());
    app.invoke(
        "set_theme_file",
        json!({ "id": CORP, "slot": "logo", "file": logo }),
    )
    .expect("logo set");
    let shown = app
        .invoke("theme_logo", json!({ "id": CORP }))
        .expect("logo");
    let file = PathBuf::from(shown.as_str().expect("path"));
    assert!(file.starts_with(app.home.root().join("cache").join("theme-files")));
    assert_eq!(fs::read(file).expect("logo"), pixel_png());
}
