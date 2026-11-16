//! The app commands, called through Tauri's IPC as the window calls them, on a
//! temporary Formwork home with synthetic profiles.

#[path = "../../../crates/ops/tests/common/mod.rs"]
mod common;

use std::fs;

use common::{CORP, Home, default_profile, installed, libreoffice_available, plain_docx, template};
use formwork_core::{FamilyPackage, Profile};
use formwork_ops::ProfileStore;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

/// The origin of the app's own pages, the only one allowed to call the commands. Tauri
/// serves them from `http://tauri.localhost` on Windows.
const APP_ORIGIN: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// The app on a temporary home, with its window.
struct TestApp {
    home: Home,
    _app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl TestApp {
    fn new() -> Self {
        let home = Home::new();
        let app = mock_builder()
            .manage(ProfileStore::in_home(home.root()))
            .manage(formwork_app_lib::OpenablePaths::default())
            .manage(formwork_app_lib::UiLanguage::default())
            .manage(formwork_app_lib::SettingsFile::in_folder(home.root()))
            .invoke_handler(formwork_app_lib::handler())
            .build(mock_context(tauri::test::noop_assets()))
            .expect("mock app");
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("window");
        Self {
            home,
            _app: app,
            window,
        }
    }

    /// Invokes a command with JSON arguments; the error is what the window receives.
    fn invoke(&self, cmd: &str, args: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: APP_ORIGIN.parse().expect("url"),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        get_ipc_response(&self.window, request)
            .map(|body| body.deserialize().expect("JSON response"))
    }

    fn convert(&self, request: Value) -> Result<Value, Value> {
        self.invoke("convert", json!({ "request": request }))
    }
}

const SPEC: &str =
    "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\n---\n# Scope\n\nBody text.\n";

#[test]
fn markdown_converts_to_docx_and_back() {
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);

    let docx = app.convert(json!({ "input": input })).expect("to DOCX");
    let docx_path = app.home.work().join("Spec-V1.2.docx");
    assert_eq!(docx["value"]["output"], json!(docx_path));
    assert_eq!(docx["value"]["profile"], CORP);
    assert!(docx_path.is_file());

    let markdown = app
        .convert(json!({ "input": docx_path }))
        .expect("to Markdown");
    let md_path = app.home.work().join("Spec-V1.2.md");
    assert_eq!(markdown["value"]["output"], json!(md_path));
    let text = fs::read_to_string(md_path).expect("Markdown output");
    assert!(text.contains("title: Spec"), "{text}");
    assert!(text.contains("Body text."), "{text}");
}

