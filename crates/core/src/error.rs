//! The error type shared by all Formwork crates.

use std::fmt;
use std::path::PathBuf;

use crate::message::{self, Language, Text};

/// A failure that stops a command. Recoverable problems are [`crate::Warning`]s instead.
///
/// Each variant has a catalog message ([`Error::text`]); `Display` shows it in English.
#[derive(Debug)]
pub enum Error {
    /// Reading or writing a file failed.
    Io(std::io::Error),

    /// The front matter is not valid YAML or has a value of the wrong shape.
    FrontMatter(String),

    /// A profile file or package is malformed (bad YAML, unknown target, missing template).
    Profile(String),

    /// No profile with this id exists in the profile store.
    ProfileNotFound(String),

    /// Required profile fields have no value and `--allow-missing` is not set (SPEC §6.2).
    MissingFields(Vec<String>),

    /// A version string does not match the version format of the profile (SPEC §10).
    Version(String),

    /// A DOCX file or template cannot be read as an Office Open XML package.
    Docx(String),

    /// The input format is not supported, e.g. a legacy `.doc` file (WRD-10), or a feature
    /// comes in a later release, e.g. the theme output. The message is an
    /// `unsupported.*` catalog entry.
    Unsupported(Text),

    /// An output file already exists and the caller did not ask to replace it (`force`).
    OutputExists(PathBuf),

    /// A profile with this id is installed and the caller did not ask to replace it (`force`).
    ProfileExists(String),

    /// The request cannot run as asked: the output is the input file, the input is already
    /// in the requested format, the format comes in a later release, a tool got the wrong
    /// input type, the template lacks where the profile starts the body (TPL-21), or a
    /// stored template is damaged (PRF-13). Nothing was written. The message is a `usage.*`
    /// catalog entry, or a `PRF-13.*` one.
    Usage(Text),

    /// A PDF engine is missing, is not allowed to run, timed out or failed (SPEC §11).
    /// Nothing was written. The message is a `pdf.*` catalog entry.
    Pdf(Text),
}

impl Error {
    /// The catalog message of this error, to show it in any language.
    pub fn text(&self) -> Text {
        match self {
            Error::Io(e) => message::io(e),
            Error::FrontMatter(detail) => message::error_front_matter(detail),
            Error::Profile(detail) => message::error_profile(detail),
            Error::ProfileNotFound(id) => message::error_profile_not_found(id),
            Error::MissingFields(keys) => message::error_missing_fields(keys.join(", ")),
            Error::Version(version) => message::error_version(format!("{version:?}")),
            Error::Docx(detail) => message::error_docx(detail),
            Error::OutputExists(path) => message::error_output_exists(path.display()),
            Error::ProfileExists(id) => message::error_profile_exists(id),
            Error::Unsupported(text) | Error::Usage(text) | Error::Pdf(text) => text.clone(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text().render(Language::En))
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // An I/O error stands for itself, as if it were returned directly.
            Error::Io(e) => e.source(),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error::Io(error)
    }
}
