//! `convert` to PDF on real files (SPEC §11, §12). Tests that export name LibreOffice and
//! skip without it; the others fail without any engine: a theme PDF without the `formwork`
//! CLI that compiles it, or an output that already exists.

use crate::common;

use std::fs;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::Command;

use common::{
    CORP, Home, bound_title_profile, bound_title_template, default_profile, libreoffice_available,
    plain_docx, reviewed_docx, template,
};
use formwork_core::FamilyPackage;
use formwork_core::theme::{ThemePdf, VariantTheme};
use formwork_ops::{
    ConvertRequest, Converted, Error, Format, OnExisting, Output, PdfEngine, PdfError, Theme,
    convert, export_pdf, output_paths,
};

const SPEC: &str = "---\ntitle: Spec\nversion: \"1.09\"\nprofile: corp\n---\n\nBody\n";

/// A request for `input` with `to`, naming LibreOffice.
fn request(input: &Path, to: &[Format]) -> ConvertRequest {
    ConvertRequest {
        input: input.to_path_buf(),
        to: to.to_vec(),
        pdf_engine: Some(PdfEngine::Libreoffice),
        allow_missing: true,
        ..ConvertRequest::default()
    }
}

/// The names of the files in the work folder, sorted.
fn files(home: &Home) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(home.work())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn is_pdf(path: &Path) -> bool {
    fs::read(path).is_ok_and(|bytes| bytes.starts_with(b"%PDF"))
}

/// Fails unless `result` is the failure of a theme PDF without the CLI that compiles it.
fn no_theme_helper(result: Result<Output<Converted>, Error>) {
    assert!(
        matches!(&result, Err(Error::Pdf(text)) if text.key() == "pdf.failed"),
        "expected the theme PDF to fail without its helper, got {result:?}"
    );
}

/// An installed profile `id`: the default profile with a theme part. With `pdf_default`,
/// its language makes its PDF from the theme by default.
pub(crate) fn install_themed_profile(home: &Home, id: &str, pdf_default: bool) {
    let mut profile = default_profile();
    profile.id = id.into();
    let mut package = common::package(profile);
    package.family.theme = Some(Theme::default());
    if pdf_default {
        package.family.variants["en"].theme = Some(VariantTheme {
            pdf: Some(ThemePdf::Default),
            ..VariantTheme::default()
        });
    }
    home.store().save(&package).unwrap();
}

/// A Markdown file of the profile `themed` that asks for a theme PDF.
const THEME_DOCUMENT: &str = "---
profile: themed
formwork:
  pdf: theme
---
Body
";

#[test]
fn markdown_gives_only_the_pdf_when_only_a_pdf_is_asked_for() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let store = home.store();
    let asked = request(&input, &[Format::Pdf]);

    let pdf = home.work().join("Spec-V1.09.pdf");
    assert_eq!(
        output_paths(&store, &asked).unwrap(),
        std::slice::from_ref(&pdf)
    );
    let out = convert(&store, &asked).unwrap();
    assert_eq!(out.value.output, pdf);
    assert_eq!(out.value.pdf, Some(pdf.clone()));
    assert_eq!(out.value.pdf_engine.as_deref(), Some("libreoffice"));
    assert!(is_pdf(&pdf));
    // The DOCX stayed in a temporary folder, which is gone.
    assert_eq!(files(&home), ["Spec-V1.09.pdf", "spec.md"]);

    match convert(&store, &asked) {
        Err(Error::OutputExists(existing)) => assert_eq!(existing, pdf),
        other => panic!("expected OutputExists, got {other:?}"),
    }
    let mut forced = asked;
    forced.force = true;
    convert(&store, &forced).unwrap();
}

