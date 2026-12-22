//! Tests of reading Markdown into the model, and of its lint.

use super::convert::split_row;
use super::lint::lint_leading_toc;
use super::*;
use crate::model::{AlertKind, Alignment, List, ListItem, ListKind, Table};
use formwork_core::diagram::NoRenderer;

fn blocks(src: &str) -> Vec<Block> {
    parse(src).value
}

fn warning_ids(src: &str) -> Vec<&'static str> {
    parse(src).warnings.iter().map(|w| w.id).collect()
}

fn lint_ids(src: &str) -> Vec<&'static str> {
    lint_body(src).iter().map(|w| w.id).collect()
}

fn lint_body(src: &str) -> Vec<Warning> {
    let mut warnings = Vec::new();
    lint_leading_toc(parse_tree(&Arena::new(), src, true), &mut warnings);
    warnings
}

fn text(s: &str) -> Inline {
    Inline::Text(s.to_string())
}

fn para(content: Vec<Inline>) -> Block {
    Block::Paragraph(content)
}

fn item(task: Option<bool>, content: Vec<Block>) -> ListItem {
    ListItem { task, content }
}

#[test]
fn headings_and_paragraphs() {
    assert_eq!(
        blocks("# Title\n\nSome *em* and **strong** and `code`.\n"),
        vec![
            Block::Heading {
                level: 1,
                content: vec![text("Title")]
            },
            para(vec![
                text("Some "),
                Inline::Emphasis(vec![text("em")]),
                text(" and "),
                Inline::Strong(vec![text("strong")]),
                text(" and "),
                Inline::Code("code".into()),
                text("."),
            ]),
        ]
    );
}

#[test]
fn inl_12_single_and_double_tilde_strike() {
    let strike = Inline::Strikethrough(vec![text("x")]);
    assert_eq!(blocks("~x~"), vec![para(vec![strike.clone()])]);
    assert_eq!(blocks("~~x~~"), vec![para(vec![strike])]);
}

#[test]
fn txt_04_soft_break_is_space_hard_break_is_kept() {
    assert_eq!(blocks("a\nb"), vec![para(vec![text("a b")])]);
    assert_eq!(
        blocks("a\\\nb"),
        vec![para(vec![text("a"), Inline::LineBreak, text("b")])]
    );
}

#[test]
fn txt_06_non_breaking_spaces_are_kept() {
    let src = "« Bonjour\u{202f}»\u{a0}: oui\u{a0}?";
    assert_eq!(blocks(src), vec![para(vec![text(src)])]);
}

#[test]
fn txt_07_typography_is_kept() {
    let src = "“quoted” – dash — and… \"plain\" 'x' -- ...";
    assert_eq!(blocks(src), vec![para(vec![text(src)])]);
}

#[test]
fn hdg_06_setext_heading() {
    assert_eq!(
        blocks("Title\n=====\n\nSub\n---\n\n---\n"),
        vec![
            Block::Heading {
                level: 1,
                content: vec![text("Title")]
            },
            Block::Heading {
                level: 2,
                content: vec![text("Sub")]
            },
            Block::ThematicBreak,
        ]
    );
}

#[test]
fn lst_02_ordered_list_start() {
    assert_eq!(
        blocks("3. a\n4. b\n"),
        vec![Block::List(List {
            kind: ListKind::Ordered { start: 3 },
            items: vec![
                item(None, vec![para(vec![text("a")])]),
                item(None, vec![para(vec![text("b")])]),
            ],
        })]
    );
}

#[test]
fn lst_03_nested_lists() {
    let inner = Block::List(List {
        kind: ListKind::Ordered { start: 1 },
        items: vec![item(None, vec![para(vec![text("inner")])])],
    });
    assert_eq!(
        blocks("- outer\n  1. inner\n"),
        vec![Block::List(List {
            kind: ListKind::Bullet,
            items: vec![item(None, vec![para(vec![text("outer")]), inner])],
        })]
    );
}

#[test]
fn lst_04_item_with_several_blocks() {
    assert_eq!(
        blocks("- one\n\n  two\n\n  ```\n  code\n  ```\n"),
        vec![Block::List(List {
            kind: ListKind::Bullet,
            items: vec![item(
                None,
                vec![
                    para(vec![text("one")]),
                    para(vec![text("two")]),
                    Block::CodeBlock {
                        language: None,
                        code: "code".into()
                    },
                ]
            )],
        })]
    );
}

#[test]
fn lst_05_loose_and_tight_lists_give_the_same_model() {
    assert_eq!(blocks("- a\n- b\n"), blocks("- a\n\n- b\n"));
}

#[test]
fn lst_06_task_list() {
    assert_eq!(
        blocks("- [ ] todo\n- [x] done\n- plain\n"),
        vec![Block::List(List {
            kind: ListKind::Bullet,
            items: vec![
                item(Some(false), vec![para(vec![text("todo")])]),
                item(Some(true), vec![para(vec![text("done")])]),
                item(None, vec![para(vec![text("plain")])]),
            ],
        })]
    );
}

#[test]
fn enc_03_tab_indentation_counts_as_four_columns() {
    let nested = blocks("- a\n\t- b\n");
    assert_eq!(nested, blocks("- a\n    - b\n"));
    let Block::List(list) = &nested[0] else {
        panic!("expected a list");
    };
    assert!(matches!(list.items[0].content[1], Block::List(_)));
}

