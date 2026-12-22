//! Tables through Word.

use super::*;

/// TBL-10: two tables in a row read back as two tables with no block between them,
/// with and without the stored source.
#[test]
fn tbl_10_adjacent_tables_read_back_without_a_separator_block() {
    let package = profile_package();
    let markdown = "| A | B |\n| --- | --- |\n| 1 | 2 |\n\n| C | D |\n| --- | --- |\n| 3 | 4 |\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    for bytes in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    }
}

/// TBL-10: the separator after a quoted table is not content either.
#[test]
fn tbl_10_a_table_after_a_quote_reads_back_without_a_separator_block() {
    let package = profile_package();
    let markdown =
        "> | A |\n> | --- |\n\n| B |\n| --- |\n\n> | C |\n> | --- |\n\n> | D |\n> | --- |\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    for bytes in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
    }
}

/// The extra cells of a long row reach the DOCX (TBL-08), and `convert` and `check`
/// give each warning the same whole-file line, front matter included.
#[test]
fn convert_keeps_extra_cells_and_warns_at_the_lines_check_gives() {
    let markdown = "---\ntitle: T\n---\n\n<span>x</span>\n\n| A | B |\n|---|---|\n| une cellule | deux | trois |\n";
    let docx = markdown_to_docx(
        markdown,
        Path::new("."),
        &profile_package(),
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD → DOCX");
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(docx.value))
        .expect("zip")
        .by_name("word/document.xml")
        .expect("document")
        .read_to_string(&mut xml)
        .expect("UTF-8 part");
    assert!(xml.contains(">trois<"), "extra cell text is lost");

    // Template warnings have no line: only the Markdown ones are compared.
    let located = |warnings: &[formwork_core::Warning]| {
        warnings
            .iter()
            .filter_map(|w| match w.location {
                Some(Location::Line(line)) => Some((w.id, line)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let converted = located(&docx.warnings);
    let checked = located(&check(markdown, &Default::default(), &Sketch).expect("valid document"));
    assert_eq!(converted, [("HTM-01", 5), ("HTM-01", 5), ("TBL-08", 9)]);
    assert_eq!(checked, converted);
}

/// LAY-20: number columns read back as Word shows them. An unchanged document gives its
/// Markdown back as written; a table edited in Word, or a file read without its source,
/// gets `---:` on its columns of numbers.
#[test]
fn lay_20_right_aligned_numbers_add_no_markdown_to_an_unchanged_table() {
    let fixture = fixture_named("LAY-20-number-columns");
    let source = fs::read_to_string(fixture.input()).unwrap();
    let package = layout_package(serde_json::json!({ "tables": { "align_numbers": true } }));
    let docx = markdown_to_docx(&source, &fixture.dir, &package, &[], true, None, &Sketch)
        .expect("MD → DOCX")
        .value;
    let back = |docx: &[u8]| {
        docx_to_markdown(docx, &package.profile, &fixture.dir.join("back.md"))
            .expect("DOCX → MD")
            .value
            .markdown
    };
    assert_eq!(back(&docx), source);
    let edited = edit_parts(&docx, |name, xml| match name {
        "word/document.xml" => xml.replace("Licences", "Licenses"),
        _ => xml,
    });
    let edited = back(&edited);
    assert!(edited.contains("| --- | ---: | ---: | --- |"), "{edited}");
    // The other table comes back as written.
    assert!(
        edited.contains("| Region | Units |\n|:---|:---|\n"),
        "{edited}"
    );
    assert!(back(&plain(&docx)).contains("---: |"));
}