#[test]
fn form_is_prefilled_and_a_missing_required_field_stops_the_conversion() {
    let app = TestApp::new();
    let input = app.home.write(
        "draft.md",
        "---\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );

    let form = app.invoke("form", json!({ "input": input })).expect("form");
    assert_eq!(form["profile"], CORP);
    let fields = form["fields"].as_array().expect("fields");
    let keys: Vec<_> = fields.iter().map(|f| f["key"].as_str()).collect();
    assert_eq!(keys, [Some("title"), Some("version"), Some("access")]);
    assert_eq!(fields[0]["required"], true);
    assert_eq!(fields[0]["value"], Value::Null);
    assert_eq!(fields[1]["value"], "1.2");
    assert_eq!(fields[2]["default"], "Internal");
    assert_eq!(fields[2]["options"], json!(["Internal", "Public"]));

    let error = app
        .convert(json!({ "input": input }))
        .expect_err("missing title");
    assert_eq!(
        error,
        json!({ "message": "missing required fields: title", "kind": "other", "subject": null })
    );

    let done = app
        .convert(json!({ "input": input, "values": { "title": "Draft" }, "write_back": true }))
        .expect("with the title");
    assert_eq!(done["value"]["input_updated"], true);
    let rewritten = fs::read_to_string(&input).expect("input");
    assert!(rewritten.contains("title: Draft"), "{rewritten}");
}

#[test]
fn an_existing_output_is_refused_until_forced() {
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    app.convert(json!({ "input": input })).expect("first run");

    let error = app
        .convert(json!({ "input": input }))
        .expect_err("output exists");
    assert_eq!(error["kind"], "output_exists");
    let output = app.home.work().join("Spec-V1.2.docx");
    assert_eq!(error["subject"], json!(output));

    app.convert(json!({ "input": input, "force": true }))
        .expect("forced");

    let error = app
        .convert(json!({ "input": input, "output": input, "force": true }))
        .expect_err("output is the input");
    let message = format!(
        "{} is the input file; choose another output",
        input.display()
    );
    assert_eq!(
        error,
        json!({ "message": message, "kind": "other", "subject": null })
    );
}

#[test]
fn only_the_files_of_the_last_conversion_can_be_opened() {
    let app = TestApp::new();
    let stranger = app.home.write("other.txt", "private");
    for cmd in ["open_path", "reveal_path"] {
        let error = app
            .invoke(cmd, json!({ "path": stranger }))
            .expect_err("before any conversion");
        let refused = format!(
            "{} is not a file of the last conversion",
            stranger.display()
        );
        assert_eq!(error["message"], refused, "{cmd}");
    }

    let input = app.home.write("spec.md", SPEC);
    app.convert(json!({ "input": input })).expect("convert");
    for cmd in ["open_path", "reveal_path"] {
        let error = app
            .invoke(cmd, json!({ "path": stranger }))
            .expect_err("after a conversion");
        let refused = format!(
            "{} is not a file of the last conversion",
            stranger.display()
        );
        assert_eq!(error["message"], refused, "{cmd}");
    }
}

#[test]
fn warnings_and_errors_come_in_the_ui_language_with_their_id() {
    let app = TestApp::new();
    let input = app
        .home
        .write("note.md", "# Note\n\nSee ![logo](missing.png).\n");

    let english = app.convert(json!({ "input": input })).expect("convert");
    let warning = &english["warnings"][0];
    assert_eq!(warning["id"], "IMG-01");
    assert_eq!(
        warning["message"],
        "Image `missing.png` not found; its alt text is kept"
    );

    app.invoke("set_language", json!({ "language": "fr" }))
        .expect("set language");
    let french = app
        .convert(json!({ "input": input, "force": true }))
        .expect("convert");
    let warning = &french["warnings"][0];
    assert_eq!(warning["id"], "IMG-01");
    assert_eq!(warning["key"], "IMG-01.not-found");
    assert_eq!(warning["args"], json!({ "src": "missing.png" }));
    assert_eq!(
        warning["message"],
        "Image `missing.png` introuvable ; son texte de remplacement est gardé"
    );

    let error = app
        .convert(json!({ "input": input, "output": input, "force": true }))
        .expect_err("output is the input");
    let expected = format!(
        "{} est le fichier d’entrée ; choisissez une autre sortie",
        input.display()
    );
    assert_eq!(error["message"], expected);

    // The window shows this refusal for a file it cannot convert.
    let notes = app.home.write("notes.txt", "text");
    let error = app
        .invoke("output_paths", json!({ "request": { "input": notes } }))
        .expect_err("unsupported file");
    let expected = format!(
        "Fichier non pris en charge : {} ; choisissez un fichier .md ou .docx",
        notes.display()
    );
    assert_eq!(error["message"], expected);
}

#[test]
fn the_output_paths_are_known_before_converting() {
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    let request = json!({ "input": input, "values": { "version": "2.0" } });
    let planned = app
        .invoke("output_paths", json!({ "request": request }))
        .expect("output paths");
    assert_eq!(planned, json!([app.home.work().join("Spec-V2.0.docx")]));
    let done = app.convert(request).expect("convert");
    assert_eq!(done["value"]["output"], planned[0]);

    let both = json!({ "input": input, "to": ["docx", "pdf"] });
    let planned = app
        .invoke("output_paths", json!({ "request": both }))
        .expect("output paths");
    let work = app.home.work();
    assert_eq!(
        planned,
        json!([work.join("Spec-V1.2.docx"), work.join("Spec-V1.2.pdf")])
    );

    // The Settings folder: the same names, in that folder.
    let folder = app.home.root().join("out");
    let moved = json!({ "input": input, "to": ["pdf"], "output_dir": folder });
    let planned = app
        .invoke("output_paths", json!({ "request": moved }))
        .expect("output paths");
    assert_eq!(planned, json!([folder.join("Spec-V1.2.pdf")]));
}

#[test]
fn the_document_names_its_profile_or_none() {
    let app = TestApp::new();
    let named = app.home.write("spec.md", SPEC);
    let profile = app
        .invoke("document_profile", json!({ "input": named }))
        .expect("Markdown");
    assert_eq!(profile, CORP);
    let plain = app.home.write("plain.docx", plain_docx());
    let profile = app
        .invoke("document_profile", json!({ "input": plain }))
        .expect("DOCX");
    assert_eq!(profile, Value::Null);
}

#[test]
fn markdown_converts_to_docx_and_pdf() {
    if !libreoffice_available() {
        return;
    }
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    let done = app
        .convert(json!({ "input": input, "to": ["docx", "pdf"], "pdf_engine": "libreoffice" }))
        .expect("DOCX and PDF");
    let pdf = app.home.work().join("Spec-V1.2.pdf");
    assert_eq!(
        done["value"]["output"],
        json!(app.home.work().join("Spec-V1.2.docx"))
    );
    assert_eq!(done["value"]["pdf"], json!(pdf));
    assert_eq!(done["value"]["pdf_engine"], "libreoffice");
    assert!(fs::read(pdf).expect("PDF").starts_with(b"%PDF"));
}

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
        "after_conversion": "show_result"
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
        "after_conversion": "open_folder"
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
    let expected: Vec<_> = formwork_pdf::available()
        .into_iter()
        .map(|engine| json!({ "engine": engine.id(), "version": formwork_pdf::version(engine) }))
        .collect();
    assert_eq!(found, json!(expected));
}

