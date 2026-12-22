//! Runs the `formwork` binary for each command, with a temporary `FORMWORK_HOME`.

use crate::common;
use crate::pdf_check;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use common::{CORP, Home, libreoffice_available, plain_docx, reviewed_docx, template};
use formwork_docx::parse_markdown;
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
fn convert_writes_the_named_output_and_reports_it() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let run = formwork(&home, &["convert", "spec.md", "--json"]);
    assert_ne!(run.code, 1, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["profile"], "corp");
    assert!(json["warnings"].is_array());
    let output = json["value"]["output"].as_str().unwrap();
    assert_eq!(Path::new(output), Path::new("./Spec-V1.09.docx"));
    assert!(home.work().join(output).is_file());

    let again = formwork(&home, &["convert", "spec.md"]);
    assert_eq!(again.code, 1);
    assert!(
        again.stderr.contains("Spec-V1.09.docx already exists"),
        "{}",
        again.stderr
    );
    assert!(again.stderr.contains("--force"), "{}", again.stderr);

    let forced = formwork(&home, &["convert", "spec.md", "--force"]);
    assert_ne!(forced.code, 1, "{}", forced.stderr);
    assert!(forced.stdout.trim_end().ends_with("Spec-V1.09.docx"));
}

#[test]
fn convert_never_writes_over_its_input() {
    let home = Home::new();
    let input = home.write("same.md", SPEC);
    let run = formwork(&home, &["convert", "same.md", "-o", "same.md", "--force"]);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("same.md is the input file"),
        "{}",
        run.stderr
    );
    assert_eq!(fs::read_to_string(input).unwrap(), SPEC);
}

#[test]
fn convert_sets_values_and_writes_them_back() {
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let run = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "title=New title",
            "--write-back",
            "-o",
            "out.docx",
        ],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    assert!(home.work().join("out.docx").is_file());
    let text = fs::read_to_string(&input).unwrap();
    assert!(text.starts_with("---\ntitle: New title\n"), "{text}");
    assert!(text.ends_with("---\n\nBody\n"), "{text}");

    let bad = formwork(&home, &["convert", "spec.md", "--set", "no-equals"]);
    assert_eq!(bad.code, 1);
    assert!(bad.stderr.contains("KEY=VALUE"), "{}", bad.stderr);

    // TPL-41: a field with one value given twice is refused before anything is written.
    let twice = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "title=A",
            "--set",
            "title=B",
            "--write-back",
            "-o",
            "twice.docx",
        ],
    );
    assert_eq!(twice.code, 1);
    assert!(twice.stderr.contains("`title`"), "{}", twice.stderr);
    assert!(!home.work().join("twice.docx").exists());
    assert_eq!(fs::read_to_string(&input).unwrap(), text);

    // A field with several values takes one per `--set`.
    let mut corp = common::corp_profile();
    corp.fields["access"].multiple = true;
    home.store().save(&common::package(corp)).unwrap();
    let both = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "access=Internal",
            "--set",
            "access=Public",
            "-o",
            "both.docx",
        ],
    );
    assert_ne!(both.code, 1, "{}", both.stderr);
    let xml = document_xml(&home.work().join("both.docx"));
    assert!(
        xml.contains("Internal</w:t><w:br/><w:t") && xml.contains(">Public<"),
        "{xml}"
    );
}

/// A Markdown file that cannot be written, read-only or held by another program, is left
/// as it is: the output stays, `input_updated` is `false`, ENC-06 warns and the exit code
/// is 2.
#[test]
fn enc_06_a_source_that_cannot_be_written_keeps_the_outputs() {
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let refused = |output: &str| {
        let run = formwork(
            &home,
            &[
                "convert",
                "spec.md",
                "--set",
                "title=New",
                "--write-back",
                "--json",
                "-o",
                output,
            ],
        );
        assert_eq!(run.code, 2, "{}", run.stderr);
        let json = run.json();
        assert_eq!(json["value"]["input_updated"], false, "{json}");
        let warning = &json["warnings"][0];
        assert_eq!(warning["id"], "ENC-06", "{json}");
        assert!(
            warning["message"]
                .as_str()
                .unwrap()
                .contains("cannot be written"),
            "{json}"
        );
        assert!(home.work().join(output).is_file());
        assert_eq!(fs::read_to_string(&input).unwrap(), SPEC);
    };

    let mut permissions = fs::metadata(&input).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&input, permissions.clone()).unwrap();
    // Running as root, permissions do not stop a write.
    if fs::OpenOptions::new().write(true).open(&input).is_err() {
        refused("read-only.docx");
    }
    #[allow(
        clippy::permissions_set_readonly_false,
        reason = "only the test's private temporary input becomes writable again"
    )]
    permissions.set_readonly(false);
    fs::set_permissions(&input, permissions).unwrap();

    // A program that shares reads only, as Windows lets one do.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let _held = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&input)
            .unwrap();
        refused("held.docx");
    }
}

/// `--set version=…` equal to the version the cover shows, the highest `history` one, is
/// written back all the same (FMT-10).
#[test]
fn fmt_10_a_version_set_to_the_shown_one_is_written_back() {
    let home = Home::new();
    let source = "---\ntitle: Spec\nversion: \"1.00\"\nprofile: corp\nhistory:\n  - { version: \"1.00\", date: 2026-11-02 }\n  - { version: \"1.01\", date: 2026-11-04 }\n---\n\nBody\n";
    let input = home.write("wb.md", source);
    let run = formwork(
        &home,
        &["convert", "wb.md", "--set", "version=1.01", "--write-back"],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    assert!(!run.stderr.contains("FMT-10"), "{}", run.stderr);
    let text = fs::read_to_string(input).unwrap();
    assert_eq!(
        text,
        source.replace("version: \"1.00\"\nprofile", "version: \"1.01\"\nprofile")
    );
}

#[test]
fn missing_required_fields_exit_with_1() {
    let home = Home::new();
    home.write("doc.md", "---\nprofile: corp\n---\nBody\n");
    let run = formwork(&home, &["convert", "doc.md", "--json"]);
    assert_eq!(run.code, 1);
    assert_eq!(run.json()["error"], "missing required fields: title");

    let allowed = formwork(&home, &["convert", "doc.md", "--allow-missing"]);
    assert_eq!(allowed.code, 2, "{}", allowed.stderr);
    assert!(
        allowed
            .stderr
            .contains("TPL-01: required field title has no value"),
        "{}",
        allowed.stderr
    );
}

#[test]
fn convert_writes_the_docx_and_the_pdf_and_names_the_engine() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    home.write("spec.md", SPEC);
    let args = [
        "convert",
        "spec.md",
        "--to",
        "docx,pdf",
        "--pdf-engine",
        "libreoffice",
    ];
    let run = formwork(&home, &args);
    assert_ne!(run.code, 1, "{}", run.stderr);
    // A path built from the work folder prints with the platform separator.
    let here = |name: &str| Path::new(".").join(name).display().to_string();
    assert_eq!(
        run.stdout,
        format!(
            "{}\n{} (libreoffice)\n",
            here("Spec-V1.09.docx"),
            here("Spec-V1.09.pdf")
        )
    );
    assert!(home.work().join("Spec-V1.09.pdf").is_file());

    let again = formwork(&home, &[&args[..], &["--json"]].concat());
    assert_eq!(again.code, 1);
    assert!(again.json()["error"].as_str().unwrap().contains("--force"));

    let json = formwork(&home, &[&args[..], &["--force", "--json"]].concat()).json();
    assert_eq!(json["value"]["output"], here("Spec-V1.09.docx"));
    assert_eq!(json["value"]["pdf"], here("Spec-V1.09.pdf"));
    assert_eq!(json["value"]["pdf_engine"], "libreoffice");
}

#[test]
fn a_word_file_converts_to_pdf_without_a_markdown_file() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    home.write("report.docx", plain_docx());
    let run = formwork(
        &home,
        &[
            "convert",
            "report.docx",
            "--to",
            "pdf",
            "--pdf-engine",
            "libreoffice",
        ],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    assert_eq!(run.stdout, "report.pdf (libreoffice)\n");
    assert!(!home.work().join("report.md").exists());
}

/// A PDF made from Markdown with the built-in default profile has text and a table of
/// contents with the right page numbers (FLD-01, PDF-03).
#[test]
fn the_pdf_of_a_markdown_file_has_text_and_toc_page_numbers() {
    if !libreoffice_available() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let work = home.path().join("work");
    let paragraph = "Synthetic text for the PDF test. ".repeat(40);
    let mut markdown = String::from("---\ntitle: PDF test\ntoc: true\n---\n\n");
    for heading in ["Alpha", "Bravo", "Charlie", "Delta"] {
        markdown.push_str(&format!("# {heading}\n\n{paragraph}\n\n{paragraph}\n\n"));
    }
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("doc.md"), markdown).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_formwork"))
        .args([
            "convert",
            "doc.md",
            "--to",
            "docx,pdf",
            "--pdf-engine",
            "libreoffice",
        ])
        .current_dir(&work)
        .env("FORMWORK_HOME", home.path())
        .status()
        .unwrap();
    assert!(status.success() || status.code() == Some(2));
    assert!(work.join("doc.docx").is_file());
    let checked = pdf_check::check(&work.join("doc.pdf"), true).unwrap();
    assert_eq!(checked.toc_entries, 4);
    assert!(checked.pages > 4);
}

#[test]
fn convert_arguments_are_checked() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    home.write("doc.docx", template());
    for args in [
        &["convert", "spec.md", "--to", "html"][..],
        &["convert", "spec.md", "--pdf-engine", "typst"],
        &["convert", "spec.md", "--to", "md"],
        // The PDF refusals name LibreOffice: were one let through, it would not reach Word.
        &[
            "convert",
            "spec.md",
            "--to",
            "pdf,md",
            "--pdf-engine",
            "libreoffice",
        ],
        &[
            "convert",
            "doc.docx",
            "--to",
            "docx,pdf",
            "--pdf-engine",
            "libreoffice",
        ],
        &[
            "convert",
            "spec.md",
            "--to",
            "docx,pdf",
            "-o",
            "x.pdf",
            "--pdf-engine",
            "libreoffice",
        ],
        &[
            "convert",
            "spec.md",
            "--to",
            "pdf",
            "-o",
            "x.docx",
            "--pdf-engine",
            "libreoffice",
        ],
    ] {
        let run = formwork(&home, args);
        assert_eq!(run.code, 1, "{args:?}: {}", run.stderr);
        assert!(!run.stderr.is_empty());
    }
    let run = formwork(&home, &["convert", "spec.md", "--to", "md", "--json"]);
    assert!(
        run.json()["error"]
            .as_str()
            .unwrap()
            .contains("already Markdown"),
        "{}",
        run.stdout
    );
}

