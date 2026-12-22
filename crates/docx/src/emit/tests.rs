//! Tests of the canonical Markdown.

use super::*;
use crate::model::ListItem;

fn t(text: &str) -> Inline {
    Inline::Text(text.to_string())
}

fn p(inlines: Vec<Inline>) -> Block {
    Block::Paragraph(inlines)
}

fn item(content: Vec<Block>) -> ListItem {
    ListItem {
        task: None,
        content,
    }
}

fn bullets(items: Vec<ListItem>) -> Block {
    Block::List(List {
        kind: ListKind::Bullet,
        items,
    })
}

fn ordered(start: u32, items: Vec<ListItem>) -> Block {
    Block::List(List {
        kind: ListKind::Ordered { start },
        items,
    })
}

fn link(url: &str, title: Option<&str>, content: Vec<Inline>) -> Inline {
    Inline::Link {
        url: url.to_string(),
        title: title.map(str::to_string),
        content,
    }
}

/// Emits blocks and asserts that no warning was raised.
fn md(blocks: Vec<Block>) -> String {
    let output = emit(&blocks);
    assert!(output.warnings.is_empty(), "{:?}", output.warnings);
    output.value
}

/// Emits one paragraph.
fn para(inlines: Vec<Inline>) -> String {
    md(vec![p(inlines)])
}

/// A one-column table whose only body cell is `cell`.
fn cell_table(cell: Vec<Inline>) -> Block {
    Block::Table(Table {
        alignments: vec![Alignment::None],
        header: vec![vec![t("h")]],
        rows: vec![vec![cell]],
    })
}

#[test]
fn inl_01_nested_formatting() {
    let bold = Inline::Strong(vec![t("a "), Inline::Emphasis(vec![t("b")]), t(" c")]);
    assert_eq!(para(vec![bold]), "**a *b* c**\n");
}

#[test]
fn inl_02_edge_spaces_outside_delimiters() {
    let inlines = vec![t("a"), Inline::Strong(vec![t(" bold ")]), t("b")];
    assert_eq!(para(inlines), "a **bold** b\n");
}

#[test]
fn inl_03_asterisks_never_underscores() {
    let inlines = vec![
        t("foo"),
        Inline::Emphasis(vec![t("bar")]),
        t("baz snake_case_name"),
    ];
    assert_eq!(para(inlines), "foo*bar*baz snake_case_name\n");
}

#[test]
fn inl_04_flanking_fallback() {
    let inlines = vec![t("a"), Inline::Strong(vec![t("\"b\"")]), t("c")];
    assert_eq!(para(inlines), "a<strong>\"b\"</strong>c\n");
    let inlines = vec![t("x"), Inline::Emphasis(vec![t("(y)")]), t("z")];
    assert_eq!(para(inlines), "x<em>(y)</em>z\n");
}

#[test]
fn inl_05_bold_italic() {
    let strong_em = Inline::Strong(vec![Inline::Emphasis(vec![t("x")])]);
    let em_strong = Inline::Emphasis(vec![Inline::Strong(vec![t("x")])]);
    assert_eq!(para(vec![strong_em]), "***x***\n");
    assert_eq!(para(vec![em_strong]), "***x***\n");
}

#[test]
fn inl_06_identical_runs_merged() {
    let inlines = vec![
        Inline::Strong(vec![t("con")]),
        Inline::Strong(vec![t("tract")]),
        t(" "),
        Inline::Emphasis(vec![Inline::Emphasis(vec![t("s")])]),
    ];
    assert_eq!(para(inlines), "**contract** *s*\n");
}

#[test]
fn inl_07_code_with_backticks() {
    assert_eq!(para(vec![Inline::Code("a`b".into())]), "``a`b``\n");
    assert_eq!(para(vec![Inline::Code("`x".into())]), "`` `x ``\n");
    assert_eq!(para(vec![Inline::Code(" a ".into())]), "`  a  `\n");
}

