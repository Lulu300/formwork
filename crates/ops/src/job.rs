//! The jobs that the long-lived programs, the app and the MCP server, hand to a helper
//! process, so that the memory of the conversion engines goes with it (SPEC §15). The
//! helper is a `formwork` CLI with the hidden [`HELPER_COMMAND`]: [`run`] starts it,
//! [`serve`] is its side, and one process does one [`Job`].
//!
//! The helper reads one JSON line on stdin, the request, and answers two on stdout: a
//! header (the protocol, the Formwork version, its temporary folder, and why it read no job
//! if so), then the result with its warnings, or the [`Failure`].
//!
//! Its stdin stays open while the job runs. The caller closes it to cancel, and the system
//! closes it when the caller ends, even killed: the helper then cancels the job
//! ([`Cancel`]), stops the engines it started, removes its files and exits. A helper that
//! ends without an answer cannot do that: [`run`] does it in its place.

mod tree;

use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;

use formwork_core::message::{self, Text};
use formwork_core::profile::{PdfEngine, ProfileStore};
use formwork_core::{Error, Output};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tempfile::TempDir;

use crate::convert::ConvertRequest;
use crate::diagram::cli_command;
use crate::helper::{self, CANCEL_POLL, Cancel};
use crate::job::tree::ProcessTree;

/// The hidden CLI subcommand. Not `app-job`, its name until 4.14: that helper waits for the
/// end of its stdin before it answers, so an old CLI must not know the command.
pub const HELPER_COMMAND: &str = "run-job";

/// The version of the protocol.
pub const PROTOCOL: u32 = 2;

/// The Formwork version on both sides of the protocol.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The work of one helper process. `diagram_cli` is the CLI of
/// [`ConvertRequest::diagram_cli`], which a request never carries in its JSON.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    /// [`convert`](crate::convert()), whose value is a [`Converted`](crate::Converted).
    Convert {
        /// What to convert; its `cancel` is the one given to [`run`].
        request: Box<ConvertRequest>,
        /// Draws the diagrams, and makes the theme PDF and the fonts of the web page.
        diagram_cli: Option<PathBuf>,
    },
    /// [`check_file`](crate::check_file), whose value is `()`.
    CheckFile {
        /// The Markdown file.
        input: PathBuf,
        /// Draws the diagrams.
        diagram_cli: Option<PathBuf>,
    },
    /// [`render_preview`](crate::render_preview), whose value is a
    /// [`Preview`](crate::Preview).
    RenderPreview {
        /// The profile.
        id: String,
        /// Its variant.
        lang: String,
        /// The PDF engine, else the variant's.
        engine: Option<PdfEngine>,
    },
    /// The call of an MCP tool, whose value is what the CLI gives [`serve`] for it.
    CallTool {
        /// The tool.
        name: String,
        /// Its arguments.
        arguments: Map<String, Value>,
    },
}

/// An [`Error`] as it crosses the protocol: what a front end needs to show it as it shows
/// the error itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    /// What failed.
    pub kind: FailureKind,
    /// The existing output file (`output_exists`) or profile id (`profile_exists`).
    pub subject: Option<String>,
    /// The catalog message ([`Error::text`]).
    pub text: Text,
}

/// The failures a front end handles itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    /// [`Error::OutputExists`].
    OutputExists,
    /// [`Error::ProfileExists`].
    ProfileExists,
    /// The job was cancelled ([`Cancel::caused`]).
    Cancelled,
    /// Any other failure.
    Other,
}

impl From<&Error> for Failure {
    fn from(error: &Error) -> Self {
        let (kind, subject) = match error {
            Error::OutputExists(path) => {
                (FailureKind::OutputExists, Some(path.display().to_string()))
            }
            Error::ProfileExists(id) => (FailureKind::ProfileExists, Some(id.clone())),
            _ if Cancel::caused(error) => (FailureKind::Cancelled, None),
            _ => (FailureKind::Other, None),
        };
        Self {
            kind,
            subject,
            text: error.text(),
        }
    }
}

impl Failure {
    /// The helper gave no result, for the reason `detail` (`error.helper`).
    fn of_helper(detail: String) -> Self {
        Self {
            kind: FailureKind::Other,
            subject: None,
            text: message::error_helper(detail),
        }
    }
}

/// Why no helper took the job: the CLI is missing, cannot start, does not know the command
/// or has another version, e.g. since an update replaced it, or the request cannot be
/// written. Nothing ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoHelper(pub String);

impl From<NoHelper> for Failure {
    fn from(NoHelper(detail): NoHelper) -> Self {
        Self::of_helper(detail)
    }
}

/// What [`run`] writes on the helper's stdin.
#[derive(Serialize)]
struct Request<'a> {
    protocol: u32,
    version: &'static str,
    job: &'a Job,
}

/// A [`Request`] as the helper reads it.
#[derive(Deserialize)]
struct ReceivedRequest {
    protocol: u32,
    version: String,
    job: Job,
}

