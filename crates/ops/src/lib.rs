//! File-level operations shared by the CLI, the MCP server and the desktop app:
//! pick a profile, read the input, name and write the outputs (SPEC §2, §12).
//!
//! The engine crates work on bytes and strings. This crate is the only one that
//! touches files, so the three front ends behave the same way.

mod convert;
mod document;
mod files;
mod profiles;

use std::env;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

pub use convert::{ConvertRequest, Converted, convert, output_path};
pub use document::{BumpRequest, Form, FormField, bump_version, check_file, check_markdown, form};
pub use formwork_core::profile::{DEFAULT_PROFILE_ID, ProfileStore};
pub use formwork_core::slug::slug;
pub use formwork_core::warning::Location;
pub use formwork_core::{Error, Output, Profile, ProfilePackage, Warning};
pub use profiles::{export_profile, import_profile, inspect_template, new_profile, save_profile};

/// Environment variable that moves the Formwork folder, e.g. for tests or portable installs.
pub const HOME_VARIABLE: &str = "FORMWORK_HOME";

/// A document format Formwork converts to or from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Word document (`.docx`).
    Docx,
    /// Markdown (`.md`).
    Md,
}

impl Format {
    /// The format named for a message: "Markdown" or "a Word document".
    fn describe(self) -> &'static str {
        match self {
            Format::Docx => "a Word document",
            Format::Md => "Markdown",
        }
    }
}

/// The user's profile store: `$FORMWORK_HOME/profiles` when the variable is set, else
/// `profiles/` in the OS config folder of the app `Formwork` (for example
/// `~/Library/Application Support/Formwork/profiles` on macOS). Without a home folder,
/// `.formwork/profiles` in the current folder.
pub fn profile_store() -> ProfileStore {
    let home = match env::var_os(HOME_VARIABLE).filter(|dir| !dir.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => ProjectDirs::from("", "", "Formwork").map_or_else(
            || PathBuf::from(".formwork"),
            |dirs| dirs.config_dir().into(),
        ),
    };
    ProfileStore::new(home.join("profiles"))
}

/// Picks the profile of a Markdown document: the caller's choice, else the front matter
/// `profile`, else [`DEFAULT_PROFILE_ID`].
fn chosen_profile<'a>(explicit: Option<&'a str>, front_matter: Option<&'a str>) -> &'a str {
    explicit.or(front_matter).unwrap_or(DEFAULT_PROFILE_ID)
}
