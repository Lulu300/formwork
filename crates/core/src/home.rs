//! The Formwork folder: where the settings, the profiles and the engines' work files live.

use std::env;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::message;

/// Environment variable that moves the Formwork folder, e.g. for tests or portable installs.
pub const HOME_VARIABLE: &str = "FORMWORK_HOME";

/// Name of the settings file shared by the CLI, the MCP server and the app (D12).
pub const CONFIG_FILE: &str = "config.json";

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

/// The settings of `config.json` in the Formwork folder. A missing file means the defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Folder of the installed profiles, in place of `profiles/` in the Formwork folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profiles_dir: Option<PathBuf>,
}

impl Config {
    /// Reads `config.json` of the Formwork folder `home`; the defaults when it is missing.
    /// A file that cannot be read or parsed is an error naming it.
    pub fn load(home: &Path) -> Result<Config, Error> {
        let path = home.join(CONFIG_FILE);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Config::default()),
            Err(e) => return Err(config_error(&path, e)),
        };
        serde_json::from_slice(&bytes).map_err(|e| config_error(&path, e))
    }

    /// Writes `config.json` of the Formwork folder `home`, replacing it atomically.
    pub fn save(&self, home: &Path) -> Result<(), Error> {
        let json = serde_json::to_vec_pretty(self).expect("the config serializes to JSON");
        write_atomic(&home.join(CONFIG_FILE), &json)
    }
}

/// The default profile folder: `profiles/` in the Formwork folder `home`.
pub fn default_profiles_dir(home: &Path) -> PathBuf {
    home.join("profiles")
}

/// The profile folder in use for the Formwork folder `home`: `profiles_dir` of its
/// `config.json`, else [`default_profiles_dir`].
///
/// A folder set in `config.json` must exist: when it cannot be reached (an unplugged disk,
/// a network folder offline), the error names it. Formwork never falls back silently to
/// the default folder. The default folder may be missing; it is created on first save.
pub fn profiles_dir(home: &Path) -> Result<PathBuf, Error> {
    match Config::load(home)?.profiles_dir {
        None => Ok(default_profiles_dir(home)),
        Some(dir) => match fs::metadata(&dir) {
            Ok(meta) if meta.is_dir() => Ok(dir),
            Ok(_) => Err(unreachable(&dir, "not a folder")),
            Err(e) => Err(unreachable(&dir, e)),
        },
    }
}

/// Writes `bytes` to `path` through a temporary file in the same folder, renamed over
/// `path`, so a reader never sees a half-written file. Creates the folder if needed.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut temp = tempfile::Builder::new()
        .prefix(".formwork-")
        .suffix(".tmp")
        .tempfile_in(folder)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| Error::Io(e.error))?;
    Ok(())
}

fn config_error(path: &Path, error: impl std::fmt::Display) -> Error {
    Error::Usage(message::usage_config_unreadable(path.display(), error))
}

fn unreachable(dir: &Path, reason: impl std::fmt::Display) -> Error {
    Error::Usage(message::usage_profiles_dir_unreachable(
        dir.display(),
        reason,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_when_missing_and_round_trips() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(Config::load(home.path()).unwrap(), Config::default());
        assert_eq!(
            profiles_dir(home.path()).unwrap(),
            home.path().join("profiles")
        );

        let chosen = home.path().join("shared");
        fs::create_dir(&chosen).unwrap();
        let config = Config {
            profiles_dir: Some(chosen.clone()),
        };
        config.save(home.path()).unwrap();
        assert_eq!(Config::load(home.path()).unwrap(), config);
        assert_eq!(profiles_dir(home.path()).unwrap(), chosen);
    }

    #[test]
    fn an_unreachable_profile_folder_is_an_error_naming_it() {
        let home = tempfile::tempdir().unwrap();
        let gone = home.path().join("offline");
        Config {
            profiles_dir: Some(gone.clone()),
        }
        .save(home.path())
        .unwrap();
        let error = profiles_dir(home.path()).unwrap_err().to_string();
        assert!(error.contains(&gone.display().to_string()), "{error}");
    }

    #[test]
    fn a_broken_config_is_an_error_naming_it() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(CONFIG_FILE), "{ not json").unwrap();
        let error = Config::load(home.path()).unwrap_err().to_string();
        assert!(error.contains(CONFIG_FILE), "{error}");
    }

    #[test]
    fn atomic_write_replaces_the_file_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/a.txt");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        let names: Vec<_> = fs::read_dir(dir.path().join("sub"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["a.txt"]);
    }
}