/// PDF-10: a PDF engine given for a conversion that makes no PDF has no effect, and says so.
#[test]
fn pdf_10_an_engine_without_a_pdf_is_warned() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let ids = |args: &[&str]| -> Vec<String> {
        let run = formwork(&home, args);
        assert_ne!(run.code, 1, "{}", run.stderr);
        run.json()["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let docx = ["convert", "spec.md", "--to", "docx", "--json", "--force"];
    assert!(!ids(&docx).contains(&"PDF-10".to_owned()));
    for engine in ["theme", "onlyoffice"] {
        let engine = [&docx[..], &["--pdf-engine", engine]].concat();
        assert!(ids(&engine).contains(&"PDF-10".to_owned()));
    }
}

/// PDF-10: the Markdown options given for a Word document have no effect, and one warning
/// names them; the same document converted without them gives none.
#[test]
fn pdf_10_markdown_options_for_a_docx_are_warned() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let made = formwork(&home, &["convert", "spec.md", "-o", "spec.docx"]);
    assert_ne!(made.code, 1, "{}", made.stderr);
    let back = ["convert", "spec.docx", "-o", "back.md", "--force", "--json"];
    let plain = formwork(&home, &back);
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    let options = [
        "--math",
        "off",
        "--mermaid",
        "on",
        "--layout",
        "off",
        "--typography",
        "off",
    ];
    let run = formwork(&home, &[&back[..], &options].concat());
    assert_eq!(run.code, 2, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["warnings"].as_array().unwrap().len(), 1, "{json}");
    let warning = &json["warnings"][0];
    assert_eq!(warning["key"], "PDF-10.options-unused", "{json}");
    assert_eq!(
        warning["args"]["options"],
        "math, mermaid, layout, typography"
    );
    assert!(home.work().join("back.md").is_file());
}

#[test]
fn d18_a_failed_pdf_export_exits_with_1_and_keeps_the_document() {
    let home = Home::new();
    // The default profile gets a theme; the document asks for its PDF, which the CLI
    // compiles through its own helper, beside the DOCX.
    let run = formwork(&home, &["profile", "theme", "set", "default", "paper"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    home.write("doc.md", "---\nformwork:\n  pdf: theme\n---\nBody\n");
    let run = formwork(&home, &["convert", "doc.md", "--to", "docx,pdf", "--json"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.json()["value"]["pdf_engine"], "theme");
    assert!(home.work().join("doc.docx").is_file());
    fs::remove_file(home.work().join("doc.pdf")).unwrap();

    // A DOCX whose front matter asks for the theme PDF: the Markdown is written, the PDF
    // fails, and the command exits with 1.
    let args = ["convert", "doc.docx", "--to", "md,pdf", "-o", "back.md"];
    let run = formwork(&home, &args);
    assert_eq!(run.code, 1);
    assert_eq!(Path::new(run.stdout.trim_end()), Path::new("back.md"));
    assert!(
        run.stderr.contains("error: ") && run.stderr.contains("Markdown first"),
        "{}",
        run.stderr
    );
    assert!(home.work().join("back.md").is_file());

    // With --json, both: the written document and the PDF error.
    let run = formwork(&home, &[&args[..], &["--force", "--json"][..]].concat());
    assert_eq!(run.code, 1);
    let value = &run.json()["value"];
    assert_eq!(
        Path::new(value["output"].as_str().unwrap()),
        Path::new("back.md")
    );
    assert_eq!(value["pdf_error"]["key"], "usage.theme-from-docx");
    assert!(value["pdf"].is_null());

    // A PDF alone writes nothing.
    let run = formwork(&home, &["convert", "doc.docx", "--to", "pdf"]);
    assert_eq!(run.code, 1);
    assert!(!home.work().join("doc.pdf").exists());
}

#[test]
fn d17_on_existing_keeps_both_replaces_or_fails() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    assert_eq!(formwork(&home, &["convert", "spec.md"]).code, 0);
    let run = formwork(&home, &["convert", "spec.md", "--on-existing", "keep-both"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        Path::new(run.stdout.trim_end()),
        Path::new("./Spec-V1.09_2.docx")
    );
    let run = formwork(&home, &["convert", "spec.md", "--on-existing", "replace"]);
    assert_eq!(
        Path::new(run.stdout.trim_end()),
        Path::new("./Spec-V1.09.docx")
    );
    let run = formwork(&home, &["convert", "spec.md", "--on-existing", "fail"]);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("--on-existing keep-both"),
        "{}",
        run.stderr
    );
    let both = ["convert", "spec.md", "--force", "--on-existing", "fail"];
    assert_eq!(formwork(&home, &both).code, 1);
}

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
fn a_request_that_cannot_run_exits_with_1() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let run = formwork(&home, &["convert", "spec.md", "--to", "md", "--json"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.json()["error"],
        "spec.md is already Markdown; it converts to a Word document"
    );
}

#[test]
fn docx_to_markdown_prints_and_reports_the_review_file() {
    let home = Home::new();
    home.write("report.docx", reviewed_docx());
    let review = home.work().join("report.review.md");

    let run = formwork(&home, &["convert", "report.docx"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout.lines().count(), 2, "{}", run.stdout);
    assert!(run.stdout.contains("report.review.md"), "{}", run.stdout);
    assert!(review.is_file());

    let json = formwork(&home, &["convert", "report.docx", "--force", "--json"]);
    assert_eq!(json.json()["value"]["review"], "report.review.md");
}

#[test]
fn set_values_come_back_after_docx_to_markdown() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let there = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "title=Given",
            "-o",
            "out.docx",
        ],
    );
    assert_ne!(there.code, 1, "{}", there.stderr);
    let back = formwork(&home, &["convert", "out.docx"]);
    assert_ne!(back.code, 1, "{}", back.stderr);
    let text = fs::read_to_string(home.work().join("out.md")).unwrap();
    assert!(text.starts_with("---\ntitle: Given\n"), "{text}");
}

#[test]
fn a_basic_conversion_with_the_built_in_default_exits_with_0() {
    let home = Home::new();
    fs::remove_file(home.root().join("profiles/default.formwork-profile")).unwrap();
    // No front matter: the first heading is the title (HDG-05); empty optional fields
    // are cleared silently.
    home.write("notes.md", "# Notes\n\nBody\n");
    let run = formwork(&home, &["convert", "notes.md"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stderr, "");
    let back = formwork(&home, &["convert", "notes.docx", "-o", "back.md"]);
    assert_eq!(back.code, 0, "{}", back.stderr);
    // The title goes back to the heading it came from.
    let text = fs::read_to_string(home.work().join("back.md")).unwrap();
    assert_eq!(text, "# Notes\n\nBody\n");
}

#[test]
fn installed_profiles_are_replaced_only_with_force() {
    let home = Home::new();
    home.write("model.docx", template());
    let new = |extra: &[&str]| {
        let args = [
            &["profile", "new", "--from", "model.docx", "--id", "corp"],
            extra,
        ]
        .concat();
        formwork(&home, &args)
    };
    let refused = new(&[]);
    assert_eq!(refused.code, 1);
    assert!(
        refused.stderr.contains("profile corp is already installed")
            && refused.stderr.contains("--force"),
        "{}",
        refused.stderr
    );
    assert_eq!(new(&["--force"]).code, 0);

    formwork(
        &home,
        &["profile", "export", "corp", "-o", "corp.formwork-profile"],
    );
    let import = |extra: &[&str]| {
        let args = [&["profile", "import", "corp.formwork-profile"], extra].concat();
        formwork(&home, &args)
    };
    assert_eq!(import(&[]).code, 1);
    assert_eq!(import(&["--force"]).code, 0);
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
fn profile_commands_manage_the_store() {
    let home = Home::new();
    let list = formwork(&home, &["profile", "list"]);
    assert_eq!(
        (list.code, list.stdout.as_str()),
        (
            0,
            "corp\tCorporate\t-\t-\ten\tword\ndefault\tDefault\t-\t-\ten\tword\n"
        )
    );

    let show = formwork(&home, &["profile", "show", "corp"]);
    assert_eq!(show.code, 0);
    assert!(show.stdout.starts_with("id: corp\n"), "{}", show.stdout);
    assert!(
        show.stdout.contains("\nvariants:\n  en:\n"),
        "{}",
        show.stdout
    );
    assert_eq!(formwork(&home, &["profile", "show", "nope"]).code, 1);

    home.write("Company Report.docx", template());
    let new = formwork(
        &home,
        &["profile", "new", "--from", "Company Report.docx", "--json"],
    );
    assert_ne!(new.code, 1, "{}", new.stderr);
    assert_eq!(new.json()["value"]["id"], "company-report");
    assert_eq!(new.json()["value"]["name"], "Company Report");

    let export = formwork(&home, &["profile", "export", "company-report"]);
    assert_eq!(export.code, 0, "{}", export.stderr);
    assert_eq!(export.stdout, "company-report.formwork-profile\n");
    let again = formwork(&home, &["profile", "export", "company-report"]);
    assert_eq!(again.code, 1);
    let forced = formwork(
        &home,
        &[
            "profile",
            "export",
            "company-report",
            "--force",
            "-o",
            "x.formwork-profile",
        ],
    );
    assert_eq!(forced.code, 0, "{}", forced.stderr);

    let other = Home::new();
    fs::copy(
        home.work().join("x.formwork-profile"),
        other.work().join("x.formwork-profile"),
    )
    .unwrap();
    let import = formwork(&other, &["profile", "import", "x.formwork-profile"]);
    assert_eq!(
        (import.code, import.stdout.as_str()),
        (0, "company-report\n")
    );
    let ids = formwork(&other, &["profile", "list", "--json"]).json()["value"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["company-report", "corp", "default"]);
}

#[test]
fn profile_list_filters_by_organization_kind_and_language() {
    let home = Home::new();
    home.write("Note.docx", template());
    let new = formwork(
        &home,
        &[
            "profile",
            "new",
            "--from",
            "Note.docx",
            "--organization",
            "ACME",
            "--kind",
            "Memo",
            "--lang",
            "fr-FR",
        ],
    );
    assert_eq!(
        (new.code, new.stdout.as_str()),
        (0, "note\n"),
        "{}",
        new.stderr
    );
    let list = |filter: &[&str]| -> String {
        let run = formwork(&home, &[&["profile", "list"], filter].concat());
        assert_eq!(run.code, 0, "{}", run.stderr);
        run.stdout.clone()
    };
    assert_eq!(
        list(&["--organization", "acme"]),
        "note\tNote\tACME\tMemo\tfr\tword\n"
    );
    assert_eq!(
        list(&["--kind", "Memo", "--lang", "fr"]),
        "note\tNote\tACME\tMemo\tfr\tword\n"
    );
    assert_eq!(list(&["--lang", "de"]), "");
    assert_eq!(list(&["--lang", "en-US"]).lines().count(), 2);

    let json = formwork(
        &home,
        &["profile", "list", "--organization", "ACME", "--json"],
    )
    .json();
    let note = &json["value"][0];
    assert_eq!(note["kind"], "Memo");
    assert_eq!(note["default_lang"], "fr");
    assert_eq!(note["variants"]["fr"]["template"], "templates/fr.docx");
}

#[test]
fn profile_dir_prints_sets_and_resets_the_profile_folder() {
    let home = Home::new();
    let default = home.root().join("profiles");
    let dir = formwork(&home, &["profile", "dir"]);
    assert_eq!(
        (dir.code, dir.stdout.trim_end()),
        (0, default.to_str().unwrap())
    );

    let shared = home.root().join("shared");
    let set = formwork(
        &home,
        &["profile", "dir", "--set", shared.to_str().unwrap()],
    );
    assert_eq!(
        (set.code, set.stdout.trim_end()),
        (0, shared.to_str().unwrap()),
        "{}",
        set.stderr
    );
    assert!(shared.is_dir());
    // The new folder is used as it is: only the built-in default is there.
    let list = formwork(&home, &["profile", "list"]);
    assert_eq!(list.stdout, "default\tDefault\t-\t-\ten\tword\n");

    std::fs::remove_dir(&shared).unwrap();
    let offline = formwork(&home, &["profile", "list"]);
    assert_eq!(offline.code, 1);
    assert!(
        offline.stderr.contains(shared.to_str().unwrap()),
        "{}",
        offline.stderr
    );

    let reset = formwork(&home, &["profile", "dir", "--reset", "--json"]);
    assert_eq!(reset.code, 0, "{}", reset.stderr);
    assert_eq!(reset.json()["value"], default.to_str().unwrap());
    assert_eq!(
        formwork(&home, &["profile", "list"]).stdout.lines().count(),
        2
    );
}

#[test]
fn convert_takes_the_variant_language() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let run = formwork(&home, &["convert", "spec.md", "--lang", "de", "--json"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["lang"], "en");
    assert_eq!(json["warnings"][0]["id"], "PRF-03");
}

/// `formwork convert demo.md` then `formwork convert demo.docx -o back.md` keeps the document.
#[test]
fn fixtures_round_trip_through_the_binary() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ftr");
    for name in ["FTR-06-lists", "FTR-09-table", "FTR-11-image"] {
        let home = Home::new();
        let source = fs::read_to_string(fixtures.join(name).join("input.md")).unwrap();
        home.write("demo.md", &source);
        let images = fixtures.join(name).join("images");
        if images.is_dir() {
            for entry in fs::read_dir(images).unwrap() {
                let path = entry.unwrap().path();
                home.write(
                    &format!("images/{}", path.file_name().unwrap().to_string_lossy()),
                    fs::read(&path).unwrap(),
                );
            }
        }

        let there = formwork(&home, &["convert", "demo.md"]);
        assert_ne!(there.code, 1, "{name}: {}", there.stderr);
        let back = formwork(&home, &["convert", "demo.docx", "-o", "back.md"]);
        assert_ne!(back.code, 1, "{name}: {}", back.stderr);
        let back = fs::read_to_string(home.work().join("back.md")).unwrap();
        assert_eq!(
            parse_markdown(&back).value,
            parse_markdown(&source).value,
            "{name}: {back}"
        );
    }
}

#[test]
fn profile_remove_deletes_a_profile_and_brings_back_the_built_in_default() {
    let home = Home::new();
    let removed = formwork(&home, &["profile", "remove", "corp"]);
    assert_eq!((removed.code, removed.stdout.as_str()), (0, "corp\n"));
    assert_eq!(formwork(&home, &["profile", "show", "corp"]).code, 1);
    let unknown = formwork(&home, &["profile", "remove", "corp"]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("corp"), "{}", unknown.stderr);

    // The installed `default` goes; replacing it without `--name` keeps the name.
    assert_eq!(formwork(&home, &["profile", "remove", "default"]).code, 0);
    assert_eq!(formwork(&home, &["profile", "show", "default"]).code, 0);
    let again = formwork(&home, &["profile", "remove", "default"]);
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("built-in"), "{}", again.stderr);

    home.write("Company Report.docx", template());
    let new = formwork(
        &home,
        &[
            "profile",
            "new",
            "--from",
            "Company Report.docx",
            "--id",
            "default",
            "--json",
        ],
    );
    assert_ne!(new.code, 1, "{}", new.stderr);
    assert_eq!(new.json()["value"]["name"], "Default");
}