#[test]
fn markdown_gives_the_docx_and_the_pdf_with_the_same_name() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let store = home.store();

    let both = request(&input, &[Format::Docx, Format::Pdf]);
    let out = convert(&store, &both).unwrap();
    assert_eq!(out.value.output, home.work().join("Spec-V1.09.docx"));
    assert_eq!(out.value.pdf, Some(home.work().join("Spec-V1.09.pdf")));
    assert_eq!(
        files(&home),
        ["Spec-V1.09.docx", "Spec-V1.09.pdf", "spec.md"]
    );

    // `-o` names the DOCX; the PDF takes its name.
    let mut named = request(&input, &[Format::Pdf, Format::Docx]);
    named.output = Some(home.work().join("out/report.docx"));
    let out = convert(&store, &named).unwrap();
    assert_eq!(out.value.output, home.work().join("out/report.docx"));
    assert_eq!(out.value.pdf, Some(home.work().join("out/report.pdf")));
    assert!(is_pdf(&home.work().join("out/report.pdf")));

    // `-o` names the PDF when it is the only output.
    let mut only = request(&input, &[Format::Pdf]);
    only.output = Some(home.work().join("out/only.pdf"));
    let out = convert(&store, &only).unwrap();
    assert_eq!(out.value.output, home.work().join("out/only.pdf"));
    assert_eq!(out.value.pdf, Some(out.value.output.clone()));
}

#[test]
fn word_files_give_markdown_the_pdf_or_both() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    let input = home.write("report.docx", plain_docx());
    let store = home.store();

    let pdf_only = convert(&store, &request(&input, &[Format::Pdf])).unwrap();
    assert_eq!(pdf_only.value.output, home.work().join("report.pdf"));
    assert_eq!(pdf_only.value.pdf_engine.as_deref(), Some("libreoffice"));
    assert_eq!(files(&home), ["report.docx", "report.pdf"]);

    let mut both = request(&input, &[Format::Md, Format::Pdf]);
    both.output = Some(home.work().join("back.md"));
    let out = convert(&store, &both).unwrap();
    assert_eq!(out.value.output, home.work().join("back.md"));
    assert_eq!(out.value.pdf, Some(home.work().join("back.pdf")));
    assert!(is_pdf(&home.work().join("back.pdf")));
    assert!(
        fs::read_to_string(home.work().join("back.md"))
            .unwrap()
            .contains("Plain text.")
    );
}

/// TPL-39: LibreOffice cannot open a DOCX whose SharePoint properties part an ONLYOFFICE
/// save broke; the PDF comes from a repaired copy, and the input stays as it is.
#[test]
fn tpl_39_a_broken_sharepoint_part_is_repaired_in_the_copy_a_pdf_engine_gets() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    let broken = common::with_broken_properties(plain_docx());
    let input = home.write("broken.docx", &broken);
    let out = convert(&home.store(), &request(&input, &[Format::Pdf])).unwrap();
    assert!(is_pdf(&home.work().join("broken.pdf")));
    let ids: Vec<&str> = out.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TPL-39"]);
    assert_eq!(fs::read(&input).unwrap(), broken);
}

#[test]
fn every_output_is_checked_before_anything_is_written() {
    let home = Home::new();
    let store = home.store();
    let input = home.write("spec.md", SPEC);
    let pdf = home.write("Spec-V1.09.pdf", "old");
    let both = request(&input, &[Format::Docx, Format::Pdf]);
    match convert(&store, &both) {
        Err(Error::OutputExists(existing)) => assert_eq!(existing, pdf),
        other => panic!("expected OutputExists, got {other:?}"),
    }
    assert_eq!(files(&home), ["Spec-V1.09.pdf", "spec.md"]);

    // The review file counts too.
    let docx = home.write("report.docx", reviewed_docx());
    let review = home.write("report.review.md", "old");
    match convert(&store, &request(&docx, &[Format::Md, Format::Pdf])) {
        Err(Error::OutputExists(existing)) => assert_eq!(existing, review),
        other => panic!("expected OutputExists, got {other:?}"),
    }
    assert!(!home.work().join("report.md").exists());
    assert!(!home.work().join("report.pdf").exists());
}

#[test]
fn a_format_equal_to_the_input_type_fails_even_next_to_pdf() {
    let home = Home::new();
    let markdown = home.write("a.md", "Body\n");
    let docx = home.write("a.docx", template());
    for (input, to) in [(&markdown, Format::Md), (&docx, Format::Docx)] {
        let result = convert(&home.store(), &request(input, &[Format::Pdf, to]));
        assert!(matches!(result, Err(Error::Usage(_))), "{result:?}");
    }
}