#[test]
fn cod_08_indented_code_block() {
    assert_eq!(
        blocks("    let x = 1;\n    let y = 2;\n"),
        vec![Block::CodeBlock {
            language: None,
            code: "let x = 1;\nlet y = 2;".into()
        }]
    );
}

#[test]
fn fenced_code_block_with_language() {
    assert_eq!(
        blocks("```rust title=\"x\"\nfn main() {}\n```\n"),
        vec![Block::CodeBlock {
            language: Some("rust".into()),
            code: "fn main() {}".into()
        }]
    );
}

#[test]
fn quote_nests() {
    assert_eq!(
        blocks("> a\n>\n> > b\n"),
        vec![Block::Quote(vec![
            para(vec![text("a")]),
            Block::Quote(vec![para(vec![text("b")])]),
        ])]
    );
}

#[test]
fn quo_03_github_alerts() {
    for (name, kind) in [
        ("NOTE", AlertKind::Note),
        ("TIP", AlertKind::Tip),
        ("IMPORTANT", AlertKind::Important),
        ("WARNING", AlertKind::Warning),
        ("CAUTION", AlertKind::Caution),
    ] {
        let out = parse(&format!("> [!{name}]\n> Careful\n"));
        assert_eq!(
            out.value,
            vec![Block::Alert {
                kind,
                content: vec![para(vec![text("Careful")])]
            }]
        );
        assert!(out.warnings.is_empty());
    }
}

#[test]
fn quo_04_unknown_alert_becomes_note() {
    let out = parse("> [!info]-\n> Hello\n");
    assert_eq!(
        out.value,
        vec![Block::Alert {
            kind: AlertKind::Note,
            content: vec![para(vec![text("Hello")])]
        }]
    );
    assert_eq!(out.warnings[0].id, "QUO-04");
    assert_eq!(out.warnings[0].location, Some(Location::Line(1)));
}

#[test]
fn quo_04_bold_note_stays_a_quote() {
    let out = parse("> **Note**\n> Hello\n");
    assert!(matches!(out.value[0], Block::Quote(_)));
    assert!(out.warnings.is_empty());
}

#[test]
fn table_with_alignments() {
    let cell = |s: &str| vec![text(s)];
    assert_eq!(
        blocks("| a | b | c | d |\n|---|:--|:-:|--:|\n| 1 | 2 | 3 | 4 |\n"),
        vec![Block::Table(Table {
            alignments: vec![
                Alignment::None,
                Alignment::Left,
                Alignment::Center,
                Alignment::Right
            ],
            header: vec![cell("a"), cell("b"), cell("c"), cell("d")],
            rows: vec![vec![cell("1"), cell("2"), cell("3"), cell("4")]],
        })]
    );
}

#[test]
fn table_cell_line_break() {
    let Block::Table(table) = &blocks("| a |\n|---|\n| x<br>y |\n")[0] else {
        panic!("expected a table");
    };
    assert_eq!(
        table.rows[0][0],
        vec![text("x"), Inline::LineBreak, text("y")]
    );
}

#[test]
fn tbl_08_long_rows_keep_their_extra_cells() {
    let cell = |s: &str| vec![text(s)];
    let out =
        parse("| A | B |\n|---|:-:|\n| x |\n| une cellule | deux | trois |\n| 1 | 2 | 3 | 4 |\n");
    assert_eq!(
        out.value,
        vec![Block::Table(Table {
            alignments: vec![
                Alignment::None,
                Alignment::Center,
                Alignment::None,
                Alignment::None
            ],
            header: vec![cell("A"), cell("B"), vec![], vec![]],
            rows: vec![
                vec![cell("x"), vec![], vec![], vec![]],
                vec![cell("une cellule"), cell("deux"), cell("trois"), vec![]],
                vec![cell("1"), cell("2"), cell("3"), cell("4")],
            ],
        })]
    );
    // One warning per table, at the first long row.
    assert_eq!(out.warnings.len(), 1);
    assert_eq!(out.warnings[0].id, "TBL-08");
    assert_eq!(out.warnings[0].location, Some(Location::Line(4)));
}

#[test]
fn tbl_08_extra_cells_are_inline_markdown() {
    let Block::Table(table) = &blocks("| A |\n|---|\n| a | `x \\| y` | **b** \\| c\n")[0] else {
        panic!("expected a table");
    };
    assert_eq!(
        table.rows[0],
        vec![
            vec![text("a")],
            vec![Inline::Code("x | y".into())],
            vec![Inline::Strong(vec![text("b")]), text(" | c")],
        ]
    );
}

#[test]
fn tbl_08_extra_cells_in_a_quote_keep_their_warning_lines() {
    let out = parse("text\n\n> | A |\n> |---|\n> | a | <span>b</span> |\n");
    let Block::Quote(quote) = &out.value[1] else {
        panic!("expected a quote");
    };
    let Block::Table(table) = &quote[0] else {
        panic!("expected a table");
    };
    assert_eq!(table.rows[0], vec![vec![text("a")], vec![text("b")]]);
    let lines: Vec<_> = out.warnings.iter().map(|w| (w.id, &w.location)).collect();
    let line = Some(Location::Line(5));
    assert_eq!(
        lines,
        [("HTM-01", &line), ("HTM-01", &line), ("TBL-08", &line)]
    );
}

