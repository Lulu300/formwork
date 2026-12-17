//! The Formwork folder: where the settings, the profiles and the engines' work files live.

use std::env;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek};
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
    /// Whether Formwork checks the font folders against ONLYOFFICE's font list (PDF-16);
    /// `None` for the default, on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watch_fonts: Option<bool>,
    /// The font folders watched besides the default ones of the OS; `None` for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_folders: Option<Vec<PathBuf>>,
    /// Keys this version does not know, kept so a newer Formwork's settings survive a save.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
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

/// The font watch settings of the Formwork folder `home`: the switch (on by default) and
/// the folders added to the default ones. A missing or unreadable `config.json` gives the
/// defaults.
pub fn font_watch(home: &Path) -> (bool, Vec<PathBuf>) {
    let config = Config::load(home).unwrap_or_default();
    (
        config.watch_fonts.unwrap_or(true),
        config.font_folders.unwrap_or_default(),
    )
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
///
/// On Unix the file keeps the permissions of the file it replaces; a new file gets the
/// usual ones (`0666` minus the umask), as `fs::write` gives.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    write_atomic_flushed(path, bytes).map(|_| ())
}

/// As [`write_atomic`], and says whether the flush was a full one (`false` when the file
/// system refused it as unsupported and a plain `fsync` was used, see [`Written`]), so
/// that a caller with a warning channel can warn (ENC-06.flush-weakened).
pub fn write_atomic_flushed(path: &Path, bytes: &[u8]) -> Result<bool, Error> {
    let (temp, _, full_flush) = stage(path, &mut &*bytes, false)?;
    temp.persist(path).map_err(|e| Error::Io(e.error))?;
    Ok(full_flush)
}

/// Replaces the existing file `path` with what `data` reads, keeping what makes it that
/// file (ENC-06). Returns the names of the extended attributes that could not be kept, or
/// `None` when `ready` said no and the file was left alone.
///
/// The new bytes are first written in full beside the file and flushed to disk. Then
/// `ready` runs, just before they take its place, e.g. to check that nobody saved the
/// file meanwhile. The file is then replaced atomically, as by [`write_atomic`], with
/// its permissions and extended attributes (Finder tags) copied onto the new one. A file
/// with other hard links (macOS, Linux and Windows) is written in place instead, so that
/// the other names see the new content: the new bytes are copied over it in one pass. A
/// crash during that copy leaves it half written, but the new bytes stay complete in the
/// `.formwork-*.tmp` file beside it, as they do when the copy fails.
pub fn write_keeping(
    path: &Path,
    data: impl Read,
    ready: impl FnOnce() -> io::Result<bool>,
) -> Result<Option<Vec<String>>, Error> {
    Ok(write_keeping_flushed(path, data, ready)?.map(|written| written.lost))
}

/// As [`write_keeping`], and also says whether every flush was a full one, so that the
/// caller can warn when it was not (ENC-06.flush-weakened).
pub fn write_keeping_flushed(
    path: &Path,
    mut data: impl Read,
    ready: impl FnOnce() -> io::Result<bool>,
) -> Result<Option<Written>, Error> {
    let linked = other_names(path);
    let (temp, lost, staged) = stage(path, &mut data, !linked)?;
    if !ready()? {
        return Ok(None);
    }
    let mut full_flush = staged;
    if linked {
        full_flush &= copy_over(temp, path)?;
    } else {
        temp.persist(path).map_err(|e| Error::Io(e.error))?;
    }
    Ok(Some(Written { lost, full_flush }))
}

/// What [`write_keeping`] wrote and what it could not keep of the replaced file.
#[derive(Debug)]
pub struct Written {
    /// The extended attributes that could not be copied onto the new file.
    pub lost: Vec<String>,
    /// Whether every flush was a full one. `false` when the file system refused the full
    /// flush as unsupported (an SMB share on macOS) and a plain `fsync` was used instead
    /// (ENC-06.flush-weakened).
    pub full_flush: bool,
}

/// Flushes `file` to disk, as fully as the file system allows: `Ok(true)` after a full
/// flush, `Ok(false)` after the plain `fsync` that replaced a full flush the file system
/// refused as unsupported. Any other error fails.
fn flush(file: &fs::File) -> io::Result<bool> {
    flush_with(|| file.sync_all(), || plain_fsync(file))
}

/// The logic of [`flush`] with the two flushes given, so that a test can make either fail.
fn flush_with(
    full: impl FnOnce() -> io::Result<()>,
    plain: impl FnOnce() -> io::Result<()>,
) -> io::Result<bool> {
    match full() {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::Unsupported => plain().map(|()| false),
        Err(e) => Err(e),
    }
}