/// The PDF error of a partial result whose PDF was refused with the catalog key `key`.
fn refused<'a>(out: &'a Output<Converted>, key: &str) -> &'a PdfError {
    let error = out.value.pdf_error.as_ref().expect("a PDF error");
    assert_eq!(error.text.key(), key);
    assert_eq!(out.value.pdf, None);
    // The engine asked for stays, so that a retry keeps the same source.
    assert!(out.value.pdf_engine.is_some());
    error
}

/// A failure that a DOCX gives when asked for a theme PDF.
fn theme_from_docx(result: Result<Output<Converted>, Error>) {
    assert!(
        matches!(&result, Err(Error::Usage(text)) if text.key() == "usage.theme-from-docx"),
        "{result:?}"
    );
}

#[test]
fn a_failed_pdf_keeps_the_document_and_reports_the_error() {
    let home = Home::new();
    install_themed_profile(&home, "themed", false);
    let store = home.store();
    let input = home.write("doc.md", THEME_DOCUMENT);
    // The theme PDF fails without the CLI that compiles it: the DOCX stays.
    let mut asked = request(&input, &[Format::Docx, Format::Pdf]);
    asked.pdf_engine = None;
    let out = convert(&store, &asked).unwrap();
    let error = refused(&out, "pdf.failed");
    assert!(error.message.contains("Typst"), "{}", error.message);
    assert_eq!(out.value.pdf, None);
    assert_eq!(files(&home), ["doc.docx", "doc.md"]);

    // From Word: the Markdown is written; the DOCX's front matter asks for the theme PDF,
    // which a DOCX never gives, nor silently one from another engine.
    let mut back = request(&home.work().join("doc.docx"), &[Format::Md, Format::Pdf]);
    back.pdf_engine = None;
    back.output = Some(home.work().join("back.md"));
    let out = convert(&store, &back).unwrap();
    let error = refused(&out, "usage.theme-from-docx");
    assert!(
        error.message.contains("Markdown first"),
        "{}",
        error.message
    );
    assert_eq!(out.value.output, home.work().join("back.md"));
    assert_eq!(files(&home), ["back.md", "doc.docx", "doc.md"]);
    let json = serde_json::to_value(&out.value).unwrap();
    let error = &json["pdf_error"];
    assert_eq!(error["key"], "usage.theme-from-docx");
    for field in ["args", "message", "detail"] {
        assert!(!error[field].is_null(), "{field}: {json}");
    }
}

#[test]
fn a_failed_pdf_only_conversion_leaves_nothing() {
    let home = Home::new();
    install_themed_profile(&home, "themed", false);
    let store = home.store();
    let input = home.write("doc.md", THEME_DOCUMENT);
    let mut asked = request(&input, &[Format::Pdf]);
    asked.pdf_engine = None;
    no_theme_helper(convert(&store, &asked));
    assert_eq!(files(&home), ["doc.md"]);
    // Nor a folder made to hold the PDF's name.
    asked.output = Some(home.work().join("out/sub/doc.pdf"));
    no_theme_helper(convert(&store, &asked));
    assert_eq!(files(&home), ["doc.md"]);
}

