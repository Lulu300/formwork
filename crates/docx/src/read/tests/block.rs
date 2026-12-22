//! Headings, lists, quotes, code blocks, tables and breaks.

use super::*;

// ---- Headings ----

#[test]
fn hdg_06_empty_headings_of_a_formwork_document_come_back() {
    let body = [ps("Titre1", ""), ps("Titre2", &r(" "))].concat();
    let metadata = EmbeddedMetadata::default();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(emit_markdown(&out.value).value, "#\n\n##\n");
    // Elsewhere an empty heading paragraph is only spacing.
    assert_eq!(md(&body), "");
}

#[test]
fn hdg_01_heading_7_becomes_level_6() {
    let out = read(&ps("Heading7", &r("Deep")));
    assert_eq!(
        out.value,
        vec![Block::Heading {
            level: 6,
            content: vec![Inline::Text("Deep".into())]
        }]
    );
    assert_eq!(out.warnings[0].id, "HDG-01");
}

#[test]
fn hdg_02_localized_style_ids_are_matched_by_name() {
    assert_eq!(md(&ps("Titre1", &r("Intro"))), "# Intro\n");
    assert_eq!(md(&ps("Titre2", &r("Sub"))), "## Sub\n");
}

#[test]
fn hdg_03_fake_headings_stay_paragraphs() {
    let body = p(&rp(r#"<w:b/><w:sz w:val="40"/>"#, "Big title"));
    assert_eq!(md(&body), "**Big title**\n");
}

// ---- Lists ----

#[test]
fn lst_02_and_03_kind_start_and_nesting_come_from_numbering() {
    let body = [li(3, 0, "three"), li(3, 1, "child"), li(3, 0, "four")].concat();
    let blocks = read(&body).value;
    let [Block::List(list)] = blocks.as_slice() else {
        panic!("one list expected: {blocks:?}")
    };
    assert_eq!(list.kind, ListKind::Ordered { start: 3 });
    assert_eq!(list.items.len(), 2);
    assert!(
        matches!(&list.items[0].content[1], Block::List(child) if child.kind == ListKind::Ordered { start: 1 })
    );
    assert_eq!(md(&body), "3. three\n   1. child\n4. four\n");
}

#[test]
fn lst_03_list_styles_carry_the_numbering() {
    let body = [ps("ListBullet", &r("a")), ps("ListBullet", &r("b"))].concat();
    assert_eq!(md(&body), "- a\n- b\n");
}

#[test]
fn lst_04_continuation_paragraphs_join_the_item() {
    let continued = r#"<w:p><w:pPr><w:ind w:left="720"/></w:pPr><w:r><w:t>more</w:t></w:r></w:p>"#;
    let code = r#"<w:p><w:pPr><w:pStyle w:val="CodeBlock"/><w:ind w:left="720"/></w:pPr><w:r><w:t>x = 1</w:t></w:r></w:p>"#;
    let body = [
        li(4, 0, "item"),
        continued.into(),
        code.into(),
        li(4, 0, "next"),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "- item\n\n  more\n\n  ```\n  x = 1\n  ```\n\n- next\n"
    );
}

#[test]
fn lst_06_task_glyphs_become_task_markers() {
    let body = [li(4, 0, "☐ todo"), li(4, 0, "☑ done")].concat();
    assert_eq!(md(&body), "- [ ] todo\n- [x] done\n");
}

#[test]
fn lst_06_check_box_controls_give_the_task_state() {
    // The state comes from `w14:checked`, an `ST_OnOff` value, whatever glyph the control shows.
    let item = |checked: &str, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="4"/></w:numPr></w:pPr><w:sdt><w:sdtPr><w14:checkbox>{checked}</w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>x</w:t></w:r></w:sdtContent></w:sdt>{}</w:p>"#,
            r(&format!(" {text}"))
        )
    };
    let body = [
        item(r#"<w14:checked w14:val="1"/>"#, "one"),
        item(r#"<w14:checked w14:val="on"/>"#, "on"),
        item("<w14:checked/>", "bare"),
        item(r#"<w14:checked w14:val="0"/>"#, "zero"),
        item(r#"<w14:checked w14:val="off"/>"#, "off"),
        item("", "none"),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "- [x] one\n- [x] on\n- [x] bare\n- [ ] zero\n- [ ] off\n- [ ] none\n"
    );
}

#[test]
fn quo_02_quote_paragraphs_with_numbering_are_list_items_of_the_quote() {
    let item = |text: &str, extra: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:ind w:left="1440" w:hanging="360"/></w:pPr>{extra}{}</w:p>"#,
            r(text)
        )
    };
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("text")].concat(),
        ),
        item("a", ""),
        item("b", &mark_end(1)),
    ]
    .concat();
    assert_eq!(md(&body), "> text\n>\n> - a\n> - b\n");
    // Outside a quote range, the paragraph stays a quote paragraph.
    assert_eq!(md(&item("a", "")), "> a\n");

    // A level beyond Word's last one reads as the last one (LST-03).
    let deep = item("a", "").replace(r#"w:ilvl w:val="0""#, r#"w:ilvl w:val="3000000""#);
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("text")].concat(),
        ),
        deep,
        p(&mark_end(1)),
    ]
    .concat();
    assert_eq!(md(&body), "> text\n>\n> - a\n");

    // A negative indent counts as none.
    let negative = item("a", "").replace(r#"w:left="1440""#, r#"w:left="-2147483648""#);
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("text")].concat(),
        ),
        negative,
        p(&mark_end(1)),
    ]
    .concat();
    assert_eq!(md(&body), "> text\n>\n> - a\n");
}

