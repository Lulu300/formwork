//! Tests of HTML tables: reading, spans and canonical HTML.

use super::*;

fn text(s: &str) -> Inline {
    Inline::Text(s.to_owned())
}

fn parse(html: &str) -> Option<Parsed<'_>> {
    super::parse(html, &mut { Room::DOCUMENT })
}

/// The canonical HTML of the table `html` starts with, and the warning keys.
fn canonical(html: &str) -> (String, Vec<&'static str>) {
    let parsed = parse(html).expect("a table");
    let keys = parsed.warnings.iter().map(Text::key).collect();
    (parsed.table.into_html(), keys)
}

#[test]
fn tbl_09_spans_header_and_alignment_are_kept() {
    let (html, warnings) = canonical(concat!(
        "<table>\n<thead><tr><th colspan=2>Name</th><th>Score</th></tr></thead>\n",
        "<tbody><tr><TD ROWSPAN='2' style=\"text-align: center\">A</TD><td>x</td><td align=right>1</td></tr>\n",
        "<tr><td>y</td><td>2</td></tr></tbody>\n</table>"
    ));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        html,
        concat!(
            "<table>\n",
            "<tr><th colspan=\"2\">Name</th><th>Score</th></tr>\n",
            "<tr><td rowspan=\"2\" align=\"center\">A</td><td>x</td><td align=\"right\">1</td></tr>\n",
            "<tr><td>y</td><td>2</td></tr>\n",
            "</table>"
        )
    );
}