#[test]
fn export_pdf_retries_the_pdf_of_an_existing_docx() {
    let home = Home::new();
    install_themed_profile(&home, "themed", false);
    let store = home.store();
    let input = home.write("doc.md", THEME_DOCUMENT);
    let mut asked = request(&input, &[Format::Docx]);
    asked.pdf_engine = None;
    convert(&store, &asked).unwrap();
    let docx = home.work().join("doc.docx");

    // The engine the DOCX records is the theme: refused; nothing is written.
    theme_from_docx(export_pdf(&store, &docx, None, OnExisting::Fail));
    assert_eq!(files(&home), ["doc.docx", "doc.md"]);
    // Only a DOCX can be exported this way.
    assert!(matches!(
        export_pdf(&store, &input, None, OnExisting::Fail),
        Err(Error::Unsupported(_))
    ));

    if !libreoffice_available() {
        return;
    }
    let libreoffice = Some(PdfEngine::Libreoffice);
    let out = export_pdf(&store, &docx, libreoffice, OnExisting::Fail).unwrap();
    assert_eq!(out.value.pdf, Some(home.work().join("doc.pdf")));
    assert_eq!(out.value.pdf_engine.as_deref(), Some("libreoffice"));
    assert!(is_pdf(&home.work().join("doc.pdf")));
    match export_pdf(&store, &docx, libreoffice, OnExisting::Fail) {
        Err(Error::OutputExists(existing)) => assert_eq!(existing, home.work().join("doc.pdf")),
        other => panic!("expected OutputExists, got {other:?}"),
    }
    let out = export_pdf(&store, &docx, libreoffice, OnExisting::KeepBoth).unwrap();
    assert_eq!(out.value.pdf, Some(home.work().join("doc_2.pdf")));
    assert!(is_pdf(&home.work().join("doc_2.pdf")));
}

/// The result of a request that names LibreOffice over a theme setting: it exports with
/// LibreOffice, or fails because LibreOffice is missing, never with the theme.
fn libreoffice_or_missing(result: Result<Output<Converted>, Error>) {
    if formwork_pdf::available().contains(&formwork_pdf::Engine::LibreOffice) {
        assert_eq!(
            result.unwrap().value.pdf_engine.as_deref(),
            Some("libreoffice")
        );
    } else {
        assert!(matches!(result, Err(Error::Pdf(_))), "{result:?}");
    }
}

#[test]
fn the_engine_comes_from_the_request_then_the_document_then_the_profile() {
    let home = Home::new();
    install_themed_profile(&home, "themed", false);
    install_themed_profile(&home, "theme-default", true);
    let store = home.store();
    let theme_profile = "---\nprofile: theme-default\n---\nBody\n";
    let libreoffice_document =
        "---\nprofile: theme-default\nformwork:\n  pdf_engine: libreoffice\n---\nBody\n";
    let no_request = |input: &Path| ConvertRequest {
        pdf_engine: None,
        ..request(input, &[Format::Pdf])
    };

    // The document's option, then the variant's theme default.
    let input = home.write("document.md", THEME_DOCUMENT);
    no_theme_helper(convert(&store, &no_request(&input)));
    let input = home.write("profile.md", theme_profile);
    no_theme_helper(convert(&store, &no_request(&input)));

    // The request beats the document; the document beats the profile.
    let input = home.write("document.md", THEME_DOCUMENT);
    libreoffice_or_missing(convert(&store, &request(&input, &[Format::Pdf])));
    let input = home.write("both.md", libreoffice_document);
    libreoffice_or_missing(convert(&store, &no_request(&input)));

    // The same order for a DOCX that embeds its front matter.
    let docx = ConvertRequest {
        pdf_engine: None,
        ..request(&home.write("embedded.md", THEME_DOCUMENT), &[Format::Docx])
    };
    convert(&store, &docx).unwrap();
    let embedded = home.work().join("embedded.docx");
    theme_from_docx(convert(&store, &no_request(&embedded)));
    let named = ConvertRequest {
        force: true,
        ..request(&embedded, &[Format::Pdf])
    };
    libreoffice_or_missing(convert(&store, &named));
}

#[test]
fn a_named_engine_that_is_not_installed_is_an_error() {
    if formwork_pdf::available().contains(&formwork_pdf::Engine::Word) {
        eprintln!("skipped: Word is installed");
        return;
    }
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let mut asked = request(&input, &[Format::Pdf]);
    asked.pdf_engine = Some(PdfEngine::Word);
    let error = convert(&home.store(), &asked).unwrap_err();
    assert!(matches!(error, Error::Pdf(_)), "{error:?}");
    assert_eq!(files(&home), ["spec.md"]);

    // Next to a DOCX, the DOCX stays and the result names the missing engine.
    asked.to = vec![Format::Docx, Format::Pdf];
    let out = convert(&home.store(), &asked).unwrap();
    let error = out.value.pdf_error.expect("a PDF error");
    assert_eq!(error.text.key(), "pdf.not-found");
    assert_eq!(files(&home), ["Spec-V1.09.docx", "spec.md"]);
}

