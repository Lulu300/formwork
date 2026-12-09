//! Format-neutral building blocks shared by every Formwork output format:
//! profiles and their families, front matter, embedded metadata, versions, warnings and
//! their messages, typography and layout settings, the fixed texts of a template, the
//! Formwork folder, and the previous templates kept until a replace is accepted, bounded
//! reads of zip entries, and the environment of the programs Formwork starts from an
//! AppImage.
//! See SPEC §6 and §10 (`docs/spec/`).
//!
//! Public library API: `formwork-core`, `formwork-docx`, `formwork-ops` and `formwork-pdf`
//! are the crates a library calls. Changes to them are listed under "Library API" in
//! `CHANGELOG.md`.

pub mod appimage;
pub mod archive;
pub mod diagram;
pub mod edit;
pub mod error;
pub mod family;
pub mod front_matter;
pub mod home;
pub mod layout;
pub mod message;
pub mod metadata;
pub mod pending;
pub mod profile;
pub mod slug;
pub mod template_text;
pub mod theme;
pub mod typography;
pub mod version;
pub mod warning;

pub use error::Error;
pub use family::{FamilyPackage, ProfileFamily};
pub use front_matter::FrontMatter;
pub use metadata::EmbeddedMetadata;
pub use profile::{Profile, ProfilePackage};
pub use warning::{Output, Warning};