#[test]
fn inl_08_code_span() {
    let inlines = vec![t("run "), Inline::Code("cargo test".into())];
    assert_eq!(para(inlines), "run `cargo test`\n");
}

#[test]
fn inl_09_code_content_is_literal() {
    let inlines = vec![Inline::Code("**not bold** <b>".into())];
    assert_eq!(para(inlines), "`**not bold** <b>`\n");
}

#[test]
fn inl_10_formatting_in_link_text() {
    let inlines = vec![link(
        "https://e.com",
        None,
        vec![Inline::Strong(vec![t("x")])],
    )];
    assert_eq!(para(inlines), "[**x**](https://e.com)\n");
}

#[test]
fn inl_11_html_tags() {
    let inlines = vec![
        Inline::Underline(vec![t("u")]),
        t(" H"),
        Inline::Subscript(vec![t("2")]),
        t("O x"),
        Inline::Superscript(vec![t("3")]),
    ];
    assert_eq!(para(inlines), "<u>u</u> H<sub>2</sub>O x<sup>3</sup>\n");
}

#[test]
fn inl_12_strikethrough() {
    let inlines = vec![Inline::Strikethrough(vec![t("old")]), t(" new")];
    assert_eq!(para(inlines), "~~old~~ new\n");
}

#[test]
fn txt_01_escape_only_where_parsing() {
    let plain = "2 * 3, snake_case, [x], C:\\Users, a < b, ~ 5 min";
    assert_eq!(para(vec![t(plain)]), format!("{plain}\n"));
    let syntax = "*no* `code` [a](b) ~~no~~ \\*";
    assert_eq!(
        para(vec![t(syntax)]),
        "\\*no\\* \\`code\\` \\[a](b) \\~\\~no\\~\\~ \\\\\\*\n"
    );
}

#[test]
fn mth_01_dollars_are_escaped_only_where_they_would_be_math() {
    assert_eq!(
        para(vec![t("It costs $5 and $10.")]),
        "It costs $5 and $10.\n"
    );
    assert_eq!(para(vec![t("text $x$ here")]), "text \\$x\\$ here\n");
    assert_eq!(para(vec![t("a "), Inline::Math("x^2".into())]), "a $x^2$\n");
    assert_eq!(md(vec![Block::Math("x".into())]), "$$\nx\n$$\n");
    let amounts = "Montants en M$. Le total : 12 217 M$, soit 5$/mois.";
    assert_eq!(para(vec![t(amounts)]), format!("{amounts}\n"));
    // A letter or a digit against a formula would make it text.
    let n = || Inline::Math("n".into());
    assert_eq!(
        para(vec![t("the "), n(), t("th row")]),
        "the $n$&#116;h row\n"
    );
    assert_eq!(
        para(vec![t("2"), n(), t(" and "), n(), t("-th")]),
        "&#50;$n$ and $n$-th\n"
    );
}

#[test]
fn lnk_09_plain_emails_stay_readable() {
    let text = "write to jean@example.fr.";
    assert_eq!(para(vec![t(text)]), format!("{text}\n"));
}

#[test]
fn lnk_09_plain_urls_stay_readable() {
    let text = "see https://example.fr and www.example.fr.";
    assert_eq!(para(vec![t(text)]), format!("{text}\n"));
    let heading = Block::Heading {
        level: 1,
        content: vec![t(text)],
    };
    assert_eq!(md(vec![heading]), format!("# {text}\n"));
    let table = cell_table(vec![t(text)]);
    assert_eq!(md(vec![table]), format!("| h |\n| --- |\n| {text} |\n"));
}

#[test]
fn lnk_09_lost_link_still_falls_back() {
    // Glued to a letter, a bare URL would read back as text.
    let inlines = vec![
        t("x"),
        link("https://e.com", None, vec![t("https://e.com")]),
    ];
    assert_eq!(para(inlines), "x<https://e.com>\n");
}

