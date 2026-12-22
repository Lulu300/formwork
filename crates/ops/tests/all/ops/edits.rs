//! Changes to a Markdown source: version bumps, document edits and guarded writes.

use std::fs;

use formwork_ops::{
    BumpRequest, DocumentEdit, Error, HistoryEntry, bump_version, edit_document, form,
};

use crate::common::{Home, template};
#[cfg(unix)]
use crate::ops::{converted, request};

#[test]
fn bump_version_changes_only_version_date_and_history() {
    let home = Home::new();
    let body = "\nBody  with  spaces\n\n- item\n";
    let original = format!(
        "---\nclient: ACME   # customer\nauthor: [Ann, Bob]\nversion: \"1.09\"  # always quoted\ndate: 2026-01-01\nhistory:\n  - {{ version: \"1.09\", date: 2026-01-01 }}\n# keep me\nprofile: corp\n---\n{body}"
    );
    let input = home.write("doc.md", &original);
    let bump = BumpRequest {
        changes: "Fix typos".into(),
        ..BumpRequest::default()
    };
    let bumped = bump_version(&home.store(), &input, &bump).unwrap();
    assert_eq!(bumped.value, "1.10");
    assert!(bumped.warnings.is_empty());
    let text = fs::read_to_string(&input).unwrap();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    // Line diff: `version` and `date` change, one history entry is added after the last
    // one, and every other line stays.
    let mut expected: Vec<String> = original.lines().map(str::to_owned).collect();
    expected[3] = "version: \"1.10\"  # always quoted".into();
    expected[4] = format!("date: {today}");
    expected.insert(
        7,
        format!("  - {{ version: \"1.10\", date: {today}, author: Ann, changes: Fix typos }}"),
    );
    assert_eq!(text.lines().collect::<Vec<_>>(), expected);

    // The first version follows the profile format; an explicit author wins.
    let first = home.write("first.md", "---\nprofile: corp\n---\nBody\n");
    let bump = BumpRequest {
        changes: "Creation".into(),
        author: Some("Eve".into()),
        major: false,
    };
    assert_eq!(
        bump_version(&home.store(), &first, &bump).unwrap().value,
        "1.00"
    );
    assert_eq!(
        fs::read_to_string(&first).unwrap(),
        format!(
            "---\nprofile: corp\ndate: {today}\nversion: \"1.00\"\nhistory:\n  - {{ version: \"1.00\", date: {today}, author: Eve, changes: Creation }}\n---\nBody\n"
        )
    );

    // A document with a version needs no profile, even one that is not installed.
    let foreign = home.write("foreign.md", "---\nversion: \"2.0\"\nprofile: gone\n---\n");
    assert_eq!(
        bump_version(&home.store(), &foreign, &bump).unwrap().value,
        "2.1"
    );
    let first_foreign = home.write("first-foreign.md", "---\nprofile: gone\n---\n");
    assert!(matches!(
        bump_version(&home.store(), &first_foreign, &bump),
        Err(Error::ProfileNotFound(id)) if id == "gone"
    ));

    let bad = home.write("bad.md", "---\nversion: v1\n---\n");
    assert!(matches!(
        bump_version(&home.store(), &bad, &bump),
        Err(Error::Version(_))
    ));
    assert_eq!(fs::read_to_string(&bad).unwrap(), "---\nversion: v1\n---\n");
}

