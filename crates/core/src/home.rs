//! The Formwork folder: where the settings, the profiles and the engines' work files live.

use std::env;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek};
use std::path::{Path, PathBuf};
use std::time::Duration;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::message;

/// Environment variable that moves the Formwork folder, e.g. for tests or portable installs.
pub const HOME_VARIABLE: &str = "FORMWORK_HOME";

/// Name of the settings file shared by the CLI, the MCP server and the app.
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
    persist(temp, path, None, rename_over)?;
    Ok(full_flush)
}

/// Says whether the file at the given path is still the one that the new bytes of
/// [`write_keeping_flushed`] were made from.
///
/// It may run twice, the second time on the replaced file under its temporary name. So it
/// must compare neither the path nor the change time (`ctime`), which a rename updates.
pub type Unchanged<'a> = dyn Fn(&Path) -> io::Result<bool> + 'a;

/// Replaces the existing file `path` with what `data` reads, keeping what makes it that
/// file (ENC-06). Returns what could not be kept and whether every flush was a full one, so
/// that the caller can warn (ENC-06.flush-weakened), or `None` when `unchanged` said no and
/// the file was left alone.
///
/// The new bytes are first written in full beside the file and flushed to disk. The file is
/// then replaced atomically, as by [`write_atomic`], with its permissions and extended
/// attributes (Finder tags) copied onto the new one.
///
/// [`Unchanged`] runs just before the replacement and, on macOS and Linux where the file
/// system can swap two files, a second time just after, on the replaced file: a save made in
/// between is put back. When it cannot be, both versions stay on disk and the error names
/// them. `None` replaces whatever is there.
///
/// A file with other hard links (macOS, Linux and Windows) is written in place instead, so
/// that the other names see the new content: the new bytes are copied over it in one pass.
/// A crash during that copy leaves it half written, but the new bytes stay complete in the
/// `.formwork-*.tmp` file beside it, as they do when the copy fails.
pub fn write_keeping_flushed(
    path: &Path,
    mut data: impl Read,
    unchanged: Option<&Unchanged<'_>>,
) -> Result<Option<Written>, Error> {
    let linked = other_names(path);
    let (temp, lost, staged) = stage(path, &mut data, !linked)?;
    if let Some(unchanged) = unchanged
        && !unchanged(path)?
    {
        return Ok(None);
    }
    let mut written = Written {
        lost,
        full_flush: staged,
        left: None,
    };
    match unchanged {
        _ if linked => written.full_flush &= copy_over(temp, path)?,
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Some(unchanged) if known_to_swap(temp.path()) => {
            return exchange(temp, path, unchanged, swap, written);
        }
        _ => {
            if !persist(temp, path, unchanged, rename_over)? {
                return Ok(None);
            }
        }
    }
    Ok(Some(written))
}

/// `ERROR_SHARING_VIOLATION` of Windows: another program holds the file.
const SHARING_VIOLATION: i32 = 32;

/// How often [`persist`] tries: with the wait of [`rename_over`], for half a second.
const TRIES: u32 = 10;

/// Replaces `path` with `temp` through `rename`, tried again while its error says that
/// another program holds the file. The holder may have saved it, so `path` must still be
/// `unchanged` before each new try: `false`, with `path` left alone, when it is not.
fn persist(
    temp: tempfile::NamedTempFile,
    path: &Path,
    unchanged: Option<&Unchanged<'_>>,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<bool, Error> {
    let temp = temp.into_temp_path().keep().map_err(|e| e.error)?;
    let mut tries = 1;
    let renamed = loop {
        match rename(&temp, path) {
            Err(e) if e.raw_os_error() == Some(SHARING_VIOLATION) && tries < TRIES => tries += 1,
            other => break other.map(|()| true),
        }
        match unchanged.map_or(Ok(true), |unchanged| unchanged(path)) {
            Ok(true) => {}
            changed => break changed,
        }
    };
    if !matches!(renamed, Ok(true)) {
        let _ = fs::remove_file(&temp);
    }
    Ok(renamed?)
}