/// The first line of the helper.
#[derive(Serialize, Deserialize)]
struct Header {
    protocol: u32,
    version: String,
    /// The folder that holds the helper's temporary files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    temp: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl Header {
    /// Whether the helper is this Formwork.
    fn is_ours(&self) -> bool {
        self.protocol == PROTOCOL && self.version == VERSION
    }
}

/// The second line of the helper.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Answer<T> {
    Done(Output<T>),
    Failed(Failure),
}

/// Runs `job` in a helper process of the `formwork` CLI `cli`, on the Formwork folder
/// `home`, and waits for it as long as the job takes, unless `cancel` stops it. `T` is the
/// value the [`Job`] names. What a helper that took the job wrote on stderr goes to this
/// process's.
///
/// # Errors
///
/// [`NoHelper`] when no helper took the job. A helper that crashes or gives an unreadable
/// answer is a [`Failure`], as an error of the job itself.
pub fn run<T: DeserializeOwned>(
    cli: &Path,
    home: &Path,
    job: &Job,
    cancel: &Cancel,
) -> Result<Result<Output<T>, Failure>, NoHelper> {
    let request = Request {
        protocol: PROTOCOL,
        version: VERSION,
        job,
    };
    // JSON holds UTF-8 text only: a path that is not, e.g. the diagram CLI's, cannot go.
    let mut input = serde_json::to_vec(&request)
        .map_err(|e| NoHelper(format!("cannot write the request: {e}")))?;
    input.push(b'\n');
    let ended = exchange(cli, home, &input, cancel)
        .map_err(|e| NoHelper(format!("cannot run {}: {e}", cli.display())))?;

    let mut lines = ended.stdout.split(|byte| *byte == b'\n');
    let header = lines.next().unwrap_or_default();
    if header.is_empty() {
        // A helper sends its header before it starts the job.
        return Err(NoHelper(ended.without_answer(cli)));
    }
    let unreadable = || format!("{} gave an unreadable answer", cli.display());
    let Ok(header) = serde_json::from_slice::<Header>(header) else {
        return Ok(Err(Failure::of_helper(unreadable())));
    };
    if !header.is_ours() {
        return Err(NoHelper(format!(
            "{} is Formwork {} (protocol {}), not {VERSION} (protocol {PROTOCOL})",
            cli.display(),
            header.version,
            header.protocol
        )));
    }
    let _ = io::stderr().write_all(&ended.stderr);
    if let Some(error) = header.error {
        let detail = format!("{} refused the request: {error}", cli.display());
        return Ok(Err(Failure::of_helper(detail)));
    }
    if !ended.succeeded() {
        clean_after(header.temp.as_deref());
    }
    // A whole answer counts, however the helper ended: the job is done.
    let answer = lines.next().unwrap_or_default();
    Ok(read_answer(answer).unwrap_or_else(|_| {
        let stopped = answer.is_empty() || !ended.succeeded();
        Err(Failure::of_helper(if stopped {
            ended.without_answer(cli)
        } else {
            unreadable()
        }))
    }))
}

/// How a helper process ended.
struct Ended {
    /// An error when the system cannot tell, e.g. for a caller that ignores `SIGCHLD`.
    status: io::Result<ExitStatus>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl Ended {
    fn succeeded(&self) -> bool {
        self.status.as_ref().is_ok_and(ExitStatus::success)
    }

    /// Says that the helper of `cli` stopped without an answer. What it said on stderr,
    /// e.g. a panic, tells why.
    fn without_answer(&self, cli: &Path) -> String {
        let status = match &self.status {
            Ok(status) => status.to_string(),
            Err(e) => e.to_string(),
        };
        let mut detail = format!("{} stopped without an answer ({status})", cli.display());
        let said = String::from_utf8_lossy(&self.stderr);
        if !said.trim().is_empty() {
            detail.push_str(": ");
            detail.push_str(said.trim());
        }
        detail
    }
}

/// Starts the helper of `cli`, writes `input` on its stdin, closed once `cancel` is
/// cancelled, and waits for its end. The processes that a helper which failed leaves behind
/// are killed. Only a helper that cannot start is an error.
fn exchange(cli: &Path, home: &Path, input: &[u8], cancel: &Cancel) -> io::Result<Ended> {
    let mut command = cli_command(cli);
    command
        .arg(HELPER_COMMAND)
        .env(crate::HOME_VARIABLE, home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    tree::lead(&mut command);
    let mut child = helper::start(&mut command)?;
    let tree = ProcessTree::of(&child);
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let (end, ended) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let stdout = scope.spawn(|| read_all(stdout));
        let stderr = scope.spawn(|| read_all(stderr));
        scope.spawn(move || {
            // A helper that stopped reading has ended: its status tells.
            let _ = stdin.write_all(input);
            while !cancel.is_cancelled()
                && ended.recv_timeout(CANCEL_POLL) == Err(RecvTimeoutError::Timeout)
            {}
        });
        let status = child.wait();
        drop(end);
        // Before the pipes are read to their end: on Windows, every process the helper
        // started holds them too, even after a success.
        if cfg!(windows) || !status.as_ref().is_ok_and(ExitStatus::success) {
            tree.kill();
        }
        Ok(Ended {
            stdout: stdout.join().expect("a pipe is read"),
            stderr: stderr.join().expect("a pipe is read"),
            status,
        })
    })
}

