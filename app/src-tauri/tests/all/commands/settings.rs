//! The Settings screen: app settings, PDF engines, version and command line.

use super::{TestApp, listed, message};
use crate::common::CORP;
use serde_json::{Value, json};
use std::fs;

/// Every setting with its default, as the window receives them.
fn default_settings() -> Value {
    json!({
        "default_profile": null,
        "pdf_engine": null,
        "output_folder": null,
        "chosen_folder": null,
        "language": null,
        "theme": "auto",
        "dark_variant": "dark",
        "ui_scale": 100,
        "start_view": "advanced",
        "folder_column": "left",
        "recent_count": 5,
        "default_formats": ["docx"],
        "on_existing": "fail",
        "after_conversion": "show_result",
        "organization": null,
        "check_updates": true,
        "watch_fonts": true,
        "font_folders": []
    })
}

/// The default settings with `changes`.
fn settings_with(changes: Value) -> Value {
    let mut settings = default_settings();
    for (key, value) in changes.as_object().expect("changes") {
        settings[key] = value.clone();
    }
    settings
}

#[test]
fn settings_are_the_defaults_without_a_file() {
    let app = TestApp::new();
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(
        loaded,
        json!({
            "settings": default_settings(),
            "file": app.home.root().join("settings.json"),
            "unreadable": false,
            "missing_profile": null,
            "missing_folders": []
        })
    );
}

/// ONLYOFFICE, which Formwork 4.9 cannot read in `settings.json`, is stored apart: 4.9 sees
/// Automatic and keeps every other setting, and this version reads ONLYOFFICE back.
#[test]
fn an_onlyoffice_engine_setting_leaves_the_file_readable_by_4_9() {
    let app = TestApp::new();
    let settings = settings_with(json!({ "pdf_engine": "onlyoffice", "language": "fr" }));
    app.invoke("save_settings", json!({ "settings": settings }))
        .expect("save");
    let file: Value =
        serde_json::from_slice(&fs::read(app.home.root().join("settings.json")).expect("file"))
            .expect("JSON");
    let mut as_4_9 = file.clone();
    as_4_9
        .as_object_mut()
        .expect("object")
        .remove("newer_pdf_engine");
    assert_eq!(as_4_9, settings_with(json!({ "language": "fr" })));
    assert_eq!(file["newer_pdf_engine"], "onlyoffice");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["settings"], settings);

    // Another engine leaves no `newer_pdf_engine`.
    let word = settings_with(json!({ "pdf_engine": "word" }));
    app.invoke("save_settings", json!({ "settings": word }))
        .expect("save");
    let file: Value =
        serde_json::from_slice(&fs::read(app.home.root().join("settings.json")).expect("file"))
            .expect("JSON");
    assert_eq!(file, word);
}

#[test]
fn settings_are_saved_and_read_back() {
    let app = TestApp::new();
    let folder = app.home.work();
    let settings = json!({
        "default_profile": CORP,
        "pdf_engine": "libreoffice",
        "output_folder": folder,
        "chosen_folder": folder,
        "language": "fr",
        "theme": "oled",
        "dark_variant": "oled",
        "ui_scale": 120,
        "start_view": "simple",
        "folder_column": "right",
        "recent_count": 20,
        "default_formats": ["docx", "pdf"],
        "on_existing": "keep_both",
        "after_conversion": "open_folder",
        "organization": "ACME",
        "check_updates": false,
        "watch_fonts": false,
        "font_folders": ["/extra/fonts"]
    });
    app.invoke("save_settings", json!({ "settings": settings }))
        .expect("save");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["settings"], settings);
    assert_eq!(loaded["unreadable"], false);
    assert_eq!(loaded["missing_folders"], json!([]));

    // Saving again replaces the file and leaves no temporary file behind.
    app.invoke("save_settings", json!({ "settings": default_settings() }))
        .expect("save");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["settings"], default_settings());
    let names: Vec<_> = fs::read_dir(app.home.root())
        .expect("home")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert!(
        !names
            .iter()
            .any(|name| name.to_string_lossy().starts_with("formwork-settings")),
        "{names:?}"
    );
}