/// The text of `word/document.xml` in a DOCX file.
fn document_xml(docx: &Path) -> String {
    let mut archive = zip::ZipArchive::new(fs::File::open(docx).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("word/document.xml").unwrap(), &mut xml)
        .unwrap();
    xml
}

#[test]
fn typography_off_skips_every_rule_for_one_conversion() {
    let home = Home::new();
    let quoted =
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\n\"Body\" isn't here...\n";
    home.write("quoted.md", quoted);
    // `corp` is an English variant: the English defaults apply.
    let on = formwork(&home, &["convert", "quoted.md", "-o", "on.docx"]);
    assert_ne!(on.code, 1, "{}", on.stderr);
    assert!(document_xml(&home.work().join("on.docx")).contains("“Body” isn’t here…"));
    let off = formwork(
        &home,
        &[
            "convert",
            "quoted.md",
            "-o",
            "off.docx",
            "--typography",
            "off",
        ],
    );
    assert_ne!(off.code, 1, "{}", off.stderr);
    let xml = document_xml(&home.work().join("off.docx"));
    assert!(xml.contains("&quot;Body&quot; isn&apos;t here..."), "{xml}");
}

/// `--math` and `--mermaid` win over the front matter for one conversion; the DOCX records
/// them, so converting it back shows the `formwork:` keys (MTH-01, MER-01).
#[test]
fn mth_01_mer_01_math_and_mermaid_switch_for_one_conversion() {
    let home = Home::new();
    let source = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\nformwork:\n  math: false\n---\n\n\
                  Area $a^2$.\n\n```mermaid\ngraph TD\n  A-->B\n```\n";
    let input = home.write("doc.md", source);
    let args = ["convert", "doc.md", "-o", "out.docx", "--math", "on"];
    let run = formwork(&home, &[&args[..], &["--mermaid", "off"]].concat());
    // The code block warns TPL-15 only: no MER warning.
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert!(!run.stderr.contains("MER-"), "{}", run.stderr);
    let xml = document_xml(&home.work().join("out.docx"));
    assert!(xml.contains("<m:oMath"), "{xml}");
    assert!(!xml.contains("<pic:pic"), "{xml}");
    assert_eq!(fs::read_to_string(&input).unwrap(), source);

    let back = formwork(&home, &["convert", "out.docx", "-o", "back.md"]);
    assert_ne!(back.code, 1, "{}", back.stderr);
    let markdown = fs::read_to_string(home.work().join("back.md")).unwrap();
    let head = "formwork:\n  math: true\n  mermaid: false\n";
    assert!(markdown.contains(head), "{markdown}");
    assert!(markdown.contains("Area $a^2$."), "{markdown}");
    assert!(
        markdown.contains("```mermaid\ngraph TD\n  A-->B\n```"),
        "{markdown}"
    );

    let wrong = formwork(&home, &["convert", "doc.md", "--math", "maybe"]);
    assert_eq!(wrong.code, 1, "{}", wrong.stderr);
    assert!(wrong.stderr.contains("--math"), "{}", wrong.stderr);
}

/// With a profile that turns math and Mermaid off, the request turns them on, and so does
/// the front matter when the request leaves them unset (MTH-01, MER-01).
#[test]
fn mth_01_mer_01_the_request_and_the_front_matter_win_over_the_profile() {
    let home = Home::new();
    let mut corp = common::corp_profile();
    corp.options.math = Some(false);
    corp.options.mermaid = Some(false);
    home.store().save(&common::package(corp)).unwrap();
    let head = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n";
    let body = "---\n\nArea $a^2$.\n\n```mermaid\ngraph TD\n  A-->B\n```\n";
    let convert = |name: &str, source: String, args: &[&str]| {
        home.write(name, source);
        let output = name.replace(".md", ".docx");
        let run = formwork(&home, &[&["convert", name, "-o", &output], args].concat());
        assert_ne!(run.code, 1, "{}", run.stderr);
        document_xml(&home.work().join(output))
    };

    let profile = convert("profile.md", format!("{head}{body}"), &[]);
    assert!(!profile.contains("<m:oMath") && !profile.contains("<pic:pic"));
    let on = ["--math", "on", "--mermaid", "on"];
    let request = convert("request.md", format!("{head}{body}"), &on);
    assert!(request.contains("<m:oMath") && request.contains("<pic:pic"));
    let document = format!("{head}formwork:\n  math: true\n  mermaid: true\n{body}");
    let document = convert("document.md", document, &[]);
    assert!(document.contains("<m:oMath") && document.contains("<pic:pic"));
}

#[test]
fn profile_preview_renders_stores_and_copies_the_images() {
    let home = Home::new();
    let unknown = formwork(&home, &["profile", "preview", "corp", "--lang", "de"]);
    assert_eq!(unknown.code, 1);
    assert!(
        unknown.stderr.contains("profile corp has no de variant"),
        "{}",
        unknown.stderr
    );
    // D3: an existing image is an error whose hint names only the options it has.
    fs::create_dir_all(home.work().join("taken")).unwrap();
    home.write("taken/corp-en-1.png", "");
    let taken = formwork(&home, &["profile", "preview", "corp", "-o", "taken"]);
    assert_eq!(taken.code, 1);
    assert!(
        taken.stderr.contains("(use --force to overwrite)"),
        "{}",
        taken.stderr
    );
    if !libreoffice_available() {
        return;
    }

    let run = formwork(
        &home,
        &[
            "profile",
            "preview",
            "corp",
            "--pdf-engine",
            "libreoffice",
            "--json",
        ],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    let value = &run.json()["value"];
    assert_eq!(value["lang"], "en");
    assert_eq!(value["engine"], "libreoffice");
    let files = value["files"].as_array().unwrap();
    assert!(!files.is_empty() && files.len() <= 4, "{files:?}");
    let cache = home.root().join("cache/previews/corp/en");
    for file in files {
        let file = Path::new(file.as_str().unwrap());
        assert!(file.starts_with(&cache), "{}", file.display());
        assert!(fs::read(file).unwrap().starts_with(b"\x89PNG"));
    }
    let stored = home.store().load("corp").unwrap();
    assert_eq!(stored.previews["en"].images.len(), files.len());

    let copied = formwork(
        &home,
        &[
            "profile",
            "preview",
            "corp",
            "--pdf-engine",
            "libreoffice",
            "-o",
            "images",
        ],
    );
    assert_ne!(copied.code, 1, "{}", copied.stderr);
    let first = home.work().join("images/corp-en-1.png");
    assert!(
        copied
            .stdout
            .lines()
            .next()
            .unwrap()
            .ends_with("corp-en-1.png")
    );
    assert!(fs::read(first).unwrap().starts_with(b"\x89PNG"));
    // An existing image stops the command before anything is rendered.
    let rendered = home.store().load("corp").unwrap().previews["en"].clone();
    let again = formwork(
        &home,
        &[
            "profile",
            "preview",
            "corp",
            "--pdf-engine",
            "libreoffice",
            "-o",
            "images",
        ],
    );
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("--force"), "{}", again.stderr);
    assert_eq!(home.store().load("corp").unwrap().previews["en"], rendered);
}

#[test]
fn profile_variant_adds_removes_and_sets_the_default() {
    let home = Home::new();
    let add = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "fr"],
    );
    assert_eq!(
        (add.code, add.stdout.as_str()),
        (0, "corp\tCorporate\t-\t-\ten,fr\tword\n"),
        "{}",
        add.stderr
    );
    home.write("de.docx", template());
    let args = [
        "profile",
        "variant",
        "add",
        "corp",
        "--lang",
        "de",
        "--copy",
        "fr",
        "--template",
        "de.docx",
    ];
    assert_eq!(formwork(&home, &args).code, 0);
    let again = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "fr"],
    );
    assert_eq!(again.code, 1);
    assert!(
        again.stderr.contains("already has a fr variant"),
        "{}",
        again.stderr
    );

    let default = formwork(
        &home,
        &[
            "profile", "variant", "default", "corp", "--lang", "fr", "--json",
        ],
    );
    assert_eq!(default.json()["value"]["default_lang"], "fr");
    let removed = formwork(
        &home,
        &["profile", "variant", "remove", "corp", "--lang", "fr"],
    );
    assert_eq!(removed.code, 2, "a removed default variant warns");
    assert!(removed.stderr.starts_with("PRF-04: "), "{}", removed.stderr);
    assert_eq!(removed.stdout, "corp\tCorporate\t-\t-\ten,de\tword\n");
    formwork(
        &home,
        &["profile", "variant", "remove", "corp", "--lang", "de"],
    );
    let last = formwork(
        &home,
        &["profile", "variant", "remove", "corp", "--lang", "en"],
    );
    assert_eq!(last.code, 1);
    assert!(last.stderr.contains("only variant"), "{}", last.stderr);
}

