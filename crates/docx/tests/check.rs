//! `formwork check` on a whole document: front matter and body warnings together.

mod common;

use common::Sketch;
use formwork_core::warning::Location;
use formwork_docx::check;

/// Front matter warnings are kept, and body warnings point at file lines, not body lines.
#[test]
fn check_reports_front_matter_and_body_warnings_with_file_lines() {
    let markdown =
        "---\ntitle: Report\nformwork:\n  unknown_option: x\n---\nSee [the guide](guide.md).\n";

    let warnings = check(markdown, &Default::default(), &Sketch).expect("valid document");

    assert!(
        warnings.iter().any(|warning| warning.id == "FMT-05"),
        "missing the front matter warning: {warnings:?}"
    );
    let link = warnings
        .iter()
        .find(|warning| warning.id == "LNK-08")
        .expect("relative link to a .md file is reported");
    assert_eq!(link.location, Some(Location::Line(6)));
}
