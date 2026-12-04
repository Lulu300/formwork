//! What the clients of the CLI's hidden helpers share: starting the helper and reading
//! its JSON lines as they come, so that a slow helper can be given up on.

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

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
