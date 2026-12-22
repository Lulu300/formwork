//! Conversions with a theme: the theme PDF without the CLI that compiles it, the web page, and the
//! form.

use formwork_ops::{
    ConvertRequest, Error, Format, add_theme_variant, add_variant, convert, output_paths, set_theme,
};

use crate::common::{self, CORP, Home};
#[cfg(unix)]
use crate::themes::running;
use crate::themes::{acme, key, request};

#[test]
fn a_conversion_follows_the_output_rules_and_writes_nothing_without_the_engine() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let input = home.write(
        "rapport.md",
        "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n",
    );

    // No Word template: a PDF by default, from the theme; no DOCX. Without the CLI that
    // compiles it, the theme PDF fails and nothing is written.
    let paths = output_paths(&store, &request(input.clone(), &[])).unwrap();
    assert_eq!(paths, [home.work().join("rapport.pdf")]);
    assert_eq!(
        key(convert(&store, &request(input.clone(), &[]))),
        "pdf.failed"
    );
    assert!(!home.work().join("rapport.pdf").exists());
    assert_eq!(
        key(convert(&store, &request(input.clone(), &[Format::Docx]))),
        "usage.no-word-template"
    );
    let page = request(input.clone(), &[Format::Pdf, Format::Html]);
    assert_eq!(
        output_paths(&store, &page).unwrap(),
        [
            home.work().join("rapport.pdf"),
            home.work().join("rapport.html")
        ]
    );
    // The web page is written; the theme PDF fails beside it (D18).
    let partial = convert(&store, &page).unwrap().value;
    assert_eq!(partial.pdf_error.unwrap().text.key(), "pdf.failed");
    assert!(home.work().join("rapport.html").is_file());
    std::fs::remove_file(home.work().join("rapport.html")).unwrap();

    // A built-in theme, without a profile.
    let built_in = ConvertRequest {
        theme: Some("paper".parse().unwrap()),
        ..request(home.write("note.md", "Texte.\n"), &[Format::Html])
    };
    let with_profile = ConvertRequest {
        profile: Some("acme".into()),
        ..built_in.clone()
    };
    assert_eq!(
        key(convert(&store, &with_profile)),
        "usage.theme-and-profile"
    );

    // A Word profile has no web page, and a DOCX never gives one.
    let word = request(home.write("word.md", "Texte.\n"), &[Format::Html]);
    assert_eq!(key(convert(&store, &word)), "usage.no-theme");
    let docx = home.write("plain.docx", common::template());
    assert_eq!(
        key(convert(&store, &request(docx.clone(), &[Format::Html]))),
        "usage.theme-from-docx"
    );
    let themed_docx = ConvertRequest {
        theme: Some("paper".parse().unwrap()),
        ..request(docx, &[])
    };
    assert_eq!(key(convert(&store, &themed_docx)), "usage.theme-from-docx");

    let mut written: Vec<_> = std::fs::read_dir(home.work())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    written.sort();
    assert_eq!(written, ["note.md", "plain.docx", "rapport.md", "word.md"]);
}