#[test]
fn quo_02_indented_quote_after_a_list_outside_a_quote_range_stays_a_quote() {
    // A quote indented by hand in Word after a plain list is not a list continuation.
    for left in ["720", "1440"] {
        let quote = format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:ind w:left="{left}"/></w:pPr>{}</w:p>"#,
            r("quoted")
        );
        assert_eq!(
            md(&[li(1, 0, "item"), quote].concat()),
            "- item\n\n> quoted\n"
        );
    }
}

#[test]
fn brk_01_hidden_rules_are_still_rules() {
    let rule = r#"<w:p><w:pPr><w:pStyle w:val="Rule"/><w:rPr><w:vanish/></w:rPr></w:pPr></w:p>"#;
    assert_eq!(
        md(&[p(&r("a")), rule.to_owned(), p(&r("b"))].concat()),
        "a\n\n---\n\nb\n"
    );
}

#[test]
fn lst_07_typed_lists_become_real_lists() {
    let body = [p(&r("- one")), p(&r("• two")), p(&r("1) three"))].concat();
    let out = read(&body);
    assert_eq!(
        emit_markdown(&out.value).value,
        "- one\n- two\n\n1. three\n"
    );
    assert!(out.warnings.iter().any(|w| w.id == "LST-07"));
}

#[test]
fn lst_08_mixed_lists_are_split() {
    let body = [li(4, 0, "bullet"), li(2, 0, "number")].concat();
    let blocks = read(&body).value;
    assert!(matches!(blocks.as_slice(), [Block::List(a), Block::List(b)]
        if a.kind == ListKind::Bullet && b.kind == ListKind::Ordered { start: 1 }));
}

#[test]
fn lst_01_each_numbering_instance_is_its_own_list() {
    let body = [li(2, 0, "a"), li(3, 0, "b")].concat();
    assert_eq!(read(&body).value.len(), 2);
}

// ---- Code ----

