//! Lists, quotes, alerts and code blocks.

use super::*;

#[test]
fn known_language_is_colored() {
    let (out, _) = write(&[code(Some("rust"), "fn main() {}")]);
    assert!(out.value.xml.contains("<w:color w:val="));
    assert!(out.warnings.iter().all(|w| w.id == "TPL-15"));
}

#[test]
fn cod_11_unknown_code_theme_falls_back_with_a_warning() {
    let mut profile = profile();
    profile.options.code_theme = Some("No Such Theme".into());
    let out = write_into(
        &[code(Some("rust"), "let x = 1;")],
        &mut package(),
        &profile,
        Path::new("."),
    );
    assert!(out.value.xml.contains("<w:color w:val="));
    assert!(ids(&out).contains(&"COD-11"));
}

/// The paragraph Formwork writes between two code blocks (COD-12).
const SEPARATOR: &str = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr></w:p>"#;

#[test]
fn cod_12_a_collapsed_paragraph_separates_two_code_blocks() {
    let separator = SEPARATOR;
    let xml = xml_of(&[
        code(None, "a"),
        code(None, "b"),
        para(vec![text("x")]),
        code(None, "c"),
        Block::Math(r"\foo{x}".into()),
        Block::Math("x^2".into()),
        code(None, "f"),
        Block::Quote(vec![code(None, "d"), code(None, "e")]),
    ]);
    // Between a and b, c and the refused math, which is code, f and the quote, d and e;
    // an equation is no code.
    assert_eq!(count(&xml, separator), 4, "{xml}");
    // The separator before the quote stays out of its bookmark range.
    let quote = xml.find("_FormworkQuote1").expect("quote bookmark");
    assert_eq!(count(&xml[quote..], separator), 1);
    // A single block has no separator.
    assert!(!xml_of(&[para(vec![text("x")]), code(None, "a")]).contains(separator));
}

#[test]
fn cod_12_code_blocks_in_a_list_item_are_separated() {
    let xml = xml_of(&[list(
        ListKind::Bullet,
        vec![item(vec![
            para(vec![text("i")]),
            code(None, "a"),
            code(None, "b"),
        ])],
    )]);
    assert_eq!(count(&xml, SEPARATOR), 1, "{xml}");
    let (before, after) = xml.split_once(SEPARATOR).expect("separator");
    assert!(before.contains(">a<") && after.contains(">b<"));
}

#[test]
fn cod_12_a_hidden_comment_between_code_blocks_still_gets_the_separator() {
    let xml = xml_of(&[
        code(None, "a"),
        Block::Comment(" note ".into()),
        code(None, "b"),
    ]);
    // The comment takes no room in Word: the separator goes after it, before b.
    let (before, after) = xml.split_once(SEPARATOR).expect("separator");
    assert!(before.contains("&lt;!-- note --&gt;"), "{xml}");
    assert!(after.contains(">b<") && !after.contains("note"), "{xml}");
}

