//! Version bump: next version, history entry and date (SPEC §10), and the version a
//! document shows: the higher of `version` and its highest `history` version (FMT-10).

use crate::front_matter::HistoryEntry;
use crate::{Error, FrontMatter};

/// What one version bump records.
#[derive(Debug, Clone, PartialEq)]
pub struct Bump {
    /// Version format from the profile `version` field: `x.y`, `x.yz` or `x.y.z`. Only
    /// shapes the first version.
    pub format: String,
    /// Increment the major part (`--major`): `1.04` → `2.00`, `1.2.10` → `2.0.0`.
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
/// The width the user wrote is kept (`1.09` gives `1.10`, `1.2` gives `1.3`, `1.2.9`
/// gives `1.2.10`). Without a version, the first one comes from the format (`x.yz` gives
/// `1.00`, `x.y.z` gives `1.0.0`). Fails with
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

/// The version after `current` (`major.minor` or `major.minor.patch`, digits only),
/// keeping the written width of each part. A minor bump raises the last part. A major
/// bump raises the first and resets the others: `1.09` → `2.00` keeps the width of a
/// two-part version, `1.2.10` → `2.0.0` resets a three-part one to single zeros.
fn next_version(current: &str, major: bool) -> Result<String, Error> {
    let malformed = || Error::Version(current.to_string());
    let parts: Vec<&str> = current.split('.').collect();
    let digits = |part: &&str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !(2..=3).contains(&parts.len()) || !parts.iter().all(digits) {
        return Err(malformed());
    }
    let raised = |part: &str| -> Result<String, Error> {
        let number: u64 = part.parse().map_err(|_| malformed())?;
        Ok(format!("{:0>width$}", number + 1, width = part.len()))
    };
    let (first, rest) = parts.split_first().expect("two or three parts");
    let next: Vec<String> = if major {
        let zero = |part: &&str| match rest.len() {
            1 => "0".repeat(part.len()),
            _ => "0".to_string(),
        };
        std::iter::once(raised(first)?)
            .chain(rest.iter().map(zero))
            .collect()
    } else {
        let (last, others) = parts.split_last().expect("two or three parts");
        others
            .iter()
            .map(|part| part.to_string())
            .chain(std::iter::once(raised(last)?))
            .collect()
    };
    Ok(next.join("."))
}

/// The first version of a document, shaped by `format`: `x.yz` gives `1.00`, `x.y` gives
/// `1.0` and `x.y.z` gives `1.0.0`.
fn first_version(format: &str) -> Result<String, Error> {
    let invalid = || Error::Version(format.to_string());
    let parts: Vec<&str> = format
        .strip_prefix("x.")
        .ok_or_else(invalid)?
        .split('.')
        .collect();
    let valid = |part: &&str| !part.is_empty() && part.chars().all(|c| matches!(c, 'y' | 'z'));
    if parts.len() > 2 || !parts.iter().all(valid) {
        return Err(invalid());
    }
    let zeros: Vec<String> = parts.iter().map(|part| "0".repeat(part.len())).collect();
    Ok(format!("1.{}", zeros.join(".")))
}

/// Whether `version` is higher than `other`, part by part as numbers (`1.10` > `1.9`,
/// `1.2.1` > `1.2`). A version not made of numbers is neither higher nor lower.
pub fn is_higher(version: &str, other: &str) -> bool {
    matches!((numbers(version), numbers(other)), (Some(a), Some(b)) if a > b)
}

/// The parts of `version` as numbers, which sort as [`is_higher`] compares them; `None`
/// for a version not made of numbers.
pub fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|n| n.trim().parse().ok()).collect()
}

/// The highest version among the `history` entries ([`is_higher`]); `None` without
/// entries.
pub fn highest_in_history(history: &[HistoryEntry]) -> Option<&str> {
    history
        .iter()
        .map(|entry| entry.version.as_str())
        .filter(|version| !version.trim().is_empty())
        .reduce(|best, version| {
            if is_higher(version, best) {
                version
            } else {
                best
            }
        })
}

/// The version a document shows (FMT-10): the higher of `version` and the highest
/// `history` version, so that an update forgotten in one place never shows an old
/// version. With it, both values when they differ.
pub fn shown_version(front_matter: &FrontMatter) -> (Option<String>, Option<(String, String)>) {
    let version = front_matter
        .version
        .as_deref()
        .filter(|v| !v.trim().is_empty());
    let highest = highest_in_history(&front_matter.history);
    match (version, highest) {
        (Some(version), Some(highest)) if is_higher(highest, version) => (
            Some(highest.to_owned()),
            Some((version.to_owned(), highest.to_owned())),
        ),
        (Some(version), Some(highest)) if is_higher(version, highest) => (
            Some(version.to_owned()),
            Some((version.to_owned(), highest.to_owned())),
        ),
        (version, highest) => (version.or(highest).map(str::to_owned), None),
    }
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
    fn three_part_versions_bump_their_last_part_or_their_first() {
        for (from, to) in [
            ("1.2.3", "1.2.4"),
            ("1.0.09", "1.0.10"),
            ("2.10.9", "2.10.10"),
        ] {
            assert_eq!(next(from, "x.y.z", false), to);
        }
        assert_eq!(next("1.2.3", "x.y.z", true), "2.0.0");
        assert_eq!(next("1.20.03", "x.y.z", true), "2.0.0");
        assert_eq!(next("1.2.10", "x.y.z", true), "2.0.0");
        // Two parts keep their width.
        assert_eq!(next("1.09", "x.y.z", true), "2.00");
        assert_eq!(next("", "x.y.z", false), "1.0.0");
        assert_eq!(next("", "x.yy.zz", false), "1.00.00");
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
        for version in ["1", "v1.0", "1.0.1.2", "1.", ".5", "1..2"] {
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
        for format in ["x.", "x.y.z.z", "x.y.", "x.a"] {
            assert!(
                matches!(
                    bump(&mut fm, &request(format, false)),
                    Err(Error::Version(_))
                ),
                "{format}"
            );
        }
    }

    #[test]
    fn fmt_10_the_document_shows_the_higher_of_version_and_history() {
        let fm = |version: Option<&str>, history: &[&str]| FrontMatter {
            version: version.map(str::to_owned),
            history: history
                .iter()
                .map(|v| HistoryEntry {
                    version: (*v).to_owned(),
                    ..HistoryEntry::default()
                })
                .collect(),
            ..FrontMatter::default()
        };
        let pair = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert!(is_higher("1.10", "1.9") && is_higher("1.2.1", "1.2"));
        assert!(!is_higher("draft", "1.0") && !is_higher("1.0", "draft"));
        assert_eq!(
            highest_in_history(&fm(None, &["1.9", "1.10", "1.2"]).history),
            Some("1.10")
        );
        assert_eq!(
            shown_version(&fm(Some("1.1"), &["1.0", "1.2"])),
            (Some("1.2".into()), pair("1.1", "1.2"))
        );
        assert_eq!(
            shown_version(&fm(Some("1.3"), &["1.2"])),
            (Some("1.3".into()), pair("1.3", "1.2"))
        );
        assert_eq!(
            shown_version(&fm(None, &["1.2", "1.0"])),
            (Some("1.2".into()), None)
        );
        assert_eq!(
            shown_version(&fm(Some("1.2"), &["1.2"])),
            (Some("1.2".into()), None)
        );
        assert_eq!(shown_version(&fm(Some(""), &[])), (None, None));
    }
}