/// The history editor rewrites only what changed: an untouched entry keeps its line and
/// comment, an edited one only its changed key, and author and toc their own lines
/// (FMT-09); the form reads them back, with the version from the history (FMT-10).
#[test]
fn edit_document_sets_history_author_and_toc_and_the_form_reads_them() {
    let home = Home::new();
    let original = "---\nprofile: corp\nlang: fr-FR\nauthor: Ann  # lead\nversion: \"1.0\"\nhistory:\n  - { version: \"1.0\", date: 2026-01-02, author: Ann, changes: Draft }  # first\n  - { version: \"1.1\", date: 2026-02-03, changes: Fix }\n---\nBody\n";
    let input = home.write("doc.md", original);

    let read = form(&home.store(), &input, None, None).unwrap();
    assert_eq!(read.author, ["Ann"]);
    assert_eq!((read.toc, read.lang.as_deref()), (None, Some("fr-FR")));
    assert_eq!(read.history.len(), 2);
    let version = read.fields.iter().find(|field| field.key == "version");
    assert_eq!(version.unwrap().value.as_deref(), Some("1.1"));

    let mut history = read.history.clone();
    history[1].changes = Some("Fix typos".into());
    history.push(HistoryEntry {
        version: "1.2".into(),
        date: "2026-03-04".into(),
        author: Some("Bob".into()),
        changes: None,
    });
    let edit = DocumentEdit {
        history: Some(history.clone()),
        author: Some(vec!["Ann".into(), " ".into(), "Bob".into()]),
        toc: Some(true),
        expected: Some(read.hash.clone()),
    };
    let written = edit_document(&input, &edit).unwrap();
    assert!(written.warnings.is_empty(), "{:?}", written.warnings);
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nprofile: corp\nlang: fr-FR\nauthor:\n  - Ann\n  - Bob\nversion: \"1.0\"\nhistory:\n  - { version: \"1.0\", date: 2026-01-02, author: Ann, changes: Draft }  # first\n  - { version: \"1.1\", date: 2026-02-03, changes: Fix typos }\n  - { version: \"1.2\", date: 2026-03-04, author: Bob }\ntoc: true\n---\nBody\n"
    );
    let read = form(&home.store(), &input, None, None).unwrap();
    assert_eq!((read.author.len(), read.toc), (2, Some(true)));
    assert_eq!(read.history, history);
    let version = read.fields.iter().find(|field| field.key == "version");
    assert_eq!(version.unwrap().value.as_deref(), Some("1.2"));

    // A key left out stays; no entry removes `history`, one author is a text again.
    let edit = DocumentEdit {
        history: Some(Vec::new()),
        author: Some(vec!["Eve".into()]),
        ..DocumentEdit::default()
    };
    edit_document(&input, &edit).unwrap();
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nprofile: corp\nlang: fr-FR\nauthor: Eve\nversion: \"1.0\"\ntoc: true\n---\nBody\n"
    );

    let docx = home.write("doc.docx", template());
    assert!(matches!(
        edit_document(&docx, &DocumentEdit::default()),
        Err(Error::Unsupported(_))
    ));
}

/// A history edited from a reading the file no longer matches is refused, nothing written,
/// so that an entry saved meanwhile by another program is never dropped (ENC-06).
#[test]
fn enc_06_an_edit_from_an_older_reading_is_refused() {
    let home = Home::new();
    let input = home.write("doc.md", "---\nversion: \"1.0\"\n---\nBody\n");
    let opened = form(&home.store(), &input, None, None).unwrap();
    // Another program adds an entry while the editor is open.
    let saved =
        "---\nversion: \"1.0\"\nhistory:\n  - { version: \"1.0\", date: 2026-01-02 }\n---\nBody\n";
    fs::write(&input, saved).unwrap();
    let edit = DocumentEdit {
        history: Some(Vec::new()),
        expected: Some(opened.hash.clone()),
        ..DocumentEdit::default()
    };
    let error = edit_document(&input, &edit).unwrap_err();
    let Error::Usage(text) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(text.key(), "ENC-06.edit-refused");
    assert_eq!(fs::read_to_string(&input).unwrap(), saved);

    // Read again, the edit goes through.
    let reread = form(&home.store(), &input, None, None).unwrap();
    assert_ne!(reread.hash, opened.hash);
    let edit = DocumentEdit {
        expected: Some(reread.hash),
        ..edit
    };
    edit_document(&input, &edit).unwrap();
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nversion: \"1.0\"\n---\nBody\n"
    );
}

/// Writers that read the same version take turns: each one that finds the file changed
/// starts again from it.
#[test]
fn enc_06_concurrent_version_bumps_lose_none() {
    let home = Home::new();
    let store = home.store();
    let input = home.write("doc.md", "---\nversion: \"1.00\"\n---\nBody\n");
    let bump = BumpRequest {
        changes: "Edit".into(),
        ..BumpRequest::default()
    };
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| bump_version(&store, &input, &bump).unwrap());
        }
    });
    let text = fs::read_to_string(&input).unwrap();
    assert!(text.contains("version: \"1.04\""), "{text}");
    assert_eq!(text.matches("changes: Edit").count(), 4, "{text}");
}