#[test]
fn a_web_page_follows_the_output_rules() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let input = home.write(
        "rapport.md",
        "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n",
    );
    let page = request(input.clone(), &[Format::Html]);
    let converted = convert(&store, &page).unwrap().value;
    let html = home.work().join("rapport.html");
    assert_eq!(converted.output, html);
    assert_eq!(converted.html.as_ref(), Some(&html));
    assert_eq!(
        (converted.profile.as_str(), converted.lang.as_str()),
        ("acme", "fr")
    );
    let text = std::fs::read_to_string(&html).unwrap();
    assert!(text.contains("<h1 class=\"title\">Bilan</h1>"), "{text}");
    assert!(text.contains("<html lang=\"fr\">"));

    // An existing page: refused before anything is written, replaced, or kept beside.
    assert!(matches!(
        convert(&store, &page),
        Err(Error::OutputExists(_))
    ));
    let keep_both = ConvertRequest {
        on_existing: formwork_ops::OnExisting::KeepBoth,
        ..page.clone()
    };
    let second = convert(&store, &keep_both).unwrap().value;
    assert_eq!(second.html, Some(home.work().join("rapport_2.html")));
    let force = ConvertRequest {
        force: true,
        output: Some(home.work().join("page.htm")),
        ..page.clone()
    };
    assert_eq!(
        convert(&store, &force).unwrap().value.output,
        home.work().join("page.htm")
    );

    // A built-in theme names the page after the input; the result names the theme.
    let built_in = ConvertRequest {
        theme: Some("paper".parse().unwrap()),
        ..request(home.write("note.md", "# Note\n\nTexte.\n"), &[Format::Html])
    };
    let converted = convert(&store, &built_in).unwrap().value;
    assert_eq!(converted.html, Some(home.work().join("note.html")));
    assert_eq!(
        (converted.profile.as_str(), converted.theme.as_deref()),
        ("", Some("paper"))
    );
    // Without the CLI that compiles it, the theme PDF fails beside the written page (D18).
    let both = request(
        home.write("both.md", "Texte.\n"),
        &[Format::Pdf, Format::Html],
    );
    let both = ConvertRequest {
        profile: Some("acme".into()),
        ..both
    };
    let partial = convert(&store, &both).unwrap().value;
    assert_eq!(partial.pdf_error.unwrap().text.key(), "pdf.failed");
    assert_eq!(partial.output, home.work().join("both.html"));
    assert!(home.work().join("both.html").is_file());
}

/// A theme profile's form lists its fields, which have no target, and their values reach
/// the web page (WP-56 §1); a Word profile's form keeps only the fields with a target.
#[test]
fn a_theme_profile_form_lists_its_fields_and_their_values_reach_the_page() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let input = home.write("rapport.md", "---\nprofile: acme\n---\nTexte.\n");
    let form = formwork_ops::form(&store, &input, None, None).unwrap();
    let keys: Vec<_> = form
        .fields
        .iter()
        .map(|f| (f.key.as_str(), f.word))
        .collect();
    assert_eq!(
        keys,
        [
            ("title", false),
            ("subtitle", false),
            ("author", false),
            ("date", false),
            ("version", false),
            ("status", false)
        ]
    );
    let page = ConvertRequest {
        values: [("title".to_owned(), "Bilan Orbis".to_owned())].into(),
        write_back: false,
        ..request(input, &[Format::Html])
    };
    let converted = convert(&store, &page).unwrap().value;
    let html = std::fs::read_to_string(converted.html.unwrap()).unwrap();
    assert!(
        html.contains("<h1 class=\"title\">Bilan Orbis</h1>"),
        "{html:.400}"
    );

    let word = home.write("note.md", "---\nprofile: corp\n---\nBody\n");
    let form = formwork_ops::form(&store, &word, None, None).unwrap();
    assert!(form.fields.iter().all(|field| field.word));
}

#[test]
fn smp_19_is_one_warning_for_a_pdf_and_a_web_page() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    add_theme_variant(&store, "acme", "pl", None).unwrap();
    let input = home.write(
        "pl.md",
        "---\nprofile: acme\nlang: pl\n---\n# Tytul\n\n> [!NOTE]\n> Tekst.[^1]\n\n[^1]: Przypis.\n",
    );
    let both = request(input, &[Format::Pdf, Format::Html]);
    let warnings = convert(&store, &both).unwrap().warnings;
    let smp_19: Vec<_> = warnings.iter().filter(|w| w.id == "SMP-19").collect();
    assert_eq!(smp_19.len(), 1, "{warnings:?}");
    // The PDF's footer shows "Page" and "of"; only the page shows the alert as well.
    let message = &smp_19[0].message;
    assert!(
        message.contains("Note") && message.contains("Page"),
        "{message}"
    );
}

