//! Tests of the conversion history: recording, reading and what the home page shows.

use super::*;

#[test]
fn a_cleared_history_no_longer_makes_its_files_openable() {
    let home = tempfile::tempdir().expect("home");
    let input = home.path().join("spec.md");
    update(home.path(), |entries| {
        entries.push(entry(&input, "corp", 1))
    })
    .expect("record");
    let openable = OpenablePaths::default();
    let entries = read(home.path());
    shown_recents(&openable, &entries, &latest_by_input(&entries), 5);
    assert!(openable.check(&input).is_ok());

    clear(home.path(), &openable).expect("clear");
    assert!(read(home.path()).is_empty());
    assert!(openable.check(&input).is_err());
}

fn entry(input: &Path, profile: &str, time: u64) -> Entry {
    Entry {
        input: input.to_path_buf(),
        time,
        profile: profile.into(),
        lang: "fr".into(),
        formats: vec![Format::Docx],
        output: input.with_extension("docx"),
        pdf: None,
        review: None,
        html: None,
        pdf_engine: None,
        theme: None,
        values: IndexMap::new(),
        allow_missing: false,
        pdf_error: None,
        state: FileState::of(input).unwrap_or(FileState {
            size: 0,
            modified: 0,
        }),
    }
}

/// A conversion of `input` with every other setting at its default.
fn asked(input: &Path) -> ConvertRequest {
    ConvertRequest {
        input: input.to_path_buf(),
        ..ConvertRequest::default()
    }
}

#[test]
fn the_history_is_written_atomically_and_read_back() {
    let home = tempfile::tempdir().expect("home");
    assert!(read(home.path()).is_empty());
    let first = entry(Path::new("/work/a.md"), "corp", 1);
    update(home.path(), |entries| entries.push(first.clone())).expect("write");
    assert_eq!(read(home.path()), vec![first]);
    // Only the history file is left: the temporary file was renamed over it.
    let names: Vec<_> = fs::read_dir(home.path())
        .expect("folder")
        .map(|item| item.expect("item").file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("history.json")]);
}

#[test]
fn an_unreadable_history_counts_as_empty() {
    let home = tempfile::tempdir().expect("home");
    fs::write(path(home.path()), "not json").expect("file");
    assert!(read(home.path()).is_empty());
}

#[test]
fn the_history_keeps_the_newest_conversions() {
    let home = tempfile::tempdir().expect("home");
    update(home.path(), |entries| {
        for n in 0..MAX_ENTRIES as u64 + 3 {
            entries.push(entry(Path::new("/work/a.md"), "corp", n));
        }
    })
    .expect("write");
    let kept = read(home.path());
    assert_eq!(kept.len(), MAX_ENTRIES);
    assert_eq!(kept[0].time, 3);
}

#[test]
fn recent_files_are_the_last_conversion_of_each_file_newest_first() {
    let a = Path::new("/work/a.md");
    let b = Path::new("/work/b.md");
    let c = Path::new("/work/c.md");
    let entries = vec![
        entry(a, "corp", 1),
        entry(b, "corp", 2),
        entry(a, "memo", 3),
        entry(c, "corp", 4),
    ];
    let recents = recent(&latest_by_input(&entries), 2);
    assert_eq!(
        recents.iter().map(|e| e.time).collect::<Vec<_>>(),
        vec![4, 3]
    );
    assert_eq!(recents[1].profile, "memo");
    assert_eq!(recent(&latest_by_input(&entries), 10).len(), 3);
}

#[test]
fn the_status_compares_the_input_with_its_state_after_the_conversion() {
    let work = tempfile::tempdir().expect("work");
    let input = work.path().join("a.md");
    fs::write(&input, "---\ntitle: A\n---\nText.\n").expect("input");
    // The write-back rewrites the input during the conversion; the state is taken
    // after it, so the file is up to date.
    fs::write(&input, "---\ntitle: A\nauthor: Me\n---\nText.\n").expect("write-back");
    let converted = entry(&input, "corp", 1);
    assert_eq!(converted.status(), Status::UpToDate);

    fs::write(&input, "---\ntitle: A\nauthor: Me\n---\nText, edited.\n").expect("edit");
    assert_eq!(converted.status(), Status::Modified);

    fs::remove_file(&input).expect("remove");
    assert_eq!(converted.status(), Status::Missing);
}

#[test]
fn a_recorded_conversion_keeps_the_formats_and_files_written() {
    let home = tempfile::tempdir().expect("home");
    let input = home.path().join("a.md");
    fs::write(&input, "text").expect("input");
    let converted = Converted {
        output: home.path().join("a.docx"),
        images: vec![],
        review: None,
        profile: "corp".into(),
        lang: "fr".into(),
        input_updated: true,
        pdf: None,
        pdf_engine: None,
        pdf_error: None,
        html: None,
        theme: None,
    };
    record(home.path(), &asked(&input), &converted).expect("record");
    let with_pdf = Converted {
        pdf: Some(home.path().join("a.pdf")),
        ..converted.clone()
    };
    record(home.path(), &asked(&input), &with_pdf).expect("record");

    let entries = read(home.path());
    assert_eq!(entries[0].formats, vec![Format::Docx]);
    assert_eq!(entries[1].formats, vec![Format::Docx, Format::Pdf]);
    assert_eq!(entries[1].output, converted.output);
    assert_eq!(
        (entries[1].profile.as_str(), entries[1].lang.as_str()),
        ("corp", "fr")
    );
    assert_eq!(Some(entries[1].state), FileState::of(&input));
    assert_eq!(
        profile_uses(&entries),
        vec![ProfileUse {
            profile: "corp".into(),
            count: 2
        }]
    );
}

