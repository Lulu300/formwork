//! What the clients of the CLI's hidden helpers share: starting the helper and reading
//! its JSON lines as they come, so that a slow helper can be given up on.

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use formwork_core::Error;

use crate::diagram::cli_command;

/// Starts `cli` with the helper subcommand `command`, its stdin and stdout piped, with no
/// console window on Windows ([`cli_command`]).
pub(crate) fn spawn(cli: &Path, command: &str) -> io::Result<Child> {
    start(
        cli_command(cli)
            .arg(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
}

/// Starts `command`. On Linux, a just-written executable can fail to start with "Text file
/// busy" while another thread's fork still holds it open, so that error is retried a few
/// times.
pub(crate) fn start(command: &mut Command) -> io::Result<Child> {
    let mut attempt = 0;
    loop {
        match command.spawn() {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && attempt < 5 => {
                attempt += 1;
                thread::sleep(Duration::from_millis(20 * attempt));
            }
            started => return started,
        }
    }
}

/// How long a page or theme-PDF job may take, from the start of the helper to its result:
/// a 100-page document takes about half a second, so this only stops a stuck helper. An
/// unoptimised build on a loaded machine is far slower, hence the wide margin there.
pub(crate) const TIME_LIMIT: Duration =
    Duration::from_secs(if cfg!(debug_assertions) { 600 } else { 60 });

/// How long a helper that sent its whole answer may take to exit before it is stopped.
pub(crate) const TIME_TO_EXIT: Duration = Duration::from_secs(1);

/// Ends the helper `child`. After a `clean` exchange it exits by itself and is given up to
/// [`TIME_TO_EXIT`]; a slow, confused or cancelled one is killed at once.
pub(crate) fn stop(child: &mut Child, clean: bool) {
    let exit_by = Instant::now() + if clean { TIME_TO_EXIT } else { Duration::ZERO };
    let running = |child: &mut Child| matches!(child.try_wait(), Ok(None));
    while running(child) && Instant::now() < exit_by {
        thread::sleep(Duration::from_millis(1));
    }
    if running(child) {
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// Writes `input` on the helper's stdin from another thread, beside the reading, so that
/// neither pipe fills up; the stdin closes once written.
pub(crate) fn send(child: &mut Child, input: Vec<u8>) {
    let mut stdin = child.stdin.take().expect("stdin is piped");
    thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
}

/// The lines of the helper's stdout, as they come.
pub(crate) fn read_lines(child: &mut Child) -> mpsc::Receiver<String> {
    let stdout = child.stdout.take().expect("stdout is piped");
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    receiver
}

/// How often a client waiting for its helper looks at its [`Cancel`].
pub(crate) const CANCEL_POLL: Duration = Duration::from_millis(25);

/// A request to give up a render, e.g. a preview that a newer edit supersedes. Clones
/// share the flag; a fresh [`Cancel::default`] is never cancelled unless someone calls
/// [`Cancel::cancel`], so the callers that cannot be superseded just pass one. A client
/// waiting for its helper looks at it, kills the helper and gives up with the error
/// [`Cancel::caused`] tells apart, which is no message for the user.
#[derive(Debug, Clone, Default)]
pub struct Cancel {
    /// Set by [`Cancel::cancel`].
    own: Arc<AtomicBool>,
    /// The flags of the cancels this one follows ([`Cancel::follower`]).
    followed: Vec<Arc<AtomicBool>>,
}

/// Two cancels are equal when both are, or both are not, cancelled.
impl PartialEq for Cancel {
    fn eq(&self, other: &Self) -> bool {
        self.is_cancelled() == other.is_cancelled()
    }
}

impl Cancel {
    /// Asks the render holding `self` to stop.
    pub fn cancel(&self) {
        self.own.store(true, Ordering::SeqCst);
    }

    /// Whether [`Cancel::cancel`] was called, on `self` or on a cancel it follows.
    pub fn is_cancelled(&self) -> bool {
        std::iter::once(&self.own)
            .chain(&self.followed)
            .any(|flag| flag.load(Ordering::SeqCst))
    }

    /// A cancel that is cancelled with `self`, and that can also be cancelled alone, e.g.
    /// to stop one render of a conversion when another of its outputs fails.
    pub(crate) fn follower(&self) -> Cancel {
        let mut followed = self.followed.clone();
        followed.push(self.own.clone());
        Cancel {
            own: Arc::default(),
            followed,
        }
    }

    /// Whether `error` is the failure of a cancelled render.
    pub fn caused(error: &Error) -> bool {
        matches!(error, Error::Io(e) if e.kind() == io::ErrorKind::Interrupted)
    }

    /// The failure of a render cancelled.
    pub(crate) fn error() -> Error {
        Error::Io(io::Error::new(io::ErrorKind::Interrupted, "cancelled"))
    }
}

/// Why no line came from a helper.
pub(crate) enum NoLine {
    /// The deadline passed.
    TimedOut,
    /// The helper closed its output.
    Closed,
    /// The render was cancelled.
    Cancelled,
}

/// The next line of the helper before `deadline`, looking at `cancel` every
/// [`CANCEL_POLL`].
pub(crate) fn next_line(
    lines: &mpsc::Receiver<String>,
    deadline: Instant,
    cancel: &Cancel,
) -> Result<String, NoLine> {
    loop {
        if cancel.is_cancelled() {
            return Err(NoLine::Cancelled);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        match lines.recv_timeout(left.min(CANCEL_POLL)) {
            Ok(line) => return Ok(line),
            Err(RecvTimeoutError::Disconnected) => return Err(NoLine::Closed),
            Err(RecvTimeoutError::Timeout) if left <= CANCEL_POLL => return Err(NoLine::TimedOut),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}