#[test]
fn a_result_without_a_pdf_has_no_pdf_fields() {
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let out = convert(&home.store(), &request(&input, &[])).unwrap();
    let json = serde_json::to_value(&out.value).unwrap();
    // Compared as a set: key order depends on serde_json's `preserve_order` feature.
    let keys: std::collections::BTreeSet<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let expected = [
        "images",
        "input_updated",
        "lang",
        "output",
        "profile",
        "review",
    ];
    assert_eq!(keys, expected.into_iter().collect());
    assert_eq!(out.value.profile, CORP);
}

#[test]
fn output_names_the_document_else_the_pdf_and_must_match_its_extension() {
    let home = Home::new();
    let store = home.store();
    let markdown = home.write("spec.md", SPEC);
    let word = home.write("report.docx", plain_docx());
    // Each of these would write the document and then overwrite it with the PDF, or write
    // a PDF under a name that is not one: they fail before anything is written.
    for (input, to, output) in [
        (&markdown, vec![Format::Docx, Format::Pdf], "x.pdf"),
        (&markdown, vec![Format::Docx, Format::Pdf], "x.md"),
        (&markdown, vec![Format::Pdf], "z.docx"),
        (&word, vec![Format::Md, Format::Pdf], "y.pdf"),
        (&word, vec![Format::Md, Format::Pdf], "y.docx"),
        (&word, vec![Format::Pdf], "z.md"),
    ] {
        let mut asked = request(input, &to);
        asked.output = Some(home.work().join(output));
        let result = convert(&store, &asked);
        assert!(
            matches!(result, Err(Error::Usage(_))),
            "{output}: {result:?}"
        );
        assert!(
            matches!(output_paths(&store, &asked), Err(Error::Usage(_))),
            "{output}"
        );
    }
    assert_eq!(files(&home), ["report.docx", "spec.md"]);
}

/// TPL-38: ONLYOFFICE ignores data bindings, so the PDF of a Markdown conversion goes
/// through the same copy as a DOCX's, where the header copy that Formwork's fill leaves
/// untouched shows the title too, and Formwork's own fill gives no warning. Opt-in with
/// `FORMWORK_TEST_ONLYOFFICE=1`; needs Poppler's `pdftotext`.
#[test]
fn tpl_38_a_markdown_pdf_from_onlyoffice_shows_the_bound_header_copy() {
    if !onlyoffice_and_pdftotext() {
        return;
    }
    let home = Home::new();
    let store = home.store();
    let package = FamilyPackage::single(bound_title_profile(), "en".into(), bound_title_template());
    store.save(&package).unwrap();
    let input = home.write(
        "doc.md",
        "---\nprofile: bound\ntitle: Real title\n---\n\nBody\n",
    );
    let mut asked = request(&input, &[Format::Pdf]);
    asked.pdf_engine = Some(PdfEngine::Onlyoffice);
    let out = convert(&store, &asked).unwrap();
    assert_eq!(out.value.pdf_engine.as_deref(), Some("onlyoffice"));
    let ids: Vec<&str> = out.warnings.iter().map(|w| w.id).collect();
    assert!(!ids.contains(&"TPL-38"), "{ids:?}");
    let text = pdf_text(&home.work().join("doc.pdf"));
    assert!(!text.contains("Sample title"), "{text}");
    assert_eq!(text.matches("Real title").count(), 2, "{text}");
}

/// FLD-04: `x2t` computes no field, so a DOCX edited elsewhere whose header stores a stale
/// `IF` result goes to ONLYOFFICE through a copy with the result Formwork works out; the
/// input stays as it is. Opt-in as above.
#[test]
fn fld_04_an_onlyoffice_pdf_of_a_docx_shows_the_field_results_formwork_works_out() {
    if !onlyoffice_and_pdftotext() {
        return;
    }
    let home = Home::new();
    let docx = common::stale_field_docx();
    let input = home.write("edited.docx", &docx);
    let mut asked = request(&input, &[Format::Pdf]);
    asked.pdf_engine = Some(PdfEngine::Onlyoffice);
    let out = convert(&home.store(), &asked).unwrap();
    assert_eq!(out.value.pdf_engine.as_deref(), Some("onlyoffice"));
    let text = pdf_text(&home.work().join("edited.pdf"));
    assert!(
        text.contains("Right label") && !text.contains("Stale label"),
        "{text}"
    );
    assert_eq!(fs::read(&input).unwrap(), docx);
}

