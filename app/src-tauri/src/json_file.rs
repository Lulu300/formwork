//! The app's own JSON files in the Formwork folder (settings, history, pinned folders,
//! app state), written atomically.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use formwork_ops::Error;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Reads a JSON file; a missing file is [`io::ErrorKind::NotFound`] and a file that does
/// not hold a `T` is [`io::ErrorKind::InvalidData`].
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = fs::read(path)?;
    serde_json::from_slice(&bytes).map_err(io::Error::from)
}

/// Replaces `path` with `value` as JSON, atomically: a crash leaves the old file or the
/// new one, never half of it. The folder is created when missing. A file that already
/// holds exactly this JSON is left alone: no temporary file, no sync, no rename.
pub(crate) fn write<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), Error> {
    let json = serde_json::to_vec_pretty(value).map_err(io::Error::from)?;
    if fs::read(path).is_ok_and(|current| current == json) {
        return Ok(());
    }
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut file = tempfile::Builder::new()
        .prefix("formwork-")
        .tempfile_in(folder)?;
    file.write_all(&json)?;
    // Not `write_atomic`: these files stay private to the user, as the temporary file is.
    let temp = file.into_temp_path().keep().map_err(|error| error.error)?;
    fs::rename(&temp, path).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unchanged_file_is_not_replaced() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("state.json");
        write(&path, &["a"]).expect("first write");
        let first = fs::metadata(&path).expect("meta").modified().expect("time");
        std::thread::sleep(std::time::Duration::from_millis(20));

        write(&path, &["a"]).expect("same value");
        assert_eq!(
            fs::metadata(&path).expect("meta").modified().expect("time"),
            first
        );

        write(&path, &["b"]).expect("new value");
        assert_eq!(read::<Vec<String>>(&path).expect("read"), ["b"]);
        assert!(fs::metadata(&path).expect("meta").modified().expect("time") > first);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("state.json");
        for value in ["new", "replaced"] {
            write(&path, value).expect("write");
            let mode = fs::metadata(&path).expect("meta").permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{value}");
        }
    }

    #[test]
    fn a_failed_write_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("state.json");
        // A file cannot replace a folder.
        fs::create_dir(&path).expect("folder");
        write(&path, "value").expect_err("a folder is there");
        assert_eq!(fs::read_dir(dir.path()).expect("list").count(), 1);
    }
}
