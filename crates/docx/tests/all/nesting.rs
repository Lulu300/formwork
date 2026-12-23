//! Nested and hostile Markdown: no stack overflow, no memory blow-up, and no text lost
//! without a warning (HTM-01, FTN-01, FTN-02, INL-09, LST-03, QUO-01, QUO-03,
//! MTH-01, TBL-09).

use formwork_core::Warning;
use formwork_core::warning::Location;
use formwork_docx::model::{Block, Inline};
use formwork_docx::{emit_markdown, parse_markdown};

use crate::linear_time::assert_linear;

/// The keys of `warnings`, in order.
fn keys(warnings: &[Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.text.key()).collect()
}

fn text(text: &str) -> Inline {
    Inline::Text(text.to_owned())
}

/// The deepest nesting of formatting in `inlines`.
fn depth(inlines: &[Inline]) -> usize {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => 1 + depth(content),
            _ => 0,
        })
        .max()
        .unwrap_or(0)
}

/// The inlines of a body that is one paragraph.
fn paragraph(blocks: &[Block]) -> &[Inline] {
    match blocks {
        [Block::Paragraph(content)] => content,
        other => panic!("not one paragraph: {other:?}"),
    }
}

/// HTM-01, QUO-01: formatting, tags and quotes nested past 64 levels are flattened with
/// one warning, their text kept, and the model is shallow enough to write back.
#[test]
fn htm_01_deep_nesting_is_flattened_with_one_warning() {
    let tags = format!("{}x{}", "<u>".repeat(500), "</u>".repeat(500));
    let emphasis = format!("{}x{}", "_".repeat(5000), "_".repeat(5000));
    let crossed = format!("{}x{}", "<u>*".repeat(100), "*</u>".repeat(100));
    for markdown in [tags, emphasis, crossed] {
        let parsed = parse_markdown(&markdown);
        assert_eq!(keys(&parsed.warnings), ["HTM-01.too-deep"]);
        let content = paragraph(&parsed.value);
        assert!(depth(content) <= 64, "{markdown:.20}: too deep");
        let back = emit_markdown(&parsed.value).value;
        assert!(back.contains('x'), "{markdown:.20}: text lost");
    }
    let cell = format!(
        "<table><tr><td>{}x{}</td></tr></table>",
        "<u>".repeat(500),
        "</u>".repeat(500)
    );
    let parsed = parse_markdown(&cell);
    assert_eq!(keys(&parsed.warnings), ["HTM-01.too-deep"]);
    assert!(matches!(&parsed.value[..], [Block::Html(html)] if html.contains('x')));

    let quotes = parse_markdown(&format!("{}x", "> ".repeat(5000)));
    assert_eq!(keys(&quotes.warnings), ["QUO-01.nested"]);
    assert!(emit_markdown(&quotes.value).value.contains('x'));
}

/// LST-03: lists nested past 64 levels, alone or between quotes, are flattened with one
/// warning, their text kept in order, and the model is shallow enough to write back.
#[test]
fn lst_03_deep_lists_are_flattened_with_one_warning() {
    let lists = |prefix: &str| -> String {
        (0..1500)
            .map(|level| format!("{}{prefix}w{level}\n", "  ".repeat(level)))
            .collect()
    };
    let quotes_and_lists: String = (0..700)
        .map(|level| format!("{}> - w{level}\n", ">   ".repeat(level)))
        .collect();
    let words = |markdown: &str| -> Vec<String> {
        markdown
            .split_whitespace()
            .filter(|word| word.starts_with('w'))
            .map(str::to_owned)
            .collect()
    };
    for (markdown, expected) in [
        (lists("- "), vec!["LST-03.flattened"]),
        (lists("- [x] "), vec!["LST-03.flattened"]),
        (quotes_and_lists, vec!["LST-03.flattened", "QUO-01.nested"]),
    ] {
        let parsed = parse_markdown(&markdown);
        let mut warned = keys(&parsed.warnings);
        warned.sort_unstable();
        assert_eq!(warned, expected, "{markdown:.20}");
        let back = emit_markdown(&parsed.value).value;
        assert_eq!(words(&back), words(&markdown), "{markdown:.20}");
    }
    // 64 levels stay lists.
    let markdown: String = lists("- ")
        .lines()
        .take(64)
        .map(|l| format!("{l}\n"))
        .collect();
    let parsed = parse_markdown(&markdown);
    assert!(parsed.warnings.is_empty());
    assert_eq!(emit_markdown(&parsed.value).value, markdown);
}