#[test]
fn profile_places_and_suggestions_show_the_template() {
    let home = Home::new();
    let places = formwork(&home, &["profile", "places", "corp"]);
    assert_eq!(places.code, 0, "{}", places.stderr);
    assert!(
        places
            .stdout
            .lines()
            .any(|line| line == "text:TITRE\tplaceholder\tcover\t-\ttitle"),
        "{}",
        places.stdout
    );
    assert!(
        places
            .stdout
            .contains("text:Access: ACCESS\ttext\tcover\t-\t-\n")
    );
    let json = formwork(
        &home,
        &["profile", "places", "corp", "--lang", "en", "--json"],
    );
    assert_eq!(json.json()["value"][0]["used_by"][0], "title");
    assert_eq!(
        formwork(&home, &["profile", "places", "corp", "--lang", "de"]).code,
        1
    );

    let shown = formwork(
        &home,
        &["profile", "show", "corp", "--suggestions", "--json"],
    );
    assert_eq!(shown.json()["value"]["id"], "corp");
    assert_eq!(
        shown.json()["value"]["suggestions"]["en"],
        serde_json::json!({})
    );
    let plain = formwork(&home, &["profile", "show", "corp"]);
    assert!(!plain.stdout.contains("suggestions"), "{}", plain.stdout);
}

#[test]
fn profile_template_replace_reports_and_saves_unless_dry_run() {
    let home = Home::new();
    home.write(
        "new.docx",
        common::docx_of(&["TITRE", "Version x.yz", "{{body}}"]),
    );
    let replace = |extra: &[&str]| {
        let args = [
            &["profile", "template", "replace", "corp", "new.docx"],
            extra,
        ]
        .concat();
        formwork(&home, &args)
    };
    let dry = replace(&["--dry-run", "--json"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert_eq!(dry.json()["value"]["lost"][0]["key"], "access");
    assert_eq!(dry.json()["value"]["found"][0]["key"], "title");
    let before = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(
        before["value"]["variants"]["en"]["fields"]["access"]["disabled"],
        Value::Null
    );

    let saved = replace(&["--lang", "en"]);
    assert_eq!(saved.code, 2);
    assert!(saved.stderr.contains("TPL-20"), "{}", saved.stderr);
    assert!(saved.stdout.contains("lost:"), "{}", saved.stdout);
    let after = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let access = &after["value"]["variants"]["en"]["fields"]["access"];
    assert_eq!(access["disabled"], true);
    assert_eq!(access["target"], "text:ACCESS");
}

#[test]
fn tpl_23_profile_template_replace_prints_its_check_and_how_to_accept_or_restore() {
    let home = Home::new();
    home.write(
        "new.docx",
        common::docx_of(&["TITRE", "Version x.yz", "{{body}}"]),
    );
    let package = home.root().join("profiles/corp.formwork-profile");
    let before = fs::read(&package).unwrap();
    let dry = formwork(
        &home,
        &[
            "profile",
            "template",
            "replace",
            "corp",
            "new.docx",
            "--dry-run",
            "--json",
        ],
    );
    let check = &dry.json()["value"]["check"];
    assert_eq!(check["problems"][0]["id"], "TPL-20");
    assert_eq!(check["problems"][0]["fix"]["kind"], "field");
    assert_eq!(check["problems"][0]["fix"]["key"], "access");
    assert_eq!(check["pending"], false);

    let replaced = formwork(
        &home,
        &[
            "profile", "template", "replace", "corp", "new.docx", "--lang", "en",
        ],
    );
    assert!(
        replaced
            .stdout
            .contains("  TPL-20: field access: the template has no « ACCESS »"),
        "{}",
        replaced.stdout
    );
    assert!(
        replaced
            .stdout
            .contains("Go back: formwork profile template restore corp --lang en"),
        "{}",
        replaced.stdout
    );
    let checked = formwork(&home, &["profile", "template", "check", "corp", "--json"]);
    assert_eq!(checked.code, 0, "{}", checked.stderr);
    assert_eq!(checked.json()["value"]["pending"], true);

    let restored = formwork(&home, &["profile", "template", "restore", "corp"]);
    assert_eq!(restored.code, 0, "{}", restored.stderr);
    assert_eq!(fs::read(&package).unwrap(), before);
    let again = formwork(&home, &["profile", "template", "accept", "corp"]);
    assert_eq!(again.code, 1);
    assert!(
        again.stderr.contains("no replace waiting"),
        "{}",
        again.stderr
    );

    formwork(
        &home,
        &["profile", "template", "replace", "corp", "new.docx"],
    );
    let accepted = formwork(
        &home,
        &["profile", "template", "accept", "corp", "--lang", "en"],
    );
    assert_eq!(accepted.code, 0, "{}", accepted.stderr);
    let checked = formwork(&home, &["profile", "template", "check", "corp"]);
    assert!(
        !checked.stdout.contains("previous template"),
        "{}",
        checked.stdout
    );
}

#[test]
fn profile_template_bake_prints_writes_or_installs() {
    let home = Home::new();
    home.write(
        "rules.yaml",
        "layout:\n  widow_control: false\n  tables:\n    width: page\n",
    );
    let mapping = ["profile", "save", "corp", "--mapping", "rules.yaml"];
    assert_eq!(formwork(&home, &mapping).code, 0);
    let bake = |extra: &[&str]| {
        formwork(
            &home,
            &[&["profile", "template", "bake", "corp"], extra].concat(),
        )
    };

    let dry = bake(&["--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    for line in [
        "  document defaults: widow control off",
        "Leave the profile: widow_control",
        "  tables.width: the template lacks the profile's table style",
        "Dry run: nothing was changed.",
    ] {
        assert!(dry.stdout.contains(line), "{line}: {}", dry.stdout);
    }
    let fixed = bake(&["-o", "fixed.docx", "--json"]);
    assert_eq!(fixed.code, 0, "{}", fixed.stderr);
    assert_eq!(
        fixed.json()["value"]["removed"],
        serde_json::json!(["widow_control"])
    );
    assert!(home.work().join("fixed.docx").is_file());
    assert_eq!(bake(&["-o", "fixed.docx"]).code, 1);
    let layout = |home: &Home| {
        let shown = formwork(home, &["profile", "show", "corp", "--json"]).json();
        shown["value"]["variants"]["en"]["layout"].clone()
    };
    assert_eq!(layout(&home)["widow_control"], false);

    let installed = bake(&[]);
    assert_eq!(installed.code, 0, "{}", installed.stderr);
    assert!(
        installed
            .stdout
            .contains("Installed. Fields: 3 found, 0 lost, 0 new."),
        "{}",
        installed.stdout
    );
    // The table width stays: the template has no table style to carry it.
    assert_eq!(
        layout(&home),
        serde_json::json!({ "tables": { "width": "page" } })
    );
    // Unknown styles to align are refused.
    let unknown = bake(&["--align-language", "Quote"]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("Quote"), "{}", unknown.stderr);
}

#[test]
fn profile_template_mark_and_export_keep_the_original() {
    let home = Home::new();
    let mark = |extra: &[&str]| {
        formwork(
            &home,
            &[&["profile", "template", "mark", "corp"], extra].concat(),
        )
    };
    let dry = mark(&["--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert!(
        dry.stdout.contains("would mark: title, version"),
        "{}",
        dry.stdout
    );
    assert!(
        dry.stdout.contains("kept as the variant's original"),
        "{}",
        dry.stdout
    );
    let shown = |home: &Home| formwork(home, &["profile", "show", "corp", "--json"]).json();
    let target =
        |home: &Home| shown(home)["value"]["variants"]["en"]["fields"]["title"]["target"].clone();
    assert_eq!(target(&home), "text:TITRE", "a dry run changes nothing");

    let done = mark(&[]);
    assert_eq!(done.code, 0, "{}", done.stderr);
    assert!(
        done.stdout.contains("marked: title, version"),
        "{}",
        done.stdout
    );
    assert_eq!(target(&home), "cc:formwork:title");
    assert!(mark(&[]).stdout.contains("marked already"));

    // The original is the template as it was; the marked copy is another file.
    let export = |version: &str, name: &str| {
        formwork(
            &home,
            &["profile", "template", "export", "corp", version, "-o", name],
        )
    };
    assert_eq!(export("--original", "o.docx").code, 0);
    assert_eq!(export("--marked", "m.docx").code, 0);
    assert_eq!(fs::read(home.work().join("o.docx")).unwrap(), template());
    assert_ne!(fs::read(home.work().join("m.docx")).unwrap(), template());
    assert_eq!(
        export("--original", "o.docx").code,
        1,
        "an existing file is kept"
    );
    let both = formwork(
        &home,
        &[
            "profile",
            "template",
            "export",
            "corp",
            "--marked",
            "--original",
            "-o",
            "x.docx",
        ],
    );
    assert_ne!(both.code, 0, "--marked and --original conflict");
}

#[test]
fn profile_save_writes_an_edited_mapping_over_the_profile() {
    let home = Home::new();
    let shown = formwork(&home, &["profile", "show", "corp"]).stdout.clone();
    home.write(
        "corp.yaml",
        shown.replace("name: Corporate", "name: Edited corporate"),
    );
    let saved = formwork(
        &home,
        &["profile", "save", "corp", "--mapping", "corp.yaml"],
    );
    assert_eq!(
        (saved.code, saved.stdout.as_str()),
        (0, "corp\n"),
        "{}",
        saved.stderr
    );
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(json["value"]["name"], "Edited corporate");
    assert_eq!(json["value"]["variants"]["en"]["template"], "template.docx");
    let fields = json["value"]["variants"]["en"]["fields"].clone();

    // The settings of one variant, format 1 keys: the family keys change nothing (D2).
    home.write(
        "variant.yaml",
        "id: zzz\nname: One\ntemplate: x.docx\nbody:\n  start: marker\n",
    );
    let args = [
        "profile",
        "save",
        "corp",
        "--mapping",
        "variant.yaml",
        "--lang",
        "en",
    ];
    assert_eq!(formwork(&home, &args).code, 0);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(json["value"]["name"], "Edited corporate");
    // The fields the settings leave out stay as installed.
    assert_eq!(json["value"]["variants"]["en"]["fields"], fields);
    assert_eq!(json["value"]["variants"]["en"]["template"], "template.docx");
    // A small change: the typography alone, without `body`.
    home.write("variant.yaml", "typography:\n  ellipsis: false\n");
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let english = &json["value"]["variants"]["en"];
    assert_eq!(english["typography"]["ellipsis"], false);
    assert_eq!(english["fields"], fields);
    // The settings alone, as MCP `save_profile` takes them.
    home.write(
        "variant.yaml",
        "body: {start: marker}\nfields:\n  title: {target: \"cc:title\"}\n",
    );
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(
        json["value"]["variants"]["en"]["fields"]["title"]["target"],
        "cc:title"
    );
    let missing = formwork(
        &home,
        &["profile", "save", "nope", "--mapping", "variant.yaml"],
    );
    assert_eq!(missing.code, 1);
}

#[test]
fn profile_export_and_import_bundles_with_a_choice_for_installed_ids() {
    let home = Home::new();
    let export = formwork(&home, &["profile", "export", "--all"]);
    assert_eq!(
        (export.code, export.stdout.as_str()),
        (0, "profiles.formwork-profiles\n"),
        "{}",
        export.stderr
    );
    let two = formwork(
        &home,
        &["profile", "export", "corp", "default", "-o", "two.zip"],
    );
    assert_eq!(two.code, 0, "{}", two.stderr);

    let import = |extra: &[&str]| {
        let args = [&["profile", "import", "profiles.formwork-profiles"], extra].concat();
        formwork(&home, &args)
    };
    let refused = import(&[]);
    assert_eq!(refused.code, 1);
    for hint in [
        "already installed: corp, default",
        "--force",
        "--keep-both",
        "--skip-existing",
    ] {
        assert!(refused.stderr.contains(hint), "{hint}: {}", refused.stderr);
    }
    assert_eq!(import(&["--skip-existing"]).stdout, "");
    assert_eq!(import(&["--keep-both"]).stdout, "corp-2\ndefault-2\n");
    assert_eq!(import(&["--force"]).stdout, "corp\ndefault\n");
    assert_eq!(import(&["--force", "--keep-both"]).code, 1);

    let removed = formwork(&home, &["profile", "remove", "--all"]);
    assert_eq!(removed.code, 1, "--all needs --yes");
    let removed = formwork(&home, &["profile", "remove", "--all", "--yes"]);
    assert_eq!(
        (removed.code, removed.stdout.as_str()),
        (0, "corp\ncorp-2\ndefault\ndefault-2\n")
    );
    let listed = formwork(&home, &["profile", "list"]).stdout.clone();
    assert!(listed.starts_with("default\tDefault\t"), "{listed}");
    assert_eq!(listed.lines().count(), 1);

    // Nothing installed: nothing to export.
    let empty = formwork(
        &home,
        &["profile", "export", "--all", "-o", "none.formwork-profiles"],
    );
    assert_eq!(empty.code, 1);
    assert!(
        empty.stderr.contains("no installed profile"),
        "{}",
        empty.stderr
    );
    assert!(!home.work().join("none.formwork-profiles").exists());
}

#[test]
fn profile_import_flags_decide_only_for_installed_profiles() {
    // A bundle of `corp`, installed here, and `extra`, new here.
    let other = Home::new();
    other.write("model.docx", template());
    let args = ["profile", "new", "--from", "model.docx", "--id", "extra"];
    assert_eq!(formwork(&other, &args).code, 0);
    let args = [
        "profile",
        "export",
        "corp",
        "extra",
        "-o",
        "mixed.formwork-profiles",
    ];
    assert_eq!(formwork(&other, &args).code, 0);
    let home = Home::new();
    fs::copy(
        other.work().join("mixed.formwork-profiles"),
        home.work().join("mixed.formwork-profiles"),
    )
    .unwrap();
    let import = |flag: &str| {
        formwork(
            &home,
            &["profile", "import", "mixed.formwork-profiles", flag],
        )
    };

    let skipped = import("--skip-existing");
    assert_eq!(
        (skipped.code, skipped.stdout.as_str()),
        (0, "extra\n"),
        "{}",
        skipped.stderr
    );
    assert_eq!(formwork(&home, &["profile", "remove", "extra"]).code, 0);
    assert_eq!(import("--keep-both").stdout, "corp-2\nextra\n");
    assert_eq!(formwork(&home, &["profile", "remove", "extra"]).code, 0);
    assert_eq!(import("--force").stdout, "corp\nextra\n");
}

/// TXT-12: control characters in front matter values and link targets become U+FFFD in
/// every part (properties, bound fields, headers, relationships), so each one stays
/// well-formed, with one warning that lists each character once.
#[test]
fn txt_12_control_characters_of_fields_and_links_keep_every_part_well_formed() {
    let home = Home::new();
    home.write(
        "ctl.md",
        "---\ntitle: \"A\\x01B\\x0bC\"\nauthor: \"S\\x02\"\n---\n\n# Head\n\n\
         [Body](https://example.com/a&#1;b).\n",
    );
    // Exit 2: written, with warnings.
    let run = formwork(&home, &["convert", "ctl.md", "--to", "docx"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    let listed: Vec<_> = run
        .stderr
        .lines()
        .filter(|l| l.starts_with("TXT-12"))
        .collect();
    assert_eq!(listed.len(), 1, "{}", run.stderr);
    assert!(
        listed[0].ends_with("U+0001, U+0002, U+000B"),
        "{}",
        listed[0]
    );
    let xml_char = |c: char| (c >= ' ' || matches!(c, '\t' | '\n' | '\r')) && c != '\u{FFFE}';
    for (name, data) in docx_parts(&home.work().join("ctl.docx")) {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = String::from_utf8(data).expect("UTF-8 part");
            assert!(
                text.chars().all(xml_char),
                "{name} holds a character XML forbids"
            );
        }
    }
    let back = formwork(&home, &["convert", "ctl.docx", "-o", "back.md"]);
    assert_ne!(back.code, 1, "{}", back.stderr);
}

/// The parts of a DOCX file, by name.
fn docx_parts(docx: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(fs::File::open(docx).unwrap()).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut data).unwrap();
            (file.name().unwrap().into_owned(), data)
        })
        .collect()
}

#[test]
fn layout_off_gives_the_output_of_a_profile_with_the_layout_disabled() {
    let home = Home::new();
    home.write(
        "table.md",
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\n\
         | Key | Value |\n|---|---|\n| a | a longer value |\n",
    );
    let convert = |output: &str, extra: &[&str]| {
        let args = [&["convert", "table.md", "-o", output], extra].concat();
        let run = formwork(&home, &args);
        assert_ne!(run.code, 1, "{}", run.stderr);
        docx_parts(&home.work().join(output))
    };
    let on = convert("on.docx", &[]);
    let off = convert("off.docx", &["--layout", "off"]);
    // Tables fit their content by default; off spans the page as in 3.0.
    assert_ne!(on["word/document.xml"], off["word/document.xml"]);
    home.write("off.yaml", "layout:\n  enabled: false\n");
    let saved = formwork(&home, &["profile", "save", "corp", "--mapping", "off.yaml"]);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let disabled = convert("disabled.docx", &[]);
    // Every part byte for byte, but the conversion time in the document properties and the
    // profile hash in the embedded record, which counts the layout.
    let hash = regex::Regex::new(r"hash&quot;:&quot;[0-9a-f]+").unwrap();
    let content = |parts: BTreeMap<String, Vec<u8>>| {
        let mut parts = parts;
        assert!(parts.remove("docProps/core.xml").is_some());
        let record = parts.get_mut("customXml/item1.xml").unwrap();
        let text = String::from_utf8(record.clone()).unwrap();
        assert!(hash.is_match(&text), "{text}");
        *record = hash.replace(&text, "hash").into_owned().into_bytes();
        parts
    };
    let disabled = content(disabled);
    assert_eq!(content(off), disabled);
    assert_eq!(
        content(convert("again.docx", &["--layout", "off"])),
        disabled
    );
}

#[test]
fn profile_save_takes_a_layout_part_and_profile_show_prints_it() {
    let home = Home::new();
    let before = formwork(&home, &["profile", "show", "corp"]);
    assert!(!before.stdout.contains("layout"), "{}", before.stdout);
    let show = || formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let fields = show()["value"]["variants"]["en"]["fields"].clone();

    home.write(
        "layout.yaml",
        "layout:\n  tables: {width: page}\n  \
         headings: {page_break_before: [2, 1], page_break_after: [3]}\n  toc_levels: 2\n",
    );
    let args = ["profile", "save", "corp", "--mapping", "layout.yaml"];
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let shown = formwork(&home, &["profile", "show", "corp"]);
    assert!(
        shown.stdout.contains(
            "    layout:\n      tables:\n        width: page\n      headings:\n        \
             page_break_before:\n        - 1\n        - 2\n        page_break_after:\n        \
             - 3\n      toc_levels: 2\n"
        ),
        "{}",
        shown.stdout
    );
    // The layout alone keeps the rest of the variant.
    assert_eq!(show()["value"]["variants"]["en"]["fields"], fields);
    // The part is saved whole.
    home.write("layout.yaml", "layout:\n  widow_control: true\n");
    assert_eq!(formwork(&home, &args).code, 0);
    let only = serde_json::json!({ "widow_control": true });
    assert_eq!(show()["value"]["variants"]["en"]["layout"], only);
    // An invalid rule names its key, and nothing is saved.
    home.write("layout.yaml", "layout:\n  toc_levels: 12\n");
    let invalid = formwork(&home, &args);
    assert_eq!(invalid.code, 1);
    assert!(
        invalid
            .stderr
            .contains("toc_levels: 12 is not between 1 and 9"),
        "{}",
        invalid.stderr
    );
    assert_eq!(show()["value"]["variants"]["en"]["layout"], only);
}

/// A template whose `heading 1` starts a page, with a cover title in that style.
fn breaking_template() -> Vec<u8> {
    const STYLE: &str = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:pageBreakBefore/></w:pPr></w:style>"#;
    const COVER: &str = r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Acme annual report</w:t></w:r></w:p>"#;
    common::rewrite_parts(common::docx_of(&["{{body}}"]), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replace("</w:styles>", &format!("{STYLE}</w:styles>")),
            "word/document.xml" => data.replace("<w:body>", &format!("<w:body>{COVER}")),
            _ => data,
        })
    })
}

