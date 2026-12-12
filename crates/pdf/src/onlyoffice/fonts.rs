//! The font watch of the ONLYOFFICE engine (PDF-16): `x2t` knows only the fonts the desktop
//! app listed in `AllFonts.js` at its last start. When a font folder is newer than that
//! list, Formwork starts the app hidden before a PDF, so that it lists the fonts again.
//! The check runs when asked, never in the background.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use formwork_core::{Warning, appimage, message};

use super::{Install, Os, Suite, THIS_OS};
use crate::process;

/// How long the app has to write the new font list.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(20);

/// How often the folder of the font list is looked at while waiting.
const POLL: Duration = Duration::from_millis(250);

/// How long the font folder of the app must stay unchanged before the app is closed, so
/// that no file it writes after `AllFonts.js` is cut.
const QUIET: Duration = Duration::from_millis(1500);

/// What the user chose in Settings; the CLI and the MCP server keep the defaults.
struct Watch {
    /// Whether a stale font list is refreshed and reported.
    enabled: bool,
    /// The folders added to the default ones of this OS.
    extra: Vec<PathBuf>,
}

static WATCH: Mutex<Watch> = Mutex::new(Watch {
    enabled: true,
    extra: Vec::new(),
});

/// Turns the font watch on or off, and sets the folders it watches besides the default
/// ones. The default is on, with no extra folder.
pub(crate) fn set_watch(enabled: bool, extra: Vec<PathBuf>) {
    *WATCH.lock().unwrap_or_else(PoisonError::into_inner) = Watch { enabled, extra };
}

/// The font folders of `os`, given the user's home, the Windows folder and the local app
/// data folder. A folder that does not exist is no problem: the check skips it.
fn default_folders(
    os: Os,
    home: Option<&Path>,
    windows: Option<&Path>,
    local_data: Option<&Path>,
) -> Vec<PathBuf> {
    let under = |base: Option<&Path>, rest: &str| base.map(|base| base.join(rest));
    let fixed = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<Vec<_>>();
    let (system, user) = match os {
        Os::Mac => (
            fixed(&["/System/Library/Fonts", "/Library/Fonts"]),
            vec![under(home, "Library/Fonts")],
        ),
        Os::Windows => (
            vec![windows.unwrap_or(Path::new(r"C:\Windows")).join("Fonts")],
            vec![under(local_data, r"Microsoft\Windows\Fonts")],
        ),
        Os::Linux => (
            fixed(&["/usr/share/fonts", "/usr/local/share/fonts"]),
            vec![under(home, ".local/share/fonts"), under(home, ".fonts")],
        ),
    };
    system
        .into_iter()
        .chain(user.into_iter().flatten())
        .collect()
}

/// The default font folders of this OS.
pub(crate) fn default_folders_here() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    default_folders(
        THIS_OS,
        var("HOME").as_deref(),
        var("SystemRoot").as_deref(),
        var("LOCALAPPDATA").as_deref(),
    )
}

/// The folders to watch now: none when the watch is off.
fn watched() -> Vec<PathBuf> {
    let watch = WATCH.lock().unwrap_or_else(PoisonError::into_inner);
    if !watch.enabled {
        return Vec::new();
    }
    let mut folders = default_folders_here();
    folders.extend(watch.extra.iter().cloned());
    folders
}

/// The newest change time among `dir` and the folders under it. A folder changes when a
/// font file is added to it or removed from it.
fn newest_change(dir: &Path) -> Option<SystemTime> {
    let own = fs::metadata(dir).and_then(|meta| meta.modified()).ok()?;
    let below = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| newest_change(&entry.path()));
    below.chain([own]).max()
}

