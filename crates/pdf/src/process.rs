//! Running an engine: one export at a time per engine (PDF-04), each within a time limit
//! (PDF-05).

use std::env;
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use formwork_core::Error;

use crate::Engine;

/// The time limit of one engine run (SPEC §11).
pub(crate) const TIMEOUT: Duration = Duration::from_secs(120);

/// Waits until no other export uses `engine`, in this process or another one. The lock
/// holds until the returned file is dropped.
///
/// The lock file stays in the temp folder: removing it would let two processes lock two
/// different files of the same name.
pub(crate) fn lock(engine: Engine) -> Result<File, Error> {
    let name = format!("formwork-pdf-{}.lock", engine.id());
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(env::temp_dir().join(name))?;
    file.lock()?;
    Ok(file)
}

/// How an engine run ended.
#[derive(Debug, PartialEq)]
pub(crate) enum Run {
    /// The engine exited by itself, with its console output.
    Exited { success: bool, output: String },
    /// The engine ran past the limit and was killed.
    TimedOut,
}

/// Runs `command` within `limit`, with its console output in `log`. On timeout, the
/// command and every process it started are killed.
pub(crate) fn run(mut command: Command, log: &Path, limit: Duration) -> io::Result<Run> {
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
        if Instant::now() >= deadline {
            kill_tree(&mut child);
            return Ok(Run::TimedOut);
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Kills `child` and the processes it started. Failures are ignored: the process may
/// have ended in the meantime.
///
/// The engine stays in Formwork's process group, so that Ctrl-C in a terminal stops it
/// too. Its descendants (soffice.bin) are found from the process tree instead.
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

    #[test]
    fn run_returns_the_status_and_the_console_output() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.txt");
        let run = run(shell("echo engine said no&& exit 3"), &log, TIMEOUT).unwrap();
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
        let run = run(shell(hang), &log, Duration::from_millis(300)).unwrap();
        assert_eq!(run, Run::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[test]
    fn a_timeout_also_kills_the_processes_the_engine_started() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.txt");
        let run = run(
            shell("sleep 31 & echo $!; wait"),
            &log,
            Duration::from_millis(500),
        )
        .unwrap();
        assert_eq!(run, Run::TimedOut);
        let grandchild = fs::read_to_string(&log).unwrap().trim().to_string();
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

    #[test]
    fn the_lock_is_held_until_dropped() {
        let held = lock(Engine::LibreOffice).unwrap();
        let other = File::open(env::temp_dir().join("formwork-pdf-libreoffice.lock")).unwrap();
        assert!(other.try_lock().is_err());
        drop(held);
        // Waits rather than tries: a process another test starts at this moment holds a
        // copy of the descriptor until it runs its program.
        other.lock().unwrap();
    }
}
