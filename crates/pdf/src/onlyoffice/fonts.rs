//! The font watch of the ONLYOFFICE engine (PDF-16): `x2t` knows only the fonts the desktop
//! app listed in `AllFonts.js` at its last start. When a font file is missing from that
//! list, Formwork starts the app hidden before a PDF, so that it lists the fonts again.
//! The check runs when asked, never in the background.

use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use formwork_core::{Warning, appimage, message};

use super::{Install, Os, Suite, THIS_OS};
use crate::process;

/// How long the app has to write the new font list.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(20);

/// How long a private X server has to report its display before it counts as not started.
const XVFB_TIMEOUT: Duration = Duration::from_secs(10);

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

/// The file, beside `AllFonts.js`, where the app records every file it scanned at its last
/// font refresh. `AllFonts.js` itself leaves out faces it already has from another file.
const SCAN_LOG: &str = "fonts.log";

/// The extensions of the font files the check looks for, lower case.
const FONT_EXTENSIONS: [&str; 6] = ["ttf", "ttc", "otf", "otc", "pfb", "pfa"];

/// Appends the font files in `dir` and the folders under it to `found`.
fn font_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            font_files(&path, found);
        } else if path.extension().is_some_and(|extension| {
            let extension = extension.to_string_lossy().to_lowercase();
            FONT_EXTENSIONS.contains(&extension.as_str())
        }) {
            found.push(path);
        }
    }
}

/// `path` as the scan log of `os` is compared with it: on Windows, which ignores case and
/// takes either slash, in lower case with backslashes.
fn path_key(os: Os, path: &str) -> String {
    match os {
        Os::Windows => path.to_lowercase().replace('/', "\\"),
        Os::Mac | Os::Linux => path.to_owned(),
    }
}

/// The font files in `folders` that the scan log beside the font list `list` does not
/// name, nor `known`, the files a past refresh left out of it. A file named through a
/// link counts as named. Without a scan log, every font file is unlisted: a start of the
/// app writes the log.
fn unlisted(list: &Path, known: Option<&Path>, folders: &[PathBuf]) -> Vec<PathBuf> {
    let read =
        |path: &Path| String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).into_owned();
    let log = read(&list.with_file_name(SCAN_LOG));
    let known = known.map(read).unwrap_or_default();
    let listed: HashSet<String> = log
        .lines()
        .chain(known.lines())
        .map(|line| path_key(THIS_OS, line))
        .collect();
    let is_listed = |path: &Path| listed.contains(&path_key(THIS_OS, &path.to_string_lossy()));
    let mut files = Vec::new();
    for folder in folders {
        font_files(folder, &mut files);
    }
    files.retain(|file| {
        !is_listed(file) && !fs::canonicalize(file).is_ok_and(|real| is_listed(&real))
    });
    files
}

/// Whether a font file of `folders` is missing from the font list `list` and from `known`
/// (see [`unlisted`]). A folder that merely changed, a font file touched or a file that is
/// no font, does not make the list stale. A missing list is not stale: it has its own
/// error (PDF-13).
fn is_stale(list: &Path, known: &Path, folders: &[PathBuf]) -> bool {
    list.is_file() && !unlisted(list, Some(known), folders).is_empty()
}

/// The Formwork-owned file that names the font files a refresh of `install`'s font list
/// left out of it, such as those of a folder the app does not scan, so that they do not
/// make the list stale again. It is in the temp folder, never in the app's folders.
fn known_unlisted(install: &Install) -> PathBuf {
    let suite = install.suite.to_string().to_lowercase();
    std::env::temp_dir().join(format!("formwork-fonts-{suite}-unlisted.txt"))
}

/// The warning for the engine list when `install`'s font list is stale (PDF-16).
pub(crate) fn list_warning(install: &Install) -> Option<message::Text> {
    let list = install.font_list.as_deref()?;
    is_stale(list, &known_unlisted(install), &watched()).then(message::pdf_16_stale_list)
}