#[test]
fn tbl_08_backslash_before_an_escaped_pipe_is_no_extra_cell() {
    let out = parse("| A | B |\n|---|---|\n| a \\\\| b | c |\n");
    let Block::Table(table) = &out.value[0] else {
        panic!("expected a table");
    };
    assert_eq!(table.rows[0].len(), 2);
    assert_eq!(table.header.len(), 2);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn tbl_03_split_row_follows_gfm() {
    assert_eq!(split_row("| a | b |"), ["a", "b"]);
    assert_eq!(split_row("a | b"), ["a", "b"]);
    assert_eq!(split_row("| a \\| b | |"), ["a \\| b", ""]);
    assert_eq!(split_row("| a \\\\| b |"), ["a \\\\| b"]);
    // A pipe splits cells even inside a code span.
    assert_eq!(split_row("| `x|y` |"), ["`x", "y`"]);
}

#[test]
fn check_reports_file_lines() {
    let warnings = check(
        "---\ntitle: T\n---\n| A |\n|---|\n| a | b |\n",
        &Default::default(),
        &NoRenderer,
    )
    .expect("valid");
    assert_eq!(warnings[0].id, "TBL-08");
    assert_eq!(warnings[0].location, Some(Location::Line(6)));
}

#[test]
fn brk_02_page_break_markers() {
    let expected = vec![Block::PageBreak];
    assert_eq!(blocks("<!-- pagebreak -->"), expected);
    assert_eq!(blocks("\\newpage"), expected);
}

#[test]
fn toc_marker() {
    assert_eq!(blocks("<!-- toc -->"), vec![Block::Toc]);
}

#[test]
fn htm_02_other_comment() {
    let out = parse("<!-- remember this -->\n\ntext <!-- inline --> more\n");
    assert_eq!(
        out.value,
        vec![
            Block::Comment("remember this".into()),
            para(vec![
                text("text "),
                Inline::Comment("inline".into()),
                text(" more")
            ]),
        ]
    );
    assert!(out.warnings.is_empty());
}

#[test]
fn htm_01_inline_tags() {
    let src = "<u>a</u> H<sub>2</sub>O x<sup>2</sup> <kbd>Ctrl</kbd> l1<br>l2 <br/>";
    assert_eq!(
        blocks(src),
        vec![para(vec![
            Inline::Underline(vec![text("a")]),
            text(" H"),
            Inline::Subscript(vec![text("2")]),
            text("O x"),
            Inline::Superscript(vec![text("2")]),
            text(" "),
            Inline::Code("Ctrl".into()),
            text(" l1"),
            Inline::LineBreak,
            text("l2 "),
            Inline::LineBreak,
        ])]
    );
    assert!(warning_ids(src).is_empty());
}

#[test]
fn htm_01_formatting_inside_underline() {
    assert_eq!(
        blocks("<u>a **b**</u>"),
        vec![para(vec![Inline::Underline(vec![
            text("a "),
            Inline::Strong(vec![text("b")])
        ])])]
    );
}

#[test]
fn inl_04_fallback_tags_are_formatting() {
    let src = "a<strong>\"b\"</strong>c <em>(d)</em> <del>e</del>";
    assert_eq!(
        blocks(src),
        vec![para(vec![
            text("a"),
            Inline::Strong(vec![text("\"b\"")]),
            text("c "),
            Inline::Emphasis(vec![text("(d)")]),
            text(" "),
            Inline::Strikethrough(vec![text("e")]),
        ])]
    );
    assert!(warning_ids(src).is_empty());
}

#[test]
fn lst_10_empty_comment_separates_lists() {
    let item = |s: &str| item(None, vec![para(vec![text(s)])]);
    let list = |s: &str| {
        Block::List(List {
            kind: ListKind::Bullet,
            items: vec![item(s)],
        })
    };
    assert_eq!(
        blocks("- a\n\n<!-- -->\n\n- b\n"),
        vec![list("a"), list("b")]
    );
}

#[test]
fn htm_01_unsupported_inline_tag_keeps_text() {
    let src = "a <span>b</span> c";
    assert_eq!(blocks(src), vec![para(vec![text("a b c")])]);
    assert_eq!(warning_ids(src), ["HTM-01", "HTM-01"]);
}

#[test]
fn htm_01_unclosed_tag_keeps_text() {
    let out = parse("a <u>b");
    assert_eq!(out.value, vec![para(vec![text("a b")])]);
    assert_eq!(out.warnings[0].id, "HTM-01");
}

#[test]
fn htm_01_html_block_keeps_text() {
    let out = parse("<details>\n<summary>More</summary>\n</details>\n");
    assert_eq!(out.value, vec![para(vec![text("More")])]);
    assert_eq!(out.warnings[0].id, "HTM-01");
    assert_eq!(out.warnings[0].location, Some(Location::Line(1)));
}

#[test]
fn tbl_09_html_tables_are_kept_as_canonical_html() {
    let out = parse(concat!(
        "Text.\n\n<!-- note -->\n<table class=\"x\">\n<caption>Cap</caption>\n",
        "<tr><td rowspan=2>a</td></tr>\n</table>\n<div>after</div>\n"
    ));
    assert_eq!(
        out.value,
        vec![
            para(vec![text("Text.")]),
            Block::Comment("note".into()),
            Block::Html("<table>\n<tr><td>a</td></tr>\n</table>".into()),
            para(vec![text("Cap")]),
            para(vec![text("after")]),
        ]
    );
    let warnings: Vec<_> = out.warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(
        warnings,
        [
            "HTM-01.attribute",
            "HTM-01.tag",
            "HTM-01.tag",
            // `rowspan=2` in a one-row table.
            "TBL-09.span",
            "HTM-01.html",
            "HTM-01.html"
        ]
    );
    assert!(
        out.warnings
            .iter()
            .all(|w| w.location == Some(Location::Line(4)))
    );
}

#[test]
fn lnk_04_reference_links_and_autolinks() {
    let link = |url: &str, title: Option<&str>, content: &str| Inline::Link {
        url: url.into(),
        title: title.map(Into::into),
        content: vec![text(content)],
    };
    assert_eq!(
        blocks("[ref][a] <https://b.example> https://c.example\n\n[a]: https://a.example \"T\"\n"),
        vec![para(vec![
            link("https://a.example", Some("T"), "ref"),
            text(" "),
            link("https://b.example", None, "https://b.example"),
            text(" "),
            link("https://c.example", None, "https://c.example"),
        ])]
    );
}

#[test]
fn inline_link_keeps_formatting_and_internal_anchor() {
    assert_eq!(
        blocks("[**x**](#intro)"),
        vec![para(vec![Inline::Link {
            url: "#intro".into(),
            title: None,
            content: vec![Inline::Strong(vec![text("x")])],
        }])]
    );
}

#[test]
fn image() {
    assert_eq!(
        blocks("![alt *text*](a.png \"Title\")"),
        vec![para(vec![Inline::Image {
            src: "a.png".into(),
            alt: "alt text".into(),
            title: Some("Title".into()),
        }])]
    );
}

#[test]
fn footnote_is_inlined_at_its_reference() {
    assert_eq!(
        blocks("Text[^n].\n\n[^n]: The note.\n"),
        vec![para(vec![
            text("Text"),
            Inline::Footnote(vec![para(vec![text("The note.")])]),
            text("."),
        ])]
    );
}

#[test]
fn ftn_01_footnote_cycle_is_cut_with_warning() {
    let out = parse("x[^1]\n\n[^1]: self[^1]\n");
    assert_eq!(
        out.value,
        vec![para(vec![
            text("x"),
            Inline::Footnote(vec![para(vec![text("self")])])
        ])]
    );
    assert_eq!(warning_ids("x[^1]\n\n[^1]: self[^1]\n"), ["FTN-01"]);
    assert_eq!(out.warnings[0].location, Some(Location::Line(3)));
}

#[test]
fn ftn_02_unreferenced_footnote_is_dropped_with_warning() {
    let out = parse("text\n\n[^a]: unused\n");
    assert_eq!(out.value, vec![para(vec![text("text")])]);
    assert_eq!(out.warnings[0].id, "FTN-02");
    assert_eq!(out.warnings[0].location, Some(Location::Line(3)));
}

#[test]
fn quo_04_custom_alert_title_becomes_bold_paragraph() {
    let out = parse("> [!NOTE] Custom title\n> Body\n");
    assert_eq!(
        out.value,
        vec![Block::Alert {
            kind: AlertKind::Note,
            content: vec![
                para(vec![Inline::Strong(vec![text("Custom title")])]),
                para(vec![text("Body")]),
            ]
        }]
    );
    assert_eq!(out.warnings[0].id, "QUO-04");
}

#[test]
fn inl_09_formatting_inside_kbd_is_dropped() {
    let out = parse("<kbd>**Ctrl**</kbd>");
    assert_eq!(out.value, vec![para(vec![Inline::Code("Ctrl".into())])]);
    assert_eq!(out.warnings[0].id, "INL-09");
}

#[test]
fn htm_02_comment_followed_by_text_in_one_html_block() {
    let out = parse("<!-- pagebreak -->\n<div>text</div>\n");
    assert_eq!(out.value, vec![Block::PageBreak, para(vec![text("text")])]);
    assert_eq!(out.warnings[0].id, "HTM-01");
}

#[test]
fn brk_02_inline_page_break_marker_warns() {
    let out = parse("text <!-- pagebreak -->\n");
    assert_eq!(
        out.value,
        vec![para(vec![
            text("text "),
            Inline::Comment("pagebreak".into())
        ])]
    );
    assert_eq!(out.warnings[0].id, "BRK-02");
}

#[test]
fn mth_01_prices_and_variables_are_not_math() {
    // The probes of the WP-48 spike.
    for src in [
        "It costs $5 and $10.",
        "Pay $5, then $10 more.",
        "$10-$20",
        "$100/$200",
        "US$5 and US$10",
        "$5–$10",
        "cost $5/month or $50/year",
        "The $HOME and $PATH variables",
        "a $ sign and another $ sign",
        "price $ 5 $ here",
        "$x $ y",
        "$x$5",
        "`$x$`",
        r"\$x\$",
    ] {
        let parsed = blocks(src);
        assert!(
            !format!("{parsed:?}").contains("Math("),
            "{src}: {parsed:?}"
        );
    }
}

/// The MTH-01 corpus: business text in French and English, each case with the
/// formulas it holds. `\u{a0}` and `\u{202f}` are French no-break spaces.
const AMOUNTS: &[(&str, &[&str])] = &[
    // Currencies and units: text.
    (
        "Montants en M$. Le matériel d'Acme représente 12 217 M$ sur 5 ans.",
        &[],
    ),
    (
        "Montants en M$.\u{a0}Le matériel représente 12\u{202f}217\u{a0}M$ sur 5\u{a0}ans.",
        &[],
    ),
    ("Budget 2027 : 5 k€, 3 M$, 2 k$ et 4 £ par poste.", &[]),
    ("Orbis paie US$5 et CA$7, puis 10 US$ et 12 CA$.", &[]),
    ("Globex costs $5–$10 a seat, or $50 a year.", &[]),
    ("Le prix (5 $) passe à (7 $) en 2027.", &[]),
    ("Le prix (5\u{a0}$) passe à (7\u{a0}$) en 2027.", &[]),
    ("Le prix est de 7 $, soit 0,5 M$ par an.", &[]),
    ("Le prix (7\u{a0}$), soit 5$/mois.", &[]),
    ("Coût : 7 $; total : 9 M$ ! Puis 3 $: soit 2 k$.", &[]),
    ("Abonnement à 5$/mois ou 50$/an.", &[]),
    ("Le prix est de 5 $/mois, soit 60$/an.", &[]),
    ("Prix 5\u{a0}$/mois et 3$/an.", &[]),
    ("Une hausse de 5 % à 12 M$ et de 3 % à 4 M$.", &[]),
    ("Un débit de 5 Mo/s pour 3 M$, 2 kg pour 4 k$.", &[]),
    ("the $n$th row, then $x$2", &[]),
    // Other inline Markdown around amounts stays.
    ("En **M$**, le *total* est 12 M$.", &[]),
    ("[Tarifs en M$](https://acme.example/tarifs) et 5 M$.", &[]),
    // URLs, code, link titles, tables and footnotes.
    (
        "Voir https://acme.example/prix?a=5M$&b=3M$ pour le détail.",
        &[],
    ),
    ("Voir <https://acme.example/$x$> et 5 M$.", &[]),
    (
        "[Lien](https://acme.example/a$b$c \"5 M$ et $x$\") à 3 M$.",
        &[],
    ),
    ("Code `5 M$ et $x$` et `12 M$`.", &[]),
    ("```\ntotal = 5 M$ + $x$\n```\n", &[]),
    (
        "| Poste | Montant |\n| --- | --- |\n| Matériel | 12 217 M$ ou 3 M$ |\n\
         | Services \\| conseil | 5 k$ et 2 k$ |\n",
        &[],
    ),
    ("Le coût[^1].\n\n[^1]: En M$, soit 12 M$ sur 5 ans.\n", &[]),
    (
        "Le coût[^1].\n\n[^1]: En M$, soit 12 M$.\n\nMontants en M$. Total 3 M$.\n",
        &[],
    ),
    // Formulas next to amounts.
    (r"Le coût $C = n \cdot p$ vaut 5 M$.", &[r"C = n \cdot p"]),
    ("Pour 5 M$, la marge $m$ suffit.", &["m"]),
    ("Avec $x$ et 3 M$ en plus de $y$.", &["x", "y"]),
    ("«\u{a0}$x$\u{a0}» vaut 12\u{a0}M$.", &["x"]),
    (r"Une remise de $r = 5\%$ sur 12 M$.", &[r"r = 5\%"]),
    (
        "| Formule | Montant |\n| --- | --- |\n| $a + b$ | 5 M$ |\n",
        &["a + b"],
    ),
    ("Le gain[^1].\n\n[^1]: Soit $g$ sur 12 M$.\n", &["g"]),
    ("Étape 2 $x$ et P1 $(a+b)$ pour 7 $.", &["x", "(a+b)"]),
    // French open intervals.
    ("Pour $]0,1[$ et $]a,b]$, soit 5 M$.", &["]0,1[", "]a,b]"]),
];

#[test]
fn mth_01_amounts_are_text_next_to_formulas() {
    for (src, expected) in AMOUNTS {
        assert_eq!(formulas(src), *expected, "{src}");
        // Text reads as with math off: nothing else changes.
        if expected.is_empty() {
            assert_eq!(blocks(src), parse_with_math(src, false).value, "{src}");
        }
        let warnings = check(src, &Default::default(), &NoRenderer).unwrap();
        assert!(warnings.is_empty(), "{src}: {warnings:?}");
    }
}

#[test]
fn mth_01_an_amount_lets_a_later_dollar_open_a_formula() {
    assert_eq!(
        blocks("En M$ (**$x$**) et 5 M$."),
        [para(vec![
            text("En M$ ("),
            Inline::Strong(vec![Inline::Math("x".into())]),
            text(") et 5 M$.")
        ])]
    );
}

#[test]
fn mth_01_text_dollars_before_a_formula_leave_it_a_formula() {
    assert_eq!(
        formulas(r#"Next to text: x$^2$ and $2$x and ($x$) and "$y$"."#),
        ["x", "y"]
    );
    assert_eq!(
        formulas("5 M$ et 3 M$, puis $a$ et 2 M$ ($b$)."),
        ["a", "b"]
    );
}

/// [`parse_tree`] as 4.0.4 ran it: one round per text formula of a block.
fn parse_tree_by_rounds<'a>(arena: &'a Arena<'a>, text: &str) -> &'a AstNode<'a> {
    let mut text = text.to_owned();
    loop {
        let root = parse_document(arena, &text, &options(true));
        let mut openers: Vec<usize> = text_formulas(root, &text)
            .into_iter()
            .map(|(open, _)| open)
            .collect();
        openers.sort_unstable();
        if openers.is_empty() {
            return root;
        }
        text = escape_at(&text, &openers);
    }
}

/// The nodes of a tree, in order, with their values.
fn tree_nodes<'a>(root: &'a AstNode<'a>) -> Vec<String> {
    root.descendants()
        .map(|node| format!("{:?}", node.data.borrow().value))
        .collect()
}