#[test]
fn canonical_html_parses_back_to_itself() {
    let (html, _) = canonical(concat!(
        "<table><tr><th>A <b>bold</b>  and <i><b>both</b></i></th><th>&eacute; &amp; &lt;x&gt;</th></tr>",
        "<tr><td><a href=\"https://x.fr/?a=1&amp;b=2\" title=\"t\">link</a><br> <code>a  b</code></td>",
        "<td><s>old</s> <u>u</u><sub>2</sub><sup>3</sup> <!-- note --> <img src=\"i.png\" alt='a \"b\"'></td></tr></table>"
    ));
    assert!(html.contains("<th>A <strong>bold</strong> and <em><strong>both</strong></em></th>"));
    assert!(html.contains("<th>é &amp; &lt;x&gt;</th>"));
    assert!(html.contains(
        r#"<a href="https://x.fr/?a=1&amp;b=2" title="t">link</a><br> <code>a b</code>"#
    ));
    assert!(html.contains(r#"<!-- note --> <img src="i.png" alt="a &quot;b&quot;">"#));
    assert_eq!(canonical(&html), (html.clone(), Vec::new()));
}

#[test]
fn tbl_09_rows_are_filled_and_spans_shortened() {
    let mut table = parse(concat!(
        "<table><tr><td rowspan=5>a</td><td>b</td><td rowspan=2>c</td></tr>",
        "<tr><td colspan=3>d</td></tr><tr></tr></table>"
    ))
    .expect("a table")
    .table;
    let grid = table.layout();
    // `a` stops at the last row, `d` at the cell `c` spans into.
    assert_eq!(table.rows[0][0].rows, 3);
    assert_eq!(table.rows[1][0].columns, 1);
    assert_eq!(grid[1], vec![(0, 0), (1, 0), (0, 2)]);
    // The empty last row gets empty cells next to the spanning one.
    assert_eq!(grid[2], vec![(0, 0), (2, 0), (2, 1)]);
    assert_eq!(table.layout(), grid, "a laid-out table keeps its layout");
}

#[test]
fn tbl_09_a_table_stays_about_as_large_as_its_content() {
    let rows = 1_000;
    let table = |first: String, next: &str| format!("<table>{first}{}", next.repeat(rows));
    let cells = |cell: &str, count: usize| format!("<tr>{}", cell.repeat(count));
    let (span, unmerged) = ("TBL-09.span", "TBL-09.unmerged");
    for (html, texts, expected) in [
        // One wide title, over short rows; wider than any table.
        (
            table(cells("<td colspan=1000>a", 1), "<tr><td>a"),
            rows + 1,
            vec![],
        ),
        (
            table(cells("<td colspan=4294967295>a", 1), "<tr><td>a"),
            rows + 1,
            vec![span],
        ),
        (
            table(cells("<td colspan=1000>a", 1_000), "<tr>"),
            1_000,
            vec![unmerged],
        ),
        // Cells to the last row: all of the first row, one more per row.
        (
            table(cells("<td rowspan=0>a", 60), "<tr>"),
            60,
            vec![unmerged],
        ),
        (
            table(String::new(), "<tr><td rowspan=65534>a"),
            rows,
            vec![unmerged],
        ),
        // More real columns than Word has, over too many rows.
        (
            table(cells("<td>a", 5_000), "<tr>"),
            63,
            vec!["TBL-09.columns"],
        ),
    ] {
        let mut room = Room {
            cells: 5_000,
            ..Room::DOCUMENT
        };
        let parsed = super::parse(&html, &mut room).expect("a table");
        let keys: Vec<_> = parsed.warnings.iter().map(Text::key).collect();
        assert_eq!(keys, expected, "{html:.40}");
        let mut table = parsed.table;
        let count = table.rows.iter().map(Vec::len).sum::<usize>();
        let source = html.matches("<td").count();
        assert!(count <= 5_000 + 9 * source, "{html:.40}: {count} cells");
        let slots = table.layout().iter().map(Vec::len).sum::<usize>();
        assert!(slots <= 1_500_000, "{html:.40}: {slots} slots");
        let canonical = table.clone().into_html();
        assert_eq!(canonical.matches(">a<").count(), texts, "{html:.40}");
        let again = parse(&canonical).expect("a table");
        assert!(again.warnings.is_empty(), "{html:.40}");
        assert_eq!(again.table, table, "{html:.40}: a table laid out stays so");
    }
    // Longer than any number Rust holds.
    let huge = format!("<table><tr><td colspan={0} rowspan={0}>a", "9".repeat(30));
    let keys: Vec<_> = parse(&huge).unwrap().warnings;
    assert_eq!(keys.iter().map(Text::key).collect::<Vec<_>>(), [span]);

    // The tables of a document share what they may add.
    let html = table(cells("<td rowspan=0>a", 63), "<tr>");
    let mut room = Room::DOCUMENT;
    let mut warned = 0;
    for _ in 0..20 {
        let parsed = super::parse(&html, &mut room).expect("a table");
        warned += parsed.warnings.len();
    }
    assert_eq!(warned, 19);
}

#[test]
fn tbl_09_wide_and_merged_tables_are_kept() {
    let row = |cells: String| format!("<tr>{cells}</tr>\n");
    let wide =
        |span: usize, count: usize| row(format!("<td colspan=\"{span}\">a</td>").repeat(count));
    // More columns than Word allows, and than any row has cells.
    let quarters = wide(30, 4) + &wide(10, 12);
    let halves = wide(52, 2) + &wide(2, 52);
    // Merged columns next to the lines they hold, over many rows.
    let groups = |merged: usize, lines: usize, groups: usize| {
        let first = format!("<td rowspan=\"{lines}\">a</td>").repeat(merged);
        let rest = row("<td>b</td>".to_owned()).repeat(lines - 1);
        (row(first + "<td>b</td>") + &rest).repeat(groups)
    };
    for rows in [
        quarters,
        halves,
        groups(12, 20, 125),
        groups(15, 20, 125),
        groups(10, 50, 50),
        groups(30, 3_000, 1),
    ] {
        let html = format!("<table>\n{rows}</table>");
        let parsed = parse(&html).expect("a table");
        assert!(parsed.warnings.is_empty(), "{html:.60}");
        assert_eq!(parsed.table.into_html(), html);
    }
}

#[test]
fn htm_01_unsupported_markup_is_dropped_with_a_warning() {
    let parsed = parse(concat!(
        "<table border=1><caption>Cap</caption><tr class=x><td width=3>a <span>b</span>",
        "<table><tr><td>in</td><td>ner</td></tr></table></td><td align=justify>c</td></tr></table>",
        "<p>after</p>"
    ))
    .expect("a table");
    let keys: Vec<_> = parsed.warnings.iter().map(Text::key).collect();
    assert_eq!(
        keys,
        [
            "HTM-01.attribute",
            "HTM-01.tag",
            "HTM-01.tag",
            "HTM-01.attribute",
            "HTM-01.attribute",
            "HTM-01.tag",
            "HTM-01.tag",
            "HTM-01.tag",
            "HTM-01.attribute",
        ]
    );
    assert_eq!(parsed.stray, vec![text("Cap")]);
    assert_eq!(parsed.rest, "<p>after</p>");
    assert_eq!(
        parsed.table.into_html(),
        "<table>\n<tr><td>a b in ner</td><td>c</td></tr>\n</table>"
    );
}

#[test]
fn htm_01_list_items_in_a_cell_are_lines() {
    let (html, warnings) =
        canonical("<table><tr><td><ul><li>one</li><li>two</li></ul></td></tr></table>");
    assert_eq!(html, "<table>\n<tr><td>one<br>two</td></tr>\n</table>");
    assert_eq!(warnings, ["HTM-01.tag"; 6]);
}

#[test]
fn tbl_09_shortened_spans_warn_once_per_table() {
    let (_, warnings) = canonical(
        "<table><tr><td rowspan=9>a</td><td rowspan=2>b</td></tr><tr><td colspan=3>c</td></tr></table>",
    );
    assert_eq!(warnings, ["TBL-09.span"]);
    // `rowspan="0"` spans to the last row on purpose.
    let (html, warnings) =
        canonical("<table><tr><td rowspan=0>a</td><td>b</td></tr><tr><td>c</td></tr></table>");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(html.contains(r#"<td rowspan="2">a</td>"#));
}

#[test]
fn inl_09_code_in_a_cell_keeps_its_text_and_warns() {
    let (html, warnings) = canonical(concat!(
        "<table><tr><td><code><a href=\"https://x.org\">link</a> <b>bold</b></code> ",
        "<kbd>Ctrl</kbd></td></tr></table>"
    ));
    assert_eq!(warnings, ["INL-09.code"]);
    assert!(html.contains("<td><code>link bold</code> <code>Ctrl</code></td>"));
}

#[test]
fn leading_th_rows_are_headers_and_other_th_cells_are_not() {
    let table = parse("<table><tr><th>a</th></tr><tr><th>b</th></tr><tr><td>c</td></tr><tr><th>d</th></tr></table>")
        .expect("a table")
        .table;
    assert_eq!(table.header_rows, 2);
    assert!(parse("<div><table></table></div>").is_none());
    assert!(parse("<table><tr></tr></table>").is_none());
}

#[test]
fn pipe_tables_become_one_header_row_and_aligned_cells() {
    let table = Table {
        alignments: vec![Alignment::Right],
        header: vec![vec![text("H")]],
        rows: vec![vec![vec![text("a")], vec![text("b")]]],
    };
    let html = HtmlTable::from(&table).into_html();
    assert_eq!(
        html,
        "<table>\n<tr><th align=\"right\">H</th><th></th></tr>\n<tr><td align=\"right\">a</td><td>b</td></tr>\n</table>"
    );
}

#[test]
fn footnotes_are_found_at_any_depth() {
    let mut table = HtmlTable::from(&Table {
        alignments: Vec::new(),
        header: vec![vec![Inline::Strong(vec![Inline::Footnote(Vec::new())])]],
        rows: Vec::new(),
    });
    assert!(table.has_footnote());
    table.rows[0][0].content.clear();
    assert!(!table.has_footnote());
}
