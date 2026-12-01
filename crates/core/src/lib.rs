//! Format-neutral building blocks shared by every Formwork output format:
//! profiles and their families, front matter, embedded metadata, versions, warnings and
//! their messages, typography and layout settings, and the Formwork folder.
//! See SPEC.md §6 and §10.

pub mod diagram;
pub mod edit;
pub mod error;
pub mod family;
pub mod front_matter;
pub mod home;
pub mod layout;
pub mod message;
pub mod metadata;
pub mod profile;
pub mod slug;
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
