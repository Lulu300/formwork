//! Tests of reading Markdown into the model, and of its lint.

mod math;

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
