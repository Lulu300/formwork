//! The app commands, called through Tauri's IPC as the window calls them, on a
//! temporary Formwork home with synthetic profiles.

#[path = "../../../crates/ops/tests/common/mod.rs"]
mod common;

use std::fs;

use common::{CORP, Home, default_profile, template};
use formwork_core::{Profile, ProfilePackage};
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
            .manage(home.store())
            .manage(formwork_app_lib::OpenablePaths::default())
            .manage(formwork_app_lib::UiLanguage::default())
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
        .invoke("output_path", json!({ "request": { "input": notes } }))
        .expect_err("unsupported file");
    let expected = format!(
        "Fichier non pris en charge : {} ; choisissez un fichier .md ou .docx",
        notes.display()
    );
    assert_eq!(error["message"], expected);
}

#[test]
fn the_output_path_is_known_before_converting() {
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    let request = json!({ "input": input, "values": { "version": "2.0" } });
    let planned = app
        .invoke("output_path", json!({ "request": request }))
        .expect("output path");
    assert_eq!(planned, json!(app.home.work().join("Spec-V2.0.docx")));
    let done = app.convert(request).expect("convert");
    assert_eq!(done["value"]["output"], planned);
}

#[test]
fn an_imported_profile_is_listed() {
    let app = TestApp::new();
    let package = ProfilePackage {
        profile: Profile {
            id: "acme".into(),
            name: "ACME report".into(),
            ..default_profile()
        },
        template: template(),
    };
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