#[test]
fn txt_02_line_start_triggers() {
    let cases = [
        ("# no heading", "\\# no heading"),
        ("#hashtag", "#hashtag"),
        ("> no quote", "\\> no quote"),
        ("- no item", "\\- no item"),
        ("+ no item", "\\+ no item"),
        ("* no item", "\\* no item"),
        ("1. no list", "1\\. no list"),
        ("2) no list", "2\\) no list"),
        ("1984 was", "1984 was"),
        ("---", "\\---"),
        ("```", "\\`\\`\\`"),
        ("    indented", "indented"),
    ];
    for (text, expected) in cases {
        assert_eq!(para(vec![t(text)]), format!("{expected}\n"), "{text}");
    }
    let after_break = vec![t("a"), Inline::LineBreak, t("==")];
    assert_eq!(para(after_break), "a\\\n\\==\n");
}

#[test]
fn txt_03_html_and_entities() {
    let text = "<div> &amp; &#169; AT&T a <3";
    assert_eq!(para(vec![t(text)]), "\\<div> \\&amp; \\&#169; AT&T a <3\n");
}

#[test]
fn txt_04_hard_break() {
    let inlines = vec![t("a  "), Inline::LineBreak, t(" b"), Inline::LineBreak];
    assert_eq!(para(inlines), "a\\\nb\n");
}

#[test]
fn txt_05_one_line_per_paragraph() {
    let long = "word ".repeat(60);
    assert_eq!(para(vec![t(&long)]), format!("{}\n", long.trim_end()));
}

#[test]
fn txt_06_non_breaking_spaces_kept() {
    let text = "«\u{a0}Bonjour\u{a0}» :\u{202f}oui\u{202f}?";
    assert_eq!(para(vec![t(text)]), format!("{text}\n"));
}

#[test]
fn txt_07_typography_kept() {
    let text = "“quoted” — it’s…";
    assert_eq!(para(vec![t(text)]), format!("{text}\n"));
}

#[test]
fn txt_08_tabs() {
    assert_eq!(para(vec![t("a\tb")]), "a b\n");
    let code = Block::CodeBlock {
        language: None,
        code: "\tx".into(),
    };
    assert_eq!(md(vec![code]), "```\n\tx\n```\n");
}

#[test]
fn txt_09_special_word_characters() {
    let text = "co\u{ad}operate non\u{2011}breaking";
    assert_eq!(para(vec![t(text)]), "cooperate non-breaking\n");
}

#[test]
fn txt_10_emoji_and_shortcodes() {
    assert_eq!(para(vec![t("🎉 :tada:")]), "🎉 :tada:\n");
}

#[test]
fn txt_11_empty_paragraphs_dropped() {
    let blocks = vec![
        p(vec![t("a")]),
        p(vec![]),
        p(vec![t(" \t")]),
        p(vec![t("b")]),
    ];
    assert_eq!(md(blocks), "a\n\nb\n");
}

#[test]
fn hdg_06_atx_and_blank_line_before_rule() {
    let blocks = vec![
        Block::Heading {
            level: 2,
            content: vec![t("Title")],
        },
        p(vec![t("text")]),
        Block::ThematicBreak,
    ];
    assert_eq!(md(blocks), "## Title\n\ntext\n\n---\n");
}

#[test]
fn hdg_07_trailing_hash() {
    let heading = |text: &str| Block::Heading {
        level: 1,
        content: vec![t(text)],
    };
    assert_eq!(md(vec![heading("Issue #")]), "# Issue \\#\n");
    assert_eq!(md(vec![heading("C#")]), "# C#\n");
    assert_eq!(md(vec![heading("#")]), "# \\#\n");
}

