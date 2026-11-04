//! Format-neutral building blocks shared by every Formwork output format:
//! profiles, front matter, embedded metadata, versions and warnings.
//! See SPEC.md §6 and §10.

pub mod error;
pub mod front_matter;
pub mod metadata;
pub mod profile;
pub mod slug;
pub mod version;
pub mod warning;

pub use error::Error;
pub use front_matter::FrontMatter;
pub use metadata::EmbeddedMetadata;
pub use profile::{Profile, ProfilePackage};
pub use warning::{Output, Warning};