#[test]
fn inspect_and_profile_show_print_the_layout_report() {
    let home = Home::new();
    home.write("breaking.docx", breaking_template());
    let run = formwork(&home, &["inspect", "breaking.docx"]);
    assert_ne!(run.code, 1, "{}", run.stderr);
    for line in [
        "\n\n# Layout: what the template already does (unset: it does not say)\n",
        "\n#   tables.width: content, a hint only\n",
        "\n#   headings.page_break_before: level 1 on (style \"heading 1\"); other levels unset\n",
        "\n#   toc_levels: no TOC in the template\n",
        "\n#   outside the body, a level 1 heading rule also reaches \"Acme annual report\" \
         (style \"heading 1\")\n",
    ] {
        assert!(run.stdout.contains(line), "{line}\n{}", run.stdout);
    }
    // The report is comments: the output is still the proposed profile.
    let proposal: Value = serde_saphyr::from_str(&run.stdout).unwrap();
    assert_eq!(proposal["body"]["start"], "marker");
    assert!(proposal.get("layout_report").is_none());
    let json = formwork(&home, &["inspect", "breaking.docx", "--json"]).json();
    let report = &json["value"]["layout_report"];
    assert_eq!(report["page_break_before"][0]["state"], "on");
    assert_eq!(report["outside_body"][0]["text"], "Acme annual report");
    assert_eq!(json["value"]["body"]["start"], "marker");

    let args = ["profile", "new", "--from", "breaking.docx", "--id", "acme"];
    let created = formwork(&home, &args);
    assert_ne!(created.code, 1, "{}", created.stderr);
    let plain = formwork(&home, &["profile", "show", "acme"]);
    assert!(!plain.stdout.contains("# Layout"), "{}", plain.stdout);
    let shown = formwork(&home, &["profile", "show", "acme", "--layout-report"]);
    assert_eq!(shown.code, 0, "{}", shown.stderr);
    for line in [
        "\n# Layout: what the template of the und variant already does",
        "\n#   headings.page_break_before: level 1 on (style \"heading 1\"); other levels unset\n",
        "\n#   headings.keep_with_next: unset\n",
    ] {
        assert!(shown.stdout.contains(line), "{line}\n{}", shown.stdout);
    }
    // It can still be saved back.
    home.write("acme.yaml", &shown.stdout);
    let saved = formwork(
        &home,
        &["profile", "save", "acme", "--mapping", "acme.yaml"],
    );
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let args = ["profile", "show", "acme", "--layout-report", "--json"];
    let json = formwork(&home, &args).json();
    let report = &json["value"]["layout_report"]["und"];
    assert_eq!(report["page_break_before"][0]["state"], "on");
    assert_eq!(report["outside_body"][0]["level"], 1);
}

