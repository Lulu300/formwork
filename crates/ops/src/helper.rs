//! What the clients of the CLI's hidden helpers share: starting the helper and reading
//! its JSON lines as they come, so that a slow helper can be given up on.

use std::cell::RefCell;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use formwork_core::Error;

use crate::diagram::cli_command;

/// Starts `cli` with the helper subcommand `command`, its stdin and stdout piped, with no
/// console window on Windows ([`cli_command`]). On Linux, a just-written executable can
/// fail to start with "Text file busy" while another thread's fork still holds it open, so
/// that error is retried a few times.
pub(crate) fn spawn(cli: &Path, command: &str) -> io::Result<Child> {
    let mut attempt = 0;
    loop {
        let started = cli_command(cli)
            .arg(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        match started {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && attempt < 5 => {
                attempt += 1;
                thread::sleep(Duration::from_millis(20 * attempt));
            }
            started => return started,
        }
    }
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
const CANCEL_POLL: Duration = Duration::from_millis(25);

/// A request to give up the helper runs of one caller, e.g. a preview that a newer edit
/// supersedes. Clones share the flag. Run a render inside [`Cancel::scope`] and call
/// [`Cancel::cancel`] from another thread: the helper is killed and the render fails with
/// an error [`Cancel::caused`] tells apart, which is no message for the user.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

thread_local! {
    /// The cancel of the render running on this thread, if any.
    static CURRENT: RefCell<Option<Cancel>> = const { RefCell::new(None) };
}

impl Cancel {
    /// Asks the renders run in [`Cancel::scope`] to stop.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether [`Cancel::cancel`] was called.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// Runs `render`, whose helper runs on this thread stop once `self` is cancelled.
    pub fn scope<T>(&self, render: impl FnOnce() -> T) -> T {
        let before = CURRENT.with(|current| current.replace(Some(self.clone())));
        let result = render();
        CURRENT.with(|current| *current.borrow_mut() = before);
        result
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

/// Whether the render running on this thread was cancelled.
pub(crate) fn cancelled() -> bool {
    CURRENT.with(|current| current.borrow().as_ref().is_some_and(Cancel::is_cancelled))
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

/// The next line of the helper before `deadline`, looking at the cancel of the render
/// every [`CANCEL_POLL`].
pub(crate) fn next_line(
    lines: &mpsc::Receiver<String>,
    deadline: Instant,
) -> Result<String, NoLine> {
    loop {
        if cancelled() {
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