#[test]
fn cod_02_and_04_code_lines_merge_and_take_the_language() {
    let metadata = EmbeddedMetadata {
        code_languages: vec![Some("rust".into()), None],
        ..EmbeddedMetadata::default()
    };
    let body = [
        ps("CodeBlock", &r("fn main() {")),
        ps("CodeBlock", ""),
        ps("CodeBlock", &r("}")),
        p(&r("between")),
        ps("CodeBlock", &r("plain")),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(
        out.value,
        vec![
            Block::CodeBlock {
                language: Some("rust".into()),
                code: "fn main() {\n\n}".into()
            },
            Block::Paragraph(vec![Inline::Text("between".into())]),
            Block::CodeBlock {
                language: None,
                code: "plain".into()
            },
        ]
    );
    // Without metadata there is no language (COD-04).
    assert!(matches!(
        &read(&body).value[0],
        Block::CodeBlock { language: None, .. }
    ));
}

fn mark_start(id: u32, name: &str) -> String {
    format!(r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/>"#)
}

fn mark_end(id: u32) -> String {
    format!(r#"<w:bookmarkEnd w:id="{id}"/>"#)
}

/// A paragraph in `style` with a direct left indent.
fn indented(style: &str, left: u32, inner: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="{style}"/><w:ind w:left="{left}"/></w:pPr>{inner}</w:p>"#
    )
}

#[test]
fn cod_02_bookmarks_keep_adjacent_code_blocks_apart() {
    let metadata = EmbeddedMetadata {
        code_languages: vec![Some("python".into()), None],
        ..EmbeddedMetadata::default()
    };
    let first = [mark_start(1, "_FormworkCode0"), r("print(1)"), mark_end(1)].concat();
    let second = [mark_start(2, "_FormworkCode1"), r("plain"), mark_end(2)].concat();
    let body = [
        ps("CodeBlock", &first),
        // A line typed in Word after the block has no bookmark: it joins the block.
        ps("CodeBlock", &r("print(2)")),
        ps("CodeBlock", &second),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(
        out.value,
        vec![
            Block::CodeBlock {
                language: Some("python".into()),
                code: "print(1)\nprint(2)".into()
            },
            Block::CodeBlock {
                language: None,
                code: "plain".into()
            },
        ]
    );

    // A block added in Word to a document with code bookmarks gets no language,
    // never the one of the block at its position.
    let metadata = EmbeddedMetadata {
        code_languages: vec![Some("python".into()), Some("rust".into())],
        ..EmbeddedMetadata::default()
    };
    let body = [
        ps("CodeBlock", &first),
        p(&r("between")),
        ps("CodeBlock", &r("typed in Word")),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(
        out.value[2],
        Block::CodeBlock {
            language: None,
            code: "typed in Word".into()
        }
    );

    // A paragraph pasted inside the range splits the block: both halves keep its language.
    let body = [
        ps(
            "CodeBlock",
            &[mark_start(1, "_FormworkCode0"), r("a")].concat(),
        ),
        p(&r("pasted")),
        ps("CodeBlock", &[r("b"), mark_end(1)].concat()),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    let python = |code: &str| Block::CodeBlock {
        language: Some("python".into()),
        code: code.into(),
    };
    assert_eq!(
        out.value,
        vec![
            python("a"),
            Block::Paragraph(vec![Inline::Text("pasted".into())]),
            python("b"),
        ]
    );

    // The same split happens for code under a list item (LST-04).
    let body = [
        li(4, 0, "item"),
        indented(
            "CodeBlock",
            720,
            &[mark_start(1, "_FormworkCode0"), r("a")].concat(),
        ),
        indented(
            "CodeBlock",
            720,
            &[mark_start(2, "_FormworkCode1"), r("b")].concat(),
        ),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "- item\n\n  ```\n  a\n  ```\n\n  ```\n  b\n  ```\n"
    );
}

#[test]
fn quo_02_quote_bookmarks_keep_lists_and_code_inside_the_quote() {
    let item = |text: &str, extra: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="ListBullet"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:ind w:left="1440" w:hanging="360"/></w:pPr>{extra}{}</w:p>"#,
            r(text)
        )
    };
    let code = [
        mark_start(2, "_FormworkCode0"),
        r("code"),
        mark_end(2),
        mark_end(1),
    ]
    .concat();
    let body = [
        item("one", &mark_start(1, "_FormworkQuote1")),
        item("two", ""),
        indented("CodeBlock", 720, &code),
        p(&r("after")),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "> - one\n> - two\n>\n> ```\n> code\n> ```\n\nafter\n"
    );

    // A nested quote inside the bookmark is still flattened (QUO-01).
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("outer")].concat(),
        ),
        indented("Quote", 1440, &[r("inner"), mark_end(1)].concat()),
    ]
    .concat();
    let out = read(&body);
    assert_eq!(emit_markdown(&out.value).value, "> outer\n>\n> inner\n");
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["QUO-01"]
    );
}

