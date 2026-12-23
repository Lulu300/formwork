//! Runs the `formwork` binary for each command, with a temporary `FORMWORK_HOME`.

mod bundles;
mod convert;
mod convert_pdf;
mod preview;
mod profile;
mod run_job;
mod template;
mod theme;

use crate::common;

use std::fs;
use std::process::Command;

use common::{Home, template};
use serde_json::Value;

/// The outcome of one run of the binary.
struct Run {
    args: String,
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout).expect("JSON on stdout")
    }
}

/// With `--json` the warnings are on stdout, which the assertions on the exit code do not
/// show: a failing test prints them after its panic message.
impl Drop for Run {
    fn drop(&mut self) {
        if std::thread::panicking()
            && let Ok(json) = serde_json::from_str::<Value>(&self.stdout)
            && let Some(warnings) = json["warnings"].as_array()
            && !warnings.is_empty()
        {
            eprintln!("{} warned: {}", self.args, json["warnings"]);
        }
    }
}

/// Runs `formwork` in the `work/` folder of `home`.
fn formwork(home: &Home, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_formwork"))
        .args(args)
        .current_dir(home.work())
        .env("FORMWORK_HOME", home.root())
        .output()
        .expect("run formwork");
    Run {
        args: format!("{args:?}"),
        code: output.status.code().expect("exit code"),
        stdout: String::from_utf8(output.stdout).expect("UTF-8 stdout"),
        stderr: String::from_utf8(output.stderr).expect("UTF-8 stderr"),
    }
}

const SPEC: &str = "---\ntitle: Spec\nversion: \"1.09\"\nauthor: Ann\nprofile: corp\n---\n\nBody\n";