#[cfg(unix)]
#[test]
fn a_linked_source_is_rewritten_and_stays_a_link() {
    let home = Home::new();
    let real = home.write("real.md", "---\nversion: \"1.00\"\n---\nBody\n");
    let link = home.work().join("link.md");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let bump = BumpRequest::default();
    bump_version(&home.store(), &link, &bump).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(fs::read_to_string(&real).unwrap().contains("1.01"));
}

/// A Markdown file that is read-only fails the bump with the reason, in words (ENC-06).
#[test]
fn enc_06_a_read_only_source_fails_the_bump_with_the_reason() {
    let home = Home::new();
    let original = "---\nversion: \"1.00\"\n---\nBody\n";
    let input = home.write("doc.md", original);
    let mut permissions = fs::metadata(&input).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&input, permissions).unwrap();
    if fs::OpenOptions::new().write(true).open(&input).is_ok() {
        // Running as root: permissions do not stop a write.
        return;
    }
    let error = bump_version(&home.store(), &input, &BumpRequest::default()).unwrap_err();
    let Error::Usage(text) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(text.key(), "usage.source-read-only");
    let message = error.to_string();
    assert!(message.contains("ENC-06"), "{message}");
    assert!(!message.contains("os error"), "{message}");
    assert_eq!(fs::read_to_string(&input).unwrap(), original);
}

/// Another program that holds the file without sharing writes (Windows only).
#[cfg(windows)]
#[test]
fn enc_06_a_source_held_by_another_program_fails_the_bump_with_the_reason() {
    use std::os::windows::fs::OpenOptionsExt;
    let home = Home::new();
    let original = "---\nversion: \"1.00\"\n---\nBody\n";
    let input = home.write("doc.md", original);
    // FILE_SHARE_READ only.
    let _holder = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&input)
        .unwrap();
    let error = bump_version(&home.store(), &input, &BumpRequest::default()).unwrap_err();
    assert!(matches!(&error, Error::Usage(text) if text.key() == "usage.source-held"));
    assert!(!error.to_string().contains("os error"), "{error}");
}

/// A guarded write keeps permissions, hard links and, on macOS, extended attributes such
/// as Finder tags (ENC-06).
#[cfg(unix)]
#[test]
fn enc_06_guarded_writes_keep_permissions_hard_links_and_attributes() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let home = Home::new();
    let tag = "formwork-test-tag";
    for (write_back, linked) in [(false, false), (false, true), (true, false), (true, true)] {
        let input = home.write("doc.md", "---\nversion: \"1.00\"\n---\nBody\n");
        let link = home.work().join("link.md");
        let _ = fs::remove_file(&link);
        if linked {
            fs::hard_link(&input, &link).unwrap();
        }
        fs::set_permissions(&input, fs::Permissions::from_mode(0o640)).unwrap();
        let inode = fs::metadata(&input).unwrap().ino();
        #[cfg(target_os = "macos")]
        let tagged = std::process::Command::new("/usr/bin/xattr")
            .args(["-w", "com.apple.metadata:_kMDItemUserTags", tag])
            .arg(&input)
            .status()
            .is_ok_and(|status| status.success());

        if write_back {
            let mut asked = request(&input);
            asked.write_back = true;
            asked.output = Some(home.work().join(format!("out{linked}.docx")));
            asked.values.insert("client".into(), "ACME".into());
            assert!(converted(&home, &asked).value.input_updated);
        } else {
            bump_version(&home.store(), &input, &BumpRequest::default()).unwrap();
        }

        let meta = fs::metadata(&input).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o640);
        // A file with other names is written in place; any other is replaced atomically.
        assert_eq!(meta.ino() == inode, linked);
        if linked {
            assert_eq!(fs::read(&link).unwrap(), fs::read(&input).unwrap());
        }
        assert_ne!(
            fs::read_to_string(&input).unwrap(),
            "---\nversion: \"1.00\"\n---\nBody\n"
        );
        #[cfg(target_os = "macos")]
        if tagged {
            let shown = std::process::Command::new("/usr/bin/xattr")
                .args(["-p", "com.apple.metadata:_kMDItemUserTags"])
                .arg(&input)
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&shown.stdout).trim(), tag);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = tag;
    }
}
