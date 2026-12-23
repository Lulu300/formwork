//! The hidden `run-job` helper, called as the app and the MCP server call it.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::common::Home;

/// The lines the hidden `run-job` helper answers to `request` on stdin, in the `work/`
/// folder of `home`, as JSON.
fn run_job(home: &Home, request: &str) -> Vec<Value> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_formwork"))
        .arg(formwork_ops::job::HELPER_COMMAND)
        .current_dir(home.work())
        .env("FORMWORK_HOME", home.root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run formwork");
    // Open until the answer is there: the helper cancels its job when it closes.
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(stdin, "{request}").expect("request");
    let output = child.wait_with_output().expect("answer");
    assert!(output.status.success(), "{:?}", output.status);
    String::from_utf8(output.stdout)
        .expect("UTF-8 stdout")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON line"))
        .collect()
}

/// A request of the `run-job` helper for `job`.
fn job_request(job: Value) -> String {
    let protocol = formwork_ops::job::PROTOCOL;
    serde_json::json!({ "protocol": protocol, "version": env!("CARGO_PKG_VERSION"), "job": job })
        .to_string()
}

/// A conversion and a preview render: a header, then the result with its warnings, or the
/// error as kind, subject and catalog text, the same as in process.
#[test]
fn the_job_helper_answers_a_conversion_and_a_preview_as_its_callers_read_them() {
    let home = Home::new();
    let input = home.write(
        "spec.md",
        "---\ntitle: Spec\nprofile: corp\n---\n![Logo](logo.png)\n",
    );
    let convert = job_request(serde_json::json!({
        "convert": { "request": { "input": input, "values": { "author": "Eve" }, "write_back": true }, "diagram_cli": null }
    }));
    let lines = run_job(&home, &convert);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["protocol"], formwork_ops::job::PROTOCOL);
    assert_eq!(lines[0]["version"], env!("CARGO_PKG_VERSION"));
    let temp = Path::new(lines[0]["temp"].as_str().expect("temp"));
    assert!(!temp.exists(), "{} stays", temp.display());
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

    let again = run_job(&home, &convert);
    let failed = &again[1]["failed"];
    assert_eq!(failed["kind"], "output_exists");
    assert_eq!(failed["subject"], done["value"]["output"]);
    assert_eq!(failed["text"]["key"], "error.output-exists");

    let preview = job_request(serde_json::json!({
        "render_preview": { "id": "nosuch", "lang": "en", "engine": null }
    }));
    let failed = &run_job(&home, &preview)[1]["failed"];
    assert_eq!(failed["kind"], "other");
    assert_eq!(failed["subject"], Value::Null);
    assert_eq!(
        failed["text"],
        serde_json::json!({ "key": "error.profile-not-found", "args": { "id": "nosuch" } })
    );
}

/// A request the `run-job` helper cannot read, or from another Formwork, gets a header
/// that says why, and nothing runs.
#[test]
fn the_job_helper_refuses_what_it_cannot_read() {
    let home = Home::new();
    let refusal = |request: &str| {
        let lines = run_job(&home, request);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["protocol"], formwork_ops::job::PROTOCOL);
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
    let unknown = job_request(serde_json::json!({ "print": {} }));
    assert!(refusal(&unknown).starts_with("unreadable request"));
    assert!(!home.work().join("doc.docx").exists(), "nothing ran");
}
