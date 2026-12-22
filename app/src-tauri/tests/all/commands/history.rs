//! The conversion history and the pinned folders of the home page.

use super::{SPEC, TestApp, message, word_installed};
use crate::common::{CORP, libreoffice_available};
use serde_json::{Value, json};
use std::fs;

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