/// TBL-09: HTML tables and comments side by side in one block are read one after the
/// other, however many there are.
#[test]
fn tbl_09_thousands_of_tables_in_one_block_are_all_kept() {
    let table = "<table><tr><td>a</td></tr></table>";
    let count = 5000;
    let markdown = format!("{}<!-- c -->{table} b", table.repeat(count));
    let parsed = parse_markdown(&markdown);
    assert_eq!(keys(&parsed.warnings), ["HTM-01.html"]);
    let tables = |blocks: &[Block]| blocks.iter().all(|b| matches!(b, Block::Html(_)));
    assert_eq!(parsed.value.len(), count + 3);
    assert!(tables(&parsed.value[..count]));
    assert_eq!(parsed.value[count], Block::Comment("c".to_owned()));
    assert!(tables(&parsed.value[count + 1..=count + 1]));
    assert_eq!(paragraph(&parsed.value[count + 2..]), [text("b")]);
}

/// FTN-01: footnotes that reference the next one twice, 24 times over, would expand to
/// 2²⁴ notes; the expansion stops with one warning, and costs no more than for 12.
#[test]
fn ftn_01_a_footnote_dag_is_cut_at_a_bounded_cost() {
    let parse = |labels: usize| {
        let mut markdown = String::from("Text[^1]\n\n");
        for label in 1..=labels {
            let next = label + 1;
            markdown.push_str(&format!("[^{label}]: a[^{next}][^{next}]\n\n"));
        }
        parse_markdown(&markdown)
    };
    // The notes of 12 labels are already more than a document may expand.
    for labels in [12, 24] {
        let warnings = parse(labels).warnings;
        let cut = keys(&warnings)
            .into_iter()
            .filter(|key| *key == "FTN-01.cut");
        assert_eq!(cut.count(), 1, "{:?}", keys(&warnings));
    }
    assert_linear(12, |labels| {
        parse(labels);
    });
}

/// FTN-02: a label defined twice keeps its last definition and warns at the first.
#[test]
fn ftn_02_a_repeated_definition_warns() {
    let parsed = parse_markdown("Text[^1]\n\n[^1]: one\n\n[^1]: two\n");
    assert_eq!(keys(&parsed.warnings), ["FTN-02.duplicate"]);
    assert_eq!(parsed.warnings[0].location, Some(Location::Line(3)));
    assert_eq!(
        paragraph(&parsed.value)[1],
        Inline::Footnote(vec![Block::Paragraph(vec![text("two")])])
    );
}

/// HTM-01: an empty element such as `<table/>`, `<td/>` or `<u/>` opens nothing.
#[test]
fn htm_01_empty_elements_hold_nothing() {
    let parsed = parse_markdown(
        "<table><tr><td>a<table/><u/>b<td/></tr><tr><td>c</td></tr></table>\n\na <u/>b",
    );
    assert_eq!(keys(&parsed.warnings), ["HTM-01.tag"]);
    match &parsed.value[..] {
        [Block::Html(html), Block::Paragraph(content)] => {
            assert_eq!(
                html,
                "<table>\n<tr><td>ab</td><td></td></tr>\n<tr><td>c</td><td></td></tr>\n</table>"
            );
            assert_eq!(content, &[text("a b")]);
        }
        other => panic!("{other:?}"),
    }
}

