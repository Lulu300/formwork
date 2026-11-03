//! Version bump: next version, history entry and date (SPEC §10).

use crate::front_matter::HistoryEntry;
use crate::{Error, FrontMatter};

/// What one version bump records.
#[derive(Debug, Clone, PartialEq)]
pub struct Bump {
    /// Version format from the profile `version` field, e.g. `x.yz`. Only shapes the first version.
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

/// Increments `version`, appends a `history` entry and sets `date`.
///
/// The width the user wrote is kept (`1.09` gives `1.10`, `1.2` gives `1.3`). Without a
/// version, the first one comes from the format (`x.yz` gives `1.00`). Fails with
/// [`Error::Version`] when the current version or the format is malformed.
pub fn bump(front_matter: &mut FrontMatter, bump: &Bump) -> Result<(), Error> {
    let version = match front_matter.version.as_deref().filter(|v| !v.is_empty()) {
        Some(current) => next_version(current, bump.major)?,
        None => first_version(&bump.format)?,
    };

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

/// The version after `current` (`major.minor`, digits only), keeping the written width.
fn next_version(current: &str, major: bool) -> Result<String, Error> {
    let malformed = || Error::Version(current.to_string());
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let (first, last) = current
        .split_once('.')
        .filter(|(first, last)| digits(first) && digits(last))
        .ok_or_else(malformed)?;
    if major {
        let first: u64 = first.parse().map_err(|_| malformed())?;
        Ok(format!("{}.{:0>width$}", first + 1, 0, width = last.len()))
    } else {
        let last_number: u64 = last.parse().map_err(|_| malformed())?;
        Ok(format!(
            "{first}.{:0>width$}",
            last_number + 1,
            width = last.len()
        ))
    }
}

/// The first version of a document, shaped by `format`: `x.yz` gives `1.00`, `x.y` gives `1.0`.
fn first_version(format: &str) -> Result<String, Error> {
    let minor = format
        .strip_prefix("x.")
        .filter(|minor| !minor.is_empty() && minor.chars().all(|c| matches!(c, 'y' | 'z')))
        .ok_or_else(|| Error::Version(format.to_string()))?;
    Ok(format!("1.{}", "0".repeat(minor.len())))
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
    fn minor_bump_keeps_the_written_width() {
        for (from, to) in [
            ("1.2", "1.3"),
            ("1.09", "1.10"),
            ("1.00", "1.01"),
            ("1.9", "1.10"),
            ("1.99", "1.100"),
        ] {
            assert_eq!(next(from, "x.yz", false), to);
        }
    }

    #[test]
    fn major_bump_resets_last_part_to_same_width() {
        assert_eq!(next("1.2", "x.yz", true), "2.0");
        assert_eq!(next("1.09", "x.yz", true), "2.00");
    }

    #[test]
    fn first_version_comes_from_the_format() {
        assert_eq!(next("", "x.yz", false), "1.00");
        let mut fm = FrontMatter::default();
        bump(&mut fm, &request("x.y", true)).unwrap();
        assert_eq!(fm.version.as_deref(), Some("1.0"));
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
        for version in ["1", "v1.0", "1.0.1", "1.", ".5"] {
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
    fn unknown_format_fails_when_there_is_no_version() {
        let mut fm = FrontMatter::default();
        assert!(matches!(
            bump(&mut fm, &request("major.minor", false)),
            Err(Error::Version(_))
        ));
    }
}
