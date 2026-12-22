//! PDF and web page outputs, from Word or a theme, and the retry of a failed PDF.

use super::{SPEC, TestApp, built_cli, message, warning_ids, word_installed};
use crate::common::{CORP, libreoffice_available, template};
use formwork_ops::ProfileStore;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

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