/// Asserts that [`parse_tree`] reads as the rounds do `count` texts made of `pieces`,
/// each between one of `before` and one of `after`.
fn assert_one_pass_reads_as_rounds(pieces: &[&str], before: &[&str], after: &[&str], count: usize) {
    let mut seed: u64 = 7;
    let mut next = |below: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    for _ in 0..count {
        let mut text = before[next(before.len())].to_owned();
        for _ in 0..next(16) + 4 {
            text.push_str(pieces[next(pieces.len())]);
        }
        text.push_str(after[next(after.len())]);
        let (fast, rounds) = (Arena::new(), Arena::new());
        assert_eq!(
            tree_nodes(parse_tree(&fast, &text, true)),
            tree_nodes(parse_tree_by_rounds(&rounds, &text)),
            "{text:?}"
        );
    }
}

#[test]
fn mth_01_text_dollars_found_without_rounds_are_those_the_rounds_find() {
    let pieces = [
        "x", "$", "$", "y", " ", ".", "2", "\\$", "*", "\n", "M$", "(", ")", ",", "\u{a0}", "-",
        "`", ">", "\n\n", "- ",
    ];
    assert_one_pass_reads_as_rounds(&pieces, &[""], &[""], 3000);
}

#[test]
fn mth_01_links_colons_and_cells_need_no_rounds_either() {
    let pieces = [
        "x",
        "$",
        "$",
        " ",
        "2",
        "\\$",
        "M$",
        ":",
        "|",
        "\\|",
        "\\\\|",
        "[",
        "]",
        "](",
        "](u$)",
        "![",
        "[a]",
        "](u \"t$\")",
        "(x$)",
        "'",
        ")",
        "\n",
        "\r\n",
        "*",
        "[[",
        "![a](u$ 't$')",
        "\u{b}",
        "\u{c}",
    ];
    let before = ["", "", "| a | b |\n|---|---|\n| ", "- ", "# ", "1. x\n   "];
    let after = ["", "", "\n\n[a]: /u\n"];
    assert_one_pass_reads_as_rounds(&pieces, &before, &after, 3000);
}