#[test]
fn lst_05_tight_unless_several_blocks() {
    let tight = bullets(vec![
        item(vec![p(vec![t("a")])]),
        item(vec![p(vec![t("b")])]),
    ]);
    assert_eq!(md(vec![tight]), "- a\n- b\n");
    let nested = bullets(vec![item(vec![
        p(vec![t("a")]),
        ordered(1, vec![item(vec![p(vec![t("b")])])]),
    ])]);
    assert_eq!(md(vec![nested]), "- a\n  1. b\n");
    let loose = bullets(vec![
        item(vec![p(vec![t("a")]), p(vec![t("more")])]),
        item(vec![p(vec![t("b")])]),
    ]);
    assert_eq!(md(vec![loose]), "- a\n\n  more\n\n- b\n");
}

#[test]
fn lst_09_blank_line_before_list() {
    let blocks = vec![
        p(vec![t("intro")]),
        ordered(3, vec![item(vec![p(vec![t("x")])])]),
    ];
    assert_eq!(md(blocks), "intro\n\n3. x\n");
    let nested = bullets(vec![item(vec![
        p(vec![t("a")]),
        ordered(3, vec![item(vec![p(vec![t("b")])])]),
    ])]);
    assert_eq!(md(vec![nested]), "- a\n\n  3. b\n");
}

#[test]
fn lst_10_adjacent_lists_separated() {
    let list = |text: &str| bullets(vec![item(vec![p(vec![t(text)])])]);
    assert_eq!(md(vec![list("a"), list("b")]), "- a\n\n<!-- -->\n\n- b\n");
    let mixed = vec![list("a"), ordered(1, vec![item(vec![p(vec![t("b")])])])];
    assert_eq!(md(mixed), "- a\n\n1. b\n");
}

#[test]
fn task_list_quote_and_alert() {
    let tasks = Block::List(List {
        kind: ListKind::Bullet,
        items: vec![
            ListItem {
                task: Some(false),
                content: vec![p(vec![t("todo")])],
            },
            ListItem {
                task: Some(true),
                content: vec![p(vec![t("[x] done")])],
            },
        ],
    });
    let quote = Block::Quote(vec![p(vec![t("a")]), p(vec![t("b")])]);
    let alert = Block::Alert {
        kind: AlertKind::Warning,
        content: vec![p(vec![t("careful")])],
    };
    assert_eq!(
        md(vec![tasks, quote, alert]),
        "- [ ] todo\n- [x] \\[x] done\n\n> a\n>\n> b\n\n> [!WARNING]\n> careful\n"
    );
}

#[test]
fn footnotes_follow_the_body() {
    let note = |text: &str| Inline::Footnote(vec![p(vec![t(text)])]);
    let blocks = vec![p(vec![t("a"), note("first"), t(" b"), note("second")])];
    assert_eq!(md(blocks), "a[^1] b[^2]\n\n[^1]: first\n\n[^2]: second\n");
}

#[test]
fn blocks_inside_list_items_are_indented() {
    let code = Block::CodeBlock {
        language: Some("sh".into()),
        code: "a\n\nb".into(),
    };
    let list = ordered(9, vec![item(vec![]), item(vec![p(vec![t("x")]), code])]);
    assert_eq!(
        md(vec![list]),
        "9.\n\n10. x\n\n    ```sh\n    a\n\n    b\n    ```\n"
    );
}

#[test]
fn txt_01_lone_delimiters_stay_unescaped() {
    for text in ["2*3 equals 6", "Price*", "_lead", "under_score_"] {
        assert_eq!(para(vec![t(text)]), format!("{text}\n"), "{text}");
    }
}

#[test]
fn htm_02_comment_end_in_text_is_broken_up() {
    let blocks = [
        Block::Comment("a --> b".into()),
        p(vec![t("x "), Inline::Comment("c-->d".into())]),
    ];
    let output = emit(&blocks);
    assert_eq!(output.value, "<!-- a -- > b -->\n\nx <!-- c-- >d -->\n");
    let ids: Vec<_> = output.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["HTM-02", "HTM-02"]);
}

#[test]
fn cod_03_backtick_in_language_uses_tildes() {
    let code = Block::CodeBlock {
        language: Some("a`b".into()),
        code: "~~~\nx".into(),
    };
    assert_eq!(md(vec![code]), "~~~~a`b\n~~~\nx\n~~~~\n");
}

