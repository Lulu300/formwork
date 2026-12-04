//! The `formwork` CLI installed with the app, as Settings › Command line and AI shows it,
//! so that an app user can run it in a terminal and connect an AI agent to its MCP server.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

use formwork_ops::diagram::cli_command;
use serde::Serialize;
use tauri::State;

use crate::commands::DiagramCli;

/// The link the macOS installer makes to the CLI inside the app, on the terminal's `PATH`.
const MACOS_LINK: &str = "/usr/local/bin/formwork";

/// How long the CLI may take to print its version.
const VERSION_TIMEOUT: Duration = Duration::from_secs(5);

/// The CLI installed with the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandLine {
    /// The CLI to name in commands and agent settings: on macOS the link of the installer
    /// when it leads to the app's CLI, else the app's CLI itself. `None` when the OS cannot
    /// say where the app is.
    pub path: Option<PathBuf>,
    /// What `<path> --version` printed, e.g. `formwork 4.0.4`; `None` when the CLI is
    /// missing or does not answer.
    pub version: Option<String>,
    /// macOS only: the link the installer makes on the terminal's `PATH`; `None` elsewhere.
    pub link: Option<PathBuf>,
    /// The link is missing or leads to another copy, so a terminal does not find this CLI
    /// as `formwork`.
    pub link_missing: bool,
    /// The OS, as Rust names it: `macos`, `windows` or `linux`.
    pub os: &'static str,
}

/// The CLI installed with the app, whether it answers, and the OS, for the agent setups.
#[tauri::command(async)]
pub fn command_line(cli: State<'_, DiagramCli>) -> CommandLine {
    let link = cfg!(target_os = "macos").then(|| Path::new(MACOS_LINK));
    find(cli.0.as_deref(), link)
}

/// The CLI to show for the app's CLI `cli`, preferring `link` when it leads there.
fn find(cli: Option<&Path>, link: Option<&Path>) -> CommandLine {
    let linked = link.filter(|link| match (fs::canonicalize(link), cli) {
        (Ok(target), Some(cli)) => fs::canonicalize(cli).is_ok_and(|cli| cli == target),
        _ => false,
    });
    let path = linked.or(cli).map(Path::to_path_buf);
    CommandLine {
        version: path.as_deref().and_then(version),
        link: link.map(Path::to_path_buf),
        link_missing: link.is_some() && linked.is_none(),
        path,
        os: std::env::consts::OS,
    }
}

/// What `cli --version` prints when it succeeds within [`VERSION_TIMEOUT`].
fn version(cli: &Path) -> Option<String> {
    let mut child = cli_command(cli)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + VERSION_TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(20));
    };
    let mut printed = String::new();
    child.stdout.take()?.read_to_string(&mut printed).ok()?;
    let printed = printed.trim();
    (status.success() && !printed.is_empty()).then(|| printed.to_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    /// A stand-in CLI: a shell script with `body`.
    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("script");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("executable");
        path
    }

    // One test, so that no other test of this binary starts a process while a script is
    // open for writing (ETXTBSY).
    #[test]
    fn the_cli_is_shown_with_its_version_through_the_link_that_leads_to_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        let cli = script(dir.path(), "formwork", "echo 'formwork 9.9.9'");
        let link = dir.path().join("link");

        // No link: the app's CLI, which answers.
        let found = find(Some(&cli), None);
        assert_eq!(found.path.as_deref(), Some(cli.as_path()));
        assert_eq!(found.version.as_deref(), Some("formwork 9.9.9"));
        assert!(!found.link_missing);

        // A link to it is preferred.
        symlink(&cli, &link).expect("link");
        let found = find(Some(&cli), Some(&link));
        assert_eq!(found.path.as_deref(), Some(link.as_path()));
        assert_eq!(found.version.as_deref(), Some("formwork 9.9.9"));
        assert!(!found.link_missing);

        // A link to another CLI is not.
        let other = script(dir.path(), "other", "echo 'formwork 1.0.0'");
        fs::remove_file(&link).expect("unlink");
        symlink(&other, &link).expect("link");
        let found = find(Some(&cli), Some(&link));
        assert_eq!(found.path.as_deref(), Some(cli.as_path()));
        assert!(found.link_missing);
        assert_eq!(found.link.as_deref(), Some(link.as_path()));

        // A CLI that fails, or is missing, has no version; the missing one is still named.
        let failing = script(dir.path(), "failing", "exit 1");
        assert_eq!(find(Some(&failing), None).version, None);
        let missing = dir.path().join("missing");
        let found = find(Some(&missing), Some(&link));
        assert_eq!(found.path.as_deref(), Some(missing.as_path()));
        assert_eq!(found.version, None);
        assert!(found.link_missing);

        // Without a CLI, nothing is named.
        let found = find(None, None);
        assert_eq!((found.path, found.link), (None, None));
    }
}
