//! `check_file` and `check_markdown`: the pitfalls of a source, which they never change.

use formwork_core::FamilyPackage;
use formwork_ops::{Cancel, ConvertRequest, Error, check_file, convert};

use crate::common::{self, Home, template};

#[test]
fn check_file_reports_pitfalls_and_missing_files() {
    let home = Home::new();
    let input = home.write("doc.md", "\n---\ntitle: A\n---\nBody\n");
    let ids: Vec<_> = check_file(&home.store(), &input, None, &Cancel::default())
        .unwrap()
        .iter()
        .map(|w| w.id)
        .collect();
    assert_eq!(ids, ["FMT-03"]);

    let missing = home.work().join("missing.md");
    match check_file(&home.store(), &missing, None, &Cancel::default()) {
        Err(Error::Io(e)) => assert!(e.to_string().contains("missing.md"), "{e}"),
        other => panic!("expected an I/O error, got {other:?}"),
    }
}

#[test]
fn check_markdown_lints_text_like_check_file() {
    let home = Home::new();
    let ids: Vec<_> = formwork_ops::check_markdown(
        &home.store(),
        "\n---\ntitle: A\n---\nBody\n",
        None,
        &Cancel::default(),
    )
    .unwrap()
    .iter()
    .map(|w| w.id)
    .collect();
    assert_eq!(ids, ["FMT-03"]);
}

/// IMG-01: Markdown text has no folder, so its local images give no warning, while its
/// remote ones do (IMG-08). A file's local images are checked, each one, a repeated
/// warning included.
#[test]
fn img_01_check_markdown_skips_local_images_and_check_file_checks_each() {
    let home = Home::new();
    let not_image = home.write("notes.txt", "text");
    let markdown = format!(
        "Body ![m](missing.png) ![m](missing.png) ![n]({}) ![r](https://example.com/r.png)\n",
        // Forward slashes: a backslash in a Windows path would escape its next character.
        not_image.display().to_string().replace('\\', "/")
    );
    let ids = |warnings: Vec<formwork_core::Warning>| -> Vec<&'static str> {
        warnings
            .iter()
            .map(|w| w.id)
            .filter(|id| *id != "TPL-15")
            .collect()
    };
    let text =
        formwork_ops::check_markdown(&home.store(), &markdown, None, &Cancel::default()).unwrap();
    assert_eq!(ids(text), ["IMG-08"]);
    let file = home.write("doc.md", &markdown);
    let file = check_file(&home.store(), &file, None, &Cancel::default()).unwrap();
    assert_eq!(ids(file), ["IMG-01", "IMG-01", "IMG-04", "IMG-08"]);
}

/// MER-02: once cancelled, a check or a conversion whose diagrams were not drawn fails: it
/// neither reports nor writes them as code. Without a diagram, the document is made.
#[test]
fn mer_02_a_cancel_fails_a_check_and_a_conversion_with_diagrams() {
    let home = Home::new();
    let cancel = Cancel::default();
    cancel.cancel();
    let run = |markdown: &str| {
        let input = home.write("doc.md", markdown);
        let checked = check_file(&home.store(), &input, None, &cancel).map(drop);
        let request = ConvertRequest {
            input,
            cancel: cancel.clone(),
            ..ConvertRequest::default()
        };
        [checked, convert(&home.store(), &request).map(drop)]
    };
    let docx = home.work().join("doc.docx");
    for result in run("```mermaid\nflowchart LR\n  A --> B\n```\n") {
        let error = result.expect_err("cancelled");
        assert!(Cancel::caused(&error), "{error}");
    }
    assert!(!docx.exists(), "a document without its diagrams");
    for result in run("Body\n") {
        result.expect("no diagram");
    }
    assert!(docx.is_file());
}

/// The warnings `check` gives for `markdown`, as `ID@line`, but those of the test
/// template, which lacks heading styles (TPL-15).
fn checked(home: &Home, markdown: &str) -> Vec<String> {
    formwork_ops::check_markdown(&home.store(), markdown, None, &Cancel::default())
        .unwrap()
        .iter()
        .filter(|w| w.id != "TPL-15")
        .map(|w| match &w.location {
            Some(formwork_core::warning::Location::Line(line)) => format!("{}@{line}", w.id),
            _ => w.id.to_string(),
        })
        .collect()
}

/// MTH-01: `check` reads formulas as the conversion would, with the switch of the document,
/// else of its profile variant, so a formula written as text gives no MTH-02.
#[test]
fn mth_01_check_follows_the_math_switch_of_the_profile_and_the_document() {
    let home = Home::new();
    let mut profile = common::default_profile();
    profile.id = "plain".into();
    profile.options.math = Some(false);
    home.store()
        .save(&FamilyPackage::single(profile, "en".into(), template()))
        .unwrap();
    // Each tag of the span warns.
    let body = "\n$\\foo{x}$ and <span>b</span>\n";

    // On by default: the refused formula warns, at its line in the file.
    let on = checked(&home, &format!("---\ntitle: A\n---\n{body}"));
    assert_eq!(on, ["MTH-02@5", "HTM-01@5", "HTM-01@5"]);
    // Off by the profile: no MTH-02, and the other warnings keep their lines.
    let by_profile = checked(&home, &format!("\n---\nprofile: plain\n---\n{body}"));
    assert_eq!(by_profile, ["FMT-03@1", "HTM-01@6", "HTM-01@6"]);
    // Off by the front matter.
    let by_document = checked(
        &home,
        &format!("---\nformwork:\n  math: false\n---\n{body}"),
    );
    assert_eq!(by_document, ["HTM-01@6", "HTM-01@6"]);
    // The front matter wins over the profile.
    let back_on = checked(
        &home,
        &format!("---\nprofile: plain\nformwork: {{math: true}}\n---\n{body}"),
    );
    assert_eq!(back_on, ["MTH-02@6", "HTM-01@6", "HTM-01@6"]);
    // A profile that is not installed leaves the choice to the front matter.
    let unknown = checked(&home, &format!("---\nprofile: gone\n---\n{body}"));
    assert_eq!(unknown, ["MTH-02@5", "HTM-01@5", "HTM-01@5"]);
}
