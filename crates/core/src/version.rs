//! Version bump: next version, history entry and date (SPEC §10).

use crate::front_matter::HistoryEntry;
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
pub fn bump(front_matter: &mut FrontMatter, bump: &Bump) -> Result<(), Error> {
    let current = front_matter.version.as_deref().unwrap_or_default();
    let (major, minor) = parse_version(current)?;
    let (major, minor) = if bump.major {
        (major + 1, 0)
    } else {
        (major, minor + 1)
    };
    let version = format_version(major, minor, &bump.format)?;

    front_matter.history.push(HistoryEntry {
        version: version.clone(),
        date: bump.date.clone(),
        author: bump.author.clone(),
        changes: Some(bump.changes.clone()),
    });
    front_matter.version = Some(version);
    front_matter.date = Some(bump.date.clone());
    Ok(())
}

/// Splits `major.minor` (digits only) into numbers; `1.09` gives `(1, 9)`.
pub(crate) fn parse_version(version: &str) -> Result<(u64, u64), Error> {
    let numbers = version.split_once('.').and_then(|(major, minor)| {
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if digits(major) && digits(minor) {
            Some((major.parse().ok()?, minor.parse().ok()?))
        } else {
            None
        }
    });
    numbers.ok_or_else(|| Error::Version(version.to_string()))
}

/// Writes a version in `format`: `x` is the major, the letters after the dot are the
/// minor, zero-padded to that many digits (`x.yz` gives `1.05`, `x.y` gives `1.5`).
pub(crate) fn format_version(major: u64, minor: u64, format: &str) -> Result<String, Error> {
    let width = format
        .split_once('.')
        .filter(|(major_part, minor_part)| {
            *major_part == "x"
                && !minor_part.is_empty()
                && minor_part.chars().all(|c| matches!(c, 'y' | 'z'))
        })
        .map(|(_, minor_part)| minor_part.len())
        .ok_or_else(|| Error::Version(format.to_string()))?;
    Ok(format!("{major}.{minor:0width$}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(format: &str, major: bool) -> Bump {
        Bump {
            format: format.to_string(),
            major,
            changes: "Fix".to_string(),
            author: Some("Marie".to_string()),
            date: "2026-11-03".to_string(),
        }
    }

    fn bumped(version: &str, format: &str, major: bool) -> Result<FrontMatter, Error> {
        let mut fm = FrontMatter {
            version: Some(version.to_string()),
            ..FrontMatter::default()
        };
        bump(&mut fm, &request(format, major)).map(|()| fm)
    }

    fn next(version: &str, format: &str, major: bool) -> String {
        bumped(version, format, major).unwrap().version.unwrap()
    }

    #[test]
    fn minor_bump_in_two_digits() {
        assert_eq!(next("1.00", "x.yz", false), "1.01");
        assert_eq!(next("1.09", "x.yz", false), "1.10");
    }

    #[test]
    fn major_bump_resets_minor() {
        assert_eq!(next("1.04", "x.yz", true), "2.00");
        assert_eq!(next("1.9", "x.y", true), "2.0");
    }

    #[test]
    fn minor_bump_in_one_digit_grows_past_nine() {
        assert_eq!(next("1.9", "x.y", false), "1.10");
    }

    #[test]
    fn bump_records_history_and_date() {
        let fm = bumped("1.00", "x.yz", false).unwrap();
        assert_eq!(fm.date.as_deref(), Some("2026-11-03"));
        assert_eq!(
            fm.history,
            vec![HistoryEntry {
                version: "1.01".to_string(),
                date: "2026-11-03".to_string(),
                author: Some("Marie".to_string()),
                changes: Some("Fix".to_string()),
            }]
        );
    }

    #[test]
    fn invalid_version_fails() {
        for version in ["", "1", "v1.0", "1.0.1", "1.", ".5"] {
            assert!(
                matches!(bumped(version, "x.yz", false), Err(Error::Version(_))),
                "{version:?}"
            );
        }
    }

    #[test]
    fn failed_bump_leaves_front_matter_untouched() {
        let mut fm = FrontMatter {
            version: Some("abc".to_string()),
            ..FrontMatter::default()
        };
        assert!(bump(&mut fm, &request("x.yz", false)).is_err());
        assert_eq!(fm.version.as_deref(), Some("abc"));
        assert!(fm.history.is_empty());
    }

    #[test]
    fn unknown_format_fails() {
        assert!(matches!(
            bumped("1.0", "major.minor", false),
            Err(Error::Version(_))
        ));
    }
}