#[test]
fn empty_body() {
    assert_eq!(md(vec![]), "");
}

#[test]
fn cod_03_longer_fence() {
    let code = Block::CodeBlock {
        language: Some("md".into()),
        code: "```\nx\n```".into(),
    };
    assert_eq!(md(vec![code]), "````md\n```\nx\n```\n````\n");
}

#[test]
fn tbl_01_html_as_is() {
    let html = "<table><tr><td>a</td></tr></table>";
    assert_eq!(md(vec![Block::Html(html.into())]), format!("{html}\n"));
}

#[test]
fn tbl_02_line_break_in_cell() {
    let table = cell_table(vec![t("a"), Inline::LineBreak, t("b")]);
    assert_eq!(md(vec![table]), "| h |\n| --- |\n| a<br>b |\n");
}

#[test]
fn tbl_03_pipe_escaped() {
    let table = cell_table(vec![t("a|b "), Inline::Code("x|y".into())]);
    assert_eq!(md(vec![table]), "| h |\n| --- |\n| a\\|b `x\\|y` |\n");
}

#[test]
fn tbl_05_alignment() {
    let table = Block::Table(Table {
        alignments: vec![
            Alignment::None,
            Alignment::Left,
            Alignment::Center,
            Alignment::Right,
        ],
        header: vec![vec![t("a")], vec![t("b")], vec![t("c")], vec![t("d")]],
        rows: vec![vec![vec![t("1")], vec![], vec![t("3")]]],
    });
    assert_eq!(
        md(vec![table]),
        "| a | b | c | d |\n| --- | :--- | :---: | ---: |\n| 1 | | 3 | |\n"
    );
}

#[test]
fn lnk_04_inline_and_bare_links() {
    let inlines = vec![
        link("https://e.com", None, vec![t("https://e.com")]),
        t(" and "),
        link("https://e.com/a", Some("T"), vec![t("site")]),
    ];
    assert_eq!(
        para(inlines),
        "https://e.com and [site](https://e.com/a \"T\")\n"
    );
}

#[test]
fn lnk_05_angle_destination() {
    let inlines = vec![
        link("my file (1).pdf", None, vec![t("doc")]),
        t(" "),
        Inline::Image {
            src: "img/a b.png".into(),
            alt: "A".into(),
            title: None,
        },
    ];
    assert_eq!(
        para(inlines),
        "[doc](<my file (1).pdf>) ![A](<img/a b.png>)\n"
    );
}

#[test]
fn htm_02_comments() {
    let blocks = vec![
        Block::Comment(" note ".into()),
        p(vec![t("a "), Inline::Comment("hidden".into()), t(" b")]),
    ];
    assert_eq!(md(blocks), "<!-- note -->\n\na <!-- hidden --> b\n");
}

#[test]
fn brk_01_thematic_break() {
    assert_eq!(
        md(vec![p(vec![t("a")]), Block::ThematicBreak]),
        "a\n\n---\n"
    );
}

#[test]
fn brk_02_page_break_and_toc() {
    assert_eq!(
        md(vec![Block::Toc, Block::PageBreak]),
        "<!-- toc -->\n\n<!-- pagebreak -->\n"
    );
}

#[test]
fn unparsable_formatting_warns() {
    // An inline comment at a paragraph start opens an HTML block.
    let output = emit(&[p(vec![Inline::Comment("x".into()), t(" a")])]);
    assert_eq!(output.value, "<!-- x --> a\n");
    assert_eq!(output.warnings.len(), 1);
    assert_eq!(output.warnings[0].id, "INL-04");
}

/// Model inlines as comrak renders them to HTML.
fn html(inlines: &[Inline]) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) => escape(text),
            Inline::Code(code) => format!("<code>{}</code>", escape(code)),
            Inline::Emphasis(c) => format!("<em>{}</em>", html(c)),
            Inline::Strong(c) => format!("<strong>{}</strong>", html(c)),
            Inline::Strikethrough(c) => format!("<del>{}</del>", html(c)),
            other => panic!("not generated: {other:?}"),
        })
        .collect()
}