/// A stand-in for the `formwork` CLI that runs `script` each time a conversion asks it for
/// a diagram or a theme PDF, then fails: another program acting while the conversion runs.
#[cfg(unix)]
fn meddling_cli(home: &Home, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let cli = home.root().join("meddling-formwork");
    fs::write(
        &cli,
        format!("#!/bin/sh\ncat >/dev/null\n{script}\nexit 1\n"),
    )
    .unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
    cli
}

#[cfg(unix)]
#[test]
fn enc_06_a_source_changed_or_removed_during_the_pdf_is_not_written_back() {
    let home = Home::new();
    install_themed_profile(&home, "themed", false);
    let source = "---\nprofile: themed\n---\nBody\n";
    let input = home.work().join("doc.md");
    for (script, left) in [
        (
            format!("printf edited > '{}'", input.display()),
            Some("edited"),
        ),
        (format!("rm '{}'", input.display()), None),
    ] {
        home.write("doc.md", source);
        let mut asked = request(&input, &[Format::Docx, Format::Pdf]);
        asked.pdf_engine = Some(PdfEngine::Theme);
        asked.diagram_cli = Some(meddling_cli(&home, &script));
        asked.write_back = true;
        asked.values.insert("client".into(), "ACME".into());
        asked.on_existing = OnExisting::Replace;

        let out = convert(&home.store(), &asked).unwrap();
        assert!(!out.value.input_updated);
        assert!(out.value.pdf_error.is_some());
        assert!(out.value.output.exists());
        assert!(out.warnings.iter().any(|w| w.id == "ENC-06"));
        assert_eq!(fs::read_to_string(&input).ok().as_deref(), left);
    }
}

