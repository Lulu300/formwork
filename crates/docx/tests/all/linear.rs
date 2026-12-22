//! Linear-time parsing and emission: inputs twice as long take about twice as long, and
//! the output does not change (MTH-01, TBL-08, TBL-09, HTM-01, TXT-01, INL-06).

use formwork_docx::model::{Block, Inline};
use formwork_docx::{emit_markdown, parse_markdown};

use crate::linear_time::assert_linear;

/// The text of inlines, failing on anything else.
fn text_only(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) => text.as_str(),
            other => panic!("not text: {other:?}"),
        })
        .collect()
}

/// MTH-01: amounts stay text in one pass in a paragraph with a `$` before a space, a
/// colon and a link, in a long table cell and in many cells, however many there are.
#[test]
fn mth_01_many_amounts_with_colons_links_and_cells_parse_in_linear_time() {
    let paragraph = |n: usize| format!("Budget en $ : {}[total](#t).\n", "5 M$, 3 M$, ".repeat(n));
    assert_linear(500, |n| {
        let blocks = parse_markdown(&paragraph(n)).value;
        let [Block::Paragraph(content)] = blocks.as_slice() else {
            panic!("{blocks:?}");
        };
        assert_eq!(
            text_only(&content[..1]),
            "Budget en $ : ".to_owned() + &"5 M$, 3 M$, ".repeat(n)
        );
        assert!(matches!(content[1], Inline::Link { .. }));
    });
    // One cell grows, then the number of rows.
    assert_linear(500, |n| {
        let markdown = format!("| a |\n|---|\n| {}|\n", r"5 M$ \| 3 M$, ".repeat(n));
        let blocks = parse_markdown(&markdown).value;
        let [Block::Table(table)] = blocks.as_slice() else {
            panic!("{blocks:?}");
        };
        let expected = "5 M$ | 3 M$, ".repeat(n);
        assert_eq!(text_only(&table.rows[0][0]), expected.trim_end());
    });
    let row = format!("| Coût : {}| 7 $ |\n", "5 M$, 3 M$, ".repeat(50));
    assert_linear(20, |rows| {
        let markdown = format!("| a | b |\n|---|---|\n{}", row.repeat(rows));
        let blocks = parse_markdown(&markdown).value;
        let [Block::Table(table)] = blocks.as_slice() else {
            panic!("{blocks:?}");
        };
        assert_eq!(table.rows.len(), rows);
        let expected = format!("Coût : {}", "5 M$, 3 M$, ".repeat(50));
        for row in &table.rows {
            assert_eq!(text_only(&row[0]), expected.trim_end());
            assert_eq!(text_only(&row[1]), "7 $");
        }
    });
}

/// TBL-08: the extra cells of long rows far down a table are parsed without the lines
/// before them.
#[test]
fn tbl_08_extra_cells_far_down_parse_in_linear_time() {
    assert_linear(2000, |n| {
        let markdown = format!("| a |\n|---|\n{}", "| x | y $z$ |\n".repeat(n));
        let parsed = parse_markdown(&markdown);
        let [Block::Table(table)] = parsed.value.as_slice() else {
            panic!("{:?}", parsed.value);
        };
        assert_eq!(table.rows.len(), n);
        assert_eq!(table.rows[n - 1][1].len(), 2);
    });
}

/// HTM-01: end tags that match no open tag each warn, without scanning the open ones.
#[test]
fn htm_01_unmatched_end_tags_are_found_in_linear_time() {
    assert_linear(5000, |n| {
        let markdown = format!("{}x{}\n", "<u>".repeat(n), "</b>".repeat(n));
        let parsed = parse_markdown(&markdown);
        assert!(parsed.warnings.len() > n);
        let table = format!(
            "<table><tr><td>{}x{}</td></tr></table>\n",
            "<u>".repeat(n),
            "</b>".repeat(n)
        );
        assert!(parse_markdown(&table).warnings.len() > n);
    });
}

/// TXT-01, INL-06: brackets and delimiter runs are escaped, and identical formats merged,
/// in linear time.
#[test]
fn txt_01_escapes_and_merges_emit_in_linear_time() {
    assert_linear(20_000, |n| {
        let text = format!("{}{}", "[a".repeat(n), "*".repeat(n));
        let strong: Vec<Inline> = (0..n / 10)
            .map(|i| Inline::Strong(vec![Inline::Text(format!("w{i}"))]))
            .collect();
        let blocks = [
            Block::Paragraph(vec![Inline::Text(text)]),
            Block::Paragraph(strong),
        ];
        let markdown = emit_markdown(&blocks).value;
        let (brackets, merged) = markdown.split_once("\n\n").unwrap();
        assert!(brackets.starts_with("[a[a"), "{brackets:.20}");
        assert_eq!(merged.matches("**").count(), 2);
    });
}

/// TBL-09: character references in the cells of an HTML table decode as HTML reads them.
#[test]
fn tbl_09_entities_in_cells_decode() {
    let parsed = parse_markdown(
        "<table><tr><td>a &amp; b &#233; &#xE9; &#XE9; x&nbsp;y &foo; &#0; &#1114112; &#xD800; &#xE000; &#xE001; &#9999999; &lt;i&gt; &AMP;</td><td>&CounterClockwiseContourIntegral;</td></tr></table>\n",
    );
    let [Block::Html(html)] = parsed.value.as_slice() else {
        panic!("{:?}", parsed.value);
    };
    assert_eq!(
        html,
        "<table>\n<tr><td>a &amp; b é é é x\u{a0}y &amp;foo; \u{fffd} \u{fffd} \u{fffd} \u{fffd} \u{e001} \u{fffd} &lt;i&gt; &amp;</td><td>∳</td></tr>\n</table>"
    );
}