#[test]
fn only_the_files_written_are_recorded_and_a_pdf_made_apart_joins_its_conversion() {
    let home = tempfile::tempdir().expect("home");
    let input = home.path().join("a.md");
    fs::write(&input, "text").expect("input");
    let docx = home.path().join("a.docx");
    let converted = Converted {
        output: docx.clone(),
        images: vec![],
        review: None,
        profile: "corp".into(),
        lang: "fr".into(),
        input_updated: false,
        pdf: None,
        pdf_engine: None,
        pdf_error: None,
        html: None,
        theme: None,
    };
    // A document alone records only its format.
    record(home.path(), &asked(&input), &converted).expect("record");
    assert_eq!(read(home.path())[0].formats, vec![Format::Docx]);

    // A PDF exported apart joins the newest conversion of its DOCX, once.
    let pdf = home.path().join("a.pdf");
    record_pdf(home.path(), &docx, &pdf, Some("libreoffice")).expect("PDF");
    record_pdf(home.path(), &docx, &pdf, Some("libreoffice")).expect("PDF again");
    let entry = &read(home.path())[0];
    assert_eq!(entry.formats, vec![Format::Docx, Format::Pdf]);
    assert_eq!(entry.pdf.as_deref(), Some(pdf.as_path()));

    // A Word input is its own DOCX; a PDF alone records only the PDF.
    let word = home.path().join("b.docx");
    fs::write(&word, "x").expect("word");
    let only_pdf = Converted {
        output: home.path().join("b.pdf"),
        pdf: Some(home.path().join("b.pdf")),
        ..converted.clone()
    };
    record(home.path(), &asked(&word), &only_pdf).expect("record");
    assert_eq!(read(home.path())[1].formats, vec![Format::Pdf]);
    let to_markdown = Converted {
        output: home.path().join("b.md"),
        ..converted
    };
    record(home.path(), &asked(&word), &to_markdown).expect("record");
    record_pdf(home.path(), &word, &home.path().join("b.pdf"), None).expect("PDF");
    assert_eq!(read(home.path())[2].formats, vec![Format::Md, Format::Pdf]);
}

#[test]
fn a_failed_pdf_is_recorded_until_a_pdf_of_the_document_is_made() {
    let home = tempfile::tempdir().expect("home");
    let input = home.path().join("a.md");
    fs::write(&input, "text").expect("input");
    let docx = home.path().join("a.docx");
    let failure = Error::Io(std::io::Error::other("the engine stopped"));
    let partial = Converted {
        output: docx.clone(),
        images: vec![],
        review: None,
        profile: "corp".into(),
        lang: "fr".into(),
        input_updated: false,
        pdf: None,
        pdf_engine: None,
        pdf_error: Some(formwork_ops::PdfError::from(&failure)),
        html: None,
        theme: None,
    };
    // The PDF was asked for and failed: the entry says so, with the error key, and
    // keeps it in the file, so a restart still knows.
    record(home.path(), &asked(&input), &partial).expect("record");
    let entries = read(home.path());
    assert_eq!(entries[0].formats, vec![Format::Docx, Format::Pdf]);
    assert_eq!(entries[0].pdf, None);
    assert_eq!(entries[0].pdf_error.as_deref(), Some(failure.text().key()));
    assert!(pdf_failed(&entries, &docx));
    assert!(!pdf_failed(&entries, &home.path().join("other.docx")));
    let recent = serde_json::to_value(Recent::from(entries[0].clone())).expect("JSON");
    assert_eq!(recent["pdf_error"], failure.text().key());

    // "Retry the PDF" failed again: the entry keeps the new key.
    record_pdf_failure(home.path(), &docx, "pdf.failed").expect("failure");
    assert_eq!(
        read(home.path())[0].pdf_error.as_deref(),
        Some("pdf.failed")
    );

    // A PDF made at last ends the failure.
    let pdf = home.path().join("a.pdf");
    record_pdf(home.path(), &docx, &pdf, Some("word")).expect("PDF");
    let entries = read(home.path());
    assert_eq!(entries[0].pdf_error, None);
    assert_eq!(entries[0].pdf.as_deref(), Some(pdf.as_path()));
    assert_eq!(entries[0].formats, vec![Format::Docx, Format::Pdf]);
    assert!(!pdf_failed(&entries, &docx));
}