#[test]
fn mth_01_code_spans_escapes_and_tags_need_no_rounds_either() {
    let pieces = [
        "x",
        "$",
        "$",
        " ",
        "2",
        "M$",
        "$ ",
        "`",
        "``",
        "`x$`",
        "$`",
        "`$",
        "$`x`$",
        "\\",
        "\\$",
        "\\*",
        "\\`",
        "\\]",
        "\\\n",
        "\\|",
        "\\\\|",
        "<br>",
        "</u>",
        "<",
        "[",
        "](u)",
        "](u \"\\\"$\")",
        "\u{b}",
        "\u{c}",
        "*",
        ".",
        "\n",
    ];
    let before = ["", "", "| a | b |\n|---|---|\n| ", "> ", "- "];
    let after = ["", "`", "\n\n[a]: /u\n"];
    assert_one_pass_reads_as_rounds(&pieces, &before, &after, 3000);
    // comrak takes a vertical tab or a form feed for no space beside a `$`.
    let pieces = ["$", "a", "5", "\u{b}", "\u{c}", " ", "`c` "];
    assert_one_pass_reads_as_rounds(&pieces, &["", "`c` "], &[""], 1000);
    // After `\\`, a `$` opens a formula but closes none.
    assert_one_pass_reads_as_rounds(&["$\\\\$. ", "$.", "$", "a "], &[""], &[""], 1000);
}