/// A plain `fsync`. On macOS `File::sync_all` and `sync_data` both ask for `F_FULLFSYNC`,
/// which smbfs refuses, so the system call is made directly there.
#[cfg(unix)]
fn plain_fsync(file: &fs::File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn fsync(fd: std::ffi::c_int) -> std::ffi::c_int;
    }
    // SAFETY: `fsync` only reads the descriptor, which `file` keeps open during the call.
    match unsafe { fsync(file.as_raw_fd()) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// A plain flush of the data of `file` (Windows has no full flush to fall back from).
#[cfg(not(unix))]
fn plain_fsync(file: &fs::File) -> io::Result<()> {
    file.sync_data()
}

/// Whether `path` is a file with other names (hard links).
fn other_names(path: &Path) -> bool {
    links(path).is_ok_and(|count| count > 1)
}

/// The number of names of the file `path`.
#[cfg(unix)]
fn links(path: &Path) -> io::Result<u64> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path)?;
    Ok(if meta.is_file() { meta.nlink() } else { 1 })
}

/// The number of names of the file `path`, as `GetFileInformationByHandle` gives it.
#[cfg(windows)]
fn links(path: &Path) -> io::Result<u64> {
    let file = fs::File::open(path)?;
    Ok(winapi_util::file::information(&file)?.number_of_links())
}

/// Writes what `data` reads to a new temporary file beside `path`, flushed to disk, with
/// the permissions of `path` on Unix; with `attributes` its extended attributes are copied
/// too, and the names of those that cannot be are returned, with whether the flush was a
/// full one (see [`flush`]).
fn stage(
    path: &Path,
    data: &mut dyn Read,
    attributes: bool,
) -> Result<(tempfile::NamedTempFile, Vec<String>, bool), Error> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".formwork-").suffix(".tmp");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Without this, the temporary file is owner-only (0600) and stays so once renamed.
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    let mut temp = builder.tempfile_in(folder)?;
    #[cfg(unix)]
    if let Ok(existing) = fs::metadata(path) {
        temp.as_file().set_permissions(existing.permissions())?;
    }
    io::copy(data, &mut temp)?;
    let full_flush = flush(temp.as_file())?;
    #[cfg(unix)]
    let lost = if attributes {
        copy_attributes(path, temp.path())
    } else {
        Vec::new()
    };
    #[cfg(not(unix))]
    let lost = {
        let _ = attributes;
        Vec::new()
    };
    Ok((temp, lost, full_flush))
}

/// Copies the staged bytes of `temp` over the file `path` in one pass and flushes them.
/// When the copy fails after it started, `temp` is kept, and the error names it. Whether
/// the flush was a full one (see [`flush`]).
fn copy_over(mut temp: tempfile::NamedTempFile, path: &Path) -> Result<bool, Error> {
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    let mut copy = || -> io::Result<bool> {
        temp.rewind()?;
        let length = io::copy(&mut temp, &mut file)?;
        file.set_len(length)?;
        flush(&file)
    };
    copy().map_err(|error| match temp.into_temp_path().keep() {
        Ok(kept) => Error::Io(io::Error::new(
            error.kind(),
            format!("{error}; the new content is kept in {}", kept.display()),
        )),
        Err(_) => Error::Io(error),
    })
}