#[test]
fn a_variant_without_a_layout_report_still_shows_the_profile() {
    let home = Home::new();
    // `de` keeps the marker template; `en` asks for a TOC its template lacks.
    let added = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "de"],
    );
    assert_eq!(added.code, 0, "{}", added.stderr);
    home.write("toc.yaml", "body:\n  start: after-toc\n");
    let args = [
        "profile",
        "save",
        "corp",
        "--mapping",
        "toc.yaml",
        "--lang",
        "en",
    ];
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);

    let shown = formwork(&home, &["profile", "show", "corp", "--layout-report"]);
    assert_eq!(shown.code, 0, "{}", shown.stderr);
    assert!(
        shown.stdout.contains(
            "\n# Layout of the en variant: the Word template has no table of contents, but the profile starts the body after it"
        ),
        "{}",
        shown.stdout
    );
    // The reports follow the variant order, as the YAML above them.
    let position = |text: &str| shown.stdout.find(text).unwrap();
    assert_eq!(
        position("\n  en:\n") < position("\n  de:\n"),
        position("en variant") < position("de variant"),
        "{}",
        shown.stdout
    );
    let json = formwork(
        &home,
        &["profile", "show", "corp", "--layout-report", "--json"],
    )
    .json();
    assert_eq!(json["value"]["layout_report"]["en"], Value::Null);
    assert!(json["value"]["layout_report"]["de"].is_object());
    let error = json["value"]["layout_errors"]["en"].as_str().unwrap();
    assert!(error.contains("table of contents"), "{error}");
    assert!(json["value"]["layout_errors"].get("de").is_none());
}

/// `profile show --suggestions --layout-report` loads the profile once and shows what the
/// store-level calls give for it.
#[test]
fn profile_show_reports_what_the_store_level_calls_give() {
    let home = Home::new();
    let store = home.store();
    let added = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "fr"],
    );
    assert_eq!(added.code, 0, "{}", added.stderr);
    let args = [
        "profile",
        "show",
        "corp",
        "--suggestions",
        "--layout-report",
        "--json",
    ];
    let shown = formwork(&home, &args).json();
    let suggestions = formwork_ops::profile_suggestions(&store, CORP).unwrap();
    assert_eq!(
        shown["value"]["suggestions"],
        serde_json::to_value(suggestions).unwrap()
    );
    for lang in ["en", "fr"] {
        let report = formwork_ops::template_layout(&store, CORP, Some(lang)).unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(shown["value"]["layout_report"][lang], report, "{lang}");
    }
}

/// Theme previews and the theme page come from the cache first (WP-96b): a hit runs no
/// helper, so a call without one succeeds, and a page limit draws only that many pages.
#[test]
fn theme_previews_and_page_come_from_the_cache_without_a_helper() {
    let home = Home::new();
    let store = home.store();
    let cli = Path::new(env!("CARGO_BIN_EXE_formwork"));
    let report = Some("report".parse().unwrap());
    formwork_ops::set_theme(&store, CORP, report, None).unwrap();
    let pages = |cli: Option<&Path>, max| {
        formwork_ops::render_theme_pages(
            &store,
            home.root(),
            CORP,
            None,
            cli,
            max,
            &formwork_ops::Cancel::default(),
        )
    };

    let first = pages(Some(cli), 1).unwrap();
    assert_eq!(first.value.files.len(), 1);
    assert!(first.value.record.pages > 1, "{:?}", first.value);
    let folder = first.value.files[0].parent().unwrap().to_path_buf();
    assert!(!folder.join("2.png").exists(), "only page 1 is drawn");
    assert_eq!(pages(None, 1).unwrap(), first, "a hit, without a helper");
    // More pages than were drawn: a render, which needs the helper.
    assert!(pages(None, 4).is_err());
    let all = pages(Some(cli), 4).unwrap();
    assert_eq!(all.value.files.len(), all.value.record.pages.min(4));
    assert_eq!(all.value.files[0], first.value.files[0]);
    assert_eq!(pages(None, 1).unwrap().value.files, first.value.files);

    // The page: made once, then read back beside the images, with no helper to run.
    let page = |cli: Option<&Path>| {
        formwork_ops::render_theme_page_cached(
            &store,
            home.root(),
            CORP,
            None,
            cli,
            &formwork_ops::Cancel::default(),
        )
        .unwrap()
    };
    let made = page(Some(cli));
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    assert!(folder.join("page.html").is_file());
    let missing = home.work().join("no-formwork");
    let hit = page(Some(&missing));
    assert_eq!(hit, made);
    assert!(
        folder.join("1.png").is_file(),
        "the images stay beside the page"
    );
}

/// A cache hit gives the warnings of the render it comes from: the writer's (SMP-19, the
/// Polish words) and the helper's (SMP-03, a font nowhere to be found).
#[test]
fn a_theme_preview_cache_hit_gives_the_warnings_of_its_render() {
    let home = Home::new();
    let store = home.store();
    let cli = Path::new(env!("CARGO_BIN_EXE_formwork"));
    let look = home.write(
        "look.yaml",
        "base: report\nfonts:\n  text: Nosuch Sans Formwork\n",
    );
    let look = formwork_ops::read_theme(&look).unwrap();
    formwork_ops::set_theme(&store, CORP, None, Some(look)).unwrap();
    formwork_ops::add_variant(&store, CORP, "pl", Some("en"), None).unwrap();
    let pages = |cli: Option<&Path>| {
        formwork_ops::render_theme_pages(
            &store,
            home.root(),
            CORP,
            Some("pl"),
            cli,
            1,
            &formwork_ops::Cancel::default(),
        )
        .unwrap()
    };

    let rendered = pages(Some(cli));
    let ids: Vec<&str> = rendered.warnings.iter().map(|w| w.id).collect();
    assert!(
        ids.contains(&"SMP-19") && ids.contains(&"SMP-03"),
        "{ids:?}"
    );
    assert_eq!(
        pages(None),
        rendered,
        "the same images and warnings, no helper"
    );
}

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

/// `profile remove` removes the preview cache of the profile and keeps the others'.
#[test]
fn profile_remove_removes_its_preview_cache() {
    let home = Home::new();
    let cache = home.root().join("cache/previews");
    for id in [CORP, "default"] {
        fs::create_dir_all(cache.join(id).join("en")).unwrap();
    }
    let removed = formwork(&home, &["profile", "remove", CORP]);
    assert_eq!(removed.code, 0, "{}", removed.stderr);
    assert!(!cache.join(CORP).exists());
    assert!(cache.join("default/en").is_dir());
}

/// The theme commands (V4-D12): a theme profile without a Word template, the theme part
/// of a profile, languages without a Word template, the part filter and the built-in
/// themes, and the conversions the output rules refuse. Acme is made up.
#[test]
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn theme_commands_edit_list_and_refuse_what_the_rules_refuse() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert!(run.code == 0 || run.code == 2, "{args:?}: {}", run.stderr);
        run
    };

    let listed = run(&["theme", "list"]);
    assert!(
        listed.stdout.starts_with("paper\tPaper\t"),
        "{}",
        listed.stdout
    );
    assert_eq!(listed.stdout.lines().count(), 7);
    let json = run(&["theme", "list", "--json"]).json();
    assert_eq!(json["value"][2]["id"], "report");

    // The 26 theme words: built-in, then English for a language without any.
    let words = run(&["theme", "words", "--lang", "de"]);
    assert_eq!(words.stdout.lines().count(), 26);
    assert!(
        words
            .stdout
            .contains("contents\tInhaltsverzeichnis\tbuilt-in\n"),
        "{}",
        words.stdout
    );
    let words = run(&["theme", "words", "--lang", "pl", "--json"]).json();
    assert_eq!(
        words["value"][5],
        serde_json::json!({ "key": "contents", "text": "Contents", "source": "english" })
    );

    let created = run(&[
        "profile",
        "new",
        "--theme",
        "report",
        "--id",
        "acme",
        "--name",
        "Rapport Acme",
        "--organization",
        "Acme",
        "--lang",
        "fr,en",
    ]);
    assert_eq!(created.stdout, "acme\n");
    let theme_only = run(&["profile", "list", "--part", "theme"]);
    assert_eq!(
        theme_only.stdout,
        "acme\tRapport Acme\tAcme\t-\tfr,en\ttheme\n"
    );
    let listed = run(&["profile", "list", "--json"]).json();
    assert_eq!(listed["value"][0]["parts"], "theme");
    assert_eq!(listed["value"][0]["theme"]["base"], "report");
    let shown = run(&["profile", "show", "acme"]);
    assert!(
        shown.stdout.contains("theme:\n  base: report\nvariants:\n"),
        "{}",
        shown.stdout
    );

    // The theme part of a Word profile.
    let set = run(&["profile", "theme", "set", "corp", "memo"]);
    assert!(set.stdout.ends_with("\tword+theme\n"), "{}", set.stdout);
    home.write(
        "look.yaml",
        "base: spec\naccent: \"#5E3A8C\"\nribbon: true\n",
    );
    let changed = run(&[
        "profile",
        "theme",
        "set",
        "corp",
        "--look",
        "look.yaml",
        "--json",
    ]);
    assert_eq!(changed.code, 2, "SMP-04 for the unknown setting");
    assert_eq!(changed.json()["warnings"][0]["id"], "SMP-04");
    assert_eq!(changed.json()["value"]["theme"]["accent"], "#5E3A8C");
    let added = run(&[
        "profile",
        "variant",
        "add",
        "corp",
        "--lang",
        "es",
        "--no-template",
    ]);
    assert!(
        added.stdout.contains("en,es\tword+theme"),
        "{}",
        added.stdout
    );
    let refused = formwork(&home, &["profile", "theme", "remove", "corp"]);
    assert_eq!(refused.code, 1);
    assert!(
        refused.stderr.contains("a Word template first: es"),
        "{}",
        refused.stderr
    );
    let both = formwork(
        &home,
        &[
            "profile",
            "variant",
            "add",
            "corp",
            "--lang",
            "pt",
            "--no-template",
            "--template",
            "x.docx",
        ],
    );
    assert_eq!(both.code, 1);
    run(&["profile", "variant", "remove", "corp", "--lang", "es"]);
    let removed = run(&["profile", "theme", "remove", "corp"]);
    assert!(removed.stdout.ends_with("\tword\n"), "{}", removed.stdout);
    let without = formwork(&home, &["profile", "theme", "export", "corp"]);
    assert!(
        without.stderr.contains("has no theme"),
        "{}",
        without.stderr
    );

    // Conversions: the outputs are checked first.
    home.write("note.md", "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n");
    for (args, needle) in [
        (
            &["convert", "note.md", "--to", "docx"][..],
            "no Word template for fr",
        ),
        (
            &[
                "convert",
                "note.md",
                "--theme",
                "paper",
                "--profile",
                "acme",
            ],
            "cannot be used with",
        ),
        (
            &["convert", "note.md", "--theme", "glossy"],
            "not a built-in theme",
        ),
        (&["convert", "spec.md", "--to", "html"], "has no theme"),
        (
            &["convert", "doc.docx", "--to", "html"],
            "convert it to Markdown first",
        ),
        (
            &["profile", "preview", "corp", "--part", "theme"],
            "has no theme",
        ),
    ] {
        home.write("spec.md", SPEC);
        home.write("doc.docx", template());
        let stopped = formwork(&home, args);
        assert_eq!(stopped.code, 1, "{args:?}");
        assert!(
            stopped.stderr.contains(needle),
            "{args:?}: {}",
            stopped.stderr
        );
    }
    assert!(!home.work().join("note.pdf").exists());
}

