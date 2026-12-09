//! The environment of the programs Formwork starts when it runs from an AppImage. The
//! AppImage's start scripts point the library, program, Python and GTK variables into the
//! AppImage, for the app, and start it in its own folder; a program of the system, such
//! as LibreOffice, fails with them (PDF-11).

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// Variables the start scripts set to a value that is not a path, without keeping the
/// user's: the GTK theme of the app's window, and Python's bytecode switch.
const SET_WITHOUT_PATH: &[&str] = &["GTK_THEME", "PYTHONDONTWRITEBYTECODE"];

/// Whether Formwork runs from an AppImage on Linux, whose runtime sets `APPDIR` to the
/// folder it mounts.
pub fn running() -> bool {
    appdir().is_some()
}

/// Gives `command` the environment the user had before the AppImage started Formwork, and
/// the user's working folder (`OWD`, set by the runtime). Does nothing outside an
/// AppImage and on macOS and Windows.
pub fn user_environment(command: &mut Command) -> &mut Command {
    let Some(appdir) = appdir() else {
        return command;
    };
    for (name, value) in changes(env::vars_os(), &appdir) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    if let Some(folder) = env::var_os("OWD").filter(|folder| Path::new(folder).is_dir()) {
        command.current_dir(folder);
    }
    command
}

/// The folder the AppImage is mounted at, on Linux only.
fn appdir() -> Option<String> {
    cfg!(target_os = "linux")
        .then(|| env::var("APPDIR").ok())
        .flatten()
        .filter(|dir| !dir.is_empty())
}

/// What becomes of each variable of `vars` that the AppImage in `appdir` changed: its
/// value without the entries inside `appdir`, or `None` to remove it. The start scripts
/// keep no original value, so the user's entries are what is left once the AppImage's are
/// gone.
fn changes(
    vars: impl Iterator<Item = (OsString, OsString)>,
    appdir: &str,
) -> Vec<(OsString, Option<String>)> {
    vars.filter_map(|(name, value)| {
        if SET_WITHOUT_PATH.iter().any(|set| name == *set) {
            return Some((name, None));
        }
        let value = without_appdir(value.to_str()?, appdir)?;
        Some((name, (!value.is_empty()).then_some(value)))
    })
    .collect()
}

/// `value`, a list of paths, without its entries inside `appdir` and the empty entries
/// the start scripts' joins leave; `None` when it has no entry inside `appdir`.
fn without_appdir(value: &str, appdir: &str) -> Option<String> {
    let inside = |entry: &&str| Path::new(entry).starts_with(appdir);
    value.split(':').any(|entry| inside(&entry)).then(|| {
        let outside: Vec<&str> = value
            .split(':')
            .filter(|entry| !entry.is_empty() && !inside(entry))
            .collect();
        outside.join(":")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPDIR: &str = "/tmp/.mount_FormwoXYZ";

    fn changed(vars: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
        let vars = vars.iter().map(|(name, value)| (name.into(), value.into()));
        changes(vars, APPDIR)
            .into_iter()
            .map(|(name, value)| (name.into_string().expect("name"), value))
            .collect()
    }

    #[test]
    fn the_user_entries_are_restored_and_the_appimage_ones_removed() {
        let changes = changed(&[
            // Restored: the AppImage's entries before the user's.
            (
                "PATH",
                "/tmp/.mount_FormwoXYZ/usr/bin/:/tmp/.mount_FormwoXYZ/bin/:/usr/bin:/bin",
            ),
            (
                "XDG_DATA_DIRS",
                "/tmp/.mount_FormwoXYZ/usr/share/:/usr/share:",
            ),
            // Removed: only the AppImage's entries, and the empty one of a join.
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_FormwoXYZ/usr/lib/:/tmp/.mount_FormwoXYZ/lib64/:",
            ),
            ("GTK_PATH", "/tmp/.mount_FormwoXYZ//usr/lib/gtk-3.0"),
            ("PYTHONHOME", "/tmp/.mount_FormwoXYZ/usr/"),
            ("APPDIR", APPDIR),
            ("GTK_THEME", "Adwaita:dark"),
            ("PYTHONDONTWRITEBYTECODE", "1"),
            // Untouched: the user's own, and a folder that only starts like the mount.
            ("HOME", "/home/me"),
            ("APPIMAGE", "/home/me/Formwork.AppImage"),
            ("OWD", "/home/me/notes"),
            ("OTHER", "/tmp/.mount_FormwoXYZW/lib:/opt/lib"),
        ]);
        let restored = |value: &str| Some(value.to_owned());
        assert_eq!(
            changes,
            [
                ("PATH".into(), restored("/usr/bin:/bin")),
                ("XDG_DATA_DIRS".into(), restored("/usr/share")),
                ("LD_LIBRARY_PATH".into(), None),
                ("GTK_PATH".into(), None),
                ("PYTHONHOME".into(), None),
                ("APPDIR".into(), None),
                ("GTK_THEME".into(), None),
                ("PYTHONDONTWRITEBYTECODE".into(), None),
            ]
        );
    }

    #[test]
    fn outside_an_appimage_the_environment_is_kept() {
        // `APPDIR` is unset in the test process, and ignored outside Linux.
        assert!(!running());
        let mut command = Command::new("true");
        user_environment(&mut command);
        assert_eq!(command.get_envs().count(), 0);
        assert_eq!(command.get_current_dir(), None);
    }
}