/// Whether a folder of `folders` is newer than the font list `list` and than `marker`, the
/// time of the last refresh that left the list as it was: the app rewrites its list only
/// when the set of fonts changed. A missing list is not stale: it has its own error (PDF-13).
fn is_stale(list: &Path, marker: &Path, folders: &[PathBuf]) -> bool {
    let Some(listed) = modified(list) else {
        return false;
    };
    let seen = listed.max(modified(marker).unwrap_or(SystemTime::UNIX_EPOCH));
    folders
        .iter()
        .filter_map(|folder| newest_change(folder))
        .any(|changed| changed > seen)
}

/// The Formwork-owned file whose change time records a refresh of `install`'s font list that
/// changed nothing. It is in the temp folder, never in the app's folders.
fn marker(install: &Install) -> PathBuf {
    let suite = install.suite.to_string().to_lowercase();
    std::env::temp_dir().join(format!("formwork-fonts-{suite}.stamp"))
}

/// The warning for the engine list when `install`'s font list is stale (PDF-16).
pub(crate) fn list_warning(install: &Install) -> Option<message::Text> {
    let list = install.font_list.as_deref()?;
    is_stale(list, &marker(install), &watched()).then(message::pdf_16_stale_list)
}

/// Refreshes the font list of `install` before an export when a font folder is newer than
/// it: starts the suite's app hidden, waits for the new list, and closes the instance it
/// started. With the app already running, no way to start it hidden, or no new list in
/// time, the export goes on with the old list and the result is a PDF-16 warning. A start
/// that leaves the list unchanged is recorded, so that the next check is not stale again.
pub(crate) fn refresh(install: &Install, list: &Path) -> Option<Warning> {
    let marker = marker(install);
    if !is_stale(list, &marker, &watched()) {
        return None;
    }
    let app = app_executable(install);
    if app_running(&app) {
        return Some(Warning::new(message::pdf_16_app_running()));
    }
    let Some(mut command) = hidden_launch(&app, THIS_OS, std::env::var_os("PATH")) else {
        return Some(Warning::new(message::pdf_16_no_hidden_start()));
    };
    let before = modified(list);
    appimage::user_environment(&mut command)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW`, from the Windows process creation flags.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(mut child) = command.spawn() else {
        return Some(Warning::new(message::pdf_16_not_refreshed()));
    };
    let listed = wait_for_list(&mut child, list, before);
    process::kill_tree(&mut child);
    if listed {
        return None;
    }
    let _ = fs::write(&marker, "");
    Some(Warning::new(message::pdf_16_not_refreshed()))
}

/// The command that starts `app` on `os` without a window or a stolen focus, or `None`
/// when that is not possible. The Qt `offscreen` platform does it on macOS and Windows. On
/// Linux the app insists on an X display, so `xvfb-run`, found in `path`, gives it a
/// private one; without it, no start is made rather than opening a window.
fn hidden_launch(app: &Path, os: Os, path: Option<std::ffi::OsString>) -> Option<Command> {
    if os != Os::Linux {
        let mut command = Command::new(app);
        command.env("QT_QPA_PLATFORM", "offscreen");
        return Some(command);
    }
    let xvfb = std::env::split_paths(&path?)
        .map(|dir| dir.join("xvfb-run"))
        .find(|program| program.is_file())?;
    let mut command = Command::new(xvfb);
    command.arg("-a").arg(app);
    Some(command)
}

/// The change time of `path`, if it can be read.
fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

/// Waits until `list` is newer than `before` and its folder has been quiet for [`QUIET`].
/// False on timeout or when the app exits first.
fn wait_for_list(child: &mut Child, list: &Path, before: Option<SystemTime>) -> bool {
    let folder = list.parent().unwrap_or(Path::new(""));
    let deadline = Instant::now() + REFRESH_TIMEOUT;
    let mut quiet_since: Option<(SystemTime, Instant)> = None;
    while Instant::now() < deadline {
        if modified(list) > before {
            let changed = newest_file_change(folder);
            match quiet_since {
                Some((last, since)) if Some(last) == changed => {
                    if since.elapsed() >= QUIET {
                        return true;
                    }
                }
                _ => quiet_since = changed.map(|last| (last, Instant::now())),
            }
        }
        if child.try_wait().ok().flatten().is_some() {
            return modified(list) > before;
        }
        thread::sleep(POLL);
    }
    false
}

/// The newest change time of the files in `dir`.
fn newest_file_change(dir: &Path) -> Option<SystemTime> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| modified(&entry.path()))
        .max()
}

/// The desktop app of `install`, which sits beside its `converter` folder.
fn app_executable(install: &Install) -> PathBuf {
    let converter = install.x2t.parent().unwrap_or(Path::new(""));
    match THIS_OS {
        // `<app>/Contents/Resources/converter/x2t`, and the app in `Contents/MacOS`.
        Os::Mac => {
            let name = match install.suite {
                Suite::OnlyOffice => "ONLYOFFICE",
                Suite::EuroOffice => "Nextcloud Office",
            };
            converter.join("../../MacOS").join(name)
        }
        Os::Windows => converter.join("../DesktopEditors.exe"),
        Os::Linux => converter.join("../DesktopEditors"),
    }
}

/// Whether the program `app` is running now, for any user of this computer.
fn app_running(app: &Path) -> bool {
    #[cfg(windows)]
    {
        let name = app.file_name().unwrap_or_default().to_string_lossy();
        let filter = format!("IMAGENAME eq {name}");
        Command::new("tasklist")
            .args(["/FI", &filter, "/NH"])
            .output()
            .is_ok_and(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .to_lowercase()
                    .contains(&name.to_lowercase())
            })
    }
    #[cfg(not(windows))]
    {
        let Ok(output) = appimage::user_environment(&mut Command::new("ps"))
            .args(["-A", "-o", "command="])
            .output()
        else {
            return false;
        };
        // The path as the process lists it has no `..` in it.
        let app = clean(app);
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.starts_with(&app))
    }
}

/// `path` as text without its `.` and `..` parts.
#[cfg(not(windows))]
fn clean(path: &Path) -> String {
    use std::path::Component;
    let mut parts = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                parts.pop();
            }
            Component::CurDir => {}
            other => parts.push(other),
        }
    }
    parts.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::Duration;

    use super::*;

    /// Sets the change time of `path`.
    fn touch(path: &Path, time: SystemTime) {
        File::options()
            .write(true)
            .open(path)
            .or_else(|_| File::open(path))
            .unwrap()
            .set_modified(time)
            .unwrap();
    }

    #[test]
    fn the_default_folders_of_each_os() {
        let home = Path::new("/h");
        assert_eq!(
            default_folders(Os::Mac, Some(home), None, None),
            [
                "/System/Library/Fonts",
                "/Library/Fonts",
                "/h/Library/Fonts"
            ]
            .map(PathBuf::from)
        );
        assert_eq!(
            default_folders(
                Os::Windows,
                None,
                Some(Path::new(r"D:\Win")),
                Some(Path::new(r"C:\L"))
            ),
            [
                Path::new(r"D:\Win").join("Fonts"),
                Path::new(r"C:\L").join(r"Microsoft\Windows\Fonts")
            ]
        );
        assert_eq!(
            default_folders(Os::Linux, Some(home), None, None),
            [
                "/usr/share/fonts",
                "/usr/local/share/fonts",
                "/h/.local/share/fonts",
                "/h/.fonts"
            ]
            .map(PathBuf::from)
        );
        // Without a home, only the system folders are left.
        assert_eq!(default_folders(Os::Linux, None, None, None).len(), 2);
    }

    /// PDF-16: a font folder, or a folder under it, newer than the font list makes it stale.
    #[test]
    fn pdf_16_a_folder_newer_than_the_font_list_is_stale() {
        let dir = tempfile::tempdir().unwrap();
        let fonts = dir.path().join("fonts");
        let nested = fonts.join("vendor/deep");
        fs::create_dir_all(&nested).unwrap();
        let list = dir.path().join("AllFonts.js");
        fs::write(&list, "").unwrap();
        let now = SystemTime::now();
        let ago = |seconds| now - Duration::from_secs(seconds);
        let folders = [fonts.clone(), dir.path().join("missing")];
        let marker = dir.path().join("marker");

        touch(&fonts, ago(300));
        touch(&fonts.join("vendor"), ago(300));
        touch(&nested, ago(300));
        touch(&list, ago(100));
        assert!(!is_stale(&list, &marker, &folders));

        touch(&nested, ago(10));
        assert!(is_stale(&list, &marker, &folders), "a subfolder changed");
        touch(&nested, ago(300));
        touch(&fonts, ago(10));
        assert!(is_stale(&list, &marker, &folders), "the folder changed");

        touch(&list, ago(1));
        assert!(
            !is_stale(&list, &marker, &folders),
            "the list was written after"
        );
        assert!(
            !is_stale(&dir.path().join("none.js"), &marker, &folders),
            "no list"
        );
        assert!(!is_stale(&list, &marker, &[]), "no folder");

        // A refresh that left the list as it was is recorded: the folder is no longer newer.
        touch(&list, ago(100));
        touch(&fonts, ago(10));
        assert!(is_stale(&list, &marker, &folders));
        fs::write(&marker, "").unwrap();
        touch(&marker, ago(5));
        assert!(!is_stale(&list, &marker, &folders), "unchanged refresh");
        touch(&fonts, ago(2));
        assert!(is_stale(&list, &marker, &folders), "a later change");
    }

    /// PDF-16: Linux starts the app hidden only inside `xvfb-run`; it never opens a window.
    #[test]
    fn pdf_16_linux_without_xvfb_run_makes_no_start() {
        let app = Path::new("/opt/app/DesktopEditors");
        assert!(hidden_launch(app, Os::Linux, None).is_none());
        let empty = tempfile::tempdir().unwrap();
        let path = std::env::join_paths([empty.path()]).unwrap();
        assert!(hidden_launch(app, Os::Linux, Some(path)).is_none());

        let bin = tempfile::tempdir().unwrap();
        fs::write(bin.path().join("xvfb-run"), "").unwrap();
        let path = std::env::join_paths([bin.path()]).unwrap();
        let command = hidden_launch(app, Os::Linux, Some(path)).unwrap();
        assert_eq!(command.get_program(), bin.path().join("xvfb-run"));
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["-a", "/opt/app/DesktopEditors"]
        );

        let command = hidden_launch(app, Os::Mac, None).unwrap();
        assert_eq!(command.get_program(), app);
    }

    #[test]
    fn the_watch_can_be_turned_off_and_takes_extra_folders() {
        set_watch(false, vec!["/x".into()]);
        assert!(watched().is_empty());
        set_watch(true, vec!["/x".into()]);
        assert_eq!(watched().last(), Some(&PathBuf::from("/x")));
        assert!(watched().len() > 1);
        set_watch(true, Vec::new());
    }

    #[test]
    fn the_app_sits_beside_the_converter_folder() {
        let install = |suite, x2t: &str| Install {
            suite,
            x2t: PathBuf::from(x2t),
            font_list: None,
        };
        let app = app_executable(&install(
            Suite::OnlyOffice,
            "/Applications/ONLYOFFICE.app/Contents/Resources/converter/x2t",
        ));
        #[cfg(not(windows))]
        assert_eq!(
            clean(&app),
            if THIS_OS == Os::Mac {
                "/Applications/ONLYOFFICE.app/Contents/MacOS/ONLYOFFICE"
            } else {
                "/Applications/ONLYOFFICE.app/Contents/Resources/DesktopEditors"
            }
        );
        #[cfg(windows)]
        assert!(app.ends_with("DesktopEditors.exe"));
    }
}