#[test]
fn mth_01_amounts_beside_code_escapes_and_tags_take_one_round() {
    for src in [
        "`a$b` 5 M$, 3 M$, 2 M$, $x$",
        r"\* 5 M$, 3 M$, 2 M$ \_ $x$",
        r"5 M$, 3 M$, 2 M$, [\]a$](u) `c` 3 M$, $x$",
        "5 M$<br>3 M$<br/>2 M$</u> 4 M$",
        "| a |\n|---|\n| 5 M$, 3 M$<br>4 M$, `a\\|b$` 2 M$ |\n",
        "| a |\n|---|\n| 5 M$ \\\\| 3 M$ \\| 4 M$, 2 M$ |\n",
    ] {
        let text_dollars = |text: &str| {
            let arena = Arena::new();
            let root = parse_document(&arena, text, &options(true));
            let blocks = text_formulas(root, text).into_iter();
            blocks
                .flat_map(|(_, block)| block_text_openers(text, block).expect(src))
                .collect::<Vec<usize>>()
        };
        let openers = text_dollars(src);
        assert!(!openers.is_empty(), "{src}");
        let escaped = escape_at(src, &openers);
        assert_eq!(text_dollars(&escaped), [0; 0], "{src}");
    }
}

#[test]
fn mth_01_escaped_pipes_before_a_dollar_leave_it_in_its_place() {
    // Each cell with its formulas and its text.
    let cases: &[(&str, &[&str], &str)] = &[
        (
            r"\| 5 M$, $x$ \| 3 M$, $y$",
            &["x", "y"],
            "| 5 M$, $x$ | 3 M$, $y$",
        ),
        (r"\|\|$x$\|\|a$b$ \| $z$", &["x", "z"], "||$x$||a$b$ | $z$"),
        (
            r"$a\|b$ \| 5$ \| $c\|d$",
            &["a|b", "c|d"],
            "$a|b$ | 5$ | $c|d$",
        ),
        (
            "é\\|€ 5\u{a0}M$ \\| 漢$x$ \\| $y$",
            &["y"],
            "é|€ 5\u{a0}M$ | 漢$x$ | $y$",
        ),
        (
            r"`a\|$b$` 5 M$ \| 3 M$ $x$",
            &["x"],
            "a|$b$ 5 M$ | 3 M$ $x$",
        ),
        (r"\$5 \| 5 M$ \| \$ $x$", &["x"], "$5 | 5 M$ | $ $x$"),
        (
            r"&amp;\|5 M$ &#36; \| 3 M$, $x$",
            &["x"],
            "&|5 M$ $ | 3 M$, $x$",
        ),
        (r"$$x$$ \| 5 M$ \| 3 M$", &["x"], "$$x$$ | 5 M$ | 3 M$"),
        (r"$x \| 5 $ \| 3 M$, $", &[], "$x | 5 $ | 3 M$, $"),
        // Backslashes pair from the left: `\\|` is a backslash, then a pipe.
        (r"q \\| 5 M$, 3 M$", &[], r"q \| 5 M$, 3 M$"),
        (
            r"\\| 5 M$, 3 M$, $x$ \\\| 2 M$, 1 M$",
            &["x"],
            r"\| 5 M$, 3 M$, $x$ \| 2 M$, 1 M$",
        ),
        (
            r"\\\\| 5 M$, 3 M$ \| 2 M$, $y$",
            &["y"],
            r"\\| 5 M$, 3 M$ | 2 M$, $y$",
        ),
        (
            r"`a\\|$b$` 5 M$, 3 M$ \\| $x$",
            &["x"],
            r"a\\|$b$ 5 M$, 3 M$ \| $x$",
        ),
    ];
    for (cell, math, plain) in cases {
        // Twice in the row: the second cell is read from its own start.
        let table = format!("| a | b |\n|---|---|\n| {cell} | {cell} |\n");
        assert_eq!(formulas(&table), [*math, *math].concat(), "{cell}");
        let arena = Arena::new();
        let cells: Vec<String> = parse_tree(&arena, &table, true)
            .descendants()
            .filter(|node| matches!(node.data.borrow().value, NodeValue::TableCell))
            .skip(2)
            .map(plain_text)
            .collect();
        assert_eq!(cells, [*plain, *plain], "{cell}");
    }
}