#[cfg(unix)]
fn diagram_input(home: &Home) -> PathBuf {
    install_themed_profile(home, "themed", false);
    home.write(
        "doc.md",
        "---\nprofile: themed\n---\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    )
}

#[cfg(unix)]
#[test]
fn keep_both_never_goes_back_to_an_earlier_suffix() {
    let home = Home::new();
    let input = diagram_input(&home);
    let first = home.write("doc.out", "mine");
    let earlier = home.write("doc_2.out", "old");
    let taken = home.work().join("doc_3.out");
    let script = format!(
        "rm '{}' '{}' '{}'; printf theirs > '{}'",
        input.display(),
        first.display(),
        earlier.display(),
        taken.display()
    );
    let mut asked = request(&input, &[Format::Docx]);
    asked.output = Some(first.clone());
    asked.diagram_cli = Some(meddling_cli(&home, &script));
    asked.on_existing = OnExisting::KeepBoth;
    asked.write_back = true;
    asked.values.insert("client".into(), "ACME".into());

    let store = home.store();
    assert_eq!(
        output_paths(&store, &asked).unwrap(),
        std::slice::from_ref(&taken)
    );
    let out = convert(&store, &asked).unwrap();
    assert_eq!(out.value.output, home.work().join("doc_4.out"));
    assert!(!out.value.input_updated);
    assert!(out.warnings.iter().any(|w| w.id == "ENC-06"));
    assert_eq!(fs::read(taken).unwrap(), b"theirs");
    assert_eq!(files(&home), ["doc_3.out", "doc_4.out"]);
}

#[cfg(unix)]
#[test]
fn a_name_taken_while_converting_is_never_overwritten() {
    let home = Home::new();
    let input = diagram_input(&home);
    let store = home.store();
    let taken = home.work().join("doc.pdf");
    // The diagram is drawn after the names were found free and before anything is written.
    let script = format!(
        "[ \"$1\" = render-theme ] || printf theirs > '{}'",
        taken.display()
    );
    let mut asked = request(&input, &[Format::Docx, Format::Pdf]);
    asked.pdf_engine = Some(PdfEngine::Theme);
    asked.diagram_cli = Some(meddling_cli(&home, &script));

    match convert(&store, &asked) {
        Err(Error::OutputExists(path)) => assert_eq!(path, taken),
        other => panic!("expected OutputExists, got {other:?}"),
    }
    assert_eq!(fs::read(&taken).unwrap(), b"theirs");
    assert_eq!(files(&home), ["doc.md", "doc.pdf"]);

    fs::remove_file(&taken).unwrap();
    asked.on_existing = OnExisting::KeepBoth;
    let out = convert(&store, &asked).unwrap();
    // Both formats move to the same suffix; the failed PDF gives its name back.
    assert_eq!(out.value.output, home.work().join("doc_2.docx"));
    assert!(out.value.pdf_error.is_some());
    assert_eq!(fs::read(&taken).unwrap(), b"theirs");
    assert_eq!(files(&home), ["doc.md", "doc.pdf", "doc_2.docx"]);
}

/// Whether the ONLYOFFICE tests run here: `FORMWORK_TEST_ONLYOFFICE=1` and Poppler's
/// `pdftotext`. Says how to run them when they do not.
fn onlyoffice_and_pdftotext() -> bool {
    let has_pdftotext = Command::new("pdftotext").arg("-v").output().is_ok();
    if std::env::var_os("FORMWORK_TEST_ONLYOFFICE").is_none_or(|v| v != "1") || !has_pdftotext {
        eprintln!("skipped: set FORMWORK_TEST_ONLYOFFICE=1 and install pdftotext");
        return false;
    }
    true
}

/// The text of the PDF `pdf`, as `pdftotext` reads it.
fn pdf_text(pdf: &Path) -> String {
    let text = Command::new("pdftotext")
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap()
        .stdout;
    String::from_utf8(text).unwrap()
}

/// The parts of the DOCX `bytes`, by name.
fn parts(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|n| {
            let mut entry = archive.by_index(n).unwrap();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            (entry.name().unwrap().into_owned(), data)
        })
        .collect()
}

/// The copy an engine gets is made in one open and save: the same parts and warnings as
/// the repair copy (TPL-39) handed to the engine's own copy (FLD-04), and none when
/// nothing changes.
#[test]
fn the_copy_a_pdf_engine_gets_is_made_in_one_pass() {
    use formwork_docx::PdfCopy;

    type Change = fn(&mut PdfCopy) -> Result<Vec<formwork_core::Warning>, Error>;
    // The copy made in two passes: the repair copy, saved, then opened again for the engine.
    let two_passes = |docx: &[u8], change: Change| {
        let repaired = PdfCopy::open(docx).unwrap();
        let repaired_bytes = repaired
            .value
            .into_copy()
            .unwrap()
            .expect("the part is repaired");
        let mut copy = PdfCopy::open(&repaired_bytes).unwrap().value;
        let warnings = change(&mut copy).unwrap();
        let bytes = copy.into_copy().unwrap().unwrap_or(repaired_bytes);
        (bytes, warnings, repaired.warnings)
    };
    let broken = common::with_broken_properties(common::stale_field_docx());
    let engines: [Change; 2] = [PdfCopy::for_onlyoffice, PdfCopy::for_libreoffice];
    for one_pass in engines {
        let (expected, engine_warnings, repair_warnings) = two_passes(&broken, one_pass);

        let opened = PdfCopy::open(&broken).unwrap();
        assert_eq!(opened.warnings, repair_warnings);
        let mut copy = opened.value;
        assert_eq!(one_pass(&mut copy).unwrap(), engine_warnings);
        assert_eq!(parts(&copy.into_copy().unwrap().unwrap()), parts(&expected));
    }
    // A DOCX Formwork made needs no copy for LibreOffice.
    let mut clean = PdfCopy::open(&plain_docx()).unwrap().value;
    clean.for_libreoffice().unwrap();
    assert_eq!(clean.into_copy().unwrap(), None);
}