#[test]
fn lst_01_each_list_gets_its_own_numbering_instance() {
    let numbered = |s| {
        list(
            ListKind::Ordered { start: 1 },
            vec![item(vec![para(vec![text(s)])])],
        )
    };
    let (out, package) = write(&[numbered("a"), numbered("b")]);
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#));
    assert!(xml.contains(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr>"#));
    let numbering = part(&package, "word/numbering.xml");
    assert_eq!(count(&numbering, "<w:abstractNum "), 1);
    assert_eq!(count(&numbering, "<w:startOverride "), 2);
    assert!(numbering.find("<w:abstractNum ") < numbering.find("<w:num "));
    assert!(ids(&out).contains(&"TPL-15"));
}

#[test]
fn lst_02_ordered_list_keeps_its_start() {
    let (_, package) = write(&[list(
        ListKind::Ordered { start: 3 },
        vec![item(vec![para(vec![text("c")])])],
    )]);
    let numbering = part(&package, "word/numbering.xml");
    assert!(numbering.contains(r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="3"/>"#));
    assert!(numbering.contains(r#"<w:numFmt w:val="decimal"/>"#));
}

#[test]
fn lst_03_nesting_sets_the_level() {
    let inner = list(
        ListKind::Ordered { start: 4 },
        vec![item(vec![para(vec![text("inner")])])],
    );
    let outer = list(
        ListKind::Bullet,
        vec![item(vec![para(vec![text("outer")]), inner])],
    );
    let (out, package) = write(&[outer]);
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<w:pStyle w:val="ListBullet"/><w:numPr><w:ilvl w:val="0"/>"#));
    assert!(xml.contains(r#"<w:pStyle w:val="ListNumber"/><w:numPr><w:ilvl w:val="1"/>"#));
    let numbering = part(&package, "word/numbering.xml");
    assert!(numbering.contains(r#"<w:lvlOverride w:ilvl="1"><w:startOverride w:val="4"/>"#));
}

#[test]
fn lst_04_continuation_paragraphs_have_no_number() {
    let xml = xml_of(&[list(
        ListKind::Bullet,
        vec![item(vec![
            para(vec![text("first")]),
            para(vec![text("more")]),
        ])],
    )]);
    assert_eq!(count(&xml, "<w:numPr>"), 1);
    assert!(xml.contains(r#"<w:pPr><w:pStyle w:val="Normal"/><w:ind w:left="720"/></w:pPr><w:r><w:t xml:space="preserve">more</w:t>"#));
}

#[test]
fn lst_05_each_item_is_one_numbered_paragraph() {
    let xml = xml_of(&[list(
        ListKind::Bullet,
        vec![
            item(vec![para(vec![text("a")])]),
            item(vec![para(vec![text("b")])]),
        ],
    )]);
    assert_eq!(count(&xml, "<w:p>"), 2);
    assert_eq!(count(&xml, "<w:numPr>"), 2);
}

#[test]
fn lst_06_task_items_start_with_a_check_box() {
    let task = |done, s| ListItem {
        task: Some(done),
        content: vec![para(vec![text(s)])],
    };
    let xml = xml_of(&[list(
        ListKind::Bullet,
        vec![task(false, "todo"), task(true, "done")],
    )]);
    assert_eq!(count(&xml, "<w14:checkbox>"), 2);
    assert!(xml.contains(
        r#"<w14:checked w14:val="0"/><w14:checkedState w14:val="2612" w14:font="MS Gothic"/>"#
    ));
    assert!(xml.contains(r#"<w14:checked w14:val="1"/>"#));
    assert!(xml.contains(r#"</w:sdt><w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t xml:space="preserve">todo</w:t>"#));
}

#[test]
fn lst_06_parts_with_check_boxes_declare_w14() {
    let task = ListItem {
        task: Some(true),
        content: vec![para(vec![text("done")])],
    };
    let (_, package) = write(&[list(ListKind::Bullet, vec![task])]);
    let document = part(&package, "word/document.xml");
    assert!(
        document.contains(r#"xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#)
    );
    assert!(document.contains(r#"mc:Ignorable="w14""#));
    // Already-declared parts are left alone, and an existing list gains the prefix.
    let declared = xml::declare_w14(&document);
    assert_eq!(declared, document);
    let other = xml::declare_w14(
        r#"<w:document xmlns:w="x" xmlns:mc="m" mc:Ignorable="w15"><w:body/></w:document>"#,
    );
    assert!(other.contains(r#"mc:Ignorable="w15 w14""#) && other.contains("xmlns:w14="));
    assert_eq!(other.matches("xmlns:mc=").count(), 1);
}

/// The template's list numbering is reused; the levels it leaves out are added from the
/// defaults, so a nested item names a level that exists (LST-03).
#[test]
fn template_list_numbering_is_reused() {
    let style = r#"<w:style w:type="paragraph" w:styleId="Puce"><w:name w:val="List Bullet"/><w:pPr><w:numPr><w:numId w:val="7"/></w:numPr></w:pPr></w:style>"#;
    let mut package = package_with_styles(style);
    let numbering = format!(
        r#"<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="4"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum><w:num w:numId="7"><w:abstractNumId w:val="4"/></w:num></w:numbering>"#
    );
    package
        .add_part(
            "word/numbering.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
            "word/document.xml",
            crate::package::REL_NUMBERING,
            numbering.into_bytes(),
        )
        .unwrap();
    let out = write_into(
        &[list(
            ListKind::Bullet,
            vec![item(vec![
                para(vec![text("a")]),
                list(ListKind::Bullet, vec![item(vec![para(vec![text("b")])])]),
            ])],
        )],
        &mut package,
        &profile(),
        Path::new("."),
    );
    assert!(
        out.value.xml.contains(
            r#"<w:pStyle w:val="Puce"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="8"/>"#
        )
    );
    assert!(out.value.xml.contains(r#"<w:ilvl w:val="1"/>"#));
    let numbering = part(&package, "word/numbering.xml");
    assert_eq!(count(&numbering, "<w:abstractNum "), 1);
    // The template's level stays first, as it was; the others follow in order.
    let levels: String = (0..=MAX_LEVEL)
        .map(|ilvl| format!(r#"<w:lvl w:ilvl="{ilvl}">"#))
        .collect::<Vec<_>>()
        .join(".*");
    assert!(
        regex::Regex::new(&levels).unwrap().is_match(&numbering),
        "{numbering}"
    );
    assert!(numbering.contains(
        r#"<w:abstractNum w:abstractNumId="4"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl><w:lvl w:ilvl="1">"#
    ));
    assert!(numbering.contains(r#"<w:num w:numId="8"><w:abstractNumId w:val="4"/>"#));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn cod_01_leading_spaces_tabs_and_blank_lines_are_kept() {
    let xml = xml_of(&[code(None, "  a\tb\n\n\tc")]);
    assert!(xml.contains(
        r#"<w:t xml:space="preserve">  a</w:t><w:tab/><w:t xml:space="preserve">b</w:t>"#
    ));
    assert_eq!(count(&xml, r#"<w:pStyle w:val="CodeBlock"/>"#), 3);
    assert!(xml.contains(r#"<w:r><w:tab/><w:t xml:space="preserve">c</w:t></w:r>"#));
}

#[test]
fn cod_02_one_paragraph_per_line() {
    let xml = xml_of(&[code(Some("python"), "a = 1\nb = 2\nc = 3")]);
    assert_eq!(count(&xml, "<w:p>"), 3);
    assert_eq!(count(&xml, r#"<w:pStyle w:val="CodeBlock"/>"#), 3);
}

#[test]
fn cod_04_languages_are_recorded_in_order() {
    let (out, _) = write(&[
        code(Some("rust"), "x"),
        code(None, "y"),
        code(Some("mermaid"), "graph"),
    ]);
    assert_eq!(
        out.value.code_languages,
        [Some("rust".to_owned()), None, Some("mermaid".to_owned())]
    );
}

#[test]
fn cod_06_unknown_language_is_plain_monospace() {
    let (out, _) = write(&[code(Some("no-such-language"), "x = 1")]);
    assert!(!out.value.xml.contains("<w:color"));
    assert!(out.value.xml.contains(r#"<w:pStyle w:val="CodeBlock"/>"#));
    assert!(!ids(&out).contains(&"COD-06"));
}

#[test]
fn cod_07_long_lines_are_left_to_wrap() {
    let line = "x".repeat(500);
    let xml = xml_of(&[code(None, &line)]);
    assert_eq!(count(&xml, "<w:p>"), 1);
    assert!(!xml.contains("<w:br/>"));
    assert!(xml.contains(&line));
}

#[test]
fn cod_09_short_blocks_keep_together() {
    let short = xml_of(&[code(None, "1\n2\n3")]);
    assert_eq!(count(&short, "<w:keepNext/>"), 2);
    let long: Vec<String> = (0..11).map(|i| i.to_string()).collect();
    let long = xml_of(&[code(None, &long.join("\n"))]);
    assert_eq!(count(&long, "<w:keepNext/>"), 0);
}

#[test]
fn cod_10_code_styles_use_a_monospace_font_with_fallback() {
    let (_, package) = write(&[code(None, "x")]);
    let styles = part(&package, "word/styles.xml");
    assert!(styles.contains(r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas""#));
    let fonts = part(&package, "word/fontTable.xml");
    assert!(fonts.contains(r#"<w:font w:name="Consolas"><w:altName w:val="Menlo"/><w:charset w:val="00"/><w:family w:val="modern"/><w:pitch w:val="fixed"/></w:font>"#));
}

#[test]
fn quo_01_nested_quotes_add_indentation() {
    let xml = xml_of(&[Block::Quote(vec![
        para(vec![text("outer")]),
        Block::Quote(vec![para(vec![text("inner")])]),
    ])]);
    assert!(xml.contains(r#"<w:pPr><w:pStyle w:val="Quote"/></w:pPr><w:bookmarkStart"#));
    assert!(xml.contains(r#"w:name="_FormworkQuote1"/><w:r><w:t xml:space="preserve">outer"#));
    assert!(xml.contains(r#"<w:pPr><w:pStyle w:val="Quote"/><w:ind w:left="1800"/></w:pPr><w:r><w:t xml:space="preserve">inner"#));
    // Only the top-level quote is bookmarked: nested ones are flattened on the way back.
    assert_eq!(count(&xml, "_FormworkQuote"), 1);
}

/// The id of the bookmark named `name`.
fn bookmark_id(xml: &str, name: &str) -> String {
    let at = xml
        .find(&format!(r#"w:name="{name}""#))
        .unwrap_or_else(|| panic!("no bookmark {name} in {xml}"));
    let before = &xml[..at];
    let id = &before[before.rfind(r#"w:id=""#).expect("bookmark id") + 6..];
    id[..id.find('"').expect("closed id")].to_owned()
}

#[test]
fn cod_02_each_code_block_is_wrapped_in_its_own_bookmark() {
    let xml = xml_of(&[code(None, "a\nb"), code(None, "c")]);
    let (first, second) = (
        bookmark_id(&xml, "_FormworkCode0"),
        bookmark_id(&xml, "_FormworkCode1"),
    );
    assert_ne!(first, second);
    let paragraphs = paragraphs(&xml);
    assert!(paragraphs[0].contains(r#"</w:pPr><w:bookmarkStart"#));
    assert!(paragraphs[1].ends_with(&format!(r#"<w:bookmarkEnd w:id="{first}"/>"#)));
    // The separator between the blocks is out of both ranges (COD-12).
    assert!(!paragraphs[2].contains("bookmark"));
    assert!(paragraphs[3].contains("_FormworkCode1"));
    assert!(paragraphs[3].ends_with(&format!(r#"<w:bookmarkEnd w:id="{second}"/>"#)));
}

#[test]
fn quo_02_a_quote_is_wrapped_in_a_bookmark_around_its_blocks() {
    let xml = xml_of(&[Block::Quote(vec![
        list(ListKind::Bullet, vec![item(vec![para(vec![text("i")])])]),
        code(None, "c"),
    ])]);
    let quote = bookmark_id(&xml, "_FormworkQuote1");
    let code = bookmark_id(&xml, "_FormworkCode0");
    let paragraphs = paragraphs(&xml);
    assert!(paragraphs[0].contains("_FormworkQuote1"));
    // The quote ends after the code block it holds.
    assert!(paragraphs[1].ends_with(&format!(
        r#"<w:bookmarkEnd w:id="{code}"/><w:bookmarkEnd w:id="{quote}"/>"#
    )));

    // A quote inside a list item gets its own kind of bookmark.
    let xml = xml_of(&[list(
        ListKind::Bullet,
        vec![item(vec![
            para(vec![text("a")]),
            Block::Quote(vec![para(vec![text("q")])]),
        ])],
    )]);
    assert!(xml.contains(r#"w:name="_FormworkListQuote1"/><w:r><w:t xml:space="preserve">q"#));
    assert!(!xml.contains(r#"w:name="_FormworkQuote"#));
}

#[test]
fn quo_02_lists_in_quotes_take_the_quote_style_and_code_keeps_its_own() {
    let xml = xml_of(&[Block::Quote(vec![
        list(ListKind::Bullet, vec![item(vec![para(vec![text("i")])])]),
        code(None, "c"),
    ])]);
    // The list paragraphs look like the quote: its style, the list numbering, one more step.
    assert!(xml.contains(r#"<w:pStyle w:val="Quote"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:ind w:left="1440" w:hanging="360"/>"#));
    assert!(xml.contains(r#"<w:pStyle w:val="CodeBlock"/><w:ind w:left="720"/>"#));
}

#[test]
fn quo_03_alerts_use_the_callout_style_with_a_label() {
    let (out, package) = write(&[Block::Alert {
        kind: AlertKind::Warning,
        content: vec![para(vec![text("Careful")])],
    }]);
    assert_eq!(
        out.value.xml,
        r#"<w:p><w:pPr><w:pStyle w:val="CalloutWarning"/></w:pPr><w:bookmarkStart w:id="1" w:name="_FormworkAlert1"/><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Warning</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="CalloutWarning"/></w:pPr><w:r><w:t xml:space="preserve">Careful</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>"#
    );
    let styles = part(&package, "word/styles.xml");
    assert!(styles.contains(r#"<w:left w:val="single" w:sz="24" w:space="8" w:color="9A6700"/>"#));
}

#[test]
fn quo_05_an_alert_bookmark_spans_its_code_also_in_a_quote_and_marks_list_items() {
    let alert = Block::Alert {
        kind: AlertKind::Note,
        content: vec![para(vec![text("n")]), code(None, "c")],
    };
    let xml = xml_of(std::slice::from_ref(&alert));
    let id = bookmark_id(&xml, "_FormworkAlert1");
    // The range ends after the code block the alert holds.
    assert!(xml.ends_with(&format!(r#"<w:bookmarkEnd w:id="{id}"/></w:p>"#)));
    // Inside a quote, the alert range sits inside the quote range.
    let quoted = xml_of(&[Block::Quote(vec![alert.clone()])]);
    let (quote, alert_id) = (
        bookmark_id(&quoted, "_FormworkQuote2"),
        bookmark_id(&quoted, "_FormworkAlert1"),
    );
    assert!(quoted.ends_with(&format!(
        r#"<w:bookmarkEnd w:id="{alert_id}"/><w:bookmarkEnd w:id="{quote}"/></w:p>"#
    )));
    // Inside a list item, it is marked as a quote there, which the reader reports.
    let listed = xml_of(&[list(
        ListKind::Bullet,
        vec![item(vec![para(vec![text("i")]), alert])],
    )]);
    assert!(
        listed.contains(r#"w:name="_FormworkListQuote1""#),
        "{listed}"
    );
    assert!(!listed.contains("_FormworkAlert"), "{listed}");
}

#[test]
fn quo_03_a_list_in_an_alert_stays_in_its_frame() {
    let (out, _) = write_markdown("> [!NOTE]\n> a\n>\n> - b\n>   - c\n");
    let xml = &out.value.xml;
    let frame = r#"<w:pBdr><w:left w:val="single" w:sz="24" w:space="8" w:color="#;
    for (level, left) in [(0, 600), (1, 1320)] {
        let item = format!(r#"<w:pStyle w:val="ListBullet"/><w:numPr><w:ilvl w:val="{level}"/>"#);
        let at = xml.find(&item).unwrap_or_else(|| panic!("{item} in {xml}"));
        let ppr = &xml[at..at + xml[at..].find("</w:pPr>").unwrap()];
        assert!(ppr.contains(frame), "{ppr}");
        assert!(ppr.contains("<w:shd "), "{ppr}");
        assert!(
            ppr.contains(&format!(
                r#"<w:ind w:left="{left}" w:right="240" w:hanging="360"/>"#
            )),
            "{ppr}"
        );
    }
}

#[test]
fn quo_03_a_nested_alert_is_one_step_deeper() {
    let (out, _) = write_markdown("> [!NOTE]\n> a\n>\n> > [!TIP]\n> > b\n");
    let xml = &out.value.xml;
    assert!(
        xml.contains(r#"<w:pStyle w:val="CalloutTip"/><w:ind w:left="960"/>"#),
        "{xml}"
    );
    assert!(
        !xml.contains(r#"<w:pStyle w:val="CalloutNote"/><w:ind "#),
        "{xml}"
    );
}

#[test]
fn lay_21_a_short_list_keeps_with_its_intro_and_a_long_one_only_its_first_item() {
    let on = serde_json::json!({ "lists": { "keep_with_intro": true } });
    let bullets = |count: usize| -> Vec<ListItem> {
        (0..count)
            .map(|n| item(vec![para(vec![text(&format!("item {n}"))])]))
            .collect()
    };
    // Four items, one of them nested: each keeps with the next but the last.
    let mut items = bullets(2);
    items[1].content.push(list(ListKind::Bullet, bullets(1)));
    items.extend(bullets(1));
    let short = [
        para(vec![text("Before")]),
        para(vec![text("The steps:")]),
        list(ListKind::Bullet, items),
        para(vec![text("After")]),
    ];
    let xml = xml_with_layout(&short, on.clone());
    let paragraphs: Vec<&str> = xml.split("<w:p>").skip(1).collect();
    let kept: Vec<(bool, bool)> = paragraphs
        .iter()
        .map(|p| (p.contains("<w:keepNext/>"), p.contains("<w:keepLines/>")))
        .collect();
    assert_eq!(
        kept,
        [
            (false, false),
            (true, false),
            (true, true),
            (true, true),
            (true, true),
            (false, false),
            (false, false),
        ],
        "{xml}"
    );
    assert!(paragraphs[1].starts_with(r#"<w:pPr><w:pStyle w:val="Normal"/><w:keepNext/></w:pPr>"#));
    assert!(paragraphs[2].contains(r#"<w:keepNext/><w:keepLines/><w:numPr>"#));

    // Nine items: only the intro keeps with the first one.
    let long = [
        para(vec![text("Intro")]),
        list(ListKind::Bullet, bullets(9)),
    ];
    let xml = xml_with_layout(&long, on.clone());
    assert_eq!(count(&xml, "<w:keepNext/>"), 1);
    assert_eq!(count(&xml, "<w:keepLines/>"), 0);
    assert!(xml.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:keepNext/>"#));

    // Unset, nothing keeps.
    let xml = xml_with_layout(&short, serde_json::json!({}));
    assert_eq!(count(&xml, "<w:keepNext/>"), 0);
}
