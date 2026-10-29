//! Version bump: next version, history entry and date (SPEC §10).

use crate::{Error, FrontMatter};

/// What one version bump records.
#[derive(Debug, Clone, PartialEq)]
pub struct Bump {
    /// Version format from the profile `version` field, e.g. `x.yz`.
    pub format: String,
    /// Increment the major part (`--major`): `1.04` → `2.00`.
    pub major: bool,
    /// Change note (`-m`).
    pub changes: String,
    /// Author of the change.
    pub author: Option<String>,
    /// Date of the change, ISO `YYYY-MM-DD`.
    pub date: String,
}

/// Increments `version` in its format, appends a `history` entry and sets `date`.
///
/// Fails with [`Error::Version`] when the current version does not match the format.
#[expect(unused_variables, reason = "stub until WP-01")]
pub fn bump(front_matter: &mut FrontMatter, bump: &Bump) -> Result<(), Error> {
    todo!()
}