#[test]
fn the_app_version_is_the_crate_version() {
    let app = TestApp::new();
    let version = app.invoke("app_version", json!({})).expect("version");
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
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

#[test]
fn an_imported_profile_is_listed() {
    let app = TestApp::new();
    let package = common::package(Profile {
        id: "acme".into(),
        name: "ACME report".into(),
        ..default_profile()
    });
    let file = app.home.write(
        "acme.formwork-profile",
        package.to_bytes().expect("package"),
    );

    let imported = app
        .invoke("import_profile", json!({ "file": file }))
        .expect("import");
    assert_eq!(imported["id"], "acme");
    assert_eq!(imported["name"], "ACME report");

    let listed = app.invoke("list_profiles", json!({})).expect("list");
    let ids: Vec<_> = listed["value"]
        .as_array()
        .expect("profiles")
        .iter()
        .map(|p| p["id"].as_str())
        .collect();
    assert_eq!(ids, [Some("acme"), Some(CORP), Some("default")]);

    let error = app
        .invoke("import_profile", json!({ "file": file }))
        .expect_err("already installed");
    assert_eq!(
        (&error["kind"], &error["subject"]),
        (&json!("profile_exists"), &json!("acme"))
    );
    app.invoke("import_profile", json!({ "file": file, "force": true }))
        .expect("replaced");
}

#[test]
fn the_profile_folder_changes_with_a_copy_of_the_profiles() {
    let app = TestApp::new();
    let folder = app.invoke("profiles_folder", json!({})).expect("folder");
    assert_eq!(folder["dir"], json!(app.home.root().join("profiles")));
    assert_eq!(folder["problem"], Value::Null);
    assert_eq!(
        folder["fixed"],
        std::env::var_os("FORMWORK_HOME").is_some_and(|h| !h.is_empty())
    );
    let ids = app.invoke("installed_profiles", json!({})).expect("ids");
    assert_eq!(ids, json!(["corp", "default"]));

    let shared = app.home.root().join("shared");
    let changed = app
        .invoke(
            "change_profiles_dir",
            json!({ "dir": shared, "mode": "copy", "choices": {} }),
        )
        .expect("change");
    assert_eq!(
        changed["value"],
        json!({ "status": "changed", "dir": shared, "copied": ["corp", "default"] })
    );
    assert_eq!(
        app.invoke("profiles_folder", json!({})).expect("folder")["dir"],
        json!(shared)
    );
    assert_eq!(
        app.invoke(
            "installed_profiles",
            json!({ "dir": app.home.root().join("profiles") })
        )
        .expect("old folder"),
        json!(["corp", "default"])
    );
    assert_eq!(listed(&app, CORP)["id"], CORP);

    // Back to the default folder, as it is.
    app.invoke(
        "change_profiles_dir",
        json!({ "mode": "use_as_is", "choices": {} }),
    )
    .expect("back");
    assert_eq!(
        app.invoke("profiles_folder", json!({})).expect("folder")["dir"],
        json!(app.home.root().join("profiles"))
    );
}

#[test]
fn each_profile_in_both_folders_is_replaced_or_kept_as_chosen() {
    let app = TestApp::new();
    let shared = app.home.root().join("shared");
    let theirs = ProfileStore::new(&shared);
    for id in [CORP, "default"] {
        theirs
            .save(&common::package(Profile {
                id: id.into(),
                name: format!("Team {id}"),
                ..default_profile()
            }))
            .expect("their profile");
    }
    let request = |choices: Value| json!({ "dir": shared, "mode": "move", "choices": choices });

    // Without a choice for each id in both folders, nothing changes.
    let asked = app
        .invoke("change_profiles_dir", request(json!({ "corp": "replace" })))
        .expect("asked");
    assert_eq!(
        asked["value"],
        json!({ "status": "conflicts", "ids": ["corp", "default"] })
    );
    assert_eq!(
        app.invoke("profiles_folder", json!({})).expect("folder")["dir"],
        json!(app.home.root().join("profiles"))
    );

    // Mine replaces theirs for corp; the shared folder keeps its default.
    let changed = app
        .invoke(
            "change_profiles_dir",
            request(json!({ "corp": "replace", "default": "keep" })),
        )
        .expect("change");
    assert_eq!(changed["value"]["status"], "changed");
    assert_eq!(changed["value"]["copied"], json!(["corp"]));
    assert_eq!(listed(&app, CORP)["name"], "Corporate");
    assert_eq!(listed(&app, "default")["name"], "Team default");
    // Moved: corp left the old folder; the default kept there was not moved.
    let old = ProfileStore::new(app.home.root().join("profiles"));
    assert!(!old.is_installed(CORP).expect("old corp"));
    assert!(old.is_installed("default").expect("old default"));
}

#[test]
fn every_profile_is_exported_then_deleted_and_the_built_in_default_stays() {
    let app = TestApp::new();
    let out = app
        .home
        .work()
        .join("profiles-2026-11-16.formwork-profiles");
    let exported = app
        .invoke("export_all_profiles", json!({ "out": out }))
        .expect("export");
    assert_eq!(exported["value"], json!(["corp", "default"]));
    let error = app
        .invoke("export_all_profiles", json!({ "out": out }))
        .expect_err("exists");
    assert_eq!(error["kind"], "output_exists");

    let removed = app
        .invoke("remove_all_profiles", json!({}))
        .expect("remove");
    assert_eq!(removed, json!(["corp", "default"]));
    assert_eq!(
        app.invoke("installed_profiles", json!({})).expect("ids"),
        json!([])
    );
    assert_eq!(listed(&app, "default")["name"], "Default");
}

/// The profile `id` as the window gets it from the list.
fn listed(app: &TestApp, id: &str) -> Value {
    let listed = app.invoke("list_profiles", json!({})).expect("list");
    listed["value"]
        .as_array()
        .expect("profiles")
        .iter()
        .find(|p| p["id"] == id)
        .unwrap_or_else(|| panic!("{id} is not listed"))
        .clone()
}

fn message(error: &Value) -> &str {
    error["message"].as_str().expect("message")
}

#[test]
fn the_list_carries_the_fields_and_tells_whether_default_is_installed() {
    let app = TestApp::new();
    let corp = listed(&app, CORP);
    let keys: Vec<_> = corp["fields"].as_object().expect("fields").keys().collect();
    assert_eq!(keys, ["title", "version", "access", "status"]);
    assert_eq!(corp["fields"]["title"]["target"], "text:TITRE");
    assert_eq!(corp["fields"]["status"]["disabled"], true);

    let installed = |id: &str| {
        app.invoke("is_installed", json!({ "id": id }))
            .expect("check")
    };
    assert_eq!(
        (installed(CORP), installed("nope")),
        (json!(true), json!(false))
    );
    app.invoke("remove_profile", json!({ "id": "default" }))
        .expect("remove");
    assert_eq!(installed("default"), json!(false));
    assert_eq!(listed(&app, "default")["name"], "Default");
}

#[test]
fn a_blank_profile_is_installed_under_a_new_id_and_name() {
    let app = TestApp::new();
    let created = app
        .invoke("new_blank_profile", json!({ "id": "memo", "name": "Memo" }))
        .expect("blank");
    assert_eq!(
        (&created["id"], &created["name"]),
        (&json!("memo"), &json!("Memo"))
    );
    assert!(
        !listed(&app, "memo")["fields"]
            .as_object()
            .expect("fields")
            .is_empty()
    );

    let error = app
        .invoke(
            "new_blank_profile",
            json!({ "id": "memo", "name": "Other" }),
        )
        .expect_err("taken");
    assert_eq!(
        (&error["kind"], &error["subject"]),
        (&json!("profile_exists"), &json!("memo"))
    );
    app.invoke(
        "new_blank_profile",
        json!({ "id": "memo", "name": "Other", "force": true }),
    )
    .expect("replaced");
    assert_eq!(listed(&app, "memo")["name"], "Other");

    // An empty name takes the id; replacing `default` keeps `Default`.
    let by_id = app
        .invoke("new_blank_profile", json!({ "id": "plain", "name": " " }))
        .expect("blank");
    assert_eq!(by_id["name"], "plain");
    let default = app
        .invoke(
            "new_blank_profile",
            json!({ "id": "default", "force": true }),
        )
        .expect("blank");
    assert_eq!(default["name"], "Default");
}

#[test]
fn a_profile_from_a_template_is_inspected_edited_and_installed() {
    let app = TestApp::new();
    let file = app.home.write("Company.dotx", template());
    let inspected = app
        .invoke("inspect_template", json!({ "file": file }))
        .expect("inspect");
    let mut profile = inspected["value"].clone();
    assert_eq!(profile["id"], "");
    profile["id"] = json!("company");
    profile["name"] = json!("");
    profile["fields"]["owner"] = json!({ "target": "prop:Owner", "required": true });

    let bad = |target: &str| {
        let mut bad = profile.clone();
        bad["fields"]["owner"]["target"] = json!(target);
        app.invoke("save_new_profile", json!({ "profile": bad, "file": file }))
            .expect_err("bad target")
    };
    assert!(message(&bad("owner")).contains("no `<kind>:` prefix"));
    assert!(message(&bad("")).contains("target"));
    assert!(app.home.store().load("company").is_err());

    let saved = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": file }),
        )
        .expect("save");
    assert_eq!(saved["warnings"], json!([]));
    let saved = &saved["value"];
    assert_eq!(saved["name"], "company");
    assert_eq!(saved["template"], "templates/und.dotx");
    let stored = installed(&app.home.store(), "company").profile;
    let keys: Vec<_> = stored.fields.keys().map(String::as_str).collect();
    assert_eq!(keys.last(), Some(&"owner"));
    assert!(stored.fields["owner"].required);

    let error = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": file }),
        )
        .expect_err("taken");
    assert_eq!(error["kind"], "profile_exists");
}

