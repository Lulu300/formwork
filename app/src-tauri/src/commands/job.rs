//! The work the app hands to its CLI, in a helper process: the request, its answer, and
//! stopping the helpers still running when the app quits.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, PoisonError};

use formwork_ops::app_job::{HELPER_COMMAND, PROTOCOL};
use formwork_ops::{ConvertRequest, Output, PdfEngine, message};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::commands::ErrorKind;

/// The Formwork version on both sides of the protocol.
pub(super) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The work the app hands to its CLI.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Job<'a> {
    /// A conversion, as `formwork_ops::convert` runs it, with the [`DiagramCli`] as its
    /// `diagram_cli`, which a request never carries in its JSON.
    Convert {
        request: &'a ConvertRequest,
        diagram_cli: Option<&'a Path>,
    },
    /// The preview images of a variant, as `formwork_ops::render_preview` renders them.
    RenderPreview {
        id: &'a str,
        lang: &'a str,
        engine: Option<PdfEngine>,
    },
}

/// What the app writes on the helper's stdin.
#[derive(Serialize)]
struct JobRequest<'a> {
    protocol: u32,
    version: &'static str,
    job: Job<'a>,
}

/// The first line of the helper: who answers, and why it read no job if so.
#[derive(Deserialize)]
struct JobHeader {
    protocol: u32,
    version: String,
    #[serde(default)]
    error: Option<String>,
}

/// The second line of the helper: the job's result, or its error.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum JobAnswer<T> {
    Done(Output<T>),
    Failed(JobFailure),
}

/// A job that failed, as the window receives an error: its kind, its subject and its
/// catalog text, the same as a [`CommandError`](crate::commands::CommandError) made from the error of `formwork_ops`.
#[derive(Debug, Deserialize)]
pub(crate) struct JobFailure {
    pub(super) kind: ErrorKind,
    pub(super) subject: Option<String>,
    pub(super) text: message::Text,
}

impl JobFailure {
    /// The CLI could not run the job, for the reason `detail` (`error.helper`).
    fn helper(detail: String) -> Self {
        Self {
            kind: ErrorKind::Other,
            subject: None,
            text: message::error_helper(detail),
        }
    }
}

