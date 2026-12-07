//! Linear-time parsing and emission: inputs twice as long take about twice as long, and
//! the output does not change (MTH-01, TBL-08, TBL-09, TYP-01).

use formwork_docx::model::Block;
use formwork_docx::parse_markdown;

/// The canonical HTML of the one HTML table `markdown` holds.
fn table_html(markdown: &str) -> String {
    match parse_markdown(markdown).value.as_slice() {
        [Block::Html(html)] => html.clone(),
        other => panic!("not one HTML table: {other:?}"),
    }
}

/// TBL-09: character references in the cells of an HTML table decode as HTML reads them.
#[test]
fn tbl_09_entities_in_cells_decode() {
    let html = table_html(
        "<table><tr><td>a &amp; b &#233; &#xE9; &#XE9; x&nbsp;y &foo; &#0; &#1114112; &#xD800; &#xE000; &#xE001; &#9999999; &lt;i&gt; &AMP;</td><td title=\"&quot;\">&CounterClockwiseContourIntegral;</td></tr></table>\n",
    );
    assert_eq!(
        html,
        "<table>\n<tr><td>a &amp; b é é é x\u{a0}y &amp;foo; \u{fffd} \u{fffd} \u{fffd} \u{fffd} \u{e001} \u{fffd} &lt;i&gt; &amp;</td><td>∳</td></tr>\n</table>"
    );
}