/// HTML with each link replaced by its text: a web address of the text may
/// read back as an autolink (LNK-09). `html` never writes a link.
fn unlink(html: &str) -> String {
    let mut parts = html.split("<a href=\"");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let text = part.split_once("\">").map_or(part, |(_, text)| text);
        out.push_str(&text.replacen("</a>", "", 1));
    }
    out
}

/// Builds an inline model from three text samples.
type Shape = fn(&str, &str, &str) -> Vec<Inline>;

/// Tricky inline models keep their emphasis and code structure once
/// emitted and parsed again by comrak (INL-04).
#[test]
fn tricky_inlines_survive_a_reparse() {
    let samples = [
        "a",
        "*",
        "**",
        "_",
        "__",
        "`",
        "``",
        "|",
        "<b>",
        "&amp;",
        "&",
        "#",
        "# ",
        "1. ",
        "1) ",
        "- ",
        "+ ",
        "> ",
        "\"",
        "'",
        "foo_bar",
        "x*y",
        "!",
        "[",
        "]",
        "[x](y)",
        "~",
        "~~",
        "\\",
        "\\*",
        " ",
        ".",
        "(",
        ")",
        "=",
        "---",
        "www.x.com",
        "http://x.com",
        "a@b.co",
        "<!--",
        "&#35;",
        "« ",
        ":",
    ];
    let shapes: [Shape; 6] = [
        |a, b, c| vec![t(a), Inline::Emphasis(vec![t(b)]), t(c)],
        |a, b, c| vec![t(a), Inline::Strong(vec![t(b)]), t(c)],
        |a, b, c| {
            vec![Inline::Strong(vec![
                t(a),
                Inline::Emphasis(vec![t(b)]),
                t(c),
            ])]
        },
        |a, b, c| vec![t(a), Inline::Code(b.to_string()), t(c)],
        |a, b, c| {
            vec![
                Inline::Emphasis(vec![t(a)]),
                t(b),
                Inline::Strikethrough(vec![t(c)]),
            ]
        },
        |a, b, c| {
            vec![
                t(a),
                Inline::Strong(vec![Inline::Emphasis(vec![t(b)])]),
                t(c),
            ]
        },
    ];
    // The GFM extensions of the Markdown reader, rendering raw HTML as is.
    let mut options = comrak::Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.render.r#unsafe = true;
    for (i, a) in samples.iter().enumerate() {
        for (j, b) in samples.iter().enumerate() {
            let c = samples[(i * 7 + j * 3) % samples.len()];
            for shape in shapes {
                let model = shape(a, b, c);
                let output = emit(&[Block::Paragraph(model.clone())]);
                let markdown = output.value;
                assert!(output.warnings.is_empty(), "{model:?} → {markdown:?}");
                let expected = normalize(&model, Context::Paragraph);
                let expected = if expected.is_empty() {
                    String::new()
                } else {
                    format!("<p>{}</p>\n", html(&expected))
                };
                let actual = unlink(&comrak::markdown_to_html(&markdown, &options));
                assert_eq!(actual, expected, "{model:?} → {markdown:?}");
            }
        }
    }
}

/// An inline sequence emitted in `context`, with the warnings: through the plain-text
/// shortcut when it applies, or always through the re-parse when `reparse` is set.
fn emitted(inlines: &[Inline], context: Context, reparse: bool) -> (String, Vec<Warning>) {
    let mut emitter = Emitter::default();
    let markdown = if reparse {
        emitter.warn_comment_ends(inlines);
        emitter.verified(&normalize(inlines, context), context)
    } else {
        emitter.inlines(inlines, context)
    };
    (markdown, emitter.warnings)
}

const CONTEXTS: [Context; 3] = [Context::Paragraph, Context::Heading, Context::Cell];