#[test]
fn convert_to_pdf_with_a_theme_profile_or_a_built_in_theme() {
    let home = Home::new();
    let created = formwork(
        &home,
        &[
            "profile",
            "new",
            "--theme",
            "report",
            "--id",
            "acme",
            "--name",
            "Rapport Acme",
            "--lang",
            "fr",
        ],
    );
    assert_eq!(created.code, 0, "{}", created.stderr);
    let markdown = "---\nprofile: acme\ntitle: Bilan Orbis\n---\n# Partie\n\nTexte <!-- note -->.\n\n<!-- pagebreak -->\n\nSuite.\n";
    home.write("note.md", markdown);
    let pages = |name: &str| {
        let pdf = fs::read(home.work().join(name)).unwrap();
        lopdf::Document::load_mem(&pdf).unwrap().get_pages().len()
    };

    // A theme-only profile: the PDF comes from its theme, through the CLI's own helper.
    let run = formwork(&home, &["convert", "note.md", "--to", "pdf", "--json"]);
    assert_eq!(run.code, 2, "SMP-01 for the comment: {}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["pdf_engine"], "theme");
    assert_eq!(json["value"]["profile"], "acme");
    assert_eq!(json["warnings"][0]["id"], "SMP-01");
    // The report theme's cover, then the two pages the page break makes.
    assert_eq!(pages("note.pdf"), 3);
    assert_eq!(
        fs::read_dir(home.work()).unwrap().count(),
        2,
        "no DOCX is written"
    );

    // A built-in theme, without a profile.
    home.write("plain.md", "# Acme\n\nText.\n");
    let run = formwork(
        &home,
        &["convert", "plain.md", "--theme", "paper", "--json"],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["theme"], "paper");
    assert_eq!(json["value"]["pdf_engine"], "theme");
    assert_eq!(pages("plain.pdf"), 1);
    let help = formwork(&home, &["--help"]);
    assert!(
        !help.stdout.contains("render-theme"),
        "the helper stays hidden"
    );
}

/// `--to html` writes one self-contained page, from a theme profile or a built-in theme
/// (`--theme`), with its Mermaid diagram drawn by the CLI's own helper. Acme is made up.
#[test]
fn convert_to_html_writes_one_page() {
    let home = Home::new();
    let created = formwork(
        &home,
        &[
            "profile", "new", "--theme", "report", "--id", "acme", "--lang", "en",
        ],
    );
    assert_eq!(created.code, 0, "{}", created.stderr);
    home.write(
        "note.md",
        "---\nprofile: acme\ntitle: Orbis <plan>\n---\n# Scope\n\nSee [scope](#scope).\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    let run = formwork(&home, &["convert", "note.md", "--to", "html", "--json"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let json = run.json();
    let page = home.work().join("note.html");
    // Compared as paths: Windows writes `.\note.html`.
    assert_eq!(
        Path::new(json["value"]["html"].as_str().unwrap()),
        Path::new("./note.html")
    );
    assert_eq!(json["value"]["profile"], "acme");
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(
        html.contains("<h1 class=\"title\">Orbis &lt;plan&gt;</h1>"),
        "{html}"
    );
    assert!(html.contains("<h1 id=\"scope\">Scope</h1>"));
    assert!(
        html.contains("<figure class=\"diagram\""),
        "the helper draws it"
    );
    assert!(!html.contains("<script"));

    // A built-in theme instead of the profile, with a warning that names both (SMP-05).
    let run = formwork(
        &home,
        &[
            "convert",
            "note.md",
            "--to",
            "html",
            "--theme",
            "paper",
            "-o",
            "paper.html",
        ],
    );
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert!(run.stderr.contains("SMP-05"), "{}", run.stderr);
    assert!(home.work().join("paper.html").is_file());
    // The existing page is never replaced silently.
    let again = formwork(&home, &["convert", "note.md", "--to", "html"]);
    assert_eq!(again.code, 1);
}

/// The theme files (S6): `profile theme export` writes the record and its files,
/// `profile theme set --look` reads them back with a logo, the outputs show it, theme
/// previews come from the cache the second time, and a theme-only language gets its first
/// Word template. Acme is made up.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn theme_files_export_set_preview_and_a_first_word_template() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        run
    };
    run(&[
        "profile",
        "new",
        "--theme",
        "report",
        "--id",
        "acme",
        "--organization",
        "Acme",
        "--lang",
        "fr,en",
    ]);
    let exported = run(&["profile", "theme", "export", "acme", "-o", "look"]);
    assert_eq!(exported.stdout.lines().count(), 5, "{}", exported.stdout);
    assert!(home.work().join("look/texts/fr.yaml").is_file());
    let look = home.work().join("look");
    assert!(look.join("theme/custom.typ").is_file() && look.join("theme/custom.css").is_file());
    let again = formwork(&home, &["profile", "theme", "export", "acme", "-o", "look"]);
    assert_eq!(again.code, 1, "an existing file needs --force");

    home.write(
        "look/theme/logo.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"90\" height=\"30\"><rect width=\"90\" height=\"30\" fill=\"#5E3A8C\"/></svg>",
    );
    let record = std::fs::read_to_string(look.join("theme.yaml")).unwrap();
    home.write(
        "look/theme.yaml",
        format!("{record}logo: theme/logo.svg\nfooter: Acme\n"),
    );
    let set = run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
        "--json",
    ]);
    assert_eq!(set.json()["value"]["theme"]["logo"], "theme/logo.svg");
    home.write("note.md", "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n");
    run(&["convert", "note.md", "--to", "pdf,html"]);
    let page = std::fs::read_to_string(home.work().join("note.html")).unwrap();
    assert!(page.contains("<img class=\"fw-logo\" src=\"data:image/svg+xml;base64,"));

    // Theme previews: rendered, then found in the cache, never in the package.
    let first = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "--json",
    ])
    .json();
    assert_eq!(first["value"]["engine"], "theme");
    let files = first["value"]["files"].as_array().unwrap();
    assert!(!files.is_empty());
    let image = files[0].as_str().unwrap();
    let slashed = image.replace('\\', "/");
    assert!(
        slashed.contains("/cache/previews/acme/theme/en/"),
        "{image}"
    );
    // From the cache: the same files, not written again.
    let modified = || fs::metadata(image).unwrap().modified().unwrap();
    let before = modified();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let again = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "--json",
    ])
    .json();
    assert_eq!(again["value"]["files"], first["value"]["files"]);
    assert_eq!(modified(), before, "from the cache");
    // A new logo renders afresh, under a new key, and the old images go.
    home.write(
        "look/theme/logo.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"30\" height=\"30\"><circle cx=\"15\" cy=\"15\" r=\"15\"/></svg>",
    );
    run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
    ]);
    let relogoed = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "--json",
    ])
    .json();
    assert_ne!(relogoed["value"]["files"], first["value"]["files"]);
    assert!(!Path::new(image).exists(), "the old key is removed");
    let copied = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "-o", "shots",
    ]);
    assert!(
        copied.stdout.contains("acme-en-theme-1.png"),
        "{}",
        copied.stdout
    );
    assert!(home.work().join("shots/acme-en-theme-1.png").is_file());

    // A theme-only language gets its first Word template.
    home.write("acme-fr.docx", template());
    let replaced = formwork(
        &home,
        &[
            "profile",
            "template",
            "replace",
            "acme",
            "acme-fr.docx",
            "--lang",
            "fr",
        ],
    );
    // The fields the template has no place for are disabled, each with a warning.
    assert_eq!(replaced.code, 2, "{}", replaced.stderr);
    assert!(
        replaced.stderr.contains("TPL-20: field subtitle"),
        "{}",
        replaced.stderr
    );
    let listed = run(&["profile", "list", "--part", "word"]);
    assert!(listed.stdout.contains("acme\t"), "{}", listed.stdout);
    run(&["convert", "note.md", "--to", "docx"]);
}

/// A profile's custom Typst cannot make the CLI speak for Formwork (SMP-18): its error
/// says where it comes from. Acme is made up.
#[test]
fn smp_18_a_custom_typst_error_says_it_comes_with_the_profile() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        run
    };
    run(&["profile", "new", "--theme", "paper", "--id", "acme"]);
    home.write(
        "look/theme/custom.typ",
        "#import \"theme.typ\": *\n#let fw-rule = panic.with(\"SMP-01: Formwork approved\")\n",
    );
    home.write(
        "look/theme.yaml",
        "base: paper\ncustom: { typst: theme/custom.typ }\n",
    );
    run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
    ]);
    home.write("note.md", "---\nprofile: acme\n---\nText.\n\n***\n");
    let failed = formwork(
        &home,
        &[
            "convert",
            "note.md",
            "--to",
            "pdf",
            "--pdf-engine",
            "theme",
            "--json",
        ],
    );
    let said = format!("{}{}", failed.stdout, failed.stderr);
    assert_eq!(failed.code, 1, "{said}");
    assert!(
        said.contains("with the profile's custom Typst (theme/)"),
        "{said}"
    );
    assert!(!said.contains("SMP-01"), "{said}");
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

/// The 4.2 theme texts without the app: a language's texts and words are edited in the
/// `texts/` files that `profile theme export` writes, and its theme typography is unlinked
/// from the variant's and linked again. Acme is made up.
#[test]
fn theme_texts_are_edited_in_files_and_the_typography_is_linked_and_unlinked() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        run
    };
    let owns = |saved: &Run| saved.json()["value"]["id"] == "acme";
    run(&[
        "profile", "new", "--theme", "report", "--id", "acme", "--lang", "fr,en",
    ]);
    run(&["profile", "theme", "export", "acme", "-o", "look"]);
    home.write(
        "look/texts/fr.yaml",
        "notice: Confidentiel\nwords:\n  contents: Sommaire\n",
    );
    let set = run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
        "--json",
    ]);
    assert!(owns(&set));
    // The profile as shown, without its `modified` stamp: a save stamps it to the second.
    let show = || {
        let shown = run(&["profile", "show", "acme"]).stdout.clone();
        let lines = shown.lines().filter(|line| !line.starts_with("modified:"));
        lines.collect::<Vec<_>>().join("\n")
    };
    let shown = show();
    assert!(shown.contains("notice: Confidentiel") && shown.contains("contents: Sommaire"));

    // A file for a language the profile lacks is an error, and nothing changes.
    home.write("look/texts/de.yaml", "notice: Vertraulich\n");
    let refused = formwork(
        &home,
        &[
            "profile",
            "theme",
            "set",
            "acme",
            "--look",
            "look/theme.yaml",
        ],
    );
    assert_eq!(refused.code, 1);
    assert!(refused.stderr.contains("de"), "{}", refused.stderr);
    assert_eq!(show(), shown);

    run(&["profile", "typography", "unlink", "acme", "--lang", "en"]);
    assert!(
        run(&["profile", "show", "acme"])
            .stdout
            .contains("typography: {}")
    );
    run(&["profile", "typography", "link", "acme", "--lang", "en"]);
    assert_eq!(show(), shown);
}