/// What `pipe` gives until it closes or fails.
fn read_all(mut pipe: impl Read) -> Vec<u8> {
    let mut read = Vec::new();
    let _ = pipe.read_to_end(&mut read);
    read
}

/// Removes the temporary files of a helper that ended before it could: its folder `temp`
/// and the work folders of the PDF engines.
fn clean_after(temp: Option<&Path>) {
    if let Some(temp) = temp {
        let _ = std::fs::remove_dir_all(temp);
    }
    formwork_pdf::remove_killed_exports();
}

/// The result in the line `answer`.
fn read_answer<T: DeserializeOwned>(
    answer: &[u8],
) -> serde_json::Result<Result<Output<T>, Failure>> {
    Ok(match serde_json::from_slice(answer)? {
        Answer::Done(output) => Ok(output),
        Answer::Failed(failure) => Err(failure),
    })
}

/// Does the job on stdin with the profiles of `store`, as the helper of [`run`]. `call_tool`
/// answers a [`Job::CallTool`]: the tools belong to the CLI. Only an I/O failure is an
/// error: a request the helper cannot read still gets a header that says why.
pub fn serve(
    store: &ProfileStore,
    call_tool: impl FnOnce(String, Map<String, Value>, Cancel) -> Value,
) -> io::Result<()> {
    let mut request = Vec::new();
    io::stdin().lock().read_until(b'\n', &mut request)?;
    let job = read_request(&request);
    let cancel = Cancel::default();
    let caller_gone = cancel.clone();
    thread::spawn(move || {
        // Nothing follows the request: the read ends when the caller closes the pipe.
        let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
        caller_gone.cancel();
    });
    let temp = temp_folder();
    let mut header = serde_json::to_vec(&Header {
        protocol: PROTOCOL,
        version: VERSION.to_owned(),
        temp: temp.as_ref().map(|temp| temp.path().to_owned()),
        error: job.as_ref().err().cloned(),
    })?;
    header.push(b'\n');
    let mut stdout = io::stdout().lock();
    stdout.write_all(&header)?;
    stdout.flush()?;
    if let Ok(job) = job {
        let mut answer = answer(job, store, cancel, call_tool)?;
        answer.push(b'\n');
        stdout.write_all(&answer)?;
        stdout.flush()?;
    }
    Ok(())
}

/// The job of the line `request`, or why there is none.
fn read_request(request: &[u8]) -> Result<Job, String> {
    let request: ReceivedRequest =
        serde_json::from_slice(request).map_err(|e| format!("unreadable request: {e}"))?;
    if request.protocol != PROTOCOL || request.version != VERSION {
        return Err(format!(
            "Formwork {} (protocol {}) asked, this helper is {VERSION} (protocol {PROTOCOL})",
            request.version, request.protocol
        ));
    }
    Ok(request.job)
}

/// A folder that holds the temporary files of this process from now on, except those of
/// the PDF engines, which have their own cleaning. `None` when it cannot be made, or its
/// path cannot be told to the caller: the files then go where they always do.
fn temp_folder() -> Option<TempDir> {
    let temp = tempfile::Builder::new()
        .prefix("formwork-job-")
        .tempdir()
        .ok()
        .filter(|temp| temp.path().to_str().is_some())?;
    tempfile::env::override_temp_dir(temp.path()).ok()?;
    Some(temp)
}

/// Does `job`; its result as the protocol carries it.
fn answer(
    job: Job,
    store: &ProfileStore,
    cancel: Cancel,
    call_tool: impl FnOnce(String, Map<String, Value>, Cancel) -> Value,
) -> serde_json::Result<Vec<u8>> {
    match job {
        Job::Convert {
            mut request,
            diagram_cli,
        } => {
            request.diagram_cli = diagram_cli;
            request.cancel = cancel;
            line(crate::convert(store, &request))
        }
        Job::CheckFile { input, diagram_cli } => {
            let checked = crate::check_file(store, &input, diagram_cli.as_deref(), &cancel);
            line(checked.map(|warnings| Output {
                value: (),
                warnings,
            }))
        }
        Job::RenderPreview { id, lang, engine } => {
            let home = crate::formwork_home();
            let lang = Some(lang.as_str());
            line(crate::render_preview(
                store, &home, &id, lang, engine, &cancel,
            ))
        }
        Job::CallTool { name, arguments } => line(Ok(Output {
            value: call_tool(name, arguments, cancel),
            warnings: Vec::new(),
        })),
    }
}

/// `result` as JSON on one line.
fn line<T: Serialize>(result: Result<Output<T>, Error>) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&match result {
        Ok(output) => Answer::Done(output),
        Err(error) => Answer::Failed(Failure::from(&error)),
    })
}

#[cfg(all(test, unix))]
mod tests;
