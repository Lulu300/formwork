//! Tests of the caller's side, with shell scripts in the place of the CLI. The tests of the
//! CLI (`crates/cli/tests/all`) run the real helper.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::*;

/// A script in the place of the CLI. It reads the request, says its header, then runs
/// `body`.
fn fake_cli(folder: &TempDir, body: &str) -> PathBuf {
    let temp = folder.path().join("formwork-job-x");
    fs::create_dir(&temp).unwrap();
    let header = serde_json::json!({ "protocol": PROTOCOL, "version": VERSION, "temp": temp });
    let cli = folder.path().join("formwork");
    fs::write(
        &cli,
        format!("#!/bin/sh\nread -r request\necho '{header}'\n{body}\n"),
    )
    .unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
    cli
}

/// Runs a check in the helper of `cli`.
fn check(cli: &Path, cancel: &Cancel) -> Result<Result<Output<()>, Failure>, NoHelper> {
    let job = Job::CheckFile {
        input: "doc.md".into(),
        diagram_cli: None,
    };
    run(cli, Path::new("/no/home"), &job, cancel)
}

/// The detail of the `error.helper` that `ran` failed with.
fn helper_detail(ran: Result<Result<Output<()>, Failure>, NoHelper>) -> String {
    let failure = ran.expect("a helper").expect_err("a failure");
    assert_eq!(failure.text.key(), "error.helper");
    failure.text.arg("detail").expect("detail").to_owned()
}

/// The helper of a cancelled job sees its stdin close, ends by itself and is waited for.
#[test]
fn a_cancel_closes_the_stdin_of_the_helper() {
    let folder = tempfile::tempdir().unwrap();
    let cancelled = Failure::from(&Cancel::error());
    let answer = serde_json::json!({ "failed": cancelled });
    let cli = fake_cli(&folder, &format!("cat\necho '{answer}'"));
    let cancel = Cancel::default();
    let ran = thread::scope(|scope| {
        let ran = scope.spawn(|| check(&cli, &cancel));
        thread::sleep(Duration::from_millis(100));
        assert!(!ran.is_finished(), "the stdin closed before the cancel");
        cancel.cancel();
        ran.join().unwrap()
    });
    assert_eq!(ran, Ok(Err(cancelled)));
}

/// A helper killed while it works fails its job with what it said on stderr; the process it
/// started is killed and its temporary folder removed.
#[test]
fn a_killed_helper_leaves_no_process_and_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let engine = folder.path().join("engine");
    let body = format!(
        "sleep 60 &\necho $! > '{}'\necho boom >&2\nkill -9 $$",
        engine.display()
    );
    let detail = helper_detail(check(&fake_cli(&folder, &body), &Cancel::default()));
    assert!(detail.contains("stopped without an answer"), "{detail}");
    assert!(detail.ends_with(": boom"), "{detail}");
    assert!(!folder.path().join("formwork-job-x").exists());

    let engine = fs::read_to_string(engine).unwrap();
    // A killed process that nobody reaps yet is a zombie (`Z`), which has stopped.
    let runs = || {
        let listed = Command::new("ps")
            .args(["-o", "stat=", "-p", engine.trim()])
            .output();
        let state = listed.unwrap().stdout;
        !matches!(state.trim_ascii_start().first(), None | Some(b'Z'))
    };
    let killed = Instant::now();
    while runs() {
        assert!(killed.elapsed().as_secs() < 5, "the engine still runs");
        thread::sleep(Duration::from_millis(20));
    }
}

/// The job is done: what ends the helper after its answer changes nothing.
#[test]
fn a_whole_answer_counts_even_from_a_killed_helper() {
    let folder = tempfile::tempdir().unwrap();
    let done = r#"{"done":{"value":null,"warnings":[]}}"#;
    let cli = fake_cli(&folder, &format!("echo '{done}'\nkill -9 $$"));
    let ran = check(&cli, &Cancel::default()).expect("a helper");
    assert_eq!(ran.expect("the answer").warnings, []);
    assert!(!folder.path().join("formwork-job-x").exists());
}

#[test]
fn an_unreadable_answer_is_a_failure() {
    let folder = tempfile::tempdir().unwrap();
    let cli = fake_cli(&folder, "echo 'not JSON'");
    let detail = helper_detail(check(&cli, &Cancel::default()));
    assert!(detail.ends_with("gave an unreadable answer"), "{detail}");
}

/// Nothing ran: a caller that can do the job itself may.
#[test]
fn a_cli_that_cannot_take_the_job_is_no_helper() {
    let reason = |cli: &Path| check(cli, &Cancel::default()).expect_err("no helper").0;
    let missing = reason(Path::new("/no/such/formwork"));
    assert!(
        missing.starts_with("cannot run /no/such/formwork"),
        "{missing}"
    );

    let folder = tempfile::tempdir().unwrap();
    let other = fake_cli(&folder, "");
    let script = fs::read_to_string(&other).unwrap();
    fs::write(&other, script.replace(VERSION, "0.1.0")).unwrap();
    let other = reason(&other);
    assert!(other.contains("is Formwork 0.1.0 (protocol 2)"), "{other}");

    // No header: an executable that does not know the command.
    let cli = folder.path().join("formwork");
    fs::write(&cli, "#!/bin/sh\nread -r request\necho usage >&2\nexit 2\n").unwrap();
    let unknown = reason(&cli);
    assert!(unknown.contains("stopped without an answer"), "{unknown}");
    assert!(unknown.ends_with(": usage"), "{unknown}");

    let job = Job::CheckFile {
        input: OsStr::from_bytes(b"/w/\xff.md").into(),
        diagram_cli: None,
    };
    let odd = run::<()>(Path::new("/f"), Path::new("/h"), &job, &Cancel::default());
    let NoHelper(odd) = odd.expect_err("a path that JSON cannot hold");
    assert!(odd.starts_with("cannot write the request"), "{odd}");
}
