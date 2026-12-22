//! Crafted Word files: a count or a nesting a file gives never decides alone how much
//! memory, time or stack its reading takes, and no text is lost without a warning
//! (TBL-09, FTN-01, HTM-01, WRD-03).

use std::path::Path;

use formwork_core::Warning;
use formwork_core::profile::BodyStart;
use formwork_docx::docx_to_markdown;
use regex::Regex;

use crate::common::{back, convert, edit_parts, minimal_docx, part, profile};
use crate::linear_time::assert_linear;

/// The Markdown of a Word file with this body, and its warnings.
fn read(body: &str) -> (String, Vec<Warning>) {
    let profile = profile("plain", "Plain", BodyStart::ReplaceAll);
    back(&minimal_docx(body), &profile)
}

fn keys(warnings: &[Warning]) -> Vec<&'static str> {
    warnings.iter().map(|w| w.text.key()).collect()
}

fn paragraph(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn cell(properties: &str, text: &str) -> String {
    format!(
        "<w:tc><w:tcPr>{properties}</w:tcPr>{}</w:tc>",
        paragraph(text)
    )
}

fn row(properties: &str, cells: &[String]) -> String {
    format!(
        "<w:tr><w:trPr>{properties}</w:trPr>{}</w:tr>",
        cells.concat()
    )
}

/// `inner` in `depth` pairs of `open` and `close`.
fn nested(open: &str, close: &str, depth: usize, inner: &str) -> String {
    format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
}

/// TBL-09: the columns a cell spans or a row skips are bounded by those a table can have.
#[test]
fn tbl_09_huge_column_counts_give_a_table_of_a_normal_size() {
    // Longer than any number Rust holds.
    let huge = "9".repeat(30);
    let span = format!(r#"<w:gridSpan w:val="{huge}"/>"#);
    let skip = |columns: &str| format!(r#"<w:gridBefore w:val="{columns}"/>"#);
    let table = [
        row("", &[cell(&span, "wide"), cell("", "next")]),
        row(&skip(&huge), &[cell("", "late")]),
        row("", &[cell("", "b"), cell("", "c"), cell("", "d")]),
    ];
    let (markdown, warnings) = read(&format!("<w:tbl>{}</w:tbl>", table.concat()));
    assert_eq!(keys(&warnings), ["TBL-09.skipped", "TBL-09.span"]);
    // The span ends where the other rows do.
    assert_eq!(
        markdown,
        concat!(
            "<table>\n",
            "<tr><td colspan=\"2\">wide</td><td>next</td></tr>\n",
            "<tr><td>late</td><td></td><td></td></tr>\n",
            "<tr><td>b</td><td>c</td><td>d</td></tr>\n",
            "</table>\n"
        )
    );
    // Rows that each skip as many columns as a table can have.
    let table = row(&skip("1000"), &[cell("", "late")]).repeat(1_000);
    let last = row("", &[cell("", "b"), cell("", "c")]);
    let (markdown, warnings) = read(&format!("<w:tbl>{table}{last}</w:tbl>"));
    assert_eq!(keys(&warnings), [""; 0]);
    assert_eq!(markdown.matches(">late<").count(), 1_000);
    assert!(markdown.matches("<td").count() < 110_000);
    // A row that skips too many columns warns in a table with a cell in each column too.
    let (_, warnings) = read(&format!(
        "<w:tbl>{}</w:tbl>",
        row(&skip("1001"), &[cell("", "late")]).repeat(2)
    ));
    assert!(keys(&warnings).contains(&"TBL-09.skipped"));
}

/// TBL-09: merges in a Word file are kept whatever their number, as each cell they cover is
/// in the file, and so are spans over more columns than any row has cells.
#[test]
fn tbl_09_wide_and_long_merged_word_tables_are_kept() {
    let spans = |span: usize, count: usize| {
        let span = format!(r#"<w:gridSpan w:val="{span}"/>"#);
        row("", &vec![cell(&span, "a"); count])
    };
    let html = |span: usize, count: usize| {
        let cells = format!("<td colspan=\"{span}\">a</td>").repeat(count);
        format!("<tr>{cells}</tr>\n")
    };
    let wide = format!("{}{}", spans(30, 4), spans(10, 12));

    let line = |merge: &str, text: &str| {
        let mut cells = vec![cell(merge, text); 62];
        cells.push(cell("", "b"));
        row("", &cells)
    };
    let group = line(r#"<w:vMerge w:val="restart"/>"#, "a") + &line("<w:vMerge/>", "").repeat(99);
    let merged = "<td rowspan=\"100\">a</td>".repeat(62);
    let lines = format!(
        "<tr>{merged}<td>b</td></tr>\n{}",
        "<tr><td>b</td></tr>\n".repeat(99)
    );
    for (table, expected) in [
        (wide, html(30, 4) + &html(10, 12)),
        (group.repeat(3), lines.repeat(3)),
    ] {
        let (markdown, warnings) = read(&format!("<w:tbl>{table}</w:tbl>"));
        assert_eq!(keys(&warnings), [""; 0]);
        assert_eq!(markdown, format!("<table>\n{expected}</table>\n"));
    }
}

/// TBL-09: a span shortened on the way to Markdown warns, as it does from Markdown.
#[test]
fn tbl_09_a_span_that_meets_a_merged_cell_warns() {
    let two = r#"<w:gridSpan w:val="2"/>"#;
    let restart = r#"<w:vMerge w:val="restart"/>"#;
    // The first cell is two columns wide where it starts, and one where it goes on.
    let table = [
        row(
            "",
            &[
                cell(&format!("{two}{restart}"), "a"),
                cell("", "b"),
                cell(restart, "c"),
            ],
        ),
        row(
            "",
            &[
                cell("<w:vMerge/>", ""),
                cell(two, "d"),
                cell("<w:vMerge/>", ""),
            ],
        ),
    ];
    let (markdown, warnings) = read(&format!("<w:tbl>{}</w:tbl>", table.concat()));
    assert_eq!(keys(&warnings), ["TBL-09.span"]);
    assert!(markdown.contains("<td>d</td>"), "{markdown}");
}

/// TBL-09: a wide row does not make each of many short rows as wide, whether its cells are
/// real, spanned or skipped.
#[test]
fn tbl_09_a_table_with_many_rows_stays_about_as_large_as_its_content() {
    // Enough for the empty cells to pass what a document may add.
    let rows = 3_000;
    let short = row("", &[cell("", "b")]).repeat(rows);
    let table = |first: String| format!("<w:tbl>{first}{short}</w:tbl>");
    let title = row("", &[cell(r#"<w:gridSpan w:val="63"/>"#, "a")]);
    let (markdown, warnings) = read(&table(title));
    assert_eq!(keys(&warnings), [""; 0]);
    assert!(markdown.matches("<td").count() < 3 * rows);
    assert_eq!(markdown.matches(">b<").count(), rows);

    let wide = row("", &vec![cell("", "a"); 1_000]);
    let (markdown, warnings) = read(&table(wide));
    assert_eq!(keys(&warnings), ["TBL-09.columns"]);
    assert!(markdown.matches("<td").count() < 3 * rows);
    assert_eq!(markdown.matches(">a<").count(), 63);
    assert_eq!(markdown.matches(">b<").count(), rows);
}

/// TBL-09: the empty cells made for skipped columns are not content that lets a table grow.
#[test]
fn tbl_09_skipped_columns_do_not_make_a_table_larger() {
    let rows = 5_000;
    let skip = r#"<w:gridBefore w:val="63"/>"#;
    let title = row("", &[cell(r#"<w:gridSpan w:val="560"/>"#, "a")]);
    let one = row(skip, &[cell("", "b")]).repeat(rows);
    let none = row(skip, &[]).repeat(rows);
    for (short, texts) in [(one, rows), (none, 0)] {
        let (markdown, warnings) = read(&format!("<w:tbl>{title}{short}</w:tbl>"));
        assert_eq!(keys(&warnings), ["TBL-09.unmerged"]);
        assert_eq!(markdown.matches(">a<").count(), 1);
        assert_eq!(markdown.matches(">b<").count(), texts);
        let cells = markdown.matches("<td").count();
        assert!(cells < 100_000 + 12 * rows, "{cells}");
    }
}

/// Elements nested too deep are refused, in any part, and those a reader accepts do not
/// overflow the stack of a thread, whatever they are.
#[test]
fn deep_elements_are_refused_or_read_without_overflow() {
    let run = "<w:r><w:t>text</w:t></w:r>";
    let block = paragraph("text");
    let in_paragraph = |xml: String| format!("<w:p>{xml}</w:p>");
    let body = |kind: usize, depth: usize| match kind {
        0 => nested(
            "<w:sdt><w:sdtContent>",
            "</w:sdtContent></w:sdt>",
            depth / 2,
            &block,
        ),
        1 => nested(
            "<w:tbl><w:tr><w:tc>",
            "</w:tc></w:tr></w:tbl>",
            depth / 3,
            &block,
        ),
        2 => nested("<w:customXml>", "</w:customXml>", depth, &block),
        3 => in_paragraph(nested("<w:ins>", "</w:ins>", depth, run)),
        4 => in_paragraph(nested(
            r#"<w:fldSimple w:instr="HYPERLINK &quot;https://acme.example&quot;">"#,
            "</w:fldSimple>",
            depth,
            run,
        )),
        5 => in_paragraph(format!(
            "<m:oMath>{}</m:oMath>",
            nested(
                "<m:rad><m:e>",
                "</m:e></m:rad>",
                depth / 2,
                "<m:r><m:t>text</m:t></m:r>"
            )
        )),
        _ => nested(
            "<w:p><w:r><w:pict><v:textbox><w:txbxContent>",
            "</w:txbxContent></v:textbox></w:pict></w:r></w:p>",
            depth / 5,
            &block,
        ),
    };
    let profile = profile("plain", "Plain", BodyStart::ReplaceAll);
    for kind in 0..=6 {
        let (markdown, _) = read(&body(kind, 480));
        // A nested text box is read once, not once per box around it (WRD-03).
        assert_eq!(markdown.matches("text").count(), 1, "{kind}: {markdown}");
        let deep = minimal_docx(&body(kind, 100_000));
        let error = docx_to_markdown(&deep, &profile, Path::new("back.md"))
            .expect_err("nested too deep")
            .to_string();
        assert!(error.contains("nested more than 512 levels"), "{error}");
    }
}

/// HTM-01: links in links and quote ranges in quote ranges, which no element nests, are
/// flattened past 64 levels with one warning, their text kept, in linear time.
#[test]
fn htm_01_deep_fields_and_ranges_are_flattened_with_one_warning() {
    let mark = |kind: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    let fields = |depth: usize, instruction: &str| {
        let open = format!(
            "{}<w:r><w:instrText> {instruction} </w:instrText></w:r>{}",
            mark("begin"),
            mark("separate")
        );
        let content = nested(&open, &mark("end"), depth, "<w:r><w:t>inside</w:t></w:r>");
        format!("<w:p>{content}<w:r><w:t>after</w:t></w:r></w:p>")
    };
    let quotes = |depth: usize| {
        let starts: String = (0..depth)
            .map(|id| format!(r#"<w:bookmarkStart w:id="{id}" w:name="_FormworkAlert{id}"/>"#))
            .collect();
        let ends: String = (0..depth)
            .rev()
            .map(|id| format!(r#"<w:bookmarkEnd w:id="{id}"/>"#))
            .collect();
        format!(
            "{starts}{}{ends}{}",
            paragraph("inside"),
            paragraph("after")
        )
    };
    let link = r#"HYPERLINK "https://acme.example""#;
    for body in [fields(5_000, link), fields(5_000, "IF"), quotes(5_000)] {
        let (markdown, warnings) = read(&body);
        // Links in links are no Markdown, however few they are.
        let mut keys = keys(&warnings);
        keys.retain(|key| *key != "INL-04.round-trip");
        assert_eq!(keys, ["HTM-01.too-deep"]);
        assert_eq!(markdown.matches("inside").count(), 1);
        assert_eq!(markdown.matches("after").count(), 1);
        assert!(markdown.matches("](").count() <= 64);
    }
    assert_linear(2_000, |depth| {
        read(&fields(depth, "IF"));
        read(&quotes(depth));
    });
}

/// FTN-01: a note a crafted file refers to many times is not read as often.
#[test]
fn ftn_01_a_repeated_reference_is_cut_with_one_warning() {
    let note = ["note"; 200].join("\n\n    ");
    let profile = profile("plain", "Plain", BodyStart::ReplaceAll);
    let (docx, _) = convert(
        profile.clone(),
        minimal_docx(""),
        &format!("Text[^1]\n\n[^1]: {note}\n"),
    );
    let reference =
        Regex::new("<w:r>(?:<w:rPr>.{0,80}</w:rPr>)?<w:footnoteReference [^>]*/></w:r>").unwrap();
    let xml = part(&docx, "word/document.xml");
    let found = reference.find(&xml).expect("a reference").as_str();
    let repeated = edit_parts(&docx, |name, xml| match name {
        "word/document.xml" => xml.replace(found, &found.repeat(1_000)),
        _ => xml,
    });
    let (markdown, warnings) = back(&repeated, &profile);
    assert_eq!(keys(&warnings), ["FTN-01.cut"]);
    let notes = markdown.matches("[^").count() / 2;
    assert!((2..100).contains(&notes), "{notes}");
}

/// Indents out of range in a style are no overflow.
#[test]
fn style_indents_out_of_range_are_read_without_overflow() {
    let docx = edit_parts(&minimal_docx(&paragraph("text")), |name, xml| match name {
        "word/styles.xml" => xml.replace(
            r#"<w:name w:val="Normal"/>"#,
            &format!(
                r#"<w:name w:val="Normal"/><w:pPr><w:ind w:left="{}" w:hanging="{}"/></w:pPr>"#,
                i64::MIN,
                i64::MAX
            ),
        ),
        _ => xml,
    });
    let profile = profile("plain", "Plain", BodyStart::ReplaceAll);
    assert_eq!(back(&docx, &profile).0, "text\n");
}
