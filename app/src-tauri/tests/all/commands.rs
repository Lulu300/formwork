//! The app commands, called through Tauri's IPC as the window calls them, on a
//! temporary Formwork home with synthetic profiles.

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{
    CORP, Home, default_profile, docx_of, installed, libreoffice_available, pixel_png, plain_docx,
    rewrite_parts, template,
};
use formwork_core::family::{PreviewRecord, Previews};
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
    /// The app without a diagram CLI: its diagrams stay code (MER-02). Its conversions and
    /// preview renders run in the CLI built with these tests, as in every `TestApp`.
    fn new() -> Self {
        Self::with_cli(|_| None)
    }

    /// The app whose diagrams the CLI `cli` draws, given the temporary home.
    fn with_cli(cli: impl FnOnce(&Home) -> Option<PathBuf>) -> Self {
        let home = Home::new();
        let cli = cli(&home);
        let app = mock_builder()
            .manage(ProfileStore::in_home(home.root()))
            .manage(formwork_app_lib::OpenablePaths::default())
            .manage(formwork_app_lib::UiLanguage::default())
            .manage(formwork_app_lib::DiagramCli(cli))
            .manage(formwork_app_lib::JobCli(built_cli()))
            .manage(formwork_app_lib::ThemeRequests::default())
            .manage(formwork_app_lib::ProfileListCache::default())
            .manage(formwork_app_lib::SettingsFile::in_folder(home.root()))
            .manage(formwork_app_lib::FormworkHome(home.root().to_path_buf()))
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
fn only_files_of_a_conversion_or_a_pinned_folder_can_be_opened() {
    let app = TestApp::new();
    let stranger = app.home.write("other.txt", "private");
    for cmd in ["open_path", "reveal_path"] {
        let error = app
            .invoke(cmd, json!({ "path": stranger }))
            .expect_err("before any conversion");
        let refused = format!(
            "{} is not a file of a conversion or of a pinned folder",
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
            "{} is not a file of a conversion or of a pinned folder",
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

const DIAGRAM: &str = "# Flow\n\n```mermaid\nflowchart LR\n  Acme --> Orbis\n```\n";

/// A stand-in for the app's CLI: a script that answers the diagram helper's request with a
/// header of `version` and one drawn diagram.
#[cfg(unix)]
fn fake_cli(home: &Home, version: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let svg = r#"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"120\" height=\"60\" viewBox=\"0 0 120 60\"><rect width=\"120\" height=\"60\"/></svg>"#;
    let script = format!(
        "#!/bin/sh\ncat > /dev/null\necho '{{\"protocol\":1,\"version\":\"{version}\"}}'\necho '{{\"svg\":{{\"svg\":\"{svg}\"}}}}'\n"
    );
    let path = home.root().join("formwork");
    fs::write(&path, script).expect("fake CLI");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("executable");
    path
}

/// The names of the parts of the DOCX at `path`.
fn part_names(path: &Value) -> Vec<String> {
    let file = fs::File::open(path.as_str().expect("path")).expect("DOCX");
    let zip = zip::ZipArchive::new(file).expect("zip");
    zip.file_names()
        .map(|name| name.expect("part name").into_owned())
        .collect()
}

/// The MER-02 warning of a conversion.
fn diagram_warning(converted: &Value) -> &Value {
    let warnings = converted["warnings"].as_array().expect("warnings");
    let found = warnings.iter().find(|w| w["id"] == "MER-02");
    found.unwrap_or_else(|| panic!("no MER-02 in {warnings:?}"))
}

#[cfg(unix)]
#[test]
fn the_app_cli_draws_the_diagrams_of_a_conversion() {
    let app = TestApp::with_cli(|home| Some(fake_cli(home, env!("CARGO_PKG_VERSION"))));
    let input = app.home.write("flow.md", DIAGRAM);
    let converted = app.convert(json!({ "input": input })).expect("convert");
    assert!(!warning_ids(&converted["warnings"]).contains(&"MER-02"));
    let parts = part_names(&converted["value"]["output"]);
    assert!(parts.iter().any(|name| name.ends_with(".svg")), "{parts:?}");
}

#[cfg(unix)]
#[test]
fn a_cli_of_another_version_leaves_the_diagrams_as_code() {
    let app = TestApp::with_cli(|home| Some(fake_cli(home, "3.0.3")));
    app.invoke("set_language", json!({ "language": "fr" }))
        .expect("set language");
    let input = app.home.write("flow.md", DIAGRAM);
    let converted = app.convert(json!({ "input": input })).expect("convert");
    let warning = diagram_warning(&converted);
    assert_eq!(warning["key"], "MER-02.version");
    let message = warning["message"].as_str().expect("message");
    assert!(
        message.contains("une autre version de Formwork"),
        "{message}"
    );
    assert!(message.contains("Formwork 3.0.3"), "{message}");
}

#[test]
fn without_its_cli_the_app_keeps_the_diagrams_as_code_with_a_french_warning() {
    let app = TestApp::new();
    app.invoke("set_language", json!({ "language": "fr" }))
        .expect("set language");
    let input = app.home.write("flow.md", DIAGRAM);
    let converted = app.convert(json!({ "input": input })).expect("convert");
    let warning = diagram_warning(&converted);
    assert_eq!(warning["key"], "MER-02.helper");
    let message = warning["message"].as_str().expect("message");
    assert!(
        message.starts_with("Le diagramme Mermaid 1 (`flowchart LR`) est gardé en code"),
        "{message}"
    );
    let parts = part_names(&converted["value"]["output"]);
    assert!(
        !parts.iter().any(|name| name.ends_with(".svg")),
        "{parts:?}"
    );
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
fn the_document_names_its_profile_theme_and_pdf_source_or_none() {
    let app = TestApp::new();
    let named = app.home.write("spec.md", SPEC);
    let choice = app
        .invoke("document_choice", json!({ "input": named }))
        .expect("Markdown");
    assert_eq!(
        choice,
        json!({ "profile": CORP, "theme": null, "pdf": null, "pdf_engine": null })
    );
    let themed = app.home.write(
        "themed.md",
        "---\nformwork:\n  theme: report\n  pdf: theme\n---\nBody\n",
    );
    let choice = app
        .invoke("document_choice", json!({ "input": themed }))
        .expect("themed Markdown");
    assert_eq!(
        (&choice["theme"], &choice["pdf"]),
        (&json!("report"), &json!("theme"))
    );
    let plain = app.home.write("plain.docx", plain_docx());
    let choice = app
        .invoke("document_choice", json!({ "input": plain }))
        .expect("DOCX");
    assert_eq!(choice["profile"], Value::Null);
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

#[test]
fn the_form_follows_the_variant_asked_for() {
    let app = TestApp::new();
    app.invoke(
        "add_variant",
        json!({ "id": CORP, "lang": "fr", "copyFrom": "en" }),
    )
    .expect("add fr");
    let mut family = listed(&app, CORP);
    family["variants"]["fr"]["fields"]
        .as_object_mut()
        .expect("fields")
        .remove("access");
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    let input = app.home.write("spec.md", SPEC);

    let keys = |lang: Option<&str>| {
        let form = app
            .invoke(
                "form",
                json!({ "input": input, "profile": CORP, "lang": lang }),
            )
            .expect("form");
        form["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .map(|f| f["key"].as_str().expect("key").to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(Some("fr")), ["title", "version"]);
    assert_eq!(keys(Some("en")), ["title", "version", "access"]);
    // Without a language: the document has none, so the default variant.
    assert_eq!(keys(None), ["title", "version", "access"]);
}

#[test]
fn the_language_of_a_file_comes_with_its_source() {
    let app = TestApp::new();
    let tagged = app
        .home
        .write("tagged.md", "---\nlang: fr-FR\n---\nCorps du texte.\n");
    let detected = app
        .invoke("detect_language", json!({ "input": tagged }))
        .expect("detect");
    assert_eq!(
        detected,
        json!({ "lang": "fr-FR", "source": "front_matter" })
    );
    let short = app.home.write("short.md", "Hello.\n");
    let detected = app
        .invoke("detect_language", json!({ "input": short }))
        .expect("detect");
    assert_eq!(detected, Value::Null);
}

#[test]
fn the_outputs_a_conversion_would_replace_are_listed_with_their_date() {
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    let request = json!({ "input": input, "to": ["docx", "pdf"] });
    let existing = |request: &Value| {
        app.invoke("existing_outputs", json!({ "request": request }))
            .expect("existing outputs")
    };
    assert_eq!(existing(&request), json!([]));

    let docx = app.home.write("Spec-V1.2.docx", "old");
    let found = existing(&request);
    assert_eq!(found[0]["path"], json!(docx));
    assert!(found[0]["modified"].as_u64().is_some_and(|ms| ms > 0));
    assert_eq!(found.as_array().map(Vec::len), Some(1));

    // Keeping both writes under a free name: nothing is replaced. The PDF is made with
    // LibreOffice when it is there, never with Word, which tests must not drive.
    let mut both = json!({
        "input": input,
        "to": ["docx", "pdf"],
        "pdf_engine": "libreoffice",
        "on_existing": "keep_both",
    });
    assert_eq!(existing(&both), json!([]));
    if !libreoffice_available() {
        both["to"] = json!(["docx"]);
    }
    let kept = app.convert(both).expect("keep both");
    assert_eq!(
        kept["value"]["output"],
        json!(app.home.work().join("Spec-V1.2_2.docx"))
    );
}

#[test]
fn a_failed_pdf_keeps_the_document_and_only_its_docx_can_be_exported_again() {
    // A PDF engine that is missing fails after the DOCX is written; Word must not run.
    if word_installed() {
        return;
    }
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    let request = json!({ "input": input, "to": ["docx", "pdf"], "pdf_engine": "word" });
    let english = app.convert(request.clone()).expect("partial result");
    let docx = app.home.work().join("Spec-V1.2.docx");
    assert_eq!(english["value"]["output"], json!(docx));
    assert!(docx.is_file());
    let failure = &english["value"]["pdf_error"];
    assert_eq!(failure["key"], "pdf.not-found");
    assert!(failure["detail"].is_string());

    // The PDF message follows the UI language, like the warnings.
    app.invoke("set_language", json!({ "language": "fr" }))
        .expect("set language");
    let french = app
        .convert(
            json!({ "input": input, "to": ["docx", "pdf"], "pdf_engine": "word", "force": true }),
        )
        .expect("partial result");
    assert_ne!(french["value"]["pdf_error"]["message"], failure["message"]);

    // Retrying the PDF fails the same way and writes nothing.
    let retry = app
        .invoke("export_pdf", json!({ "docx": docx, "engine": "word" }))
        .expect_err("still no Word");
    assert_eq!(retry["kind"], "other");
    assert!(!app.home.work().join("Spec-V1.2.pdf").exists());

    // Only the DOCX of the last conversion is exported: not another file, not its
    // Markdown input, not the newest template copied to open in Word.
    let stranger = app.home.write("other.docx", template());
    let refused = app
        .invoke(
            "export_pdf",
            json!({ "docx": stranger, "engine": "libreoffice" }),
        )
        .expect_err("not a file of the last conversion");
    assert!(message(&refused).contains("other.docx"), "{refused}");
    app.invoke(
        "export_pdf",
        json!({ "docx": input, "engine": "libreoffice" }),
    )
    .expect_err("the Markdown input");
    let copy = app
        .invoke("template_copy", json!({ "id": CORP, "lang": "en" }))
        .expect("template copy");
    let refused = app
        .invoke(
            "export_pdf",
            json!({ "docx": copy, "engine": "libreoffice" }),
        )
        .expect_err("the template copy");
    let name = copy
        .as_str()
        .and_then(|path| path.rsplit(['/', '\\']).next())
        .expect("name");
    assert!(message(&refused).contains(name), "{refused}");

    if libreoffice_available() {
        let pdf = app
            .invoke(
                "export_pdf",
                json!({ "docx": docx, "engine": "libreoffice", "onExisting": "replace" }),
            )
            .expect("PDF");
        let path = app.home.work().join("Spec-V1.2.pdf");
        assert_eq!(pdf["value"]["pdf"], json!(path));
        assert!(fs::read(path).expect("PDF").starts_with(b"%PDF"));

        // Where a Word input puts its outputs: another folder, the same name.
        let folder = app.home.root().join("out");
        let moved = app
            .invoke(
                "export_pdf",
                json!({ "docx": docx, "engine": "libreoffice", "outputDir": folder }),
            )
            .expect("PDF in a folder");
        assert_eq!(moved["value"]["pdf"], json!(folder.join("Spec-V1.2.pdf")));
    }
}

#[test]
fn a_built_in_theme_gives_a_web_page_and_a_failed_theme_pdf_is_a_partial_result() {
    // Without the app's CLI the web page names its fonts (SMP-07) and the theme PDF fails
    // after the page is written (D18); nothing falls back to Word or LibreOffice.
    let app = TestApp::new();
    app.invoke("set_language", json!({ "language": "fr" }))
        .expect("set language");
    let themes = app
        .invoke("built_in_themes", json!({ "language": "fr" }))
        .expect("themes");
    assert_eq!(themes[0]["id"], "paper");
    assert_eq!(themes[0]["name"], "Papier");
    assert_eq!(themes.as_array().expect("list").len(), 7);

    let input = app
        .home
        .write("notes.md", "---\ntitle: Notes\n---\n# Scope\n\nBody.\n");
    let request = json!({
        "input": input, "theme": "paper", "to": ["pdf", "html"], "pdf_engine": "theme",
    });
    let partial = app.convert(request.clone()).expect("partial result");
    let html = app.home.work().join("notes.html");
    assert_eq!(partial["value"]["html"], json!(html));
    assert_eq!(partial["value"]["output"], json!(html));
    assert_eq!(partial["value"]["theme"], "paper");
    assert!(partial["value"]["pdf_error"]["message"].is_string());
    assert!(fs::read_to_string(&html).expect("page").contains("Body."));

    // The history knows the page and that the PDF was to come from the theme.
    let recent = app
        .invoke("recent_files", json!({ "limit": 5 }))
        .expect("recent files");
    assert_eq!(recent[0]["formats"], json!(["pdf", "html"]));
    assert_eq!(recent[0]["pdf_engine"], "theme");
    assert_eq!(recent[0]["theme"], "paper");
    assert_eq!(recent[0]["existing"], json!([html]));

    // Retrying the theme PDF fails the same way, keeps the failure and writes nothing.
    let pdf = app.home.work().join("notes.pdf");
    let retry = app
        .invoke(
            "export_theme_pdf",
            json!({ "request": { "input": input, "theme": "paper", "output": pdf } }),
        )
        .expect_err("still no CLI");
    assert_eq!(retry["kind"], "other");
    assert!(!pdf.exists());
    let recent = app
        .invoke("recent_files", json!({ "limit": 5 }))
        .expect("recent files");
    assert!(recent[0]["pdf_error"].is_string());

    // Only an openable input gets a theme PDF.
    let stranger = app.home.write("other.md", "# Other\n");
    app.invoke(
        "export_theme_pdf",
        json!({ "request": { "input": stranger, "theme": "paper" } }),
    )
    .expect_err("not a file of a conversion");
}

/// The `formwork` CLI built with these tests (`target/<profile>/formwork`), as the app
/// finds the one installed beside it, e.g. to render theme PDFs and pages; `None` when it
/// was not built.
fn built_cli() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "formwork.exe"
    } else {
        "formwork"
    };
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

/// Runs the CLI `cli` on the Formwork home `home` with `args`, and returns its JSON result.
fn cli_json(cli: &Path, home: &Path, args: &[&str]) -> Value {
    let output = std::process::Command::new(cli)
        .env("FORMWORK_HOME", home)
        .args(args)
        .arg("--json")
        .output()
        .expect("run the CLI");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "CLI JSON for {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

/// The bytes of the file at the JSON path `path`.
fn bytes_at(path: &Value) -> Vec<u8> {
    fs::read(path.as_str().expect("path")).expect("output file")
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn the_theme_outputs_of_the_app_equal_the_clis() {
    // The app renders the theme PDF and embeds the web page's fonts through its CLI, as
    // the CLI does for itself: for the same request, both give the same files.
    let Some(cli) = built_cli() else {
        eprintln!("skipped: the formwork CLI is not built");
        return;
    };
    let app = TestApp::with_cli(|_| Some(cli.clone()));
    let store = ProfileStore::in_home(app.home.root());
    // A profile with a Word template (en) and a theme, and a language with the theme only.
    formwork_ops::set_theme(&store, CORP, Some("report".parse().expect("theme")), None)
        .expect("theme part");
    formwork_ops::add_theme_variant(&store, CORP, "es", None).expect("theme-only language");
    let text = "---\ntitle: Billing\nversion: \"1.2\"\nauthor: Acme\n---\n# Scope\n\nThe *billing* run, in two steps:\n\n1. Read the orders.\n2. Write the invoices.\n\n| Step | Owner |\n|---|---|\n| Read | Orbis |\n| Write | Globex |\n";
    let input = app.home.write("billing.md", text);
    let cases = [
        (
            "word+theme",
            json!({ "profile": CORP, "lang": "en", "to": ["docx", "pdf", "html"] }),
        ),
        (
            "built-in",
            json!({ "theme": "paper", "to": ["pdf", "html"] }),
        ),
        (
            "theme-only",
            json!({ "profile": CORP, "lang": "es", "to": ["pdf", "html"] }),
        ),
    ];
    for (case, asked) in cases {
        let into = app.home.root().join(format!("app-{case}"));
        let mut request = asked.clone();
        request["input"] = json!(input);
        request["pdf_engine"] = json!("theme");
        request["output_dir"] = json!(into);
        let done = app.convert(request).expect(case);
        let value = &done["value"];
        assert!(value["pdf_error"].is_null(), "{case}: {value}");
        assert_eq!(value["pdf_engine"], "theme", "{case}");

        let out = app.home.root().join(format!("cli-{case}"));
        fs::create_dir_all(&out).expect("CLI folder");
        let main = Path::new(value["output"].as_str().expect("output"));
        let named = out.join(main.file_name().expect("name"));
        let to: Vec<&str> = asked["to"]
            .as_array()
            .expect("formats")
            .iter()
            .map(|format| format.as_str().expect("format"))
            .collect();
        let mut args = vec!["convert", input.to_str().expect("input"), "--to"];
        let to = to.join(",");
        args.extend([to.as_str(), "--pdf-engine", "theme", "-o"]);
        args.push(named.to_str().expect("output"));
        for key in ["profile", "lang", "theme"] {
            if let Some(chosen) = asked[key].as_str() {
                args.extend([
                    if key == "theme" {
                        "--theme"
                    } else if key == "lang" {
                        "--lang"
                    } else {
                        "--profile"
                    },
                    chosen,
                ]);
            }
        }
        let cli_done = cli_json(&cli, app.home.root(), &args);
        assert!(bytes_at(&value["pdf"]).starts_with(b"%PDF"), "{case}");
        assert!(
            String::from_utf8(bytes_at(&value["html"]))
                .expect("UTF-8")
                .contains("invoices")
        );
        assert_eq!(
            bytes_at(&value["html"]),
            bytes_at(&cli_done["value"]["html"]),
            "{case}: web page"
        );
        assert_eq!(
            bytes_at(&value["pdf"]),
            bytes_at(&cli_done["value"]["pdf"]),
            "{case}: PDF"
        );
        assert_eq!(
            warning_ids(&done["warnings"]),
            warning_ids(&cli_done["warnings"]),
            "{case}: warnings"
        );
    }

    // A custom Typst that does not compile: the document stays, the theme PDF fails the
    // same way in both (D18), and nothing falls back to Word or LibreOffice.
    let custom = app.home.write("broken.typ", "#let broken = (\n");
    formwork_ops::set_theme_file(&store, CORP, formwork_ops::ThemeSlot::Typst, Some(&custom))
        .expect("custom Typst");
    let into = app.home.root().join("app-partial");
    let partial = app
        .convert(json!({
            "input": input, "profile": CORP, "lang": "en", "to": ["docx", "pdf"],
            "pdf_engine": "theme", "output_dir": into,
        }))
        .expect("partial result");
    assert_eq!(partial["value"]["pdf_engine"], "theme");
    let value = &partial["value"];
    assert!(Path::new(value["output"].as_str().expect("DOCX")).is_file());
    assert!(value["pdf"].is_null());
    let docx = Path::new(value["output"].as_str().expect("DOCX"));
    let named = app.home.root().join(docx.file_name().expect("name"));
    let cli_partial = cli_json(
        &cli,
        app.home.root(),
        &[
            "convert",
            input.to_str().expect("input"),
            "--to",
            "docx,pdf",
            "--pdf-engine",
            "theme",
            "--profile",
            CORP,
            "--lang",
            "en",
            "-o",
            named.to_str().expect("output"),
        ],
    );
    assert_eq!(
        value["pdf_error"]["key"],
        cli_partial["value"]["pdf_error"]["key"]
    );
    assert!(value["pdf_error"]["key"].is_string(), "{value}");
    let recent = app
        .invoke("recent_files", json!({ "limit": 1 }))
        .expect("recent files");
    assert_eq!(recent[0]["pdf_engine"], "theme");
}

#[test]
fn a_pdf_from_word_against_the_documents_theme_names_its_engine_and_stays_off_the_theme() {
    // The verifier's "Convert again" case: the document asks for the theme PDF, the user
    // chose "from Word", and the variant names LibreOffice, so nothing reaches Word. The
    // app reads the document's choice again and sends the variant's engine, which the
    // result reports; without an engine, the document's theme would win.
    let app = TestApp::new();
    let store = ProfileStore::in_home(app.home.root());
    let mut package = store.load(CORP).expect("corp");
    for variant in package.family.variants.values_mut() {
        variant.options.pdf_engine = Some(formwork_ops::PdfEngine::Libreoffice);
    }
    store.save(&package).expect("LibreOffice for corp");
    formwork_ops::set_theme(&store, CORP, None, None).expect("theme part");
    let input = app.home.write(
        "spec.md",
        "---\ntitle: Spec\nprofile: corp\nformwork:\n  pdf: theme\n---\n# Scope\n\nBody.\n",
    );
    let choice = app
        .invoke("document_choice", json!({ "input": input }))
        .expect("choice");
    assert_eq!(choice["pdf"], "theme");

    let base = json!({ "input": input, "to": ["docx", "pdf"], "on_existing": "replace" });
    let mut word = base.clone();
    word["pdf_engine"] = json!("libreoffice");
    let done = app.convert(word).expect("conversion");
    assert_eq!(done["value"]["pdf_engine"], "libreoffice", "{done}");
    let recent = app
        .invoke("recent_files", json!({ "limit": 1 }))
        .expect("recent files");
    assert_eq!(recent[0]["pdf_engine"], "libreoffice");

    // Without an engine the document's theme makes the PDF (it fails here: no CLI).
    let implicit = app.convert(base).expect("partial result");
    assert_eq!(implicit["value"]["pdf_engine"], "theme");
}

#[test]
fn a_theme_pdf_the_document_asks_for_fails_and_its_retry_stays_on_the_theme() {
    // The request names no engine: the front matter asks for the theme PDF. It fails (a
    // custom Typst that does not compile), and both the result and the history say that
    // the theme was asked, so "Retry the PDF" goes to the theme again, never to Word.
    let app = TestApp::new();
    let store = ProfileStore::in_home(app.home.root());
    formwork_ops::set_theme(&store, CORP, None, None).expect("theme part");
    let custom = app.home.write("broken.typ", "#let broken = (\n");
    formwork_ops::set_theme_file(&store, CORP, formwork_ops::ThemeSlot::Typst, Some(&custom))
        .expect("custom Typst");
    let input = app.home.write(
        "spec.md",
        "---\ntitle: Spec\nprofile: corp\nformwork:\n  pdf: theme\n---\n# Scope\n\nBody.\n",
    );
    let partial = app
        .convert(json!({
            "input": input, "to": ["docx", "pdf"], "values": { "title": "Typed" },
            "allow_missing": true,
        }))
        .expect("partial result");
    let value = &partial["value"];
    assert!(value["pdf_error"]["key"].is_string(), "{value}");
    assert_eq!(value["pdf_engine"], "theme");
    let recent = app
        .invoke("recent_files", json!({ "limit": 1 }))
        .expect("recent files");
    assert_eq!(recent[0]["pdf_engine"], "theme");
    assert_eq!(recent[0]["values"], json!({ "title": "Typed" }));
    assert_eq!(recent[0]["allow_missing"], true);

    // The retry the home page runs from that entry: the theme again, which fails again.
    let pdf = Path::new(value["output"].as_str().expect("DOCX")).with_extension("pdf");
    let retry = app
        .invoke(
            "export_theme_pdf",
            json!({ "request": {
                "input": input, "profile": CORP, "lang": recent[0]["lang"], "output": pdf,
                "values": recent[0]["values"], "allow_missing": true,
            } }),
        )
        .expect_err("the custom Typst still fails");
    assert_eq!(retry["kind"], "other");
    assert!(!pdf.exists());
    let recent = app
        .invoke("recent_files", json!({ "limit": 1 }))
        .expect("recent files");
    assert_eq!(recent[0]["pdf_engine"], "theme");
    assert!(recent[0]["pdf_error"].is_string());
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

/// The profile family `id` as the window gets it from the list.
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

/// Whether Word is installed: tests never drive it, so those that need a missing engine
/// skip.
fn word_installed() -> bool {
    let installed = formwork_pdf::available().contains(&formwork_pdf::Engine::Word);
    if installed {
        eprintln!("skipped: Word is installed");
    }
    installed
}

fn message(error: &Value) -> &str {
    error["message"].as_str().expect("message")
}

/// The ids of `warnings`, in order.
fn warning_ids(warnings: &Value) -> Vec<&str> {
    warnings
        .as_array()
        .expect("warnings")
        .iter()
        .map(|w| w["id"].as_str().expect("id"))
        .collect()
}

#[test]
fn an_imported_profile_is_listed_as_a_family() {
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

    let entries = app
        .invoke("read_bundle", json!({ "file": file }))
        .expect("read");
    assert_eq!(
        (&entries["value"][0]["id"], &entries["value"][0]["status"]),
        (&json!("acme"), &json!("new"))
    );
    let imported = app
        .invoke("import_profiles", json!({ "file": file, "choices": {} }))
        .expect("import");
    assert_eq!(
        (
            &imported["value"][0]["outcome"],
            &imported["value"][0]["installed_as"]
        ),
        (&json!("added"), &json!("acme"))
    );
    assert_eq!(imported["warnings"], json!([]));

    let all = app.invoke("list_profiles", json!({})).expect("list");
    let ids: Vec<_> = all["value"]
        .as_array()
        .expect("profiles")
        .iter()
        .map(|p| p["id"].as_str())
        .collect();
    assert_eq!(ids, [Some("acme"), Some(CORP), Some("default")]);
    assert_eq!(listed(&app, "acme")["name"], "ACME report");

    let choices = json!({ "acme": "replace" });
    let replaced = app
        .invoke(
            "import_profiles",
            json!({ "file": file, "choices": choices }),
        )
        .expect("replaced");
    assert_eq!(replaced["value"][0]["outcome"], "replaced");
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

#[test]
fn the_list_gives_families_and_tells_whether_default_is_installed() {
    let app = TestApp::new();
    let corp = listed(&app, CORP);
    assert_eq!(corp["default_lang"], "en");
    assert_eq!(corp["output_name"], "{title}-V{version}");
    let fields = &corp["variants"]["en"]["fields"];
    let keys: Vec<_> = fields.as_object().expect("fields").keys().collect();
    assert_eq!(keys, ["title", "version", "access", "status"]);
    assert_eq!(fields["title"]["target"], "text:TITRE");
    assert_eq!(fields["status"]["disabled"], true);
    assert_eq!(fields["access"]["default"], "Internal");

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
fn a_blank_profile_is_installed_as_edited_in_the_language_chosen() {
    let app = TestApp::new();
    // The window's draft: the blank template's variant, moved to French and edited.
    let blank = listed(&app, "default");
    let mut variant = blank["variants"]["en"].clone();
    variant["fields"]["memo-ref"] = json!({ "label": "Référence", "target": "text:REF" });
    let family = |id: &str, name: &str, lang: &str| {
        json!({ "id": id, "name": name, "organization": "ACME",
                "default_lang": lang, "variants": { "fr": variant.clone() } })
    };

    let saved = app
        .invoke(
            "save_blank_profile",
            json!({ "family": family("memo", "Memo", "fr") }),
        )
        .expect("blank");
    assert_eq!(
        (&saved["id"], &saved["name"], &saved["default_lang"]),
        (&json!("memo"), &json!("Memo"), &json!("fr"))
    );
    let memo = listed(&app, "memo");
    let languages: Vec<_> = memo["variants"]
        .as_object()
        .expect("variants")
        .keys()
        .collect();
    assert_eq!(languages, ["fr"]);
    assert_eq!(memo["organization"], "ACME");
    assert_eq!(
        memo["variants"]["fr"]["fields"]["memo-ref"]["label"],
        "Référence"
    );
    // It converts with the built-in template.
    let built_in = formwork_core::family::built_in_default().expect("built-in");
    let template = &memo["variants"]["fr"]["template"];
    assert_eq!(
        app.home.store().load("memo").expect("memo").templates[template.as_str().expect("path")],
        built_in.templates[template.as_str().expect("path")]
    );

    // A wrong save installs nothing: a default language without its variant, a bad target.
    let mut bad = family("half", "Half", "en");
    let error = app
        .invoke("save_blank_profile", json!({ "family": bad.clone() }))
        .expect_err("no en variant");
    assert_eq!(error["kind"], "other");
    bad["default_lang"] = json!("fr");
    bad["variants"]["fr"]["fields"]["memo-ref"]["target"] = json!("nowhere:x");
    app.invoke("save_blank_profile", json!({ "family": bad }))
        .expect_err("bad target");
    assert_eq!(
        app.invoke("is_installed", json!({ "id": "half" }))
            .expect("check"),
        json!(false)
    );

    let error = app
        .invoke(
            "save_blank_profile",
            json!({ "family": family("memo", "Other", "fr") }),
        )
        .expect_err("taken");
    assert_eq!(
        (&error["kind"], &error["subject"]),
        (&json!("profile_exists"), &json!("memo"))
    );
    app.invoke(
        "save_blank_profile",
        json!({ "family": family("memo", "Other", "fr"), "force": true }),
    )
    .expect("replaced");
    assert_eq!(listed(&app, "memo")["name"], "Other");

    // An empty name takes the id.
    let by_id = app
        .invoke(
            "save_blank_profile",
            json!({ "family": family("plain", " ", "fr") }),
        )
        .expect("blank");
    assert_eq!(by_id["name"], "plain");
}

#[test]
fn a_profile_from_a_template_is_inspected_mapped_and_installed() {
    let app = TestApp::new();
    let file = app.home.write("Company.dotx", template());
    let inspected = app
        .invoke("inspect_template", json!({ "file": file }))
        .expect("inspect");
    let mut profile = inspected["value"].clone();
    assert_eq!(profile["id"], "");
    assert_eq!(
        app.invoke("template_language", json!({ "file": file }))
            .expect("language"),
        "und"
    );

    // The places name the fields being edited that write there.
    let fields = json!({ "heading": { "target": "text:TITRE" } });
    let places = app
        .invoke("template_places", json!({ "file": file, "fields": fields }))
        .expect("places");
    let titre = places
        .as_array()
        .expect("places")
        .iter()
        .find(|p| p["target"] == "text:TITRE")
        .expect("TITRE");
    assert_eq!(titre["used_by"], json!(["heading"]));
    assert_eq!(titre["part"], "cover");

    profile["id"] = json!("company");
    profile["name"] = json!("");
    profile["fields"]["owner"] =
        json!({ "label": "Owner", "target": "prop:Owner", "required": true });
    let bad = |target: &str| {
        let mut bad = profile.clone();
        bad["fields"]["owner"]["target"] = json!(target);
        app.invoke("save_new_profile", json!({ "profile": bad, "file": file }))
            .expect_err("bad target")
    };
    assert!(message(&bad("owner")).contains("no `<kind>:` prefix"));
    assert!(message(&bad("")).contains("target"));
    assert!(app.home.store().load("company").is_err());

    let info = json!({ "organization": "ACME", "kind": "Report", "lang": "fr-FR" });
    let saved = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": file, "info": info }),
        )
        .expect("save");
    assert_eq!(saved["warnings"], json!([]));
    let family = &saved["value"];
    assert_eq!(family["name"], "company");
    assert_eq!(
        (
            &family["organization"],
            &family["kind"],
            &family["default_lang"]
        ),
        (&json!("ACME"), &json!("Report"), &json!("fr"))
    );
    assert_eq!(family["variants"]["fr"]["template"], "templates/fr.dotx");
    assert_eq!(
        family["variants"]["fr"]["fields"]["owner"]["label"],
        "Owner"
    );

    let error = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": file }),
        )
        .expect_err("taken");
    assert_eq!(error["kind"], "profile_exists");
}

#[test]
fn an_edited_family_keeps_its_templates_and_the_order_of_its_fields() {
    let app = TestApp::new();
    let before = installed(&app.home.store(), CORP);
    let mut family = listed(&app, CORP);
    family["name"] = json!("Renamed");
    family["organization"] = json!("ACME");
    family["output_name"] = json!("{title}");
    let variant = &mut family["variants"]["en"];
    variant["template"] = json!("ignored.docx");
    variant["fields"]["access"]["options"] = json!(["Internal", "Public", "Secret"]);
    variant["fields"]["version"]["label"] = json!("Revision");
    variant["fields"]["issued"] = json!({
        "target": "text:x.yz", "format": "d MMMM yyyy", "default": { "date": "conversion" }
    });
    variant["typography"] = json!({ "quotes": "german", "hyphenation": true });
    let saved = app
        .invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(saved["warnings"], json!([]));
    assert!(saved["value"]["modified"].is_string());

    let stored = app.home.store().load(CORP).expect("stored").family;
    assert_eq!(stored.name, "Renamed");
    assert_eq!(stored.organization.as_deref(), Some("ACME"));
    let after = installed(&app.home.store(), CORP);
    assert_eq!(after.template, before.template);
    assert_eq!(after.profile.template, before.profile.template);
    let keys: Vec<_> = after.profile.fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["title", "version", "access", "status", "issued"]);
    assert_eq!(after.profile.fields["access"].options.len(), 3);
    assert_eq!(
        after.profile.fields["version"].label.as_deref(),
        Some("Revision")
    );
    let listed_back = listed(&app, CORP);
    let variant = &listed_back["variants"]["en"];
    assert_eq!(
        variant["fields"]["issued"]["default"],
        json!({ "date": "conversion" })
    );
    assert_eq!(variant["typography"]["quotes"], "german");

    // A bad target leaves the profile as it was; a blank name becomes the id.
    let mut bad = family.clone();
    bad["variants"]["en"]["fields"]["title"]["target"] = json!("nowhere:x");
    let error = app
        .invoke("save_profile", json!({ "family": bad }))
        .expect_err("bad target");
    assert!(message(&error).contains("unknown kind"));
    assert_eq!(listed(&app, CORP)["name"], "Renamed");
    family["name"] = json!(" ");
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(listed(&app, CORP)["name"], CORP);
}

/// TPL-40: the editor asks which properties can be linked with the fields being edited, and
/// a saved link stays in the profile.
#[test]
fn tpl_40_link_states_come_with_their_reason_and_a_saved_link_is_kept() {
    let app = TestApp::new();
    let fields = json!({
        "title": { "target": "text:TITRE" },
        "title-2": { "source": "title", "target": "prop:Title" },
    });
    let query = json!({ "fields": fields, "linked": ["Title"], "names": ["Title", "Author"] });
    let states = app
        .invoke(
            "profile_links",
            json!({ "id": CORP, "lang": "en", "query": query }),
        )
        .expect("links");
    assert_eq!(
        states,
        json!([
            { "property": "Title", "linked": true, "blocked": { "reason": "no_control", "key": "title" } },
            { "property": "Author", "linked": false, "blocked": { "reason": "no_field" } },
        ])
    );

    let mut family = listed(&app, CORP);
    family["variants"]["en"]["linked_properties"] = json!(["Title"]);
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(
        installed(&app.home.store(), CORP).profile.linked_properties,
        ["Title"]
    );
    assert_eq!(
        listed(&app, CORP)["variants"]["en"]["linked_properties"],
        json!(["Title"])
    );
}

#[test]
fn languages_are_added_given_a_template_and_removed() {
    let app = TestApp::new();
    let added = app
        .invoke(
            "add_variant",
            json!({ "id": CORP, "lang": "fr", "copyFrom": "en" }),
        )
        .expect("add");
    let languages: Vec<_> = added["value"]["family"]["variants"]
        .as_object()
        .expect("variants")
        .keys()
        .collect();
    assert_eq!(languages, ["en", "fr"]);
    let error = app
        .invoke("add_variant", json!({ "id": CORP, "lang": "fr" }))
        .expect_err("exists");
    assert_eq!(error["kind"], "other");

    // The places of the fr template name the fields being edited.
    let fields = json!({ "titre": { "target": "text:TITRE" } });
    let places = app
        .invoke(
            "profile_places",
            json!({ "id": CORP, "lang": "fr", "fields": fields }),
        )
        .expect("places");
    let users: Vec<_> = places
        .as_array()
        .expect("places")
        .iter()
        .filter(|p| p["used_by"] != json!([]))
        .map(|p| &p["used_by"])
        .collect();
    assert_eq!(users, [&json!(["titre"])]);

    // A dry run reports without saving; the replacement disables the lost fields.
    let file = app.home.write("new.docx", plain_docx());
    let request = json!({ "id": CORP, "lang": "fr", "file": file, "dryRun": true });
    let report = app.invoke("replace_template", request).expect("dry run");
    let lost: Vec<_> = report["value"]["lost"]
        .as_array()
        .expect("lost")
        .iter()
        .map(|f| f["key"].as_str())
        .collect();
    assert_eq!(lost, [Some("title"), Some("version"), Some("access")]);
    assert_eq!(report["value"]["found"], json!([]));
    let fr = |app: &TestApp| listed(app, CORP)["variants"]["fr"].clone();
    assert_eq!(fr(&app)["fields"]["title"]["disabled"], Value::Null);

    let request = json!({ "id": CORP, "lang": "fr", "file": file });
    let replaced = app.invoke("replace_template", request).expect("replace");
    let ids = warning_ids(&replaced["warnings"]);
    let lost = ids.iter().filter(|id| **id == "TPL-20").count();
    assert_eq!(lost, 3, "{ids:?}");
    assert_eq!(fr(&app)["fields"]["title"]["disabled"], true);
    assert_eq!(fr(&app)["fields"]["title"]["target"], "text:TITRE");
    let en = listed(&app, CORP)["variants"]["en"].clone();
    assert_eq!(en["fields"]["title"]["disabled"], Value::Null);

    let suggestions = app
        .invoke("profile_suggestions", json!({ "id": CORP }))
        .expect("suggestions");
    assert!(suggestions["en"].is_object() && suggestions["fr"].is_object());

    let removed = app
        .invoke("remove_variant", json!({ "id": CORP, "lang": "en" }))
        .expect("remove");
    assert_eq!(removed["value"]["default_lang"], "fr");
    assert_eq!(warning_ids(&removed["warnings"]), ["PRF-04"]);
    let error = app
        .invoke("remove_variant", json!({ "id": CORP, "lang": "fr" }))
        .expect_err("last language");
    assert_eq!(error["kind"], "other");
}

#[test]
fn template_texts_are_edited_and_templates_copied_between_languages() {
    let app = TestApp::new();
    let args = |lang: &str| json!({ "id": CORP, "lang": lang });
    app.invoke(
        "add_variant",
        json!({ "id": CORP, "lang": "fr", "copyFrom": "en" }),
    )
    .expect("add");
    let texts = app.invoke("template_texts", args("fr")).expect("texts");
    let id = texts[0]["id"].clone();
    assert_eq!(texts[0]["text"], "Version {version}");

    // An edit that loses a token saves nothing (TPL-32); a valid one is saved at once.
    let edit = |text: &str| {
        let edits = json!([{ "id": id, "text": text }]);
        app.invoke(
            "edit_template_texts",
            json!({ "id": CORP, "lang": "fr", "edits": edits }),
        )
    };
    let error = edit("Version").expect_err("lost token");
    assert!(message(&error).contains("{version}"), "{error}");
    let edited = edit("Révision {version}").expect("edit");
    assert_eq!(edited["value"]["changed"], json!([id]));
    let texts = app.invoke("template_texts", args("fr")).expect("texts");
    assert_eq!(texts[0]["text"], "Révision {version}");
    assert_eq!(texts[0]["original"], "Version {version}");

    // Copying the en template onto fr: a dry run changes nothing, the copy is pending
    // and warns about the texts left as in en (TPL-36).
    let copy = |dry_run: bool| {
        let request = json!({ "id": CORP, "lang": "fr", "from": "en", "dryRun": dry_run });
        app.invoke("copy_template", request).expect("copy")
    };
    copy(true);
    let pending = app.invoke("pending_templates", json!({ "id": CORP }));
    assert_eq!(pending.expect("pending"), json!([]));
    let copied = copy(false);
    assert!(
        copied["value"]["check"]["pending"]
            .as_bool()
            .expect("pending")
    );
    assert_eq!(warning_ids(&copied["warnings"]).last(), Some(&"TPL-36"));
    let texts = app.invoke("template_texts", args("fr")).expect("texts");
    assert_eq!(texts[0]["text"], "Version {version}");
}

#[test]
fn profiles_are_exported_and_templates_copied_to_open_them() {
    let app = TestApp::new();
    let out = app.home.work().join("corp.formwork-profile");
    let exported = app
        .invoke("export_profile", json!({ "id": CORP, "out": out }))
        .expect("export");
    assert_eq!(exported, json!({ "value": null, "warnings": [] }));
    let error = app
        .invoke("export_profile", json!({ "id": CORP, "out": out }))
        .expect_err("exists");
    assert_eq!(
        (&error["kind"], &error["subject"]),
        (&json!("output_exists"), &json!(out.display().to_string()))
    );
    app.invoke(
        "export_profile",
        json!({ "id": CORP, "out": out, "force": true }),
    )
    .expect("replaced");
    let package = FamilyPackage::from_bytes(&fs::read(&out).expect("package")).expect("package");
    assert_eq!(package.family.id, CORP);

    // The copy goes to the cache of the Formwork folder and is replaced at each call.
    for _ in 0..2 {
        let copy = app
            .invoke("template_copy", json!({ "id": CORP, "lang": "en" }))
            .expect("copy");
        let copy = std::path::PathBuf::from(copy.as_str().expect("path"));
        assert_eq!(copy, app.home.root().join("cache/templates/corp-en.docx"));
        assert_eq!(
            fs::read(&copy).expect("copy"),
            installed(&app.home.store(), CORP)
                .template
                .expect("a Word template")
        );
    }
    let error = app
        .invoke("template_copy", json!({ "id": CORP, "lang": "de" }))
        .expect_err("no such language");
    assert_eq!(error["kind"], "other");
}

#[test]
fn a_bundle_is_read_then_imported_with_a_choice_per_installed_profile() {
    let app = TestApp::new();
    let out = app.home.work().join("corp.formwork-profile");
    app.invoke("export_profile", json!({ "id": CORP, "out": out }))
        .expect("export");
    let entries = app
        .invoke("read_bundle", json!({ "file": out }))
        .expect("read");
    let entry = &entries["value"][0];
    assert_eq!(
        (&entry["id"], &entry["status"], &entry["languages"]),
        (&json!(CORP), &json!("installed"), &json!(["en"]))
    );
    assert!(entry["installed_modified"].is_string());

    let none = app
        .invoke("import_profiles", json!({ "file": out, "choices": {} }))
        .expect("no choice");
    assert_eq!(none["value"][0]["outcome"], "conflict");

    let choices = json!({ CORP: "keep_both" });
    let imported = app
        .invoke(
            "import_profiles",
            json!({ "file": out, "choices": choices }),
        )
        .expect("keep both");
    let outcome = &imported["value"][0];
    assert_eq!(
        (&outcome["outcome"], &outcome["installed_as"]),
        (&json!("kept_both"), &json!("corp-2"))
    );
    assert_eq!(listed(&app, "corp-2")["name"], "Corporate (2)");
}

#[test]
fn the_editor_examples_come_from_the_engine() {
    let app = TestApp::new();
    let mut family = listed(&app, CORP);
    let values = json!({ "title": "Révision du système", "version": "1.2" });
    let name = |family: &Value| {
        app.invoke(
            "output_name_preview",
            json!({ "family": family, "lang": "en", "values": values }),
        )
        .expect("name")
    };
    assert_eq!(name(&family), "Revision_du_systeme-V1.2");
    family["variants"]["en"]["options"]["clean_file_names"] = json!(false);
    assert_eq!(name(&family), "Révision du système-V1.2");
    family["output_name"] = json!("{title}-{missing}");
    assert_eq!(name(&family), Value::Null);

    let date = |format: &str, lang: &str| {
        app.invoke(
            "date_example",
            json!({ "date": "2026-11-12", "format": format, "lang": lang }),
        )
        .expect("date")
    };
    assert_eq!(
        date("EEEE d MMMM yyyy", "fr")["value"],
        "jeudi 12 novembre 2026"
    );
    assert_eq!(date("dd/MM/yy", "en")["value"], "12/11/26");

    let defaults = app
        .invoke("typography_defaults", json!({ "lang": "fr" }))
        .expect("defaults");
    assert_eq!(
        (
            &defaults["space_before"],
            &defaults["quotes"],
            &defaults["hyphenation"]
        ),
        (&json!("thin"), &json!("french"), &json!(false))
    );
    let sample = |typography: Value| {
        app.invoke(
            "typeset_sample",
            json!({ "typography": typography, "lang": "fr", "text": "\"Oui\"..." }),
        )
        .expect("sample")["value"]
            .clone()
    };
    assert_eq!(sample(json!({})), "«\u{202F}Oui\u{202F}»…");
    assert_eq!(
        sample(json!({ "quotes": "keep", "ellipsis": false })),
        "\"Oui\"..."
    );
}

#[test]
fn the_layout_tab_reads_the_template_report_and_saves_the_layout() {
    let app = TestApp::new();
    // `heading 1` starts a page and keeps with the next paragraph; the cover title uses it.
    let heading = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:pageBreakBefore/></w:pPr></w:style></w:styles>"#;
    let template = rewrite_parts(
        docx_of(&["Acme annual report", "{{body}}"]),
        |name, data| {
            Some(match name {
                "word/document.xml" => data.replacen(
                    "<w:p><w:r>",
                    r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r>"#,
                    1,
                ),
                "word/styles.xml" => data.replace("</w:styles>", heading),
                _ => data,
            })
        },
    );
    let file = app.home.write("Acme.dotx", template);
    let mut profile = app
        .invoke("inspect_template", json!({ "file": file }))
        .expect("inspect")["value"]
        .clone();
    profile["id"] = json!("acme");
    profile["name"] = json!("Acme");
    app.invoke(
        "save_new_profile",
        json!({ "profile": profile, "file": file, "info": { "lang": "en" } }),
    )
    .expect("install");

    let report = app
        .invoke("template_layout", json!({ "id": "acme", "lang": "en" }))
        .expect("report");
    assert_eq!(
        report["page_break_before"][0],
        json!({ "state": "on", "sources": [{ "kind": "style", "name": "heading 1" }] })
    );
    assert_eq!(report["page_break_before"][1]["state"], "unset");
    // Keep with next without keep lines is only part of the rule.
    assert_eq!(report["keep_with_next"]["state"], "mixed");
    assert_eq!(report["table_width"]["state"], "on");
    assert_eq!(report["toc_levels"], Value::Null);
    assert_eq!(
        report["outside_body"],
        json!([{ "level": 1, "style": "heading 1", "text": "Acme annual report" }])
    );
    app.invoke("template_layout", json!({ "id": "acme", "lang": "de" }))
        .expect_err("no German variant");

    // The layout the tab edits is saved with the family, `[]` included.
    let layout = json!({ "tables": { "width": "page" }, "headings": { "page_break_before": [] } });
    let mut family = listed(&app, "acme");
    family["variants"]["en"]["layout"] = layout.clone();
    family["variants"]["en"]["options"]["page_break_after_toc"] = json!(false);
    family["variants"]["en"]["options"]["toc_update_on_open"] = json!(true);
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    let variant = &listed(&app, "acme")["variants"]["en"];
    assert_eq!(variant["layout"], layout);
    assert_eq!(variant["options"]["page_break_after_toc"], false);
    assert_eq!(variant["options"]["toc_update_on_open"], true);
}

#[test]
fn previews_rendered_before_a_change_in_the_profile_are_stale() {
    let app = TestApp::new();
    let store = app.home.store();
    let stored = |hash: Option<String>| {
        let mut package = store.load(CORP).expect("installed");
        let record = PreviewRecord {
            pages: 1,
            engine: "libreoffice".into(),
            date: "2026-11-26T10:00:00".into(),
            hash,
        };
        let images = vec![pixel_png()];
        package
            .previews
            .insert("en".into(), Previews { record, images });
        store.save(&package).expect("save previews");
    };
    let stale = || {
        app.invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
            .expect("previews")["value"]["stale"]
            .clone()
    };
    stored(Some(
        store.load(CORP).expect("installed").hash().expect("hash"),
    ));
    assert_eq!(stale(), false);

    // A layout change counts in the hash: the images no longer show the profile.
    let mut family = listed(&app, CORP);
    family["variants"]["en"]["layout"] = json!({ "widow_control": true });
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(stale(), true);

    // A record that names no hash cannot tell: stale, as for the shipped previews.
    stored(None);
    assert_eq!(stale(), true);
}

#[test]
fn previews_are_listed_and_rendered_into_the_formwork_folder() {
    let app = TestApp::new();
    let none = app
        .invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
        .expect("previews");
    assert_eq!(none, json!({ "value": null, "warnings": [] }));
    if !libreoffice_available() {
        return;
    }
    let rendered = app
        .invoke(
            "render_preview",
            json!({ "id": CORP, "lang": "en", "engine": "libreoffice" }),
        )
        .expect("render");
    assert_eq!(rendered["value"]["engine"], "libreoffice");
    let files = rendered["value"]["files"].as_array().expect("files");
    assert!(!files.is_empty());
    let first = std::path::PathBuf::from(files[0].as_str().expect("path"));
    assert!(first.starts_with(app.home.root().join("cache/previews")));
    assert!(first.is_file());
    let listed = app
        .invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
        .expect("previews");
    assert_eq!(listed["value"]["files"], rendered["value"]["files"]);
}

#[test]
fn removing_a_profile_prunes_its_previews() {
    let app = TestApp::new();
    let cache = app.home.root().join("cache/previews");
    let store = app.home.store();
    let mut other = store.load(CORP).expect("installed");
    other.family.id = "other".into();
    store.install(&other).expect("second profile");
    for id in [CORP, "other"] {
        fs::create_dir_all(cache.join(id).join("en")).expect("cache");
    }
    app.invoke("remove_profile", json!({ "id": "other" }))
        .expect("remove");
    assert!(!cache.join("other").exists());
    assert!(
        cache.join(CORP).exists(),
        "an installed profile keeps its cache"
    );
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
    assert_eq!(warning_ids(&saved["warnings"]), ["TPL-15"]);

    let replaced = app
        .invoke(
            "replace_template",
            json!({ "id": CORP, "lang": "en", "file": bare }),
        )
        .expect("replace");
    assert!(warning_ids(&replaced["warnings"]).contains(&"TPL-15"));
}

#[test]
fn the_bake_dialog_reports_exports_and_installs_the_rules_as_edited() {
    let app = TestApp::new();
    let layout = json!({ "widow_control": false });
    let request = |extra: Value| {
        let mut request = json!({
            "id": CORP, "lang": "en", "layout": layout, "pageNumbers": {}, "align": []
        });
        request
            .as_object_mut()
            .expect("object")
            .extend(extra.as_object().expect("object").clone());
        request
    };
    // The rules as edited are baked, not the installed ones (none).
    let dry = app
        .invoke("bake_template", request(json!({ "dryRun": true })))
        .expect("dry run");
    assert_eq!(
        dry["value"]["changes"],
        json!([{ "kind": "doc_defaults", "on": false }])
    );
    assert_eq!(dry["value"]["removed"], json!(["widow_control"]));
    assert_eq!(dry["value"]["fields"], Value::Null);

    // A copy of the current template, and the fixed one, where the save dialogs said.
    let copy = app.home.work().join("current.docx");
    app.invoke(
        "export_template",
        json!({ "id": CORP, "lang": "en", "original": false, "out": copy }),
    )
    .expect("copy");
    assert!(copy.is_file());
    // The file as given, and what marking would do, which a dry run never saves.
    let given = app.home.work().join("given.docx");
    app.invoke(
        "export_template",
        json!({ "id": CORP, "lang": "en", "original": true, "out": given }),
    )
    .expect("original");
    assert!(given.is_file());
    let dry = app
        .invoke(
            "mark_template",
            json!({ "id": CORP, "lang": "en", "dryRun": true }),
        )
        .expect("dry run");
    assert!(dry["value"]["marked"].is_array());
    let fixed = app.home.write("fixed.docx", "an older file");
    let written = app
        .invoke("bake_template", request(json!({ "out": fixed })))
        .expect("export");
    assert_eq!(written["value"]["output"], json!(fixed));
    assert_ne!(std::fs::read(&fixed).expect("fixed"), b"an older file");

    let installed = app
        .invoke("bake_template", request(json!({})))
        .expect("install");
    assert_eq!(installed["value"]["fields"]["lost"], json!([]));
    let report = app
        .invoke("template_layout", json!({ "id": CORP, "lang": "en" }))
        .expect("report");
    assert_eq!(report["widow_control"]["state"], "off");
}

/// The recent files of the history, as the home page reads them.
fn recents(app: &TestApp) -> Value {
    app.invoke("recent_files", json!({ "limit": 5 }))
        .expect("recents")
}

#[test]
fn a_conversion_joins_the_history_with_the_input_state_after_the_write_back() {
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    let converted = app
        .convert(
            json!({ "input": input, "values": { "title": "Specification" }, "write_back": true }),
        )
        .expect("convert");
    assert_eq!(converted["value"]["input_updated"], true);

    let recent = &recents(&app)[0];
    assert_eq!(recent["input"], json!(input));
    assert_eq!(recent["profile"], CORP);
    assert_eq!(recent["formats"], json!(["docx"]));
    assert_eq!(
        recent["status"], "up_to_date",
        "the write-back is not an edit"
    );
    assert_eq!(recent["existing"], json!([converted["value"]["output"]]));
    assert_eq!(
        app.invoke("most_used_profiles", json!({})).expect("uses"),
        json!([{ "profile": CORP, "count": 1 }])
    );

    fs::write(&input, format!("{SPEC}\nMore text.\n")).expect("edit");
    assert_eq!(recents(&app)[0]["status"], "modified");

    let moved = app.home.work().join("moved.md");
    fs::rename(&input, &moved).expect("move");
    assert_eq!(recents(&app)[0]["status"], "missing");
    // A file the history would make openable must be a Markdown or Word file.
    let script = app.home.write("run.txt", "echo");
    let bundle = app.home.work().join("Tool.app");
    fs::create_dir_all(&bundle).expect("bundle");
    for target in [&script, &bundle] {
        app.invoke("relocate_file", json!({ "from": input, "to": target }))
            .expect_err("not a document");
        recents(&app);
        app.invoke("open_path", json!({ "path": target }))
            .expect_err("still not openable");
    }
    app.invoke("relocate_file", json!({ "from": input, "to": moved }))
        .expect("locate");
    assert_eq!(recents(&app)[0]["input"], json!(moved));
    assert_eq!(recents(&app)[0]["status"], "modified");

    app.invoke("forget_file", json!({ "input": moved }))
        .expect("forget");
    assert_eq!(recents(&app), json!([]));
    app.convert(json!({ "input": moved, "force": true }))
        .expect("convert again");
    assert_eq!(recents(&app).as_array().map(Vec::len), Some(1));
    app.invoke("clear_history", json!({})).expect("clear");
    assert_eq!(recents(&app), json!([]));
}

#[test]
fn only_pinned_folders_are_listed_with_the_status_of_their_files() {
    let app = TestApp::new();
    let pinned = app.home.work().join("notes");
    fs::create_dir_all(pinned.join("2026")).expect("folders");
    let input = pinned.join("spec.md");
    fs::write(&input, SPEC).expect("input");
    fs::write(pinned.join("todo.txt"), "not listed").expect("text");
    app.convert(json!({ "input": input })).expect("convert");

    let refused = app
        .invoke("list_folder", json!({ "dir": pinned }))
        .expect_err("not pinned yet");
    assert!(message(&refused).contains("pinned folder"), "{refused}");

    let folders = json!([{
        "path": pinned,
        "profile": { "id": CORP, "lang": "en" },
        "output": { "kind": "general" },
    }]);
    app.invoke("save_pinned_folders", json!({ "folders": folders }))
        .expect("pin");
    assert_eq!(
        app.invoke("pinned_folders", json!({})).expect("pinned"),
        folders
    );

    let listing = app
        .invoke("list_folder", json!({ "dir": pinned }))
        .expect("listing");
    assert_eq!(listing["access"], "available");
    let items = listing["items"].as_array().expect("items");
    let names: Vec<_> = items
        .iter()
        .map(|item| item["name"].as_str().expect("name"))
        .collect();
    // The DOCX written next to the input is a Word file of the folder too.
    assert_eq!(names, ["2026", "Spec-V1.2.docx", "spec.md"]);
    assert_eq!(items[2]["conversion"]["status"], "up_to_date");
    assert!(
        items[1]["conversion"].is_null(),
        "an output is not converted itself"
    );
    assert_eq!(items[1]["source"], json!(input), "but comes from the input");

    fs::write(&input, format!("{SPEC}\nMore.\n")).expect("edit");
    let states = app.invoke("pinned_states", json!({})).expect("states");
    assert_eq!(states[0]["access"], "available");
    assert_eq!(
        (states[0]["files"].clone(), states[0]["modified"].clone()),
        (json!(2), json!(1))
    );

    // One snapshot gives what the four commands of the window focus give apart.
    let snapshot = app
        .invoke("home_snapshot", json!({ "limit": 5 }))
        .expect("snapshot");
    assert_eq!(snapshot["recents"], recents(&app));
    assert_eq!(
        snapshot["uses"],
        app.invoke("most_used_profiles", json!({})).expect("uses")
    );
    assert_eq!(snapshot["folders"], folders);
    assert_eq!(snapshot["states"], states);

    for cmd in ["open_path", "reveal_path"] {
        let error = app
            .invoke(cmd, json!({ "path": pinned.join("todo.txt") }))
            .expect_err("not a listed file");
        assert!(message(&error).contains("pinned folder"), "{cmd}");
    }
    let outside = app
        .invoke("list_folder", json!({ "dir": pinned.join("..") }))
        .expect_err("steps out");
    assert!(message(&outside).contains("pinned folder"), "{outside}");
}

#[test]
fn a_pdf_that_failed_stays_in_the_history_and_can_be_retried_later() {
    // A PDF engine that is missing fails after the DOCX is written; Word must not run.
    if word_installed() {
        return;
    }
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    let partial = app
        .convert(json!({ "input": input, "to": ["docx", "pdf"], "pdf_engine": "word" }))
        .expect("partial result");
    let failure = &partial["value"]["pdf_error"];
    let docx = partial["value"]["output"].clone();

    let recent = &recents(&app)[0];
    assert_eq!(
        recent["formats"],
        json!(["docx", "pdf"]),
        "the PDF was asked for"
    );
    assert!(recent["pdf"].is_null(), "and not written");
    assert_eq!(recent["pdf_error"], failure["key"]);
    assert_eq!(recent["existing"], json!([docx]));

    // Another file converted since, as after a restart: the window no longer holds that
    // conversion, yet its DOCX may still give its PDF, since the history says it failed.
    let other = app
        .home
        .write("other.md", "---\ntitle: Other\n---\nText.\n");
    app.convert(json!({ "input": other })).expect("other");
    let again = app
        .invoke("export_pdf", json!({ "docx": docx, "engine": "word" }))
        .expect_err("still no PDF");
    assert!(!message(&again).is_empty());
    let recent = &recents(&app)[1];
    assert_eq!(recent["input"], json!(input));
    assert_eq!(recent["pdf_error"], failure["key"]);
    // Any other DOCX, a copy of that one included, is not the window's to export.
    let bytes = fs::read(docx.as_str().expect("path")).expect("DOCX");
    let copy = app.home.write("copy.docx", bytes);
    let refused = app
        .invoke("export_pdf", json!({ "docx": copy, "engine": "word" }))
        .expect_err("not a conversion");
    assert!(
        message(&refused).contains("is not a file of a conversion"),
        "{refused}"
    );
    assert!(message(&refused).contains("copy.docx"), "{refused}");

    if !libreoffice_available() {
        return;
    }
    let exported = app
        .invoke(
            "export_pdf",
            json!({ "docx": docx, "engine": "libreoffice", "onExisting": "replace" }),
        )
        .expect("PDF");
    let recent = &recents(&app)[1];
    assert!(recent["pdf_error"].is_null());
    assert_eq!(recent["pdf"], exported["value"]["pdf"]);
    // Its PDF made, the DOCX is no longer the window's to export.
    let again = app
        .invoke(
            "export_pdf",
            json!({ "docx": docx, "engine": "libreoffice" }),
        )
        .expect_err("PDF made");
    assert!(
        message(&again).contains("is not a file of a conversion"),
        "{again}"
    );
}

#[test]
fn a_pdf_exported_apart_joins_its_conversion_in_the_history() {
    if !libreoffice_available() {
        return;
    }
    let app = TestApp::new();
    let input = app.home.write("spec.md", SPEC);
    // The first step of a conversion whose PDF is asked about apart: the document alone.
    let document = app
        .convert(json!({ "input": input, "to": ["docx"] }))
        .expect("document");
    let docx = document["value"]["output"].clone();
    let exported = app
        .invoke(
            "export_pdf",
            json!({ "docx": docx, "engine": "libreoffice", "onExisting": "replace" }),
        )
        .expect("PDF");

    let recent = &recents(&app)[0];
    assert_eq!(recent["formats"], json!(["docx", "pdf"]));
    assert_eq!(recent["pdf"], exported["value"]["pdf"]);
    assert_eq!(recent["existing"], json!([docx, exported["value"]["pdf"]]));
}

// The theme part of a profile (V4-D12)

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

#[test]
fn a_new_markdown_document_is_written_for_the_profile_and_language() {
    let app = TestApp::new();
    let out = app.home.work().join("corp-en.md");
    let written = app
        .invoke(
            "new_document",
            json!({ "id": CORP, "lang": "en", "out": out }),
        )
        .expect("starter");
    assert_eq!(written["value"], json!(out));
    assert_eq!(written["warnings"], json!([]));
    let text = fs::read_to_string(&out).unwrap();
    assert!(
        text.contains("profile: corp\n# Title (required)\n"),
        "{text}"
    );

    // A language the profile lacks gives its default one, with a warning in the UI language.
    let other = app
        .invoke(
            "new_document",
            json!({ "id": CORP, "lang": "de", "out": out }),
        )
        .expect("starter");
    assert_eq!(warning_ids(&other["warnings"]), ["PRF-03"]);
    let missing = app
        .invoke(
            "new_document",
            json!({ "id": "nope", "lang": "en", "out": out }),
        )
        .unwrap_err();
    assert!(message(&missing).contains("nope"), "{missing}");
}