#[test]
fn lst_06_a_task_in_a_quote_of_a_list_item_keeps_its_box() {
    let task = |id: u32, extra: &str, checked: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:numPr><w:ilvl w:val="1"/><w:numId w:val="4"/></w:numPr></w:pPr>{extra}<w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="{checked}"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>☐</w:t></w:r></w:sdtContent></w:sdt>{}{}</w:p>"#,
            r(" task"),
            if id == 0 { mark_end(1) } else { String::new() },
        )
    };
    let body = [
        li(1, 0, "item"),
        task(1, &mark_start(1, "_FormworkListQuote1"), "0"),
        task(0, "", "1"),
    ]
    .concat();
    let out = read(&body);
    assert_eq!(
        emit_markdown(&out.value).value,
        "- item\n\n> - [ ] task\n> - [x] task\n"
    );
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["QUO-02"]
    );
}

#[test]
fn lst_07_typed_markers_stay_text_in_a_formwork_document() {
    let metadata = EmbeddedMetadata::default();
    let (out, _) = read_with(&p(&r("1. not a list")), Some(&metadata));
    assert_eq!(
        out.value,
        vec![Block::Paragraph(vec![Inline::Text("1. not a list".into())])]
    );
    assert!(out.warnings.is_empty());
}

#[test]
fn cod_05_syntax_colors_are_ignored_silently() {
    let body = ps(
        "CodeBlock",
        &rp(r#"<w:color w:val="0000FF"/><w:b/>"#, "let"),
    );
    let out = read(&body);
    assert_eq!(
        out.value,
        vec![Block::CodeBlock {
            language: None,
            code: "let".into()
        }]
    );
    assert!(out.warnings.is_empty());
}

// ---- Tables ----

fn table(rows: &[String]) -> String {
    format!("<w:tbl>{}</w:tbl>", rows.concat())
}

#[test]
fn tbl_02_and_05_cells_and_alignment() {
    let right =
        r#"<w:tc><w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>9</w:t></w:r></w:p></w:tc>"#;
    let two_paragraphs = format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"900\"/></w:tcPr>{}{}</w:tc>",
        p(&r("l1")),
        p(&r("l2"))
    );
    let body = table(&[
        row(&["Name", "Qty"], true),
        format!("<w:tr>{two_paragraphs}{right}</w:tr>"),
    ]);
    let out = read(&body);
    let [Block::Table(t)] = out.value.as_slice() else {
        panic!("{:?}", out.value)
    };
    assert_eq!(t.alignments, [Alignment::None, Alignment::Right]);
    assert_eq!(
        t.rows[0][0],
        [
            Inline::Text("l1".into()),
            Inline::LineBreak,
            Inline::Text("l2".into())
        ]
    );
    assert!(out.warnings.is_empty());
}

#[test]
fn tbl_04_first_row_becomes_the_header() {
    let out = read(&table(&[row(&["a", "b"], false), row(&["c", "d"], false)]));
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["TBL-04"]
    );
    assert!(matches!(&out.value[0], Block::Table(t) if t.header.len() == 2 && t.rows.len() == 1));
}

#[test]
fn tbl_09_merged_cells_become_an_html_table_without_warning() {
    let merged = format!(
        r#"<w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>{}</w:tc></w:tr>"#,
        p(&r("wide &amp; merged"))
    );
    let out = read(&table(&[row(&["a", "b"], true), merged]));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let [Block::Html(html)] = out.value.as_slice() else {
        panic!()
    };
    assert_eq!(
        html,
        "<table>\n<tr><th>a</th><th>b</th></tr>\n<tr><td colspan=\"2\">wide &amp; merged</td></tr>\n</table>"
    );
}

