//! GitHub heading slugs and the Word bookmark names that replace them (LNK-01…03).

use std::collections::{HashMap, HashSet};

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Longest bookmark name Word accepts.
const MAX_BOOKMARK: usize = 40;

/// Gives each heading its GitHub slug, numbering duplicates `-1`, `-2` as GitHub does (LNK-03).
#[derive(Debug, Default)]
pub(crate) struct Slugger {
    seen: HashMap<String, usize>,
}

impl Slugger {
    /// The unique slug of a heading with this text.
    pub(crate) fn slug(&mut self, text: &str) -> String {
        let original = github_slug(text);
        let mut slug = original.clone();
        while self.seen.contains_key(&slug) {
            let count = self.seen.entry(original.clone()).or_default();
            *count += 1;
            slug = format!("{original}-{count}");
        }
        self.seen.insert(slug.clone(), 0);
        slug
    }
}

/// GitHub's slug: lowercase, spaces become `-`, punctuation and symbols are
/// removed, Unicode letters are kept (LNK-02).
fn github_slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() || is_combining_mark(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// A Word bookmark name for `slug`, unique among `taken`: ASCII letters, digits
/// and `_`, starting with a letter, at most 40 characters (LNK-01).
pub(super) fn bookmark_name(slug: &str, taken: &mut HashSet<String>) -> String {
    let mut base: String = slug
        .nfd()
        .filter_map(|c| match c {
            '-' | '_' => Some('_'),
            c if c.is_ascii_alphanumeric() => Some(c),
            _ => None,
        })
        .collect();
    if !base.starts_with(|c: char| c.is_ascii_alphabetic()) {
        base.insert_str(0, "h_");
    }
    base.truncate(MAX_BOOKMARK);
    let mut name = base.clone();
    let mut n = 1;
    // Word compares bookmark names without case.
    while taken.contains(&name.to_lowercase()) {
        n += 1;
        let suffix = format!("_{n}");
        name = format!(
            "{}{suffix}",
            &base[..base.len().min(MAX_BOOKMARK - suffix.len())]
        );
    }
    taken.insert(name.to_lowercase());
    name
}