#[test]
fn the_font_watch_moves_once_from_settings_json_to_config_json() {
    let app = TestApp::new();
    let home = app.home.root();
    let old = settings_with(json!({ "watch_fonts": false, "font_folders": ["/old"] }));
    fs::write(home.join("settings.json"), old.to_string()).expect("4.10 settings");
    fs::write(home.join("config.json"), r#"{"future": 1}"#).expect("config");

    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["settings"]["font_folders"], json!(["/old"]));
    let config: Value =
        serde_json::from_slice(&fs::read(home.join("config.json")).expect("config")).unwrap();
    assert_eq!(config["watch_fonts"], false);
    assert_eq!(config["font_folders"], json!(["/old"]));
    assert_eq!(config["future"], 1);

    // Once moved, config.json decides; settings.json is still written for 4.10.
    fs::write(home.join("config.json"), r#"{"font_folders": ["/shared"]}"#).unwrap();
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["settings"]["font_folders"], json!(["/shared"]));
    app.invoke("save_settings", json!({ "settings": old }))
        .expect("save");
    let stored: Value =
        serde_json::from_slice(&fs::read(home.join("settings.json")).unwrap()).unwrap();
    assert_eq!(stored["font_folders"], json!(["/old"]));
    let config: Value =
        serde_json::from_slice(&fs::read(home.join("config.json")).unwrap()).unwrap();
    assert_eq!(config["font_folders"], json!(["/old"]));
}

#[test]
fn an_unreadable_settings_file_gives_the_defaults_until_the_next_change() {
    let app = TestApp::new();
    let file = app.home.root().join("settings.json");
    fs::write(&file, "{ not json").expect("broken file");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["unreadable"], true);
    assert_eq!(loaded["settings"], default_settings());

    let settings = settings_with(
        json!({ "pdf_engine": "word", "language": "en", "theme": "light", "ui_scale": 90 }),
    );
    app.invoke("save_settings", json!({ "settings": settings }))
        .expect("save");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["unreadable"], false);
    assert_eq!(loaded["settings"], settings);
}

#[test]
fn a_settings_file_of_2_0_gets_the_defaults_of_every_newer_setting() {
    let app = TestApp::new();
    let file = app.home.root().join("settings.json");
    let folder = app.home.work();
    let older = json!({ "default_profile": null, "pdf_engine": "word", "output_folder": folder, "language": "fr" });
    fs::write(&file, older.to_string()).expect("settings");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["unreadable"], false);
    assert_eq!(
        loaded["settings"],
        settings_with(json!({ "pdf_engine": "word", "output_folder": folder, "language": "fr" }))
    );
}

#[test]
fn folders_missing_on_this_computer_are_kept_and_named() {
    let app = TestApp::new();
    let gone = app.home.root().join("elsewhere");
    let settings = settings_with(json!({ "output_folder": gone, "chosen_folder": gone }));
    app.invoke("save_settings", json!({ "settings": settings }))
        .expect("save");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["settings"], settings);
    assert_eq!(loaded["missing_folders"], json!([gone]));
}

#[test]
fn settings_are_exported_and_imported_with_their_missing_folders() {
    let app = TestApp::new();
    let settings =
        settings_with(json!({ "theme": "dark", "recent_count": 10, "default_profile": CORP }));
    app.invoke("save_settings", json!({ "settings": settings }))
        .expect("save");
    let out = app.home.work().join("formwork-settings.json");
    app.invoke("export_settings", json!({ "out": out }))
        .expect("export");
    let error = app
        .invoke("export_settings", json!({ "out": out }))
        .expect_err("exists");
    assert_eq!(error["kind"], "output_exists");
    app.invoke("export_settings", json!({ "out": out, "force": true }))
        .expect("replaced");

    // The file of another computer: a folder that does not exist here, a profile not installed.
    let gone = if cfg!(windows) {
        r"Z:\Rapports"
    } else {
        "/Volumes/Team/Rapports"
    };
    let mut other: Value = serde_json::from_slice(&fs::read(&out).expect("export")).expect("JSON");
    assert_eq!(other, settings);
    other["output_folder"] = json!(gone);
    other["default_profile"] = json!("acme");
    fs::write(&out, other.to_string()).expect("edited export");
    app.invoke("save_settings", json!({ "settings": default_settings() }))
        .expect("save");

    let imported = app
        .invoke("import_settings", json!({ "from": out }))
        .expect("import");
    assert_eq!(imported["settings"]["theme"], "dark");
    assert_eq!(imported["settings"]["recent_count"], 10);
    assert_eq!(imported["settings"]["output_folder"], gone);
    assert_eq!(imported["missing_folders"], json!([gone]));
    assert_eq!(imported["missing_profile"], "acme");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["settings"]["output_folder"], gone);

    // A file that holds no setting changes nothing: not JSON settings, an empty object,
    // another tool's settings.
    for (name, content) in [
        ("notes.json", "[1, 2]"),
        ("empty.json", "{}"),
        (
            "editor.json",
            r#"{ "editor.fontSize": 14, "files.autoSave": "off" }"#,
        ),
    ] {
        let bad = app.home.write(name, content);
        let error = app
            .invoke("import_settings", json!({ "from": bad }))
            .expect_err(name);
        assert_eq!(error["kind"], "other", "{name}");
        assert!(message(&error).contains(name), "{name}: {error}");
        let loaded = app.invoke("settings", json!({})).expect("settings");
        assert_eq!(loaded["settings"]["theme"], "dark", "{name}");
    }
    let error = app
        .invoke(
            "import_settings",
            json!({ "from": app.home.work().join("empty.json") }),
        )
        .expect_err("empty");
    assert!(message(&error).contains("no Formwork setting"), "{error}");
}

