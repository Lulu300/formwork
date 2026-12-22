//! Running an engine: one export at a time per engine (PDF-04), each within a time limit
//! (PDF-05), and stopped at once when its caller cancels the export.

use std::env;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use formwork_core::Error;

use crate::Engine;

/// The time limit of one engine run (SPEC §11).
pub(crate) const TIMEOUT: Duration = Duration::from_secs(120);

/// How often a running export looks at its cancel.
pub(crate) const POLL: Duration = Duration::from_millis(50);

/// Waits until no other export uses `engine`, in this process or another one, unless
/// `cancelled` says to give up first. The lock holds until the returned file is dropped.
///
/// The lock file stays in the temp folder: removing it would let two processes lock two
/// different files of the same name.
pub(crate) fn lock(engine: Engine, cancelled: &dyn Fn() -> bool) -> Result<File, Error> {
    let file = lock_file(engine)?;
    loop {
        if cancelled() {
            return Err(crate::cancelled_error());
        }
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) => thread::sleep(POLL),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
    }
}

/// The lock of `engine` when no export uses it now ([`lock`]).
pub(crate) fn lock_if_free(engine: Engine) -> Option<File> {
    let file = lock_file(engine).ok()?;
    file.try_lock().is_ok().then_some(file)
}

/// The lock file of `engine`, open and not locked.
fn lock_file(engine: Engine) -> io::Result<File> {
    let name = format!("formwork-pdf-{}.lock", engine.id());
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(env::temp_dir().join(name))
}

/// How an engine run ended.
#[derive(Debug, PartialEq)]
pub(crate) enum Run {
    /// The engine exited by itself, with its console output.
    Exited { success: bool, output: String },
    /// The engine ran past the limit and was killed.
    TimedOut,
    /// The caller cancelled the export: the engine was killed, or never started.
    Cancelled,
}

/// Runs `command` within `limit`, with its console output in `log`. On timeout, or as soon
/// as `cancelled` says so, the command and every process it started are killed.
pub(crate) fn run(
    mut command: Command,
    log: &Path,
    limit: Duration,
    cancelled: &dyn Fn() -> bool,
) -> io::Result<Run> {
    if cancelled() {
        return Ok(Run::Cancelled);
    }
    let file = File::create(log)?;
    command
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(file);
    let mut child = command.spawn()?;
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait()? {
            let output = String::from_utf8_lossy(&fs::read(log)?).trim().to_string();
            return Ok(Run::Exited {
                success: status.success(),
                output,
            });
        }
        if cancelled() {
            kill_tree(&mut child);
            return Ok(Run::Cancelled);
        }
        if Instant::now() >= deadline {
            kill_tree(&mut child);
            return Ok(Run::TimedOut);
        }
        thread::sleep(POLL);
    }
}

/// Kills `child` and the processes it started. Failures are ignored: the process may
/// have ended in the meantime.
///
/// The engine stays in Formwork's process group, so that Ctrl-C in a terminal, or the
/// caller of a job helper that was killed (`formwork_ops::job`), stops it too. Its
/// descendants (soffice.bin) are found from the process tree instead: the whole tree is
/// killed, on Windows too.
pub(crate) fn kill_tree(child: &mut Child) {
    #[cfg(unix)]
    {
        // All of them first: a killed parent hands its children to init.
        let pids: Vec<String> = descendants(child.id()).iter().map(u32::to_string).collect();
        if !pids.is_empty() {
            let _ = formwork_core::appimage::user_environment(&mut Command::new("kill"))
                .args(["-s", "KILL"])
                .args(&pids)
                .stderr(Stdio::null())
                .status();
        }
    }
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &child.id().to_string()])
        // A helper process reads its stdin meanwhile, which would block a program that
        // inherits it (`formwork_ops::job`).
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

