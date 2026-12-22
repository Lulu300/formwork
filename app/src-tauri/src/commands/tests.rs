//! Tests of the app commands, their CLI jobs and the openable files.

use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Stdio;

#[cfg(unix)]
use formwork_ops::ConvertRequest;
#[cfg(unix)]
use formwork_ops::app_job::PROTOCOL;
use formwork_ops::{Converted, Error, Language, ProfileStore, message};

use super::app_settings::{FoundEngine, PdfEngines};
use super::document::write_starter;
use super::job::{DiagramCli, JobCli};
#[cfg(unix)]
use super::job::{Job, RUNNING_JOBS, VERSION, run_job, stop};
use super::open::{MAX_LISTED, OpenablePaths};
use super::*;
use crate::FormworkHome;
use crate::settings::SettingsFile;

use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

/// The app on the temporary Formwork home `home`, with its window, and a way to call
/// its commands as the window does.
struct MockApp {
    _app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

/// The CLI built beside this test binary (`cargo build -p formwork`), which runs the
/// conversions and preview renders of the app.
fn built_cli() -> PathBuf {
    let exe = std::env::current_exe().expect("test binary");
    // The test binary is in a folder under `target/<profile>`, the CLI in that folder.
    exe.ancestors()
        .skip(1)
        .filter_map(|dir| formwork_ops::diagram::cli_beside(&dir.join("app")))
        .find(|cli| cli.is_file())
        .unwrap_or_else(|| {
            panic!(
                "build the CLI first, `cargo build -p formwork`, for {}",
                exe.display()
            )
        })
}

impl MockApp {
    fn new(home: &Path) -> Self {
        Self::with_cli(home, Some(built_cli()))
    }

    /// The app whose conversions and preview renders run in the CLI `cli`.
    fn with_cli(home: &Path, cli: Option<PathBuf>) -> Self {
        let app = mock_builder()
            .manage(ProfileStore::in_home(home))
            .manage(OpenablePaths::default())
            .manage(UiLanguage::default())
            .manage(FormworkHome(home.to_path_buf()))
            .manage(JobCli(cli))
            .manage(DiagramCli(None))
            .manage(SettingsFile::in_folder(home))
            .invoke_handler(crate::handler())
            .build(mock_context(tauri::test::noop_assets()))
            .expect("mock app");
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("window");
        Self { _app: app, window }
    }

    fn invoke(&self, cmd: &str, args: Value) -> Value {
        self.call(cmd, args).expect(cmd)
    }

    /// The command's answer, or the error the window receives.
    fn call(&self, cmd: &str, args: Value) -> Result<Value, Value> {
        let origin = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin.parse().expect("url"),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        get_ipc_response(&self.window, request)
            .map(|body| body.deserialize().expect("JSON response"))
    }
}

/// The styles of a variant's template reach the Advanced tab as `{id, name, kind,
/// built_in}`, and a language without a Word template fails (TPL-15, PRF-08).
#[test]
fn the_styles_of_a_variant_template_are_listed() {
    let home = tempfile::tempdir().expect("home");
    let app = MockApp::new(home.path());
    let default = formwork_core::family::built_in_default().expect("default");
    ProfileStore::in_home(home.path())
        .save(&default)
        .expect("profile");

    let styles = app.invoke("template_styles", json!({ "id": "default", "lang": "en" }));
    let styles = styles.as_array().expect("list");
    let heading = styles
        .iter()
        .find(|style| style["name"] == "Heading 1")
        .expect("Heading 1");
    assert_eq!(heading["kind"], "paragraph");
    assert_eq!(heading["built_in"], true);
    assert!(styles.iter().any(|style| style["kind"] == "table"));

    let missing = app.call("template_styles", json!({ "id": "default", "lang": "zz" }));
    assert!(missing.is_err());
}

/// The document tools of the work screen: check, new version, the history editor, and
/// the keys outside the profile fields written back with the other values (FMT-06).
#[test]
fn a_markdown_file_is_checked_bumped_and_its_history_and_keys_edited() {
    let home = tempfile::tempdir().expect("home");
    let app = MockApp::new(home.path());
    let input = home.path().join("doc.md");
    std::fs::write(
        &input,
        "\n---\nlang: fr-FR\nauthor: Ann\nversion: \"1.00\"\nhistory:\n  - { version: \"1.00\", date: 2026-01-02, author: Bob, changes: Draft }\n---\nBody\n",
    )
    .expect("input");

    let warnings = app.invoke("check_file", json!({ "input": input }));
    assert_eq!(warnings[0]["id"], "FMT-03");
    assert_eq!(warnings[0]["location"], json!({ "line": 1 }));

    let form = app.invoke("form", json!({ "input": input }));
    assert_eq!(form["author"], json!(["Ann"]));
    assert_eq!(
        (&form["toc"], &form["lang"]),
        (&Value::Null, &json!("fr-FR"))
    );
    assert_eq!(form["history"][0]["author"], "Bob");

    let request = json!({ "changes": "Review", "author": "Bob", "major": true });
    let bumped = app.invoke(
        "bump_version",
        json!({ "input": input, "request": request }),
    );
    assert_eq!(bumped["value"], "2.00");

    let opened = app.invoke("form", json!({ "input": input }));
    let mut history = opened["history"].clone();
    assert_eq!(history[1]["changes"], "Review");
    history[0]["changes"] = json!("First draft");
    let edit = json!({ "history": history, "expected": opened["hash"] });
    app.invoke("edit_document", json!({ "input": input, "edit": edit }));
    // The same edit again: the file no longer holds what the editor read (ENC-06).
    let before = std::fs::read_to_string(&input).expect("input");
    let refused = app
        .call("edit_document", json!({ "input": input, "edit": edit }))
        .expect_err("stale edit");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("doc.md changed"),
        "{refused}"
    );
    assert_eq!(std::fs::read_to_string(&input).expect("input"), before);
    let text = std::fs::read_to_string(&input).expect("input");
    assert!(text.contains("changes: First draft }"), "{text}");
    assert!(text.contains("version: \"2.00\""), "{text}");