#[test]
fn tbl_09_vertical_merges_become_row_spans() {
    let cell = |merge: &str, text: &str| {
        format!(r#"<w:tc><w:tcPr>{merge}</w:tcPr>{}</w:tc>"#, p(&r(text)))
    };
    let rows = [
        format!(
            "<w:tr>{}{}</w:tr>",
            cell(r#"<w:vMerge w:val="restart"/>"#, "tall"),
            cell("", "b")
        ),
        format!("<w:tr>{}{}</w:tr>", cell("<w:vMerge/>", ""), cell("", "c")),
        // Text left in a continued cell joins the merged cell.
        format!(
            "<w:tr>{}{}</w:tr>",
            cell(r#"<w:vMerge w:val="continue"/>"#, "more"),
            cell("", "d")
        ),
    ];
    let out = read(&table(&rows));
    let [Block::Html(html)] = out.value.as_slice() else {
        panic!()
    };
    assert_eq!(
        html,
        "<table>\n<tr><td rowspan=\"3\">tall<br>more</td><td>b</td></tr>\n<tr><td>c</td></tr>\n<tr><td>d</td></tr>\n</table>"
    );
}

#[test]
fn tbl_01_nested_tables_and_lists_keep_their_text_in_html() {
    let nested = format!("<w:tr><w:tc>{}</w:tc></w:tr>", table(&[row(&["x"], false)]));
    let out = read(&table(&[nested]));
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["TBL-01"]
    );
    assert!(matches!(&out.value[0], Block::Html(html) if html.contains("<td>x</td>")));

    let with_list = format!("<w:tr><w:tc>{}</w:tc></w:tr>", li(4, 0, "item"));
    assert!(matches!(
        &read(&table(&[with_list])).value[0],
        Block::Html(html) if html.contains("<td>item</td>")
    ));
}

// ---- Quotes, alerts, breaks ----

#[test]
fn quo_01_nested_quotes_are_flattened() {
    let nested = r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:ind w:left="720"/></w:pPr><w:r><w:t>inner</w:t></w:r></w:p>"#;
    let out = read(&[ps("Quote", &r("outer")), nested.into()].concat());
    assert_eq!(emit_markdown(&out.value).value, "> outer\n>\n> inner\n");
    assert_eq!(out.warnings[0].id, "QUO-01");
    assert_eq!(ids(&ps("Quote", &r("alone"))), Vec::<&str>::new());
}

#[test]
fn quo_03_callout_styles_become_alerts() {
    let body = [
        ps("CalloutNote", &rp("<w:b/>", "Note")),
        ps("CalloutNote", &r("Careful.")),
    ]
    .concat();
    assert_eq!(md(&body), "> [!NOTE]\n> Careful.\n");
}

#[test]
fn brk_01_horizontal_rule_style_is_a_thematic_break() {
    assert_eq!(read(&ps("Rule", "")).value, vec![Block::ThematicBreak]);
}

#[test]
fn brk_02_page_breaks() {
    let in_text = p(&format!(
        "{}<w:r><w:br w:type=\"page\"/></w:r>{}",
        r("a"),
        r("b")
    ));
    assert_eq!(
        read(&in_text).value,
        vec![
            Block::Paragraph(vec![Inline::Text("a".into())]),
            Block::PageBreak,
            Block::Paragraph(vec![Inline::Text("b".into())]),
        ]
    );
    assert_eq!(
        read(&p("<w:r><w:br w:type=\"page\"/></w:r>")).value,
        vec![Block::PageBreak]
    );
}

#[test]
fn brk_03_section_breaks_are_dropped_with_a_warning() {
    let body = format!(
        "<w:p><w:pPr><w:sectPr/></w:pPr>{}</w:p>",
        r("end of section")
    );
    let out = read(&body);
    assert_eq!(out.value.len(), 1);
    assert_eq!(out.warnings[0].id, "BRK-03");
}

// ---- Robustness and late fixes ----

#[test]
fn tbl_06_manual_column_widths_are_dropped() {
    let sized = |width: u32, text: &str| {
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            p(&r(text))
        )
    };
    let body = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="1234"/><w:gridCol w:w="3766"/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
        sized(1234, "A"),
        sized(3766, "B"),
        sized(1234, "1"),
        sized(3766, "2")
    );
    let out = read(&body);
    assert_eq!(md(&body), "| A | B |\n| --- | --- |\n| 1 | 2 |\n");
    let keys: Vec<_> = out.warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["TBL-06.widths"]);
}
