//! Commands on a document: its form, choices, outputs and conversion to Word.

use super::{SPEC, TestApp, listed, message, warning_ids};
#[cfg(unix)]
use crate::common::Home;
use crate::common::{CORP, libreoffice_available, plain_docx};
use serde_json::{Value, json};
use std::fs;
#[cfg(unix)]
use std::path::PathBuf;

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
