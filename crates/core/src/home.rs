//! The Formwork folder: where the profiles and the engines' work files live.

use std::env;
use std::path::PathBuf;

use directories::ProjectDirs;

/// Environment variable that moves the Formwork folder, e.g. for tests or portable installs.
pub const HOME_VARIABLE: &str = "FORMWORK_HOME";

/// The Formwork folder: `$FORMWORK_HOME` when the variable is set, else the OS config
/// folder of the app `Formwork` (for example `~/Library/Application Support/Formwork` on
/// macOS). Without a home folder, `.formwork` in the current folder.
pub fn formwork_home() -> PathBuf {
    match env::var_os(HOME_VARIABLE).filter(|dir| !dir.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => ProjectDirs::from("", "", "Formwork").map_or_else(
            || PathBuf::from(".formwork"),
            |dirs| dirs.config_dir().into(),
        ),
    }
}