#[test]
fn mth_01_many_amounts_in_one_block_parse_in_linear_time() {
    // One round per amount took 15 s in a release build for the first one.
    for (amounts, last, count) in [
        ("x$y$", "", 3000),
        ("a$b", "", 2000),
        (r"5 M$, 3 M$, `a` \* <br>", "", 300),
        // Each `$5` waits for the last amount to know what it opens.
        ("US$5, ", "a$b", 8000),
    ] {
        crate::linear_time::assert_linear(count, |n| {
            let blocks = parse(&(amounts.repeat(n) + last)).value;
            assert!(!format!("{blocks:?}").contains("Math("));
        });
    }
}

#[test]
fn mth_01_math_follows_the_pandoc_rules() {
    let math = |latex: &str| Inline::Math(latex.into());
    assert_eq!(
        blocks("$x$ is a variable"),
        [para(vec![math("x"), text(" is a variable")])]
    );
    assert_eq!(
        blocks("$a$-$b$"),
        [para(vec![math("a"), text("-"), math("b")])]
    );
    assert_eq!(
        blocks(r"Use $\alpha$, $\beta$."),
        [para(vec![
            text("Use "),
            math(r"\alpha"),
            text(", "),
            math(r"\beta"),
            text(".")
        ])]
    );
    assert_eq!(blocks("$`a+b`$"), [para(vec![math("a+b")])]);
    // The false positives: the one the spike found, and a spaced `$` before a suffix
    // amount. `\$` forces text.
    assert_eq!(
        blocks("from $10 to 20$ more"),
        [para(vec![text("from "), math("10 to 20"), text(" more")])]
    );
    assert_eq!(formulas("$5, or 3 M$ a seat"), ["5, or 3 M"]);
    assert_eq!(formulas("5 $US, soit 12 M$."), ["US, soit 12 M"]);
    assert_eq!(formulas("$5–$10 et 10 k$."), ["10 et 10 k"]);
    assert!(formulas(r"from \$10 to 20$, \$5, or 3 M$, 5 \$US, \$5–\$10").is_empty());
}

#[test]
fn mth_02_display_math_alone_in_its_paragraph_is_a_block() {
    let display = |latex: &str| vec![Block::Math(latex.into())];
    assert_eq!(blocks("$$x^2$$"), display("x^2"));
    assert_eq!(blocks("$$\nx^2\n$$\n"), display("x^2"));
    assert_eq!(blocks("```math\na \\\\ b\n```\n"), display(r"a \\ b"));
    // Display math among other content is inline.
    assert_eq!(
        blocks("a $$x$$ b"),
        [para(vec![text("a "), Inline::Math("x".into()), text(" b")])]
    );
    assert_eq!(
        blocks("$$a$$ $$b$$"),
        [para(vec![
            Inline::Math("a".into()),
            text(" "),
            Inline::Math("b".into())
        ])]
    );
}