/// Copies the extended attributes of `from` onto `to`; the names of those that failed.
#[cfg(unix)]
fn copy_attributes(from: &Path, to: &Path) -> Vec<String> {
    // A file without attributes, or a folder that cannot list them, has none to keep.
    let Ok(names) = xattr::list(from) else {
        return Vec::new();
    };
    names
        .filter(|name| {
            let copied = xattr::get(from, name)
                .and_then(|value| value.map_or(Ok(()), |value| xattr::set(to, name, &value)));
            copied.is_err()
        })
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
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
            ..Config::default()
        };
        config.save(home.path()).unwrap();
        assert_eq!(Config::load(home.path()).unwrap(), config);
        assert_eq!(profiles_dir(home.path()).unwrap(), chosen);
    }

    #[test]
    fn a_full_flush_refused_as_unsupported_falls_back_to_a_plain_one_and_only_then() {
        let unsupported = || Err(io::Error::from(io::ErrorKind::Unsupported));
        let other = || Err(io::Error::from(io::ErrorKind::PermissionDenied));
        // A full flush that works never asks for the plain one.
        assert!(flush_with(|| Ok(()), || panic!("no fallback needed")).unwrap());
        // Refused as unsupported (ENOTSUP on an SMB share): the plain flush replaces it.
        assert!(!flush_with(unsupported, || Ok(())).unwrap());
        // The plain flush failing too is an error.
        let failed = flush_with(unsupported, other).unwrap_err();
        assert_eq!(failed.kind(), io::ErrorKind::PermissionDenied);
        // Any other error from the full flush fails without a fallback.
        let failed = flush_with(other, || panic!("no fallback for this error")).unwrap_err();
        assert_eq!(failed.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_replaced_file_reports_a_full_flush_on_a_local_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.bin");
        fs::write(&path, b"old").unwrap();
        let written = write_keeping_flushed(&path, &b"new"[..], || Ok(true))
            .unwrap()
            .unwrap();
        assert!(written.full_flush);
        assert_eq!(fs::read(&path).unwrap(), b"new");
        // The plain `fsync` system call itself works on a regular file.
        #[cfg(unix)]
        plain_fsync(&fs::File::open(&path).unwrap()).unwrap();
    }

    #[test]
    fn font_watch_defaults_and_unknown_keys_survive_a_save() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(CONFIG_FILE), r#"{"future": 7}"#).unwrap();
        assert_eq!(font_watch(home.path()), (true, Vec::new()));

        let mut config = Config::load(home.path()).unwrap();
        config.font_folders = Some(vec!["/fonts".into()]);
        config.save(home.path()).unwrap();
        assert_eq!(font_watch(home.path()), (true, vec!["/fonts".into()]));
        let saved = fs::read_to_string(home.path().join(CONFIG_FILE)).unwrap();
        assert!(saved.contains("\"future\": 7"), "{saved}");
    }

    #[test]
    fn an_unreachable_profile_folder_is_an_error_naming_it() {
        let home = tempfile::tempdir().unwrap();
        let gone = home.path().join("offline");
        Config {
            profiles_dir: Some(gone.clone()),
            ..Config::default()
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

    #[cfg(unix)]
    #[test]
    fn atomic_write_keeps_the_permissions_of_the_file_it_replaces_else_the_usual_ones() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let dir = tempfile::tempdir().unwrap();

        // A new file: what `fs::write` gives (0666 minus the umask), not always owner-only.
        // Under a umask of 077 both are 0600, so compare with `fs::write` only.
        let usual = dir.path().join("usual.txt");
        fs::write(&usual, "x").unwrap();
        let new = dir.path().join("new.txt");
        write_atomic(&new, b"x").unwrap();
        assert_eq!(mode(&new), mode(&usual));

        // A replaced file keeps its mode.
        let kept = dir.path().join("kept.txt");
        fs::write(&kept, "old").unwrap();
        fs::set_permissions(&kept, fs::Permissions::from_mode(0o640)).unwrap();
        write_atomic(&kept, b"new").unwrap();
        assert_eq!(mode(&kept), 0o640);
        assert_eq!(fs::read(&kept).unwrap(), b"new");
    }

    /// The names in `dir`, sorted.
    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The new bytes are complete beside the file before `ready` runs and before the file
    /// is touched. A file with another name, on every platform (link count from
    /// `GetFileInformationByHandle` on Windows), is then written in place, so both names
    /// see them; a file alone is replaced. `ready` saying no leaves either alone.
    #[test]
    fn enc_06_guarded_writes_stage_beside_then_replace_or_copy_over_hard_links() {
        for linked in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("doc.md");
            let other = dir.path().join("other.md");
            fs::write(&path, b"old and longer").unwrap();
            if linked {
                fs::hard_link(&path, &other).unwrap();
            }
            let before = names(dir.path());

            let refused = write_keeping(&path, &b"new"[..], || Ok(false)).unwrap();
            assert!(refused.is_none());
            assert_eq!(fs::read(&path).unwrap(), b"old and longer");
            assert_eq!(names(dir.path()), before);

            let mut staged = None;
            let kept = write_keeping(&path, &b"new"[..], || {
                let temp = names(dir.path())
                    .into_iter()
                    .find(|name| name.starts_with(".formwork-"))
                    .expect("the new bytes are staged beside the file");
                staged = Some(fs::read(dir.path().join(temp)).unwrap());
                assert_eq!(fs::read(&path).unwrap(), b"old and longer");
                Ok(true)
            })
            .unwrap();
            assert_eq!(kept, Some(Vec::new()));
            assert_eq!(staged.as_deref(), Some(&b"new"[..]));
            assert_eq!(fs::read(&path).unwrap(), b"new");
            if linked {
                assert_eq!(fs::read(&other).unwrap(), b"new");
            }
            assert_eq!(names(dir.path()), before);
        }
    }
}