/// Renames `temp` over `path`. When another program holds `path`, waits a little and says so
/// with [`SHARING_VIOLATION`].
///
/// The standard library's rename, not `NamedTempFile::persist`: on Windows that one is
/// refused while any program, even another thread of Formwork, reads `path`.
fn rename_over(temp: &Path, path: &Path) -> io::Result<()> {
    fs::rename(temp, path).map_err(|error| {
        if !held(path, &error) {
            return error;
        }
        std::thread::sleep(Duration::from_millis(50));
        io::Error::from_raw_os_error(SHARING_VIOLATION)
    })
}

/// Whether the `error` of a rename over `path` comes from a program that has it open.
/// Windows says "access denied" for that, as for a read-only file or one the user may not
/// change, so the file is opened with the right that the rename needs to tell them apart.
#[cfg(windows)]
fn held(path: &Path, error: &io::Error) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const ACCESS_DENIED: i32 = 5;
    const DELETE: u32 = 0x0001_0000;
    if error.raw_os_error() != Some(ACCESS_DENIED) {
        return error.raw_os_error() == Some(SHARING_VIOLATION);
    }
    match fs::OpenOptions::new().access_mode(DELETE).open(path) {
        // Shared, or let go since.
        Ok(file) => file
            .metadata()
            .is_ok_and(|meta| !meta.permissions().readonly()),
        Err(error) => error.raw_os_error() == Some(SHARING_VIOLATION),
    }
}

/// Elsewhere an open file can be replaced.
#[cfg(not(windows))]
fn held(_: &Path, _: &io::Error) -> bool {
    false
}

/// Whether the volume of `path` may be asked for a [`swap`]. On macOS only APFS: on a FAT32
/// volume the call once blocked for good, in a process that could not be killed.
#[cfg(target_os = "macos")]
fn known_to_swap(path: &Path) -> bool {
    is_apfs(rustix::fs::statfs(path).map(|volume| volume.f_fstypename))
}

/// Linux file systems that cannot swap say so.
#[cfg(target_os = "linux")]
fn known_to_swap(_: &Path) -> bool {
    true
}

/// Whether statfs(2) names the file system `apfs`; not when it failed.
#[cfg(target_os = "macos")]
fn is_apfs(name: rustix::io::Result<[std::ffi::c_char; 16]>) -> bool {
    name.is_ok_and(|name| name.map(i8::cast_unsigned).starts_with(b"apfs\0"))
}

/// Swaps the files `a` and `b` in one step. A file system that cannot (ENC-06 lists them)
/// fails and leaves both as they were.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn swap(a: &Path, b: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    Ok(renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE)?)
}

/// Whether the error of [`swap`] says that the file system cannot swap these files, though it
/// can still rename one over the other.
///
/// - Both: `ENOTSUP` (rename(2) of macOS, for an APFS volume that would refuse, as the others
///   are not asked, see [`known_to_swap`]; a FUSE server on Linux) and `ENOSYS` (macOS or
///   Linux older than the call).
/// - Linux: `EINVAL` (rename(2): "the filesystem does not support one of the flags") and
///   `EXDEV` (ext4 and fscrypt, for two files of one folder with another project or key).
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn cannot_swap(error: &io::Error) -> bool {
    use rustix::io::Errno;
    let code = Errno::from_io_error(error);
    matches!(code, Some(Errno::NOTSUP | Errno::NOSYS))
        || cfg!(target_os = "linux") && matches!(code, Some(Errno::INVAL | Errno::XDEV))
}

/// What a file name holds while [`exchange`] replaces a file.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// The new file, as Formwork wrote it.
    New,
    /// Anything else: what was there before, or a save by another program.
    Other,
    Nothing,
    /// It could not be looked up.
    Unknown,
}

/// The new file: its [`stamp`] and its bytes. A save may hold the same bytes.
#[cfg(any(target_os = "linux", target_os = "macos"))]
type New = ((u64, u64, i64, i64), Vec<u8>);

/// The identity and the modification time of a file.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn stamp(meta: &fs::Metadata) -> (u64, u64, i64, i64) {
    use std::os::unix::fs::MetadataExt;
    (meta.dev(), meta.ino(), meta.mtime(), meta.mtime_nsec())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl Holds {
    fn of(name: &Path, (new, bytes): &New) -> Self {
        match fs::symlink_metadata(name) {
            Ok(meta) if stamp(&meta) == *new && fs::read(name).is_ok_and(|b| b == *bytes) => {
                Self::New
            }
            Ok(_) => Self::Other,
            Err(e) if e.kind() == ErrorKind::NotFound => Self::Nothing,
            Err(_) => Self::Unknown,
        }
    }
}