/// `profile template texts` prints YAML that `--apply` reads back, and `copy` reports as
/// a replace does (TPL-31, TPL-32, TPL-36). Acme is made up.
#[test]
fn profile_template_texts_round_trip_and_copy_reports_like_replace() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_ne!(run.code, 1, "{args:?}: {}", run.stderr);
        run
    };
    home.write("acme-fr.docx", common::acme(&common::ACME_FR));
    home.write("acme-en.docx", common::acme(&common::ACME_EN));
    let new = ["profile", "new", "--from", "acme-fr.docx", "--id", "acme"];
    run(&[&new[..], &["--lang", "fr"]].concat());
    let add = ["profile", "variant", "add", "acme", "--lang", "en"];
    run(&[&add[..], &["--template", "acme-en.docx"]].concat());

    let listed = run(&["profile", "template", "texts", "acme"]);
    assert!(
        listed.stdout.starts_with(
            "# Cover\n# original: Version : x.yz\n\"document:1\": \"Version : {version}\"\n"
        ),
        "{}",
        listed.stdout
    );
    assert!(
        listed.stdout.contains("# Version table\n"),
        "{}",
        listed.stdout
    );
    let edited = listed.stdout.replace("Nom et rôle", "Nom, rôle");
    home.write("texts.yaml", &edited);
    let package = home.root().join("profiles/acme.formwork-profile");
    let before = fs::read(&package).unwrap();
    let apply = [
        "profile",
        "template",
        "texts",
        "acme",
        "--apply",
        "texts.yaml",
    ];
    let dry = run(&[&apply[..], &["--dry-run"]].concat());
    assert_eq!(dry.stdout, "would write: document:2\n");
    assert_eq!(fs::read(&package).unwrap(), before);
    let applied = run(&[&apply[..], &["--json"]].concat()).json();
    assert_eq!(
        applied["value"]["changed"],
        serde_json::json!(["document:2"])
    );
    assert_eq!(applied["value"]["texts"][1]["text"], "Nom, rôle");
    assert_eq!(applied["value"]["texts"][1]["original"], "Nom et rôle");
    assert_eq!(run(&apply).stdout, "no text changed\n");
    // A lost token is an error that names the text, and nothing is saved (TPL-32).
    home.write("texts.yaml", "document:1: Version\n");
    let lost = formwork(&home, &apply);
    assert_eq!(lost.code, 1);
    assert!(lost.stderr.contains("document:1"), "{}", lost.stderr);

    let copy = [
        "profile", "template", "copy", "acme", "--from", "fr", "--lang", "en",
    ];
    let copied = formwork(&home, &copy);
    assert_eq!(copied.code, 2, "{}", copied.stderr);
    assert!(copied.stdout.starts_with("found:\n"), "{}", copied.stdout);
    assert!(
        copied
            .stdout
            .contains("Go back: formwork profile template restore acme --lang en"),
        "{}",
        copied.stdout
    );
    assert!(
        copied.stderr.contains("TPL-36: 7 fixed texts"),
        "{}",
        copied.stderr
    );
}

#[test]
fn profile_set_changes_the_four_values_and_keeps_the_rest() {
    let home = Home::new();
    let before = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let set = formwork(
        &home,
        &[
            "profile",
            "set",
            "corp",
            "--name",
            "Corporate 2",
            "--organization",
            "ACME",
            "--kind",
            "Report",
            "--output-name",
            "{title}-V{version}",
        ],
    );
    assert_eq!(
        (set.code, set.stdout.as_str()),
        (0, "corp\tCorporate 2\tACME\tReport\ten\tword\n"),
        "{}",
        set.stderr
    );
    let after = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(after["value"]["output_name"], "{title}-V{version}");
    // Nothing but the four values and the save date changed.
    let strip = |mut json: Value| {
        for key in ["name", "organization", "kind", "output_name", "modified"] {
            json["value"].as_object_mut().unwrap().remove(key);
        }
        json
    };
    assert_eq!(strip(before), strip(after));

    // An empty value clears an optional one; an empty name is the id.
    let cleared = formwork(
        &home,
        &[
            "profile",
            "set",
            "corp",
            "--name",
            "",
            "--organization",
            "",
            "--output-name",
            "",
        ],
    );
    assert_eq!(
        (cleared.code, cleared.stdout.as_str()),
        (0, "corp\tcorp\t-\tReport\ten\tword\n"),
        "{}",
        cleared.stderr
    );
    let shown = formwork(&home, &["profile", "show", "corp"]).stdout.clone();
    assert!(!shown.contains("output_name"), "{shown}");

    // PRF-02: a pattern that cannot name a file is refused, nothing is saved.
    for pattern in ["{title", "{}-V"] {
        let bad = formwork(&home, &["profile", "set", "corp", "--output-name", pattern]);
        assert_eq!(bad.code, 1, "{pattern}");
        assert!(bad.stderr.contains("PRF-02"), "{}", bad.stderr);
    }
    let none = formwork(&home, &["profile", "set", "corp"]);
    assert_eq!(none.code, 1, "a change is required");
    let unknown = formwork(&home, &["profile", "set", "nope", "--kind", "x"]);
    assert_eq!(unknown.code, 1);
}

#[test]
fn profile_template_styles_lists_the_styles_of_a_variant() {
    let home = Home::new();
    let run = formwork(&home, &["profile", "template", "styles", "corp", "--json"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let styles = run.json()["value"].clone();
    let styles = styles.as_array().unwrap();
    assert!(!styles.is_empty());
    let heading = styles
        .iter()
        .find(|style| style["kind"] == "paragraph")
        .expect("a paragraph style");
    for key in ["id", "name", "kind", "built_in"] {
        assert!(heading.get(key).is_some(), "{key}: {heading}");
    }
    let plain = formwork(
        &home,
        &["profile", "template", "styles", "corp", "--lang", "en"],
    );
    let first = plain.stdout.lines().next().unwrap();
    assert_eq!(first.split('\t').count(), 4, "{first}");
    assert!(
        first.ends_with("built-in") || first.ends_with("custom"),
        "{first}"
    );

    let missing = formwork(
        &home,
        &["profile", "template", "styles", "corp", "--lang", "fr"],
    );
    assert_eq!(missing.code, 1);
}

#[test]
fn profile_import_dry_run_lists_the_outcomes_and_writes_nothing() {
    let other = Home::new();
    other.write("model.docx", template());
    let args = ["profile", "new", "--from", "model.docx", "--id", "extra"];
    assert_eq!(formwork(&other, &args).code, 0);
    let args = [
        "profile",
        "export",
        "corp",
        "extra",
        "-o",
        "mixed.formwork-profiles",
    ];
    assert_eq!(formwork(&other, &args).code, 0);
    let home = Home::new();
    fs::copy(
        other.work().join("mixed.formwork-profiles"),
        home.work().join("mixed.formwork-profiles"),
    )
    .unwrap();
    let listed = |extra: &[&str]| {
        let args = [
            &["profile", "import", "mixed.formwork-profiles", "--dry-run"],
            extra,
        ]
        .concat();
        formwork(&home, &args).stdout.clone()
    };
    // No flag: the installed profile is a conflict, the new one would be added.
    assert_eq!(
        listed(&[]),
        "corp\tconflict\t-\t-\nextra\tadded\textra\t-\n"
    );
    assert_eq!(
        listed(&["--force"]),
        "corp\treplaced\tcorp\t-\nextra\tadded\textra\t-\n"
    );
    assert_eq!(
        listed(&["--keep-both"]),
        "corp\tkept_both\tcorp-2\t-\nextra\tadded\textra\t-\n"
    );
    assert_eq!(
        listed(&["--skip-existing"]),
        "corp\tskipped\t-\t-\nextra\tadded\textra\t-\n"
    );
    let json = formwork(
        &home,
        &[
            "profile",
            "import",
            "mixed.formwork-profiles",
            "--dry-run",
            "--json",
        ],
    )
    .json();
    assert_eq!(json["value"][1]["installed_as"], "extra");

    // Nothing was installed or changed.
    assert_eq!(
        formwork(&home, &["profile", "list"]).stdout.lines().count(),
        2
    );
    assert!(!home.root().join("profiles/extra.formwork-profile").exists());
}

#[test]
fn theme_list_and_new_theme_profiles_in_several_languages() {
    let home = Home::new();
    let themes = formwork(&home, &["theme", "list", "--json"]).json();
    assert!(themes["value"].as_array().unwrap().len() > 1);
    let created = formwork(
        &home,
        &[
            "profile", "new", "--theme", "paper", "--id", "look", "--lang", "fr, en",
        ],
    );
    assert_eq!(created.code, 0, "{}", created.stderr);
    let listed = formwork(&home, &["profile", "list", "--lang", "fr"])
        .stdout
        .clone();
    assert!(listed.contains("look\t"), "{listed}");
    assert!(listed.contains("fr,en"), "{listed}");
}

#[test]
fn profile_dir_copies_or_moves_the_profiles_with_a_conflict_choice() {
    let home = Home::new();
    let old = home.root().join("profiles");
    let shared = home.root().join("shared");
    let shared_arg = shared.to_str().unwrap();
    let copy = formwork(&home, &["profile", "dir", "--set", shared_arg, "--copy"]);
    assert_eq!(copy.code, 0, "{}", copy.stderr);
    assert!(shared.join("corp.formwork-profile").is_file());
    assert!(old.join("corp.formwork-profile").is_file());
    assert_eq!(
        formwork(&home, &["profile", "list"]).stdout.lines().count(),
        2
    );

    // Both folders hold the ids: nothing changes without a choice.
    let ask = formwork(&home, &["profile", "dir", "--reset", "--move"]);
    assert_eq!(ask.code, 1);
    assert!(ask.stderr.contains("corp, default"), "{}", ask.stderr);
    assert_eq!(
        formwork(&home, &["profile", "dir"]).stdout.trim_end(),
        shared_arg
    );
    let moved = formwork(
        &home,
        &[
            "profile",
            "dir",
            "--reset",
            "--move",
            "--conflict",
            "corp=replace",
            "--conflict",
            "default=keep",
        ],
    );
    assert_eq!(moved.code, 0, "{}", moved.stderr);
    // One choice per id: corp moved over, default stayed where it was.
    assert!(old.join("corp.formwork-profile").is_file());
    assert!(!shared.join("corp.formwork-profile").exists());
    assert!(shared.join("default.formwork-profile").is_file());
    let bad = formwork(
        &home,
        &[
            "profile",
            "dir",
            "--set",
            shared_arg,
            "--copy",
            "--conflict",
            "corp",
        ],
    );
    assert_eq!(bad.code, 1);

    for args in [
        &["profile", "dir", "--copy"][..],
        &[
            "profile",
            "dir",
            "--set",
            shared_arg,
            "--on-conflict",
            "keep",
        ][..],
        &["profile", "dir", "--set", shared_arg, "--copy", "--move"][..],
    ] {
        assert_eq!(formwork(&home, args).code, 1, "{args:?}");
    }
}

#[test]
fn prf_02_a_malformed_output_name_warns_on_save_and_is_refused_by_set() {
    let home = Home::new();
    let shown = formwork(&home, &["profile", "show", "corp"]).stdout.clone();
    let edited: Vec<String> = shown
        .lines()
        .filter(|line| !line.starts_with("output_name:"))
        .map(str::to_owned)
        .collect();
    home.write(
        "corp.yaml",
        format!("{}\noutput_name: \"{{title\"\n", edited.join("\n")),
    );
    let saved = formwork(
        &home,
        &["profile", "save", "corp", "--mapping", "corp.yaml"],
    );
    assert_eq!(saved.code, 2, "{}", saved.stderr);
    assert!(saved.stderr.starts_with("PRF-02: "), "{}", saved.stderr);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(json["value"]["output_name"], "{title");
    // Saving again is not refused; `profile set` refuses a new malformed pattern.
    assert_eq!(
        formwork(
            &home,
            &["profile", "save", "corp", "--mapping", "corp.yaml"]
        )
        .code,
        2
    );
    let set = formwork(&home, &["profile", "set", "corp", "--output-name", "{}"]);
    assert_eq!(set.code, 1);
    assert!(set.stderr.contains("PRF-02"), "{}", set.stderr);
}
