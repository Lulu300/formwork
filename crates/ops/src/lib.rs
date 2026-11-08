//! File-level operations shared by the CLI, the MCP server and the desktop app:
//! pick a profile, read the input, name and write the outputs (SPEC §2, §12).
//!
//! The engine crates work on bytes and strings. This crate is the only one that
//! touches files, so the three front ends behave the same way.

mod convert;
mod document;
mod files;
mod profiles;

use serde::{Deserialize, Serialize};

pub use convert::{ConvertRequest, Converted, convert, document_profile, output_paths};
pub use document::{BumpRequest, Form, FormField, bump_version, check_file, check_markdown, form};
pub use formwork_core::home::HOME_VARIABLE;
pub use formwork_core::message::{self, Language};
pub use formwork_core::profile::{DEFAULT_PROFILE_ID, PdfEngine, ProfileStore};
pub use formwork_core::slug::slug;
pub use formwork_core::warning::Location;
pub use formwork_core::{Error, Output, Profile, ProfilePackage, Warning};
pub use profiles::{
    export_profile, export_template, import_profile, inspect_template, new_blank_profile,
    new_profile, profile_name, remove_profile, save_profile, update_profile,
};

/// A document format Formwork converts to or from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Word document (`.docx`).
    Docx,
    /// Markdown (`.md`).
    Md,
    /// PDF, exported from a Word document (SPEC §11). Only an output format.
    Pdf,
}

/// The user's profile store: `profiles/` in the Formwork folder
/// ([`formwork_core::home::formwork_home`]), for example
/// `~/Library/Application Support/Formwork/profiles` on macOS.
pub fn profile_store() -> ProfileStore {
    ProfileStore::new(formwork_core::home::formwork_home().join("profiles"))
}

/// Picks the profile of a Markdown document: the caller's choice, else the front matter
/// `profile`, else [`DEFAULT_PROFILE_ID`].
fn chosen_profile<'a>(explicit: Option<&'a str>, front_matter: Option<&'a str>) -> &'a str {
    explicit.or(front_matter).unwrap_or(DEFAULT_PROFILE_ID)
}