#[test]
fn reset_puts_the_settings_back_and_keeps_profiles_folder_and_history() {
    let app = TestApp::new();
    let shared = app.home.root().join("shared");
    app.invoke(
        "change_profiles_dir",
        json!({ "dir": shared, "mode": "copy", "choices": {} }),
    )
    .expect("folder");
    let history = app.home.root().join("history.json");
    fs::write(&history, "[]").expect("history");
    let settings =
        settings_with(json!({ "theme": "oled", "language": "fr", "on_existing": "replace" }));
    app.invoke("save_settings", json!({ "settings": settings }))
        .expect("save");

    let loaded = app.invoke("reset_settings", json!({})).expect("reset");
    assert_eq!(loaded["settings"], default_settings());
    assert_eq!(
        app.invoke("settings", json!({})).expect("settings")["settings"],
        default_settings()
    );
    let folder = app.invoke("profiles_folder", json!({})).expect("folder");
    assert_eq!(folder["dir"], json!(shared));
    assert!(listed(&app, CORP)["id"] == CORP);
    assert_eq!(fs::read_to_string(&history).expect("history"), "[]");
}

#[test]
fn pdf_engines_are_detected_with_their_versions() {
    let app = TestApp::new();
    let found = app
        .invoke("detect_pdf_engines", json!({}))
        .expect("engines");
    let engines = formwork_pdf::available();
    let list = found["found"].as_array().expect("list");
    assert_eq!(list.len(), engines.len());
    for (item, engine) in list.iter().zip(&engines) {
        assert_eq!(item["engine"], engine.id());
        assert_eq!(item["version"], json!(formwork_pdf::version(*engine)));
        // PDF-16: the stale font list of ONLYOFFICE is the only engine warning.
        let warned = formwork_pdf::engine_warning(*engine).is_some();
        assert_eq!(item["warning"].is_string(), warned, "{item}");
    }
    // The install help comes only when no engine is found.
    let help = &found["install_help"];
    assert_eq!(help.is_null(), !engines.is_empty(), "{help}");
}

#[test]
fn the_app_version_is_the_crate_version() {
    let app = TestApp::new();
    let version = app.invoke("app_version", json!({})).expect("version");
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
}

#[test]
fn the_command_line_names_a_missing_cli_without_a_version() {
    let app = TestApp::with_cli(|home| Some(home.root().join("no-formwork")));
    let found = app.invoke("command_line", json!({})).expect("command line");
    // On macOS the installer's link leads to another CLI than this one, if any.
    let path = found["path"].as_str().expect("path");
    assert!(path.ends_with("no-formwork"), "{path}");
    assert_eq!(found["version"], Value::Null);
    assert_eq!(found["link_missing"], cfg!(target_os = "macos"));
    let link = if cfg!(target_os = "macos") {
        json!("/usr/local/bin/formwork")
    } else {
        Value::Null
    };
    assert_eq!(found["link"], link);
    assert_eq!(found["os"], std::env::consts::OS);
}

#[test]
fn a_default_profile_that_is_gone_falls_back_to_default() {
    let app = TestApp::new();
    let file = app.home.root().join("settings.json");
    fs::write(&file, r#"{ "default_profile": "gone", "language": "fr" }"#).expect("settings");
    let loaded = app.invoke("settings", json!({})).expect("settings");
    assert_eq!(loaded["missing_profile"], "gone");
    assert_eq!(loaded["settings"]["default_profile"], Value::Null);
    assert_eq!(loaded["settings"]["language"], "fr");

    for kept in [CORP, "default"] {
        fs::write(&file, json!({ "default_profile": kept }).to_string()).expect("settings");
        let loaded = app.invoke("settings", json!({})).expect("settings");
        assert_eq!(loaded["missing_profile"], Value::Null, "{kept}");
        assert_eq!(loaded["settings"]["default_profile"], kept);
    }
}