/// Runs `job` in the hidden [`formwork_ops::app_job`] helper of the app's CLI `cli`, so the app
/// process never loads the conversion engines, on the Formwork folder `home`, which the CLI takes as
/// its `FORMWORK_HOME`, so its profiles, previews and font watch are the app's. Waits as
/// long as the job takes, as the app did running it in process. A CLI that is missing,
/// cannot start, crashes, answers for another version or answers what cannot be read is a
/// [`JobFailure::helper`] that says which; nothing runs the job in its place.
pub(crate) fn run_job<T: DeserializeOwned>(
    cli: Option<&Path>,
    home: &Path,
    job: Job,
) -> Result<Output<T>, JobFailure> {
    let Some(cli) = cli else {
        return Err(JobFailure::helper(
            "the app cannot tell the folder it is installed in, where its formwork command line is"
                .to_owned(),
        ));
    };
    let request = JobRequest {
        protocol: PROTOCOL,
        version: VERSION,
        job,
    };
    // JSON holds UTF-8 text only: a path that is not, e.g. the diagram CLI's, cannot go.
    let input = serde_json::to_vec(&request)
        .map_err(|e| JobFailure::helper(format!("cannot write the request: {e}")))?;
    let mut command = formwork_ops::diagram::cli_command(cli);
    command
        .arg(HELPER_COMMAND)
        .env(formwork_ops::HOME_VARIABLE, home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Its own process group, which the engines it starts join, so that the app can stop
    // them all when it quits ([`stop_jobs`]).
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command
        .spawn()
        .map_err(|e| JobFailure::helper(format!("cannot run {}: {e}", cli.display())))?;
    let _running = RunningJob::new(child.id());
    // Written beside the reading, so that neither pipe fills up; the stdin closes once
    // written.
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let finished = child.wait_with_output();
    let _ = writer.join();
    let finished = finished
        .map_err(|e| JobFailure::helper(format!("{} did not finish: {e}", cli.display())))?;
    let stdout = String::from_utf8_lossy(&finished.stdout);
    let mut lines = stdout.lines();
    // Without an answer, what the CLI said on stderr, e.g. a panic, tells why.
    let stopped = || {
        let said = String::from_utf8_lossy(&finished.stderr);
        let said = said.trim();
        let mut reason = format!(
            "{} stopped without an answer ({})",
            cli.display(),
            finished.status
        );
        if !said.is_empty() {
            reason.push_str(": ");
            reason.push_str(said);
        }
        JobFailure::helper(reason)
    };
    let unreadable = || JobFailure::helper(format!("{} gave an unreadable answer", cli.display()));
    let header: JobHeader =
        serde_json::from_str(lines.next().ok_or_else(stopped)?).map_err(|_| unreadable())?;
    if header.protocol != PROTOCOL || header.version != VERSION {
        return Err(JobFailure::helper(format!(
            "{} is Formwork {} (protocol {}), not {VERSION} (protocol {PROTOCOL})",
            cli.display(),
            header.version,
            header.protocol
        )));
    }
    if let Some(error) = header.error {
        return Err(JobFailure::helper(format!(
            "{} refused the request: {error}",
            cli.display()
        )));
    }
    match serde_json::from_str(lines.next().ok_or_else(stopped)?).map_err(|_| unreadable())? {
        JobAnswer::Done(output) => Ok(output),
        JobAnswer::Failed(failure) => Err(failure),
    }
}

/// The `formwork` CLI that draws the Mermaid diagrams of the app's conversions (V4-D9): the
/// one installed with the app ([`formwork_ops::diagram::installed_cli`]), never one found
/// on `PATH`. `None` leaves each diagram as code, with a warning (MER-02).
#[derive(Debug, Clone, Default)]
pub struct DiagramCli(pub Option<PathBuf>);

/// The `formwork` CLI that runs the app's conversions and preview renders ([`run_job`]):
/// the one installed with the app ([`formwork_ops::diagram::installed_cli`]), never one
/// found on `PATH`. The conversion still draws its diagrams and compiles its theme PDF with
/// the [`DiagramCli`]; both are the same program in the app. `None`, when the OS cannot say
/// where the app is, fails the conversions and renders with a message.
#[derive(Debug, Clone, Default)]
pub struct JobCli(pub Option<PathBuf>);

/// The process ids of the helpers [`run_job`] waits for, which [`stop_jobs`] stops.
pub(super) static RUNNING_JOBS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A helper listed in [`RUNNING_JOBS`] while its job runs.
struct RunningJob(u32);

impl RunningJob {
    fn new(pid: u32) -> Self {
        RUNNING_JOBS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(pid);
        Self(pid)
    }
}

impl Drop for RunningJob {
    fn drop(&mut self) {
        RUNNING_JOBS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|pid| *pid != self.0);
    }
}

/// Stops the helpers of the jobs still running and every process they started (a PDF
/// engine): the app calls it when it quits, so that none outlives it, as they died with
/// the app when it ran them in process. On macOS and Linux each helper leads its own
/// process group, which its engines join; on Windows its process tree goes. The job's
/// command then fails, which no window sees any more.
pub(crate) fn stop_jobs() {
    let pids = RUNNING_JOBS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    stop(&pids);
}

/// Stops the helpers `pids` with the processes they started, as [`stop_jobs`] says.
pub(super) fn stop(pids: &[u32]) {
    for pid in pids {
        #[cfg(unix)]
        let mut command = {
            let mut command = std::process::Command::new("kill");
            command.args(["-s", "KILL", "--", &format!("-{pid}")]);
            command
        };
        #[cfg(windows)]
        let mut command = {
            use std::os::windows::process::CommandExt;
            /// `CREATE_NO_WINDOW`, from the Windows process creation flags.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let mut command = std::process::Command::new("taskkill");
            command
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW);
            command
        };
        let _ = formwork_core::appimage::user_environment(&mut command)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}
