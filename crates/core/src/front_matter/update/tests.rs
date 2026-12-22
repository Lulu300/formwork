//! Tests of rewriting a front matter in place.

use super::*;
use crate::front_matter::tests::parsed;

/// `markdown` updated in place after `change` to its front matter.
fn updated(markdown: &str, change: impl FnOnce(&mut FrontMatter)) -> Output<String> {
    let mut fm = parsed(markdown).value.0;
    change(&mut fm);
    let out = update(markdown, &fm).unwrap();
    assert_eq!(parsed(&out.value).value.0, fm, "{}", out.value);
    out
}

fn entry(version: &str, changes: &str) -> HistoryEntry {
    HistoryEntry {
        version: version.into(),
        date: "2026-11-04".into(),
        author: Some("Ann".into()),
        changes: Some(changes.into()),
    }
}

#[test]
fn update_changes_only_the_lines_of_changed_keys() {
    let source = "---\n# Project\nclient: ACME\ntitle: Old   # shown on the cover\n\n# Dates\ndate: 2026-01-01\ntags: [a, b]\n---\nBody\n";
    let out = updated(source, |fm| {
        fm.title = Some("New: v2".into());
        fm.set("client", "a # b").unwrap();
    });
    assert_eq!(
        out.value,
        "---\n# Project\nclient: \"a # b\"\ntitle: \"New: v2\"   # shown on the cover\n\n# Dates\ndate: 2026-01-01\ntags: [a, b]\n---\nBody\n"
    );
    assert!(out.warnings.is_empty());
    assert_eq!(updated(source, |_| {}).value, source);
}

/// DOCX → MD gives the front matter back as written: quotes, flow lists, block
/// scalars and key order stay, and only the keys Word changed are patched (FMT-11).
#[test]
fn fmt_11_every_yaml_style_stays_when_other_keys_change() {
    let source = include_str!("../../../../../tests/fixtures/torture/fm-all-keys.md");
    assert_eq!(updated(source, |_| {}).value, source);
    let out = updated(source, |fm| {
        fm.status = Some("Validé".into());
        fm.title = Some("Rapport : v2".into());
        fm.history[1].changes = Some("Revu".into());
        fm.history.push(entry("1.11", "Ajout"));
    });
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let changed: Vec<_> = out
        .value
        .lines()
        .filter(|line| !source.lines().any(|s| s == *line))
        .collect();
    assert_eq!(
        changed,
        [
            "title: \"Rapport : v2\"",
            "status: Validé",
            "    changes: Revu",
            "  - version: \"1.11\"",
            "    date: 2026-11-04",
            "    author: Ann",
            "    changes: Ajout",
        ],
        "{}",
        out.value
    );
}

#[test]
fn update_appends_new_keys_and_a_flow_history() {
    let out = updated("---\ntitle: T\n---\nBody", |fm| {
        fm.version = Some("1.00".into());
        fm.history.push(entry("1.00", "Création, v1"));
        fm.set("site", "Lyon").unwrap();
    });
    assert_eq!(
        out.value,
        "---\ntitle: T\nversion: \"1.00\"\nhistory:\n  - { version: \"1.00\", date: 2026-11-04, author: Ann, changes: \"Création, v1\" }\nsite: Lyon\n---\nBody"
    );
    let out = updated("Body\n", |fm| fm.title = Some("T".into()));
    assert_eq!(out.value, "---\ntitle: T\n---\nBody\n");
    assert!(out.warnings.is_empty());
}

#[test]
fn update_appends_history_entries_in_their_style() {
    let flow = "---\nhistory:\n    - { version: \"1.0\", date: 2026-09-01 }  # first\n# end\nnote: x\n---\n";
    let out = updated(flow, |fm| fm.history.push(entry("1.1", "Fix")));
    assert_eq!(
        out.value,
        "---\nhistory:\n    - { version: \"1.0\", date: 2026-09-01 }  # first\n    - { version: \"1.1\", date: 2026-11-04, author: Ann, changes: Fix }\n# end\nnote: x\n---\n"
    );
    let block = "---\nhistory:\n- version: \"1.0\"\n  date: 2026-09-01\n---\n";
    let out = updated(block, |fm| fm.history.push(entry("1.1", "Fix")));
    assert_eq!(
        out.value,
        "---\nhistory:\n- version: \"1.0\"\n  date: 2026-09-01\n- version: \"1.1\"\n  date: 2026-11-04\n  author: Ann\n  changes: Fix\n---\n"
    );
    assert!(out.warnings.is_empty());
}

