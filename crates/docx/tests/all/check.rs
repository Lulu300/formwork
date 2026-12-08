//! `formwork check` on a whole document: front matter and body warnings together.

use crate::common;

use common::Sketch;
use formwork_core::warning::Location;
use formwork_docx::theme::{theme_input, theme_input_prepared};
use formwork_docx::{
    check, document_title, markdown_to_docx, markdown_to_docx_warnings, prepare_markdown,
    prepare_markdown_for_check,
};

/// Front matter warnings are kept, and body warnings point at file lines, not body lines.
#[test]
fn check_reports_front_matter_and_body_warnings_with_file_lines() {
    let markdown =
        "---\ntitle: Report\nformwork:\n  unknown_option: x\n---\nSee <span>the guide</span>.\n";

    let warnings = check(markdown, &Default::default(), &Sketch).expect("valid document");

    assert!(
        warnings.iter().any(|warning| warning.id == "FMT-05"),
        "missing the front matter warning: {warnings:?}"
    );
    let tag = warnings
        .iter()
        .find(|warning| warning.id == "HTM-01")
        .expect("an HTML tag that is not read is reported");
    assert_eq!(tag.location, Some(Location::Line(6)));
}

/// A prepared document reads as its Markdown: a check gets the DOCX warnings without the
/// DOCX, the theme outputs the same input, and a file name the same title (HDG-05).
#[test]
fn a_prepared_document_reads_as_its_markdown() {
    let package = common::default_package();
    let markdown = "---\nauthor: Ada\ntoc: true\n---\n# Orbis \"plan\"\n\nText -- with $x^2$ and a note.[^1]\n\n![gone](missing.png)\n\n```mermaid\ngraph TD; A-->B\n```\n\nSee <span>this</span>.\n\n[^1]: Note.\n";
    let base_dir = std::path::Path::new("/nonexistent");
    let prepared = prepare_markdown(markdown, &package).unwrap();
    let docx = markdown_to_docx(markdown, base_dir, &package, &[], true, None, &Sketch).unwrap();
    assert!(docx.warnings.len() > 1, "{:?}", docx.warnings);
    let warnings =
        markdown_to_docx_warnings(&prepared, base_dir, &package, &[], true, None, &Sketch);
    assert_eq!(warnings.unwrap(), docx.warnings);
    assert_eq!(
        theme_input_prepared(&prepared, &package, &[], true).unwrap(),
        theme_input(markdown, &package, &[], true).unwrap()
    );
    let title = document_title(markdown, &package.profile.options).unwrap();
    assert_eq!(prepared.title(), title);
    assert_eq!(title.as_deref(), Some("Orbis \"plan\""));
}

/// A document prepared for a conversion only cannot be checked: an error, not a panic.
#[test]
fn checking_a_document_not_prepared_for_it_is_an_error() {
    let package = common::default_package();
    let prepared = prepare_markdown("# Title\n", &package).unwrap();
    let error = prepared.check(&Sketch).unwrap_err();
    assert!(matches!(error, formwork_core::Error::Usage(_)), "{error:?}");
    let prepared = prepare_markdown_for_check("# Title\n", &package).unwrap();
    assert!(prepared.check(&Sketch).is_ok());
}
