//! The error type shared by all Formwork crates.

use std::path::PathBuf;

/// A failure that stops a command. Recoverable problems are [`crate::Warning`]s instead.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Reading or writing a file failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// The front matter is not valid YAML or has a value of the wrong shape.
    #[error("invalid front matter: {0}")]
    FrontMatter(String),

    /// A profile file or package is malformed (bad YAML, unknown target, missing template).
    #[error("invalid profile: {0}")]
    Profile(String),

    /// No profile with this id exists in the profile store.
    #[error("profile not found: {0}")]
    ProfileNotFound(String),

    /// Required profile fields have no value and `--allow-missing` is not set (SPEC §6.2).
    #[error("missing required fields: {}", .0.join(", "))]
    MissingFields(Vec<String>),

    /// A version string does not match the version format of the profile (SPEC §10).
    #[error("invalid version {0:?}")]
    Version(String),

    /// A DOCX file or template cannot be read as an Office Open XML package.
    #[error("invalid DOCX: {0}")]
    Docx(String),

    /// The input format is not supported, e.g. a legacy `.doc` file (WRD-10).
    #[error("unsupported input: {0}")]
    Unsupported(String),

    /// An output file already exists and the caller did not ask to replace it (`force`).
    #[error("{} already exists", .0.display())]
    OutputExists(PathBuf),

    /// A profile with this id is installed and the caller did not ask to replace it (`force`).
    #[error("profile {0} is already installed")]
    ProfileExists(String),

    /// The request cannot run as asked: the output is the input file, the input is already
    /// in the requested format, the format comes in a later release, or a tool got the
    /// wrong input type. Nothing was written.
    #[error("{0}")]
    Usage(String),
}