#[test]
fn info_prints_the_summary_and_the_language() {
    let home = Home::new();
    home.write(
        "spec.md",
        "---\ntitle: Spec\nauthor: [Ann, Bob]\nversion: \"1.2\"\nprofile: corp\nlang: fr\nclient: ACME\n---\nBody\n",
    );
    let run = formwork(&home, &["info", "spec.md"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    for line in [
        "title: Spec",
        "author: Ann, Bob",
        "version: 1.2",
        "profile: corp",
        "lang: fr (front matter)",
        "  client: ACME",
    ] {
        assert!(run.stdout.contains(line), "{line}: {}", run.stdout);
    }
    let json = formwork(&home, &["info", "spec.md", "--json"]).json();
    assert_eq!(json["value"]["lang"]["source"], "front_matter");
    assert_eq!(json["value"]["fields"]["client"], "ACME");

    home.write("notes.txt", "x");
    assert_eq!(formwork(&home, &["info", "notes.txt"]).code, 1);
}

#[test]
fn usage_errors_exit_with_1_and_help_with_0() {
    let home = Home::new();
    assert_eq!(formwork(&home, &["convert"]).code, 1);
    assert_eq!(formwork(&home, &["frobnicate"]).code, 1);
    let help = formwork(&home, &["--help"]);
    assert_eq!(help.code, 0);
    assert!(help.stdout.contains("convert"));
}

#[test]
fn check_exits_with_0_when_clean_and_2_with_warnings() {
    let home = Home::new();
    home.write("clean.md", "# Title\n\nText.\n");
    home.write("blank.md", "\n---\ntitle: A\n---\nText.\n");

    let clean = formwork(&home, &["check", "clean.md"]);
    assert_eq!(
        (clean.code, clean.stdout.as_str(), clean.stderr.as_str()),
        (0, "", "")
    );

    let warned = formwork(&home, &["check", "blank.md"]);
    assert_eq!(warned.code, 2);
    assert!(warned.stderr.starts_with("FMT-03: "), "{}", warned.stderr);
    assert!(warned.stderr.contains("(line 1)"), "{}", warned.stderr);

    let json = formwork(&home, &["check", "blank.md", "--json"]);
    assert_eq!(json.code, 2);
    assert_eq!(json.json()["warnings"][0]["id"], "FMT-03");
    assert_eq!(json.json()["warnings"][0]["location"]["line"], 1);

    let missing = formwork(&home, &["check", "missing.md"]);
    assert_eq!(missing.code, 1);
    assert!(missing.stderr.contains("missing.md"), "{}", missing.stderr);
}

#[test]
fn inspect_prints_the_proposed_profile_yaml() {
    let home = Home::new();
    home.write("template.docx", template());
    let run = formwork(&home, &["inspect", "template.docx"]);
    assert_ne!(run.code, 1, "{}", run.stderr);
    assert!(run.stdout.contains("text:x.yz"), "{}", run.stdout);
    assert!(
        run.stdout.contains("body:\n  start: marker"),
        "{}",
        run.stdout
    );
}

#[test]
fn version_bump_prints_the_new_version() {
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let run = formwork(&home, &["version", "bump", "spec.md", "-m", "Fix"]);
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (0, "1.10\n"),
        "{}",
        run.stderr
    );
    let major = formwork(
        &home,
        &[
            "version", "bump", "spec.md", "-m", "Big", "--major", "--json",
        ],
    );
    assert_eq!(major.json()["value"], "2.00");
    let text = fs::read_to_string(input).unwrap();
    assert!(text.contains("changes: Big"), "{text}");
    assert!(text.ends_with("---\n\nBody\n"), "{text}");

    // A front matter that cannot be patched is rewritten whole, with a warning.
    home.write(
        "flow.md",
        "---\nversion: \"1.0\"\nhistory: [{ version: \"1.0\", date: 2026-01-01 }]\n---\n",
    );
    let run = formwork(&home, &["version", "bump", "flow.md", "-m", "Fix"]);
    assert_eq!((run.code, run.stdout.as_str()), (2, "1.1\n"));
    assert!(run.stderr.contains("FMT-09"), "{}", run.stderr);
}

#[test]
fn new_writes_a_starter_that_converts_and_overwrites_only_with_force() {
    let home = Home::new();
    let written = formwork(&home, &["new", "doc.md", "--profile", "corp"]);
    assert_eq!((written.code, written.stderr.as_str()), (0, ""));
    assert!(written.stdout.ends_with("doc.md\n"), "{}", written.stdout);
    let starter = std::fs::read_to_string(home.work().join("doc.md")).unwrap();
    for line in [
        "lang: en\n",
        "profile: corp\n",
        "# Title (required)\n",
        "access: Internal\n",
    ] {
        assert!(starter.contains(line), "{line:?} in {starter}");
    }
    // The small corp template lacks a `Heading 1` style: that warning is the template's,
    // and the check reports what the conversion warns.
    let checked = formwork(&home, &["check", "doc.md"]);
    assert_eq!(checked.code, 2, "{}", checked.stderr);
    assert!(
        checked
            .stderr
            .lines()
            .all(|line| line.starts_with("TPL-15"))
    );
    let converted = formwork(&home, &["convert", "doc.md"]);
    let stderr = converted.stderr.as_str();
    assert_eq!(converted.code, 2, "{stderr}");
    assert!(
        stderr.lines().all(|line| line.starts_with("TPL-15")),
        "{stderr}"
    );

    let again = formwork(
        &home,
        &["new", "doc.md", "--profile", "corp", "--lang", "fr"],
    );
    assert_eq!(again.code, 1);
    assert!(
        again
            .stderr
            .contains("already exists (use --force to overwrite)"),
        "{}",
        again.stderr
    );
    let forced = formwork(
        &home,
        &["new", "doc.md", "--profile", "corp", "--force", "--json"],
    );
    assert_eq!(forced.code, 0);
    assert!(forced.json()["value"].as_str().unwrap().ends_with("doc.md"));
    let docx = formwork(&home, &["new", "doc.docx", "--profile", "corp"]);
    assert_eq!(docx.code, 1);
    assert!(docx.stderr.contains("give a .md path"), "{}", docx.stderr);
}