/// History rows edited, removed or added in Word (WRD-11): each entry kept keeps its
/// lines, comments included; the others follow the style of the last entry.
#[test]
fn wrd_11_update_patches_edited_and_removed_history_entries_in_their_style() {
    let flow = "---\nhistory:\n  - { version: \"1.0\", date: 2026-09-01 }  # first\n  # second\n  - { version: \"1.1\", date: 2026-10-01 }\n  - {version: \"1.2\", date: 2026-11-01}\nnote: x\n---\n";
    let out = updated(flow, |fm| {
        fm.history.remove(0);
        fm.history[0].changes = Some("Fix".into());
        fm.history.push(entry("1.3", "New"));
    });
    assert_eq!(
        out.value,
        "---\nhistory:\n  # second\n  - { version: \"1.1\", date: 2026-10-01, changes: Fix }\n  - {version: \"1.2\", date: 2026-11-01}\n  - { version: \"1.3\", date: 2026-11-04, author: Ann, changes: New }\nnote: x\n---\n"
    );
    assert!(out.warnings.is_empty());
    let block = "---\nhistory:\n- version: \"1.0\"\n  date: 2026-09-01\n- version: \"1.1\"\n  date: 2026-10-01\n---\n";
    let out = updated(block, |fm| fm.history.reverse());
    assert_eq!(
        out.value,
        "---\nhistory:\n- version: \"1.1\"\n  date: 2026-10-01\n- version: \"1.0\"\n  date: 2026-09-01\n---\n"
    );
    // Every entry removed removes the key.
    let out = updated(block, |fm| fm.history.clear());
    assert_eq!(out.value, "---\n---\n");
    assert!(out.warnings.is_empty());
}

#[test]
fn fmt_09_history_comments_stay_when_entries_are_edited_removed_or_added() {
    let source = "---\nhistory:\n  - version: \"1.0\"\n    date: 2026-09-01 # kickoff\n    # internal\n    changes: First\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n";
    // Edited: only the changed key line is rewritten, comments and blank lines stay.
    let out = updated(source, |fm| {
        fm.history[0].date = "2026-09-02".into();
        fm.history[0].changes = None;
        fm.history[0].author = Some("Ann".into());
    });
    assert_eq!(
        out.value,
        "---\nhistory:\n  - version: \"1.0\"\n    date: 2026-09-02 # kickoff\n    # internal\n    author: Ann\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n"
    );
    assert!(out.warnings.is_empty());
    // A new version in its place is the same entry edited.
    let out = updated(source, |fm| fm.history[0].version = "1.0.1".into());
    assert!(out.value.contains("  - version: \"1.0.1\"\n    date: 2026-09-01 # kickoff\n    # internal\n    changes: First\n\n  # reviewed by the client\n"), "{}", out.value);
    // Removed: its comment lines stay.
    let out = updated(source, |fm| {
        fm.history.remove(0);
    });
    assert_eq!(
        out.value,
        "---\nhistory:\n    # internal\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n"
    );
    // Added: the entries around it keep their lines, the comment above the next one too.
    let out = updated(source, |fm| fm.history.insert(1, entry("1.0.5", "Patch")));
    assert_eq!(
        out.value,
        "---\nhistory:\n  - version: \"1.0\"\n    date: 2026-09-01 # kickoff\n    # internal\n    changes: First\n  - version: \"1.0.5\"\n    date: 2026-11-04\n    author: Ann\n    changes: Patch\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n"
    );
    // Every entry removed: the comments stay without the key.
    let out = updated(source, |fm| fm.history.clear());
    assert_eq!(
        out.value,
        "---\n    # internal\n  # reviewed by the client\n---\n"
    );
}

#[test]
fn update_keeps_crlf_line_endings() {
    let source = "---\r\ntitle: Old\r\nhistory:\r\n  - version: \"1.0\"\r\n    date: 2026-09-01\r\n---\r\nBody\r\n";
    let out = updated(source, |fm| {
        fm.title = Some("New".into());
        fm.history.push(entry("1.1", "Fix"));
    });
    assert_eq!(
        out.value,
        "---\r\ntitle: New\r\nhistory:\r\n  - version: \"1.0\"\r\n    date: 2026-09-01\r\n  - version: \"1.1\"\r\n    date: 2026-11-04\r\n    author: Ann\r\n    changes: Fix\r\n---\r\nBody\r\n"
    );
}

#[test]
fn fmt_09_unpatchable_layout_is_rewritten_whole_with_a_warning() {
    let source = "---\nhistory: [{ version: \"1.0\", date: 2026-09-01 }]\nnote: x\n---\nBody\n";
    let out = updated(source, |fm| fm.history.push(entry("1.1", "Fix")));
    assert_eq!(out.warnings.len(), 1);
    assert_eq!(out.warnings[0].id, "FMT-09");
    assert!(out.value.ends_with("---\nBody\n"), "{}", out.value);
    // Changing an existing entry is no append either.
    let out = updated(source, |fm| fm.history[0].version = "0.9".into());
    assert_eq!(out.warnings[0].id, "FMT-09");
}