    let request = json!({
        "input": input,
        "values": { "author": "Ann\nEve", "toc": "true" },
        "write_back": true,
        "allow_missing": true,
    });
    let done = app.invoke("convert", json!({ "request": request }));
    assert_eq!(done["value"]["input_updated"], true);
    let text = std::fs::read_to_string(&input).expect("input");
    assert!(text.contains("author:\n  - Ann\n  - Eve\n"), "{text}");
    assert!(text.contains("toc: true\n"), "{text}");

    // A profile without an author field: the authors cleared in the Document group go,
    // and "No" table of contents writes `toc: false`.
    let mut plain = formwork_core::family::built_in_default().expect("default");
    plain.family.id = "plain".into();
    for variant in plain.family.variants.values_mut() {
        variant.fields.shift_remove("author");
    }
    ProfileStore::in_home(home.path())
        .save(&plain)
        .expect("profile");
    let input = home.path().join("plain.md");
    std::fs::write(
        &input,
        "---\nprofile: plain\nauthor: [Ann, Bob]\ntoc: true\n---\nBody\n",
    )
    .expect("input");
    let request = json!({
        "input": input,
        "values": { "author": "", "toc": "false" },
        "write_back": true,
        "allow_missing": true,
    });
    app.invoke("convert", json!({ "request": request }));
    let text = std::fs::read_to_string(&input).expect("input");
    assert_eq!(text, "---\nprofile: plain\ntoc: false\n---\nBody\n");
}

/// The conversion and the preview render run in the CLI and come back as they did in
/// process: an existing output is `output_exists` with its path, so the window asks
/// before replacing it, and the messages are in the UI language.
#[test]
fn a_conversion_and_a_preview_in_the_cli_fail_as_they_did_in_process() {
    let home = tempfile::tempdir().expect("home");
    let app = MockApp::new(home.path());
    let input = home.path().join("doc.md");
    std::fs::write(&input, "---\ntitle: Doc\n---\n![Logo](logo.png)\n").expect("input");
    let request = json!({ "input": input });
    let done = app.invoke("convert", json!({ "request": request }));
    assert_eq!(done["warnings"][0]["id"], "IMG-01");
    let output = done["value"]["output"].as_str().expect("output");
    assert!(Path::new(output).is_file());

    app.invoke("set_language", json!({ "language": "fr" }));
    let exists = app
        .call("convert", json!({ "request": request }))
        .expect_err("existing output");
    assert_eq!(exists["kind"], "output_exists");
    assert_eq!(exists["subject"], output);
    assert_eq!(exists["message"], format!("{output} existe déjà"));
    let replaced = json!({ "input": input, "on_existing": "replace" });
    let again = app.invoke("convert", json!({ "request": replaced }));
    assert!(
        again["warnings"][0]["message"]
            .as_str()
            .expect("message")
            .contains("introuvable"),
        "{again}"
    );

    let missing = app
        .call(
            "render_preview",
            json!({ "id": "nosuch", "lang": "en", "engine": null }),
        )
        .expect_err("unknown profile");
    assert_eq!(missing["kind"], "other");
    assert_eq!(missing["message"], "Profil introuvable : nosuch");
}