#[test]
fn enc_02_crlf_math_reads_as_lf() {
    // A multi-line display block: its LaTeX keeps no `\r`.
    let crlf = "$$\r\na \\\\\r\nb\r\n$$\r\n";
    assert_eq!(blocks(crlf), blocks("$$\na \\\\\nb\n$$\n"));
    assert_eq!(blocks(crlf), [Block::Math("a \\\\\nb".into())]);
    assert_eq!(blocks("x $a\r\nb$"), blocks("x $a\nb$"));
}

#[test]
fn mth_01_math_off_keeps_dollars_as_text() {
    let src = "$x$ and $$y$$\n\n```math\nz\n```\n";
    assert_eq!(
        parse_with_math(src, false).value,
        [
            para(vec![text("$x$ and $$y$$")]),
            Block::CodeBlock {
                language: Some("math".into()),
                code: "z".into()
            }
        ]
    );
}

#[test]
fn mth_02_a_refused_formula_warns_with_its_line() {
    let out = parse("a\n\nb $\\foo{x}$\n\n$$\n\\bar\n$$\n\n$x$\n");
    let refused: Vec<_> = out
        .warnings
        .iter()
        .map(|w| (w.id, w.location.clone(), w.message.clone()))
        .collect();
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert_eq!(refused[0].0, "MTH-02");
    assert_eq!(refused[0].1, Some(Location::Line(3)));
    assert!(refused[0].2.contains(r"`\foo{x}`"), "{}", refused[0].2);
    assert_eq!(refused[1].1, Some(Location::Line(5)));
    // `formwork check` reports them too, unless math is off.
    assert_eq!(
        check("$\\foo$\n", &Default::default(), &NoRenderer).unwrap()[0].id,
        "MTH-02"
    );
    assert!(
        check(
            "---\nformwork:\n  math: false\n---\n$\\foo$\n",
            &Default::default(),
            &NoRenderer
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn mth_04_formulas_of_a_value() {
    assert_eq!(formulas("Energy $E=mc^2$ and $x$"), ["E=mc^2", "x"]);
    assert!(formulas("It costs $5 and $10").is_empty());
}

#[test]
fn warnings_carry_lines() {
    let out = parse("a\n\nb <span>c</span>\n");
    assert_eq!(out.warnings[0].location, Some(Location::Line(3)));
}

#[test]
fn fld_02_leading_link_list() {
    for title in ["Table of contents", "Sommaire"] {
        let src = format!("# Doc\n\n## {title}\n\n- [A](#a)\n- [B](#b)\n\n## A\n");
        assert_eq!(lint_ids(&src), ["FLD-02"], "{title}");
    }
    assert!(lint_ids("# Doc\n\n## Notes\n\n- [A](#a)\n").is_empty());
    assert!(lint_ids("# Doc\n\ntext\n\n## Sommaire\n\n- [A](#a)\n").is_empty());
    assert!(lint_ids("## Sommaire\n\n- plain\n").is_empty());
}

#[test]
fn hdg_04_manual_number() {
    assert!(has_manual_number("1.2 Scope"));
    assert!(has_manual_number("1. Intro"));
    assert!(!has_manual_number("2024 results"));
    assert!(!has_manual_number("Scope 1.2"));
}

#[test]
fn lnk_08_relative_md_link() {
    for url in ["other.md", "docs/b.md#sec", "c.markdown"] {
        assert!(is_relative_md_link(url), "{url}");
    }
    for url in ["https://a.example/b.md", "#a", "b.pdf", "mailto:a@b.c"] {
        assert!(!is_relative_md_link(url), "{url}");
    }
}

#[test]
fn img_08_remote_image() {
    for url in [
        "https://a.example/x.png",
        "ftp://a.example/x.png",
        "//a.example/x.png",
    ] {
        assert!(is_remote(url), "{url}");
    }
    assert!(!is_remote("x.png"));
}

#[test]
fn lnk_10_script_links_keep_their_text_only() {
    let src = "[a](javascript:alert(1)) [b](  VBScript:x) <data:text/html,x> \
               [c](jav&#x61;script:y) [d](https://a.example) [e](#x)\n";
    let out = parse(src);
    let ids: Vec<_> = out.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["LNK-10"; 4]);
    let Block::Paragraph(content) = &out.value[0] else {
        panic!("a paragraph")
    };
    let links: Vec<_> = content
        .iter()
        .filter_map(|inline| match inline {
            Inline::Link { url, .. } => Some(url.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(links, ["https://a.example", "#x"]);
    assert!(inlines_text(content).starts_with("a b data:text/html,x c d"));
    assert_eq!(
        link_scheme("  java\tscript:x").as_deref(),
        Some("javascript")
    );
    assert_eq!(link_scheme("docs/a.md"), None);
    assert_eq!(link_scheme("1x:y"), None);
    // An HTML table's links follow the same rule.
    let table = parse("<table><tr><td><a href=\"vbscript:x\">f</a></td></tr></table>\n");
    let ids: Vec<_> = table.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["LNK-10"]);
    assert!(!format!("{:?}", table.value).contains("Link"));
}

#[test]
fn lint_reports_lines() {
    let warnings = lint_body("# Doc\n\n## Sommaire\n\n- [A](#a)\n");
    assert_eq!(warnings[0].location, Some(Location::Line(3)));
}