#[test]
fn an_edited_profile_keeps_its_template_and_the_order_of_its_fields() {
    let app = TestApp::new();
    let before = installed(&app.home.store(), CORP);
    let mut profile = listed(&app, CORP);
    profile["name"] = json!("Renamed");
    profile["output_name"] = json!("{title}");
    profile["template"] = json!("ignored.docx");
    profile["fields"]["access"]["options"] = json!(["Internal", "Public", "Secret"]);
    app.invoke("update_profile", json!({ "profile": profile }))
        .expect("update");

    let after = installed(&app.home.store(), CORP);
    assert_eq!(after.template, before.template);
    assert_eq!(after.profile.template, before.profile.template);
    assert_eq!(after.profile.name, "Renamed");
    assert_eq!(after.profile.fields["access"].options.len(), 3);
    let keys: Vec<_> = after.profile.fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["title", "version", "access", "status"]);

    profile["fields"]["title"]["target"] = json!("nowhere:x");
    let error = app
        .invoke("update_profile", json!({ "profile": profile }))
        .expect_err("bad target");
    assert!(message(&error).contains("unknown kind"));
    assert_eq!(installed(&app.home.store(), CORP).profile.name, "Renamed");
}

#[test]
fn replacing_the_template_keeps_the_mapping_and_disables_the_fields_it_lacks() {
    let app = TestApp::new();
    let before = installed(&app.home.store(), CORP).profile;
    // The new template has none of the placeholders: every field is lost (TPL-20).
    let file = app.home.write("new.dotx", plain_docx());
    let replaced = app
        .invoke("replace_template", json!({ "id": CORP, "file": file }))
        .expect("replace");
    assert_eq!(replaced["value"]["template"], "templates/en.dotx");
    let lost = replaced["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .filter(|w| w["id"] == "TPL-20")
        .count();
    assert_eq!(lost, 3, "{}", replaced["warnings"]);

    let after = installed(&app.home.store(), CORP);
    assert_eq!(after.template, fs::read(&file).expect("file"));
    let mut expected = before.clone();
    for field in expected.fields.values_mut() {
        field.disabled = true;
    }
    assert_eq!(
        Profile {
            template: before.template.clone(),
            ..after.profile
        },
        expected,
        "the fields keep their targets and order"
    );

    let junk = app.home.write("junk.docx", "not a zip");
    app.invoke("replace_template", json!({ "id": CORP, "file": junk }))
        .expect_err("not a Word file");
    let kept = installed(&app.home.store(), CORP).template;
    assert_eq!(kept, fs::read(&file).expect("file"));
}

#[test]
fn profiles_and_templates_are_exported_until_the_file_exists() {
    let app = TestApp::new();
    for (cmd, name) in [
        ("export_profile", "corp.formwork-profile"),
        ("export_template", "corp.docx"),
    ] {
        let out = app.home.work().join(name);
        app.invoke(cmd, json!({ "id": CORP, "out": out }))
            .expect(cmd);
        assert!(out.is_file(), "{cmd}");
        let error = app
            .invoke(cmd, json!({ "id": CORP, "out": out }))
            .expect_err("exists");
        assert_eq!(
            (&error["kind"], &error["subject"]),
            (&json!("output_exists"), &json!(out.display().to_string())),
            "{cmd}"
        );
        app.invoke(cmd, json!({ "id": CORP, "out": out, "force": true }))
            .expect(cmd);
    }
    let package = fs::read(app.home.work().join("corp.formwork-profile")).expect("package");
    assert_eq!(
        FamilyPackage::from_bytes(&package)
            .expect("package")
            .family
            .id,
        CORP
    );
    let template = fs::read(app.home.work().join("corp.docx")).expect("template");
    assert_eq!(template, installed(&app.home.store(), CORP).template);
}

#[test]
fn removing_default_brings_the_built_in_one_back_and_it_cannot_be_removed() {
    let app = TestApp::new();
    app.invoke("remove_profile", json!({ "id": CORP }))
        .expect("remove");
    assert!(!app.home.store().is_installed(CORP).expect("check"));
    let error = app
        .invoke("remove_profile", json!({ "id": CORP }))
        .expect_err("gone");
    assert_eq!(error["kind"], "other");

    app.invoke("remove_profile", json!({ "id": "default" }))
        .expect("remove");
    assert_eq!(listed(&app, "default")["name"], "Default");
    let error = app
        .invoke("remove_profile", json!({ "id": "default" }))
        .expect_err("built-in");
    assert!(message(&error).contains("built-in"));
}

#[test]
fn a_profile_id_is_proposed_from_a_label() {
    let app = TestApp::new();
    let id = app
        .invoke("slug", json!({ "text": "Rapport d'activité" }))
        .expect("slug");
    assert_eq!(id, "rapport-activite");
}

#[test]
fn a_template_without_styles_is_installed_and_replaced_with_its_warning() {
    let app = TestApp::new();
    let bare = app
        .home
        .write("bare.docx", common::template_without_styles());
    let mut profile = app
        .invoke("inspect_template", json!({ "file": bare }))
        .expect("inspect")["value"]
        .clone();
    profile["id"] = json!("bare");
    profile["name"] = json!("Bare");
    let saved = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": bare }),
        )
        .expect("save");
    assert_eq!(saved["warnings"][0]["id"], "TPL-15");

    let replaced = app
        .invoke("replace_template", json!({ "id": CORP, "file": bare }))
        .expect("replace");
    let ids: Vec<_> = replaced["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .map(|w| &w["id"])
        .collect();
    assert!(ids.contains(&&json!("TPL-15")), "{ids:?}");
}