/// Swaps `temp` and `path`, then removes the replaced file, now under the temporary name,
/// if it is `unchanged`. Else another program saved it just before the swap: it is swapped
/// back, and the answer is `None`. Where the file system cannot swap them, `temp` is renamed
/// over `path`.
///
/// Both files are complete on disk at every step, so a crash loses neither: one of them is
/// then left under the temporary name. After an error, what each name holds decides: the
/// temporary file is removed only when it is the new file, untouched, and `path` is there or
/// was removed before the swap (`None` too). Else it is kept, and the error names it.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn exchange(
    temp: tempfile::NamedTempFile,
    path: &Path,
    unchanged: &Unchanged<'_>,
    swap: impl Fn(&Path, &Path) -> io::Result<()>,
    written: Written,
) -> Result<Option<Written>, Error> {
    let new = (stamp(&temp.as_file().metadata()?), fs::read(temp.path())?);
    let error = match swap(temp.path(), path) {
        Ok(()) => match unchanged(temp.path()) {
            Ok(true) => {
                let left = remove(temp);
                return Ok(Some(Written { left, ..written }));
            }
            compared => {
                let back = swap(temp.path(), path);
                compared.err().or(back.err())
            }
        },
        Err(e) if cannot_swap(&e) && Holds::of(temp.path(), &new) == Holds::New => {
            return Ok(persist(temp, path, Some(unchanged), rename_over)?.then_some(written));
        }
        // Removed since the comparison: there is no version to keep.
        Err(e) if e.kind() == ErrorKind::NotFound && Holds::of(temp.path(), &new) == Holds::New => {
            return Ok(None);
        }
        Err(e) => Some(e),
    };
    let (kept, reason) = (temp.path().display(), reason(error.as_ref()));
    let text = match (Holds::of(temp.path(), &new), Holds::of(path, &new)) {
        // The file is as another program left it. Not found: it was gone for a moment.
        (Holds::New, Holds::Other) => {
            return match error {
                Some(e) if e.kind() != ErrorKind::NotFound => Err(Error::Io(e)),
                _ => Ok(None),
            };
        }
        (Holds::Nothing, Holds::Nothing) => return Ok(None),
        (Holds::Nothing, _) => message::usage_replaced_gone(path.display()),
        (Holds::New | Holds::Other, Holds::Nothing) => {
            message::usage_only_copy(path.display(), kept, reason)
        }
        (Holds::Other, Holds::New) => message::usage_save_set_aside(path.display(), kept, reason),
        _ => message::usage_two_saves(path.display(), kept, reason),
    };
    temp.into_temp_path().keep().map_err(|e| e.error)?;
    Err(Error::Usage(text))
}

/// ` (error)` for a message, empty without one.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn reason(error: Option<&io::Error>) -> String {
    error.map_or_else(String::new, |e| format!(" ({e})"))
}

/// Removes `temp`; its name when it is still there.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn remove(temp: tempfile::NamedTempFile) -> Option<PathBuf> {
    let name = temp.path().to_path_buf();
    match temp.close() {
        Err(e) if e.kind() != ErrorKind::NotFound => Some(name),
        _ => None,
    }
}

/// What [`write_keeping_flushed`] wrote and what it could not keep of the replaced file.
#[derive(Debug)]
pub struct Written {
    /// The extended attributes that could not be copied onto the new file.
    pub lost: Vec<String>,
    /// Whether every flush was a full one. `false` when the file system refused the full
    /// flush as unsupported (an SMB share on macOS) and a plain `fsync` was used instead
    /// (ENC-06.flush-weakened).
    pub full_flush: bool,
    /// The `.formwork-*.tmp` file that still holds the replaced version, complete, because
    /// removing it failed after the new one took its place, e.g. in a folder that became
    /// read-only (ENC-06.replaced-left). `None` when nothing is left.
    pub left: Option<PathBuf>,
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
mod tests;