/// Refreshes the font list of `install` before an export when a font file is missing from
/// it: starts the suite's app hidden, waits for the new list, and closes the instance it
/// started. With the app already running, no way to start it hidden, or no new list in
/// time, the export goes on with the old list and the result is a PDF-16 warning. The
/// files still missing after the start are recorded, so that the next check is not stale
/// again. When `cancelled` says so, the app is closed at once and nothing is recorded.
pub(crate) fn refresh(
    install: &Install,
    list: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Option<Warning> {
    let known = known_unlisted(install);
    let folders = watched();
    if !is_stale(list, &known, &folders) {
        return None;
    }
    let app = app_executable(install);
    if app_running(&app) {
        return Some(Warning::new(message::pdf_16_app_running()));
    }
    let Some(start) = hidden_start(THIS_OS, std::env::var_os("PATH")) else {
        return Some(Warning::new(message::pdf_16_no_hidden_start()));
    };
    let display = match start {
        HiddenStart::Offscreen => None,
        HiddenStart::Xvfb(xvfb) => match PrivateDisplay::start(&xvfb, XVFB_TIMEOUT) {
            Some(display) => Some(display),
            None => return Some(Warning::new(message::pdf_16_not_refreshed())),
        },
    };
    let mut command = app_command(&app, display.as_ref().map(|display| display.name.as_str()));
    command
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
    let before = written(list);
    let Ok(mut child) = command.spawn() else {
        return Some(Warning::new(message::pdf_16_not_refreshed()));
    };
    let refreshed = wait_for_list(&mut child, list, before, cancelled);
    process::kill_tree(&mut child);
    drop(display);
    if cancelled() {
        // The export stops: the list the app had no time to finish says nothing.
        return None;
    }
    let left: String = unlisted(list, None, &folders)
        .iter()
        .map(|file| format!("{}\n", file.display()))
        .collect();
    let _ = fs::write(&known, left);
    (!refreshed).then(|| Warning::new(message::pdf_16_not_refreshed()))
}

/// How the app can start without a window or a stolen focus.
#[derive(Debug, PartialEq, Eq)]
enum HiddenStart {
    /// The Qt `offscreen` platform, on macOS and Windows.
    Offscreen,
    /// A private X server, this `Xvfb` program: on Linux the app insists on an X display,
    /// and its Qt platform choice is ignored.
    Xvfb(PathBuf),
}

/// How the app starts hidden on `os`, given the program folders `path`, or `None` when it
/// cannot: on Linux without `Xvfb`, no start is made rather than opening a window.
fn hidden_start(os: Os, path: Option<std::ffi::OsString>) -> Option<HiddenStart> {
    if os != Os::Linux {
        return Some(HiddenStart::Offscreen);
    }
    std::env::split_paths(&path?)
        .map(|dir| dir.join("Xvfb"))
        .find(|program| program.is_file())
        .map(HiddenStart::Xvfb)
}

/// The command that starts `app` hidden: on the X display `display` when it has one,
/// never the user's, else on the Qt `offscreen` platform.
fn app_command(app: &Path, display: Option<&str>) -> Command {
    let mut command = Command::new(app);
    appimage::user_environment(&mut command);
    match display {
        Some(display) => command
            .env("DISPLAY", display)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("XAUTHORITY"),
        None => command.env("QT_QPA_PLATFORM", "offscreen"),
    };
    command
}

/// A private X server for the hidden start on Linux, stopped when dropped.
struct PrivateDisplay {
    server: Child,
    /// Its display, e.g. `:2`.
    name: String,
}

impl PrivateDisplay {
    /// Starts `xvfb` on a free display, which it picks and reports on its output
    /// (`-displayfd`), reachable only from this computer. `None` when it does not report
    /// a display within `timeout`; the server is then stopped.
    fn start(xvfb: &Path, timeout: Duration) -> Option<Self> {
        let mut server = appimage::user_environment(&mut Command::new(xvfb))
            .args([
                "-displayfd",
                "1",
                "-nolisten",
                "tcp",
                "-screen",
                "0",
                "1280x800x24",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // Read on a thread, so that a server that stays up without a word cannot hang the
        // export. Stopping the server closes the pipe and ends the thread.
        let out = server.stdout.take()?;
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut number = String::new();
            let read = BufReader::new(out).read_line(&mut number);
            let _ = sender.send((read, number));
        });
        let read = receiver.recv_timeout(timeout);
        let (read, number) = read.unwrap_or((Ok(0), String::new()));
        let number = number.trim();
        let display = Self {
            name: format!(":{number}"),
            server,
        };
        let started = matches!(read, Ok(1..))
            && !number.is_empty()
            && number.bytes().all(|byte| byte.is_ascii_digit());
        // When it did not start, dropping it stops it.
        started.then_some(display)
    }
}

impl Drop for PrivateDisplay {
    /// Stops the server gently, so that it removes its socket and lock file, then for
    /// good if it lingers.
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = Command::new("kill")
            .args(["-s", "TERM", &self.server.id().to_string()])
            .stderr(Stdio::null())
            .status();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if self.server.try_wait().ok().flatten().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

/// The change time of `path`, if it can be read.
fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

/// The last change time of the font list `list` and of the scan log beside it.
fn written(list: &Path) -> Option<SystemTime> {
    modified(list).max(modified(&list.with_file_name(SCAN_LOG)))
}

/// Waits until the font list `list` or its scan log is newer than `before` and their
/// folder has been quiet for [`QUIET`]. Whether they were written, when [`REFRESH_TIMEOUT`]
/// ends, the app exits or `cancelled` says so first.
fn wait_for_list(
    child: &mut Child,
    list: &Path,
    before: Option<SystemTime>,
    cancelled: &dyn Fn() -> bool,
) -> bool {
    let folder = list.parent().unwrap_or(Path::new(""));
    let deadline = Instant::now() + REFRESH_TIMEOUT;
    let written = || written(list) > before;
    let mut quiet_since: Option<(SystemTime, Instant)> = None;
    while Instant::now() < deadline && !cancelled() {
        if written() {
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
            break;
        }
        thread::sleep(POLL);
    }
    written()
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

    /// PDF-16: only a font file missing from the app's scan log makes the font list stale;
    /// a touched font file or a new file that is no font does not.
    #[test]
    fn pdf_16_a_font_file_missing_from_the_scan_log_makes_the_list_stale() {
        let dir = tempfile::tempdir().unwrap();
        let fonts = dir.path().join("fonts");
        let nested = fonts.join("vendor/deep");
        fs::create_dir_all(&nested).unwrap();
        let listed = nested.join("Listed.ttf");
        fs::write(&listed, "").unwrap();
        let list = dir.path().join("AllFonts.js");
        // Backdate the list so we never need to open a directory as a file.
        File::create(&list)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();
        let log = format!("ONLYOFFICE_FONTS_VERSION_15\n{}\n", listed.display());
        fs::write(dir.path().join(SCAN_LOG), log).unwrap();
        let folders = [fonts.clone(), dir.path().join("missing")];
        let known = dir.path().join("known.txt");
        assert!(!is_stale(&list, &known, &folders));

        // Both the listed font and the folder with a new README are newer than the list.
        fs::write(nested.join("README.txt"), "").unwrap();
        let list_time = modified(&list).unwrap();
        assert!(modified(&listed).unwrap() > list_time);
        assert!(modified(&nested).unwrap() > list_time);
        assert!(!is_stale(&list, &known, &folders), "nothing new to list");

        // A new font file, its extension in any case.
        let new = fonts.join("New.OTF");
        fs::write(&new, "").unwrap();
        assert!(is_stale(&list, &known, &folders), "a new font");
        assert_eq!(unlisted(&list, None, &folders), std::slice::from_ref(&new));
        assert!(
            !is_stale(&dir.path().join("none.js"), &known, &folders),
            "no list"
        );
        assert!(!is_stale(&list, &known, &[]), "no folder");

        // A refresh that left it out of the list recorded it.
        fs::write(&known, format!("{}\n", new.display())).unwrap();
        assert!(!is_stale(&list, &known, &folders), "known to stay out");

        // Without a scan log, the app has to write one.
        fs::remove_file(dir.path().join(SCAN_LOG)).unwrap();
        assert!(is_stale(&list, &known, &folders));
    }

    /// PDF-16: a font file reached through a link counts as listed by its target.
    #[cfg(unix)]
    #[test]
    fn pdf_16_a_linked_font_file_is_listed_by_its_target() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        let fonts = dir.path().join("fonts");
        fs::create_dir_all(&real).unwrap();
        fs::create_dir_all(&fonts).unwrap();
        let target = real.join("Target.ttf");
        fs::write(&target, "").unwrap();
        std::os::unix::fs::symlink(&target, fonts.join("Link.ttf")).unwrap();
        let list = dir.path().join("AllFonts.js");
        fs::write(&list, "").unwrap();
        let target = fs::canonicalize(&target).unwrap();
        fs::write(dir.path().join(SCAN_LOG), format!("{}\n", target.display())).unwrap();
        assert_eq!(unlisted(&list, None, &[fonts]), Vec::<PathBuf>::new());
    }

    #[test]
    fn windows_paths_are_compared_without_case_or_slash() {
        assert_eq!(
            path_key(Os::Windows, "C:/Windows/Fonts\\ARIAL.TTF"),
            path_key(Os::Windows, "c:\\WINDOWS\\fonts\\arial.ttf")
        );
        assert_ne!(
            path_key(Os::Linux, "/a/B.ttf"),
            path_key(Os::Linux, "/a/b.ttf")
        );
    }

    /// PDF-16: an `Xvfb` that stays up without reporting its display does not hang the
    /// export: it is stopped and the start counts as failed.
    #[cfg(unix)]
    #[test]
    fn pdf_16_a_silent_xvfb_times_out() {
        use std::os::unix::fs::PermissionsExt;

        let bin = tempfile::tempdir().unwrap();
        let fake = bin.path().join("Xvfb");
        fs::write(&fake, "#!/bin/sh\nexec sleep 30\n").unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        let begun = Instant::now();
        assert!(PrivateDisplay::start(&fake, Duration::from_millis(300)).is_none());
        assert!(begun.elapsed() < Duration::from_secs(10));
    }

    /// PDF-16: Linux starts the app hidden only on a private `Xvfb` display; without it,
    /// it makes no start rather than open a window.
    #[test]
    fn pdf_16_linux_starts_the_app_on_a_private_xvfb_display() {
        assert_eq!(hidden_start(Os::Linux, None), None);
        let empty = tempfile::tempdir().unwrap();
        let path = std::env::join_paths([empty.path()]).unwrap();
        assert_eq!(hidden_start(Os::Linux, Some(path)), None);

        let bin = tempfile::tempdir().unwrap();
        fs::write(bin.path().join("Xvfb"), "").unwrap();
        let path = std::env::join_paths([empty.path(), bin.path()]).unwrap();
        assert_eq!(
            hidden_start(Os::Linux, Some(path)),
            Some(HiddenStart::Xvfb(bin.path().join("Xvfb")))
        );
        for os in [Os::Mac, Os::Windows] {
            assert_eq!(hidden_start(os, None), Some(HiddenStart::Offscreen));
        }

        let app = Path::new("/opt/app/DesktopEditors");
        let env = |command: &Command| {
            command
                .get_envs()
                .map(|(name, value)| (name.to_owned(), value.map(ToOwned::to_owned)))
                .collect::<Vec<_>>()
        };
        let on_display = env(&app_command(app, Some(":7")));
        assert!(on_display.contains(&("DISPLAY".into(), Some(":7".into()))));
        assert!(on_display.contains(&("WAYLAND_DISPLAY".into(), None)));
        let offscreen = env(&app_command(app, None));
        assert!(offscreen.contains(&("QT_QPA_PLATFORM".into(), Some("offscreen".into()))));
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
