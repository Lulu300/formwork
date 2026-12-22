//! The hidden `app-job` helper, called as the app calls it.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::common::Home;

/// The lines the hidden `app-job` helper answers to `request` on stdin, in the `work/`
/// folder of `home`, as JSON.
fn app_job(home: &Home, request: &str) -> Vec<Value> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_formwork"))
        .arg(formwork_ops::app_job::HELPER_COMMAND)
        .current_dir(home.work())
        .env("FORMWORK_HOME", home.root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run formwork");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(request.as_bytes()).expect("request");
    drop(stdin);
    let output = child.wait_with_output().expect("answer");
    assert!(output.status.success(), "{:?}", output.status);
    String::from_utf8(output.stdout)
        .expect("UTF-8 stdout")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON line"))
        .collect()
}

/// A request of the `app-job` helper for `job`.
fn app_job_request(job: Value) -> String {
    let protocol = formwork_ops::app_job::PROTOCOL;
    serde_json::json!({ "protocol": protocol, "version": env!("CARGO_PKG_VERSION"), "job": job })
        .to_string()
}

/// The app's conversions and preview renders run in its CLI (V4.13 point 6): a header,
/// then the result with its warnings, or the error as kind, subject and catalog text, the
/// same as in process.
#[test]
fn the_app_job_helper_answers_a_conversion_and_a_preview_as_the_app_reads_them() {
    let home = Home::new();
    let input = home.write(
        "spec.md",
        "---\ntitle: Spec\nprofile: corp\n---\n![Logo](logo.png)\n",
    );
    let convert = app_job_request(serde_json::json!({
        "convert": { "request": { "input": input, "values": { "author": "Eve" }, "write_back": true }, "diagram_cli": null }
    }));
    let lines = app_job(&home, &convert);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let header = serde_json::json!({ "protocol": formwork_ops::app_job::PROTOCOL, "version": env!("CARGO_PKG_VERSION") });
    assert_eq!(lines[0], header);
    let done = &lines[1]["done"];
    assert_eq!(done["value"]["profile"], "corp");
    assert_eq!(done["value"]["input_updated"], true);
    assert!(Path::new(done["value"]["output"].as_str().unwrap()).is_file());
    let warning = &done["warnings"][0];
    assert_eq!(
        (&warning["id"], &warning["key"]),
        (&"IMG-01".into(), &"IMG-01.not-found".into())
    );
    assert!(fs::read_to_string(&input).unwrap().contains("author: Eve"));

    let again = app_job(&home, &convert);
    let failed = &again[1]["failed"];
    assert_eq!(failed["kind"], "output_exists");
    assert_eq!(failed["subject"], done["value"]["output"]);
    assert_eq!(failed["text"]["key"], "error.output-exists");

    let preview = app_job_request(serde_json::json!({
        "render_preview": { "id": "nosuch", "lang": "en", "engine": null }
    }));
    let failed = &app_job(&home, &preview)[1]["failed"];
    assert_eq!(failed["kind"], "other");
    assert_eq!(failed["subject"], Value::Null);
    assert_eq!(
        failed["text"],
        serde_json::json!({ "key": "error.profile-not-found", "args": { "id": "nosuch" } })
    );
}

/// A request the `app-job` helper cannot read, or from another Formwork, gets a header
/// that says why, and nothing runs.
#[test]
fn the_app_job_helper_refuses_what_it_cannot_read() {
    let home = Home::new();
    let refusal = |request: &str| {
        let lines = app_job(&home, request);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["protocol"], formwork_ops::app_job::PROTOCOL);
        lines[0]["error"].as_str().expect("a reason").to_owned()
    };
    assert!(refusal("not JSON").starts_with("unreadable request"));
    let input = home.write("doc.md", "Body\n");
    let job =
        serde_json::json!({ "convert": { "request": { "input": input }, "diagram_cli": null } });
    let older = serde_json::json!({ "protocol": 1, "version": "3.0.3", "job": job });
    let reason = refusal(&older.to_string());
    assert!(
        reason.contains("Formwork 3.0.3 (protocol 1) asked"),
        "{reason}"
    );
    let unknown = app_job_request(serde_json::json!({ "print": {} }));
    assert!(refusal(&unknown).starts_with("unreadable request"));
    assert!(!home.work().join("doc.docx").exists(), "nothing ran");
}