/// HTM-01: a tag that crosses Markdown formatting or a link keeps all its text and its
/// formatting, without a warning.
#[test]
fn htm_01_tags_may_cross_markdown_formatting() {
    let underline = |content| Inline::Underline(content);
    let emphasis = |content| Inline::Emphasis(content);
    for (markdown, expected) in [
        (
            "*a <u>b* c</u>",
            vec![
                emphasis(vec![text("a "), underline(vec![text("b")])]),
                underline(vec![text(" c")]),
            ],
        ),
        (
            "<u>a *b</u> c*",
            vec![
                underline(vec![text("a "), emphasis(vec![text("b")])]),
                emphasis(vec![text(" c")]),
            ],
        ),
        (
            "[a <u>b](u) c</u>",
            vec![
                Inline::Link {
                    url: "u".to_owned(),
                    title: None,
                    content: vec![text("a "), underline(vec![text("b")])],
                },
                underline(vec![text(" c")]),
            ],
        ),
    ] {
        let parsed = parse_markdown(markdown);
        assert_eq!(keys(&parsed.warnings), Vec::<&str>::new(), "{markdown}");
        assert_eq!(paragraph(&parsed.value), expected, "{markdown}");
    }
    // Without its end tag, a start tag keeps its text with one warning.
    let parsed = parse_markdown("*a <u>b* c");
    assert_eq!(keys(&parsed.warnings), ["HTM-01.unclosed"]);
}

/// INL-09, MTH-01: a formula in `<kbd>` or in alt text keeps its text; what code cannot
/// hold warns.
#[test]
fn inl_09_formulas_keep_their_text_in_code_and_alt_text() {
    let parsed = parse_markdown(r"<kbd>$x$</kbd> ![area $A = \pi r^2$](fig.png)");
    assert_eq!(keys(&parsed.warnings), ["INL-09.kbd"]);
    match paragraph(&parsed.value) {
        [Inline::Code(code), _, Inline::Image { alt, .. }] => {
            assert_eq!(code, "$x$");
            assert_eq!(alt, r"area $A = \pi r^2$");
        }
        other => panic!("{other:?}"),
    }
    let parsed = parse_markdown("<kbd>a<br>b</kbd>");
    assert_eq!(keys(&parsed.warnings), ["INL-09.dropped"]);
    assert_eq!(paragraph(&parsed.value), [Inline::Code("a b".to_owned())]);
}

/// QUO-03, LST-06, MTH-01, MTH-02: blocks the emitter writes read back as the same model:
/// a quote starting with `[!NOTE]`, a task item or a footnote starting with a block,
/// formulas that `$…$` or `$$` cannot hold.
#[test]
fn emitted_nesting_reads_back_as_written() {
    for (markdown, emitted) in [
        (r"> \[!NOTE] x", "> \\[!NOTE] x\n"),
        ("- [ ]\n  ```\n  c\n  ```", "- [ ]\n\n  ```\n  c\n  ```\n"),
        (
            "- [x]\n  | A |\n  | - |\n  | 1 |",
            "- [x]\n\n  | A |\n  | --- |\n  | 1 |\n",
        ),
        ("- [ ]\n  # Title", "- [ ]\n\n  # Title\n"),
        (
            "Text[^1]\n\n[^1]: ```\n    c\n    ```",
            "Text[^1]\n\n[^1]: ```\n    c\n    ```\n",
        ),
        (
            "Text[^1]\n\n[^1]: | A |\n    | - |\n    | 1 |",
            "Text[^1]\n\n[^1]: | A |\n    | --- |\n    | 1 |\n",
        ),
        ("a $` .5`$ b", "a $` .5`$ b\n"),
        ("a $`.5`$ b", "a $`.5`$ b\n"),
        ("```math\n\\text{$$}\n```", "```math\n\\text{$$}\n```\n"),
        (
            "> [!NOTE]\n> a\n>\n> > [!NOTE]\n> > b",
            "> [!NOTE]\n> a\n>\n> > [!NOTE]\n> > b\n",
        ),
    ] {
        let model = parse_markdown(markdown).value;
        let back = emit_markdown(&model).value;
        assert_eq!(back, emitted, "{markdown}");
        assert_eq!(parse_markdown(&back).value, model, "{markdown}");
    }
}