/// A CLI that is missing, or that cannot answer, fails the conversion with a message
/// that names it; nothing runs in its place.
#[test]
fn a_missing_or_broken_cli_fails_with_a_clear_message() {
    let home = tempfile::tempdir().expect("home");
    let input = home.path().join("doc.md");
    std::fs::write(&input, "Body\n").expect("input");
    let request = json!({ "request": { "input": input } });
    let refused = |cli: Option<PathBuf>| {
        let app = MockApp::with_cli(home.path(), cli);
        let error = app.call("convert", request.clone()).expect_err("no CLI");
        assert_eq!(error["kind"], "other", "{error}");
        error["message"].as_str().expect("message").to_owned()
    };

    let unknown = refused(None);
    assert!(
        unknown.contains("command line installed with the app"),
        "{unknown}"
    );
    let gone = home.path().join("no-formwork");
    let missing = refused(Some(gone.clone()));
    assert!(
        missing.contains(&format!("cannot run {}", gone.display())),
        "{missing}"
    );
    assert!(!home.path().join("doc.docx").exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = |name: &str, body: &str| {
            let path = home.path().join(name);
            std::fs::write(&path, format!("#!/bin/sh\ncat >/dev/null\n{body}\n")).expect("script");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("mode");
            path
        };
        let crashed = refused(Some(script("crashed", "echo boom >&2; exit 101")));
        assert!(crashed.contains("stopped without an answer"), "{crashed}");
        assert!(crashed.contains("boom"), "{crashed}");
        let old = script("old", r#"echo '{"protocol":1,"version":"0.1.0"}'"#);
        let old = refused(Some(old));
        assert!(old.contains("is Formwork 0.1.0 (protocol 1)"), "{old}");
        let header = format!(r#"{{"protocol":{PROTOCOL},"version":"{VERSION}"}}"#);
        let garbled = script("garbled", &format!("echo '{header}'; echo 'not JSON'"));
        let garbled = refused(Some(garbled));
        assert!(garbled.contains("gave an unreadable answer"), "{garbled}");
    }
}

/// A partial result comes through the CLI as it did in process: the web page written,
/// and the theme PDF that failed beside it in `pdf_error`, in the UI language.
#[test]
fn a_partial_result_comes_back_with_its_pdf_failure() {
    let home = tempfile::tempdir().expect("home");
    let app = MockApp::new(home.path());
    app.invoke("set_language", json!({ "language": "fr" }));
    let input = home.path().join("notes.md");
    std::fs::write(&input, "---\ntitle: Notes\n---\n# Scope\n\nBody.\n").expect("input");
    let request = json!({
        "input": input, "theme": "paper", "to": ["pdf", "html"], "pdf_engine": "theme",
    });
    // The app's diagram CLI is `None` here, so the theme PDF cannot be compiled.
    let partial = app.invoke("convert", json!({ "request": request }));
    let html = home.path().join("notes.html");
    assert_eq!(partial["value"]["html"], json!(html));
    assert!(html.is_file());
    let failure = &partial["value"]["pdf_error"];
    assert!(
        failure["key"].as_str().is_some_and(|key| !key.is_empty()),
        "{failure}"
    );
    assert!(failure["detail"].is_string(), "{failure}");
    let expected: message::Text = serde_json::from_value(failure.clone()).expect("text");
    let (summary, _) = expected.render_apart(Language::Fr);
    assert_eq!(failure["message"], summary);
}

/// An answer of thousands of warnings comes back whole: the helper writes one long
/// line, which the app reads to its end.
#[test]
fn a_large_answer_comes_back_whole() {
    let home = tempfile::tempdir().expect("home");
    let app = MockApp::new(home.path());
    let pictures: String = (0..3000)
        .map(|n| format!("![P{n}](missing-{n}.png)\n\n"))
        .collect();
    let input = home.path().join("many.md");
    std::fs::write(&input, format!("---\ntitle: Many\n---\n{pictures}")).expect("input");
    let done = app.invoke("convert", json!({ "request": { "input": input } }));
    let warnings = done["warnings"].as_array().expect("warnings");
    let missing: Vec<&Value> = warnings.iter().filter(|w| w["id"] == "IMG-01").collect();
    assert_eq!(missing.len(), 3000);
    assert_eq!(missing[2999]["args"]["src"], "missing-2999.png");
}

/// A path JSON cannot hold, one that is not UTF-8, fails the job with `error.helper`
/// instead of stopping the app.
#[cfg(unix)]
#[test]
fn a_request_that_cannot_be_written_fails_with_a_clear_message() {
    use std::os::unix::ffi::OsStrExt;
    let home = tempfile::tempdir().expect("home");
    let request = ConvertRequest {
        input: home.path().join("doc.md"),
        ..ConvertRequest::default()
    };
    let odd = Path::new(std::ffi::OsStr::from_bytes(b"/opt/\xff/formwork"));
    let job = Job::Convert {
        request: &request,
        diagram_cli: Some(odd),
    };
    let failure = run_job::<Converted>(Some(&built_cli()), home.path(), job).expect_err("no JSON");
    assert_eq!(failure.kind, ErrorKind::Other);
    assert_eq!(failure.text.key(), "error.helper");
    let detail = failure.text.arg("detail").expect("detail");
    assert!(detail.contains("cannot write the request"), "{detail}");
}

/// The helper of a job that runs when the app quits is listed, and stopping it stops
/// the processes it started too, as an engine would be; the job then fails.
#[cfg(unix)]
#[test]
fn a_running_job_stops_with_the_processes_it_started() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().expect("home");
    let pids = home.path().join("pids");
    let cli = home.path().join("formwork");
    let script = format!(
        "#!/bin/sh\ncat >/dev/null\nsleep 60 &\necho $$ $! > {}.tmp\nmv {0}.tmp {0}\nwait\n",
        pids.display()
    );
    std::fs::write(&cli, script).expect("script");
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let request = ConvertRequest::default();
    let (job_home, job_cli) = (home.path().to_path_buf(), cli.clone());
    let job = std::thread::spawn(move || {
        let job = Job::Convert {
            request: &request,
            diagram_cli: None,
        };
        run_job::<Converted>(Some(&job_cli), &job_home, job)
    });
    let started = std::time::Instant::now();
    while !pids.is_file() {
        assert!(started.elapsed().as_secs() < 30, "the helper did not start");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let text = std::fs::read_to_string(&pids).expect("pids");
    let ids: Vec<u32> = text
        .split_whitespace()
        .map(|id| id.parse().expect("pid"))
        .collect();
    let (helper, engine) = (ids[0], ids[1]);
    assert!(RUNNING_JOBS.lock().unwrap().contains(&helper));

    // Only this test's helper: the other tests' jobs run beside it.
    stop(&[helper]);
    let failure = job.join().expect("job").expect_err("stopped");
    assert!(
        failure
            .text
            .arg("detail")
            .unwrap()
            .contains("stopped without an answer")
    );
    assert!(!RUNNING_JOBS.lock().unwrap().contains(&helper));
    // The kill reaches the engine a moment later, and a container without an init leaves
    // it a zombie, which `kill -0` still finds: wait for it to be gone or a zombie.
    let started = std::time::Instant::now();
    while process_is_running(engine) {
        assert!(
            started.elapsed().as_secs() < 5,
            "the engine {engine} outlived its helper"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Whether the process `pid` runs: a process that is gone, or a zombie that only waits
/// for its parent to reap it, does not.
#[cfg(unix)]
fn process_is_running(pid: u32) -> bool {
    let state = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .stderr(Stdio::null())
        .output()
        .expect("ps");
    let state = String::from_utf8_lossy(&state.stdout);
    let state = state.trim();
    !state.is_empty() && !state.starts_with('Z')
}

#[test]
fn a_screenshot_window_size_is_width_by_height() {
    assert_eq!(window_size("900x600"), Some((900.0, 600.0)));
    assert_eq!(window_size(" 1200 x 680 "), Some((1200.0, 680.0)));
    assert_eq!(window_size("900"), None);
    assert_eq!(window_size("0x600"), None);
    assert_eq!(window_size("wide x tall"), None);
}

#[test]
fn listed_files_past_the_cap_drop_the_older_listings() {
    let openable = OpenablePaths::default();
    openable.allow_listed((0..=MAX_LISTED).map(|n| PathBuf::from(format!("/work/{n}.md"))));
    assert!(openable.check(Path::new("/work/0.md")).is_ok());
    openable.allow_listed([PathBuf::from("/work/new.md")]);
    assert!(openable.check(Path::new("/work/0.md")).is_err());
    assert!(openable.check(Path::new("/work/new.md")).is_ok());

    // A listing that would pass the cap drops the older ones before it is added.
    let openable = OpenablePaths::default();
    openable.allow_listed((1..MAX_LISTED).map(|n| PathBuf::from(format!("/work/{n}.md"))));
    openable.allow_listed(["/work/a.md".into(), "/work/b.md".into()]);
    assert!(openable.check(Path::new("/work/1.md")).is_err());
    assert!(openable.check(Path::new("/work/b.md")).is_ok());
    assert_eq!(openable.0.lock().unwrap().listed.len(), 2);
}

#[test]
fn only_the_files_of_the_last_conversion_are_openable() {
    let openable = OpenablePaths::default();
    assert!(openable.check(Path::new("/work/a.md")).is_err());

    let converted = |output: &str| Converted {
        output: output.into(),
        images: vec!["/work/img/one.png".into()],
        review: Some("/work/a.review.md".into()),
        profile: "default".into(),
        lang: "en".into(),
        input_updated: false,
        pdf: Some("/work/a.pdf".into()),
        pdf_engine: Some("libreoffice".into()),
        pdf_error: None,
        html: Some("/work/a.html".into()),
        theme: None,
    };
    openable.remember("/work/a.md".into(), &converted("/work/a.docx"));
    for path in [
        "/work/a.md",
        "/work/a.docx",
        "/work/a.pdf",
        "/work/a.html",
        "/work/a.review.md",
        "/work/img/one.png",
    ] {
        assert!(openable.check(Path::new(path)).is_ok(), "{path}");
    }
    assert!(openable.check(Path::new("/etc/passwd")).is_err());

    openable.remember("/work/b.md".into(), &converted("/work/b.docx"));
    assert!(openable.check(Path::new("/work/a.docx")).is_err());
}

#[test]
fn files_of_the_history_and_of_pinned_folder_listings_are_openable() {
    let openable = OpenablePaths::default();
    openable.allow_history(["/work/a.md".into(), "/work/a.docx".into()]);
    openable.allow_listed(["/pinned/b.md".into()]);
    openable.allow_listed(["/pinned/sub/c.docx".into()]);
    for path in [
        "/work/a.md",
        "/work/a.docx",
        "/pinned/b.md",
        "/pinned/sub/c.docx",
    ] {
        assert!(openable.check(Path::new(path)).is_ok(), "{path}");
    }
    // Only the files themselves: not their folders, nor other files next to them.
    for path in ["/pinned", "/pinned/other.txt", "/work/a.pdf", "/etc/passwd"] {
        assert!(openable.check(Path::new(path)).is_err(), "{path}");
    }

    // The history read again replaces the previous one; listed files stay.
    openable.allow_history(["/work/z.md".into()]);
    assert!(openable.check(Path::new("/work/a.md")).is_err());
    assert!(openable.check(Path::new("/work/z.md")).is_ok());
    assert!(openable.check(Path::new("/pinned/b.md")).is_ok());
}

#[test]
fn only_the_docx_of_the_last_conversion_can_give_a_pdf() {
    let openable = OpenablePaths::default();
    let markdown = Converted {
        output: "/work/a.md".into(),
        images: vec!["/work/img/one.png".into()],
        review: Some("/work/a.review.md".into()),
        profile: "default".into(),
        lang: "en".into(),
        input_updated: false,
        pdf: None,
        pdf_engine: None,
        pdf_error: None,
        html: None,
        theme: None,
    };
    // A Word input: the input is the DOCX.
    openable.remember("/work/a.DOCX".into(), &markdown);
    openable.allow("/work/template.docx".into());
    assert!(openable.check_docx(Path::new("/work/a.DOCX")).is_ok());
    for other in ["/work/a.md", "/work/a.review.md", "/work/img/one.png"] {
        let refused = openable.check_docx(Path::new(other));
        assert!(matches!(refused, Err(Error::Unsupported(_))), "{other}");
    }
    let refused = openable.check_docx(Path::new("/work/template.docx"));
    assert!(matches!(refused, Err(Error::Usage(_))));

    // A Markdown input: the output is the DOCX.
    let docx = Converted {
        output: "/work/b.docx".into(),
        ..markdown
    };
    openable.remember("/work/b.md".into(), &docx);
    assert!(openable.check_docx(Path::new("/work/b.docx")).is_ok());
    assert!(openable.check_docx(Path::new("/work/a.DOCX")).is_err());
}

#[test]
fn a_pdf_exported_again_joins_the_files_of_the_last_conversion() {
    let openable = OpenablePaths::default();
    let docx = Converted {
        output: "/work/a.docx".into(),
        images: vec![],
        review: None,
        profile: "default".into(),
        lang: "en".into(),
        input_updated: false,
        pdf: None,
        pdf_engine: None,
        pdf_error: None,
        html: None,
        theme: None,
    };
    openable.remember("/work/a.md".into(), &docx);
    let pdf = Converted {
        output: "/work/a.pdf".into(),
        pdf: Some("/work/a.pdf".into()),
        ..docx
    };
    openable.add(&pdf);
    for path in ["/work/a.md", "/work/a.docx", "/work/a.pdf"] {
        assert!(openable.check(Path::new(path)).is_ok(), "{path}");
    }
}

#[test]
fn only_the_newest_written_template_is_openable_next_to_the_conversion_files() {
    let openable = OpenablePaths::default();
    openable.allow("/work/corp.docx".into());
    assert!(openable.check(Path::new("/work/corp.docx")).is_ok());
    assert!(openable.check(Path::new("/work/other.docx")).is_err());

    // A new template replaces the previous one; a conversion keeps the template.
    openable.allow("/work/memo.dotx".into());
    assert!(openable.check(Path::new("/work/corp.docx")).is_err());
    let converted = Converted {
        output: "/work/a.docx".into(),
        images: vec![],
        review: None,
        profile: "default".into(),
        lang: "en".into(),
        input_updated: false,
        pdf: None,
        pdf_engine: None,
        pdf_error: None,
        html: None,
        theme: None,
    };
    openable.remember("/work/a.md".into(), &converted);
    assert!(openable.check(Path::new("/work/memo.dotx")).is_ok());
    assert!(openable.check(Path::new("/work/a.docx")).is_ok());
}

#[test]
fn a_written_starter_can_be_shown_in_its_folder() {
    let home = tempfile::Builder::new()
        .prefix("formwork-")
        .tempdir()
        .unwrap();
    let store = ProfileStore::new(home.path().join("profiles"));
    let openable = OpenablePaths::default();
    let out = home.path().join("new.md");
    let written = write_starter(&store, &openable, "default", "en", &out).unwrap();
    assert_eq!(written.value, out);
    assert!(
        std::fs::read_to_string(&out)
            .unwrap()
            .contains("profile: default\n")
    );
    assert!(openable.check(&out).is_ok());
    // The save dialog asked before replacing: the window always replaces.
    assert!(write_starter(&store, &openable, "default", "en", &out).is_ok());
}

#[test]
fn the_install_help_comes_only_without_any_engine() {
    let none = PdfEngines::new(Vec::new(), Language::Fr);
    let help = none.install_help.expect("help");
    assert!(help.starts_with("Aucun moteur PDF trouvé"), "{help}");
    assert!(
        help.contains("https://www.libreoffice.org/download/"),
        "{help}"
    );
    let word = FoundEngine {
        engine: "word",
        version: None,
        warning: None,
    };
    assert_eq!(PdfEngines::new(vec![word], Language::En).install_help, None);
}

#[test]
fn a_technical_detail_comes_apart_from_the_sentence() {
    let failed = Error::Pdf(message::pdf_failed(
        "Word",
        "Error: Can’t get object. (-1728)",
    ));
    let error = CommandError::new(&failed, Language::Fr);
    assert_eq!(
        error.message,
        "Word n’a pas pu exporter le PDF. Détail technique : Error: Can’t get object. (-1728)"
    );
    assert_eq!(
        error.summary.as_deref(),
        Some("Word n’a pas pu exporter le PDF")
    );
    assert_eq!(
        error.detail.as_deref(),
        Some("Error: Can’t get object. (-1728)")
    );

    // A file failure is said by its kind; the OS text is the detail.
    let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    let error = CommandError::new(&Error::Io(denied), Language::Fr);
    assert_eq!(
        error.message,
        "Accès refusé à un fichier ou à un dossier. Détail technique : permission denied"
    );

    // A message without a detail stays as it is.
    let error = CommandError::new(&Error::Pdf(message::pdf_no_message("Word")), Language::Fr);
    assert_eq!(
        error.message,
        "Word n’a pas pu exporter le PDF et s’est arrêté sans message"
    );
    assert_eq!((error.summary, error.detail), (None, None));
}
