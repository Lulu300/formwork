//! The app's own JSON files in the Formwork folder (settings, history, pinned folders,
//! app state), written atomically.

use std::fs;
use std::io;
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
/// new one, never half of it. The folder is created when missing.
pub(crate) fn write<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), Error> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut file = tempfile::Builder::new()
        .prefix("formwork-")
        .tempfile_in(folder)?;
    serde_json::to_writer_pretty(&mut file, value).map_err(io::Error::from)?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}