/// The children of `pid`, their children, and so on.
#[cfg(unix)]
fn descendants(pid: u32) -> Vec<u32> {
    let Ok(output) = formwork_core::appimage::user_environment(&mut Command::new("ps"))
        .args(["-A", "-o", "pid=,ppid="])
        .output()
    else {
        return Vec::new();
    };
    let processes: Vec<(u32, u32)> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace().map(str::parse);
            Some((fields.next()?.ok()?, fields.next()?.ok()?))
        })
        .collect();
    let mut found = vec![pid];
    let mut next = 0;
    while next < found.len() {
        let parent = found[next];
        found.extend(processes.iter().filter(|p| p.1 == parent).map(|p| p.0));
        next += 1;
    }
    found.remove(0);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shell command line: `sh -c` on Unix, `cmd /C` on Windows.
    fn shell(line: &str) -> Command {
        let (shell, flag) = if cfg!(windows) {
            ("cmd", "/C")
        } else {
            ("sh", "-c")
        };
        let mut command = Command::new(shell);
        command.args([flag, line]);
        command
    }

    /// A cancel that is never given.
    fn never() -> bool {
        false
    }

    #[test]
    fn run_returns_the_status_and_the_console_output() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.txt");
        let run = run(shell("echo engine said no&& exit 3"), &log, TIMEOUT, &never).unwrap();
        assert_eq!(
            run,
            Run::Exited {
                success: false,
                output: "engine said no".into()
            }
        );
    }

    #[test]
    fn run_kills_an_engine_that_takes_too_long() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.txt");
        let hang = if cfg!(windows) {
            "ping -n 30 127.0.0.1"
        } else {
            "sleep 30"
        };
        let start = Instant::now();
        let run = run(shell(hang), &log, Duration::from_millis(300), &never).unwrap();
        assert_eq!(run, Run::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    /// An engine that starts a process of its own and prints its id, then waits for it.
    #[cfg(unix)]
    const PARENT: &str = "sleep 31 & echo $!; wait";

    /// Asserts that the process whose id the engine printed in `log` stops within 5 s.
    #[cfg(unix)]
    fn assert_stopped(log: &Path) {
        let grandchild = fs::read_to_string(log).unwrap().trim().to_string();
        // A killed process stays a zombie (`Z`) until init reaps it, which a container's
        // first process may never do: a zombie counts as stopped.
        let alive = || {
            let output = Command::new("ps")
                .args(["-o", "stat=", "-p", &grandchild])
                .output()
                .unwrap();
            let state = String::from_utf8_lossy(&output.stdout).trim().to_string();
            !state.is_empty() && !state.starts_with('Z')
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while alive() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(!alive(), "process {grandchild} still runs");
    }

    #[cfg(unix)]
    #[test]
    fn a_timeout_also_kills_the_processes_the_engine_started() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.txt");
        let run = run(shell(PARENT), &log, Duration::from_millis(500), &never).unwrap();
        assert_eq!(run, Run::TimedOut);
        assert_stopped(&log);
    }

    /// A cancel stops the engine and the processes it started at once, long before the
    /// time limit; an export cancelled before its start starts nothing.
    #[cfg(unix)]
    #[test]
    fn a_cancel_kills_the_engine_and_the_processes_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.txt");
        // Cancelled once the engine has printed the id of its process.
        let printed = || fs::metadata(&log).is_ok_and(|m| m.len() > 0);
        let start = Instant::now();
        let cancelled = run(shell(PARENT), &log, TIMEOUT, &printed).unwrap();
        assert_eq!(cancelled, Run::Cancelled);
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_stopped(&log);

        let unused = dir.path().join("unused.txt");
        let never_started = run(shell("echo started"), &unused, TIMEOUT, &|| true).unwrap();
        assert_eq!(never_started, Run::Cancelled);
        assert!(!unused.exists());
    }

    /// An export waiting for another one of its engine gives up when cancelled.
    #[test]
    fn a_cancel_stops_the_wait_for_the_lock() {
        let held = lock(Engine::Word, &never).unwrap();
        let polls = std::cell::Cell::new(0);
        let third_poll = || {
            polls.set(polls.get() + 1);
            polls.get() >= 3
        };
        let Err(Error::Io(error)) = lock(Engine::Word, &third_poll) else {
            panic!("the wait was not cancelled");
        };
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        assert_eq!(polls.get(), 3);
        drop(held);
    }

    #[test]
    fn the_lock_is_held_until_dropped() {
        let held = lock(Engine::LibreOffice, &never).unwrap();
        let other = File::open(env::temp_dir().join("formwork-pdf-libreoffice.lock")).unwrap();
        assert!(other.try_lock().is_err());
        drop(held);
        // Waits rather than tries: a process another test starts at this moment holds a
        // copy of the descriptor until it runs its program.
        other.lock().unwrap();
    }
}