#[test]
fn a_theme_conversion_records_its_web_page_and_the_source_of_its_pdf() {
    let home = tempfile::tempdir().expect("home");
    let input = home.path().join("a.md");
    fs::write(&input, "text").expect("input");
    let html = home.path().join("a.html");
    let failure = Error::Io(std::io::Error::other("the theme helper stopped"));
    // A built-in theme: a web page, and a theme PDF that failed beside it (D18).
    let partial = Converted {
        output: html.clone(),
        images: vec![],
        review: None,
        profile: String::new(),
        lang: "en".into(),
        input_updated: false,
        pdf: None,
        pdf_engine: Some("theme".into()),
        pdf_error: Some(formwork_ops::PdfError::from(&failure)),
        html: Some(html.clone()),
        theme: Some("paper".into()),
    };
    // The values typed in the form come back for a retry, with `allow_missing`.
    let mut request = asked(&input);
    request.values.insert("title".into(), "Notes".into());
    request.allow_missing = true;
    record(home.path(), &request, &partial).expect("record");
    let entry = &read(home.path())[0];
    assert_eq!(entry.formats, vec![Format::Pdf, Format::Html]);
    assert_eq!(entry.pdf_engine.as_deref(), Some("theme"));
    assert_eq!(entry.theme.as_deref(), Some("paper"));
    assert_eq!(entry.values.get("title").map(String::as_str), Some("Notes"));
    assert!(entry.allow_missing);
    assert_eq!(Recent::from(entry.clone()).existing, Vec::<PathBuf>::new());

    // "Retry the PDF" of a theme PDF joins the conversion of the Markdown input.
    assert!(pdf_failed(&read(home.path()), &input));
    let pdf = home.path().join("a.pdf");
    fs::write(&pdf, "%PDF").expect("PDF");
    fs::write(&html, "<html>").expect("page");
    record_pdf(home.path(), &input, &pdf, Some("theme")).expect("PDF");
    let entry = &read(home.path())[0];
    assert_eq!(entry.pdf.as_deref(), Some(pdf.as_path()));
    assert_eq!(entry.pdf_error, None);
    assert!(entry.values.is_empty() && !entry.allow_missing);
    assert_eq!(Recent::from(entry.clone()).existing, vec![html, pdf]);

    // A Word document with a web page beside it records the three formats.
    let both = Converted {
        output: home.path().join("a.docx"),
        pdf: Some(home.path().join("a.pdf")),
        pdf_engine: Some("libreoffice".into()),
        pdf_error: None,
        html: Some(home.path().join("a.html")),
        theme: None,
        profile: "acme-report".into(),
        ..partial
    };
    // Typed values stay out of the history once no theme PDF waits for a retry.
    let mut typed = asked(&input);
    typed.values.insert("author".into(), "Jeanne".into());
    record(home.path(), &typed, &both).expect("record");
    let entry = &read(home.path())[1];
    assert_eq!(entry.formats, vec![Format::Docx, Format::Pdf, Format::Html]);
    assert_eq!(entry.pdf_engine.as_deref(), Some("libreoffice"));
    assert!(entry.values.is_empty() && !entry.allow_missing);
}

#[test]
fn a_history_written_before_pdf_failures_were_recorded_still_reads() {
    let home = tempfile::tempdir().expect("home");
    let old = r#"[{"input":"/work/a.md","time":1,"profile":"corp","lang":"fr","formats":["docx"],"output":"/work/a.docx","pdf":null,"review":null,"state":{"size":1,"modified":2}}]"#;
    fs::write(path(home.path()), old).expect("file");
    let entries = read(home.path());
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].pdf_error, None);
}

#[test]
fn a_file_is_located_only_at_an_existing_markdown_or_word_file() {
    let home = tempfile::tempdir().expect("home");
    let gone = home.path().join("a.md");
    update(home.path(), |entries| entries.push(entry(&gone, "corp", 1))).expect("write");
    let text = home.path().join("notes.txt");
    fs::write(&text, "x").expect("text");
    let app = home.path().join("Tool.app");
    fs::create_dir(&app).expect("bundle");
    let folder_named_md = home.path().join("folder.md");
    fs::create_dir(&folder_named_md).expect("folder");
    for refused in [
        &text,
        &app,
        &folder_named_md,
        &home.path().join("missing.md"),
    ] {
        assert!(
            relocate(home.path(), &gone, refused).is_err(),
            "{}",
            refused.display()
        );
    }
    assert_eq!(read(home.path())[0].input, gone);

    let moved = home.path().join("moved.md");
    fs::write(&moved, "x").expect("moved");
    relocate(home.path(), &gone, &moved).expect("locate");
    assert_eq!(read(home.path())[0].input, moved);
}

#[test]
fn profiles_are_counted_most_used_first() {
    let a = Path::new("/work/a.md");
    let entries = vec![
        entry(a, "memo", 1),
        entry(a, "corp", 2),
        entry(a, "corp", 3),
    ];
    let uses = profile_uses(&entries);
    assert_eq!(uses[0].profile, "corp");
    assert_eq!((uses[1].profile.as_str(), uses[1].count), ("memo", 1));
}