/// INL-04: plain text skips the re-parse and is written as the re-parse would write
/// it. One trigger of each class takes the re-parse.
#[test]
fn inl_04_plain_text_skips_the_reparse_up_to_each_trigger() {
    let plain = [
        "Team 1",
        "Item 1.1",
        "Step 1: run the check",
        "(see) \"a\" l'été",
        "1,5 kg",
        "x\u{a0}y",
        "well-known = 2 + 2",
        "w.x/y z",
    ];
    for text in plain {
        assert!(reads_back_as_is(text), "{text:?}");
        for context in CONTEXTS {
            let inlines = [t(text)];
            let fast = emitted(&inlines, context, false);
            assert_eq!(fast, (text.to_string(), Vec::new()), "{context:?}");
            assert_eq!(fast, emitted(&inlines, context, true), "{context:?}");
        }
    }
    let triggers: [(&str, &[&str]); 7] = [
        (
            "inline syntax",
            &[
                "a*b", "a_b", "a~b", "a`b", "a[b", "a]b", "a<b", "a>b", "a\\b", "a&b", "a!b",
            ],
        ),
        ("heading end, cell end", &["a #", "a|b"]),
        ("math (MTH-01)", &["5 $", "a $x$"]),
        (
            "block start (TXT-02)",
            &[
                "- a",
                "+ a",
                "* a",
                "# a",
                "> a",
                "= a",
                "1. a",
                "12) a",
                ".a",
                "\u{feff}a",
            ],
        ),
        (
            "web address (LNK-09)",
            &["see https://x.org", "go to WWW.x.org", "ftp://x"],
        ),
        ("e-mail address (LNK-09)", &["a@b.co"]),
        (
            "edge space, control",
            &["\u{a0}a", "a\u{a0}", "a\rb", "a\u{0}b", "a\u{b}b"],
        ),
    ];
    for (class, texts) in triggers {
        for text in texts {
            assert!(!reads_back_as_is(text), "{class}: {text:?}");
        }
    }
}

/// INL-04: over generated inline sequences, the plain-text shortcut writes what the
/// re-parse writes, with the same warnings, in every context.
#[test]
fn inl_04_plain_text_shortcut_matches_the_reparse() {
    const PLAIN: &[&str] = &[
        "a", "Z", "é", "1", "42", " ", "  ", "-", "+", "=", ":", ".", ",", ")", "(", "/", "\"",
        "'", "%", "^", "{", "}", "«", "»", "€", "w", "ww", "http", "x.org", "\u{2028}",
    ];
    const RISKY: &[&str] = &[
        "*", "_", "~", "`", "[", "]", "<", ">", "\\", "$", "&", "#", "|", "!", "@", "www.", "s://",
        "\u{a0}", "\t", "\r", "\n", "\u{0}", "\u{feff}", "\u{ad}", "\u{2011}",
    ];
    // A fixed xorshift sequence: the cases are the same on every run.
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % bound as u64).expect("below bound")
    };
    let (mut cases, mut shortcuts) = (0, 0);
    for _ in 0..5000 {
        let text: String = (0..=next(6))
            .map(|_| match next(8) {
                0 => RISKY[next(RISKY.len())],
                _ => PLAIN[next(PLAIN.len())],
            })
            .collect();
        let inlines = match next(5) {
            0 => vec![t("a "), Inline::Strong(vec![t(&text)])],
            _ => vec![t(&text)],
        };
        for context in CONTEXTS {
            cases += 1;
            let expected = normalize(&inlines, context);
            if matches!(expected.as_slice(), [Inline::Text(text)] if reads_back_as_is(text)) {
                shortcuts += 1;
            }
            assert_eq!(
                emitted(&inlines, context, false),
                emitted(&inlines, context, true),
                "{inlines:?} in {context:?}"
            );
        }
    }
    assert!(
        shortcuts * 4 > cases,
        "{shortcuts} shortcuts in {cases} cases"
    );
}