/// A DOCX, a PDF and a web page parse the document once: each output and each warning is
/// the one its format alone gives, and the English words of the PDF and the page are one
/// SMP-19.
#[test]
fn a_multi_format_conversion_gives_what_each_format_gives_alone() {
    let home = Home::new();
    let store = home.store();
    set_theme(&store, CORP, Some("report".parse().unwrap()), None).unwrap();
    add_variant(&store, CORP, "pl", None, None).unwrap();
    let input = home.write(
        "pl.md",
        "---\nprofile: corp\nlang: pl\n---\n# Tytul\n\nTekst $x^2$.\n\n> [!NOTE]\n> Tekst.[^1]\n\n[^1]: Przypis.\n\n<!-- uwaga -->\n",
    );
    let into = |folder: &str, to: &[Format], name: &str| ConvertRequest {
        output: Some(home.work().join(folder).join(name)),
        pdf_engine: Some(formwork_ops::PdfEngine::Theme),
        ..request(input.clone(), to)
    };
    let three = [Format::Docx, Format::Pdf, Format::Html];
    let all = convert(&store, &into("all", &three, "pl.docx")).unwrap();
    let docx = convert(&store, &into("docx", &[Format::Docx], "pl.docx")).unwrap();
    let html = convert(&store, &into("html", &[Format::Html], "pl.html")).unwrap();

    // Without the CLI the PDF fails beside the written outputs (D18).
    assert!(all.value.pdf_error.is_some());
    assert_eq!(
        common::docx_text(&all.value.output),
        common::docx_text(&docx.value.output)
    );
    let page = |converted: &formwork_ops::Converted| {
        std::fs::read_to_string(converted.html.as_ref().unwrap()).unwrap()
    };
    assert_eq!(page(&all.value), page(&html.value));
    let warnings = &all.warnings;
    for alone in docx.warnings.iter().chain(&html.warnings) {
        assert!(
            alone.id == "SMP-19" || warnings.contains(alone),
            "{alone:?} missing from {warnings:?}"
        );
    }
    let smp_19: Vec<_> = warnings.iter().filter(|w| w.id == "SMP-19").collect();
    assert_eq!(smp_19.len(), 1, "{warnings:?}");
    let message = &smp_19[0].message;
    assert!(
        message.contains("Note") && message.contains("Page"),
        "{message}"
    );
    let unique: std::collections::BTreeSet<_> = warnings.iter().map(|w| &w.message).collect();
    assert_eq!(unique.len(), warnings.len(), "{warnings:?}");
}

/// A document output that fails stops the theme PDF compiling beside it: the error comes
/// at once and the helper is killed.
#[cfg(unix)]
#[test]
fn a_failed_document_stops_the_theme_pdf_compiling_beside_it() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let home = Home::new();
    let store = home.store();
    set_theme(&store, CORP, Some("report".parse().unwrap()), None).unwrap();
    let started = home.root().join("helper.pid");
    let cli = home.root().join("formwork");
    let helper = format!(
        "#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n",
        started.display()
    );
    std::fs::write(&cli, helper).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let input = home.write("plan.md", "---\nprofile: corp\ntitle: Plan\n---\nText.\n");
    // The DOCX cannot be written over a folder.
    let output = home.work().join("plan.docx");
    std::fs::create_dir_all(&output).unwrap();
    let both = ConvertRequest {
        output: Some(output),
        pdf_engine: Some(formwork_ops::PdfEngine::Theme),
        force: true,
        diagram_cli: Some(cli),
        ..request(input, &[Format::Docx, Format::Pdf])
    };

    let begun = Instant::now();
    assert!(convert(&store, &both).is_err());
    assert!(begun.elapsed() < Duration::from_secs(10));
    let pid = std::fs::read_to_string(&started).unwrap_or_default();
    while !pid.trim().is_empty() && running(pid.trim()) {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "the helper was not killed"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
