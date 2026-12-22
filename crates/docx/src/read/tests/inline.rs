//! Runs, links and references.

use super::*;

// ---- Inline formatting ----

#[test]
fn inl_01_flat_runs_rebuild_nesting() {
    let body = p(&[
        rp("<w:b/>", "a "),
        rp("<w:b/><w:i/>", "b"),
        rp("<w:b/>", " c"),
    ]
    .concat());
    assert_eq!(md(&body), "**a *b* c**\n");
}

#[test]
fn inl_02_edge_spaces_leave_the_formatting() {
    let body = p(&[r("x"), rp("<w:b/>", " bold "), r("y")].concat());
    assert_eq!(md(&body), "x **bold** y\n");
}

#[test]
fn inl_05_bold_and_italic_on_one_span() {
    assert_eq!(md(&p(&rp("<w:b/><w:i/>", "both"))), "***both***\n");
}

#[test]
fn inl_06_identical_runs_merge() {
    let body = p(&[
        rp("<w:b/>", "Hel"),
        rp("<w:b/>", "lo "),
        rp("<w:b/>", "world"),
    ]
    .concat());
    assert_eq!(
        read(&body).value,
        vec![Block::Paragraph(vec![Inline::Strong(vec![Inline::Text(
            "Hello world".into()
        )])])]
    );
}

#[test]
fn inl_08_code_char_and_monospace_runs_become_code() {
    let char_style = r#"<w:rStyle w:val="CodeChar"/>"#;
    let mono = r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/>"#;
    let body = p(&[r("use "), rp(char_style, "a()"), r(" or "), rp(mono, "b()")].concat());
    assert_eq!(md(&body), "use `a()` or `b()`\n");
}

#[test]
fn inl_09_formatting_inside_code_is_dropped() {
    let body = p(&rp(
        r#"<w:rStyle w:val="CodeChar"/><w:b/><w:color w:val="FF0000"/>"#,
        "x",
    ));
    let out = read(&body);
    assert_eq!(
        out.value,
        vec![Block::Paragraph(vec![Inline::Code("x".into())])]
    );
    assert!(out.warnings.is_empty());
}

#[test]
fn inl_11_underline_sub_sup_kept_and_colors_warned_once() {
    let colored = r#"<w:color w:val="FF0000"/>"#;
    let body = p(&[
        rp("<w:u w:val=\"single\"/>", "u"),
        rp(r#"<w:vertAlign w:val="subscript"/>"#, "s"),
        rp(r#"<w:vertAlign w:val="superscript"/>"#, "p"),
        rp(colored, "red"),
        rp(colored, "again"),
        rp(r#"<w:highlight w:val="yellow"/><w:sz w:val="40"/>"#, "big"),
    ]
    .concat());
    let out = read(&body);
    assert_eq!(
        emit_markdown(&out.value).value,
        "<u>u</u><sub>s</sub><sup>p</sup>redagainbig\n"
    );
    let kinds: Vec<_> = out
        .warnings
        .iter()
        .map(|w| (w.id, w.message.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("INL-11", "text colors were dropped"),
            ("INL-11", "highlighting were dropped"),
            ("INL-11", "font sizes were dropped"),
        ]
    );
}

#[test]
fn inl_11_formatting_on_marks_without_text_is_not_warned() {
    // Word gives comment reference marks direct formatting; they hold no text.
    let mark = r#"<w:r><w:rPr><w:sz w:val="22"/><w:rFonts w:ascii="Arial"/></w:rPr><w:commentReference w:id="1"/></w:r>"#;
    let body = p(&format!(
        r#"<w:commentRangeStart w:id="1"/>{}<w:commentRangeEnd w:id="1"/>{mark}"#,
        r("text")
    ));
    let out = read(&body);
    assert_eq!(emit_markdown(&out.value).value, "text\n");
    assert!(out.warnings.is_empty());
}

// ---- Text ----

#[test]
fn txt_04_line_break_is_a_hard_break() {
    let body = p(&format!("{}<w:r><w:br/></w:r>{}", r("a"), r("b")));
    assert_eq!(
        read(&body).value,
        vec![Block::Paragraph(vec![
            Inline::Text("a".into()),
            Inline::LineBreak,
            Inline::Text("b".into()),
        ])]
    );
}

#[test]
fn txt_06_and_07_typography_is_kept() {
    let text = "« Bonjour\u{a0}! » – “ok”…";
    assert_eq!(
        read(&p(&r(text))).value,
        vec![Block::Paragraph(vec![Inline::Text(text.into())])]
    );
}

#[test]
fn txt_08_tab_becomes_a_space_but_stays_in_code() {
    let tab = "<w:r><w:tab/><w:t>x</w:t></w:r>";
    assert_eq!(
        read(&p(&format!("{}{tab}", r("a")))).value,
        vec![Block::Paragraph(vec![Inline::Text("a x".into())])]
    );
    assert_eq!(
        read(&ps("CodeBlock", tab)).value,
        vec![Block::CodeBlock {
            language: None,
            code: "\tx".into()
        }]
    );
}

#[test]
fn txt_09_special_characters() {
    let run = r#"<w:r><w:t>a</w:t><w:softHyphen/><w:noBreakHyphen/><w:t>b</w:t><w:sym w:font="Symbol" w:char="F0B7"/><w:sym w:font="X" w:char="F0FF"/></w:r>"#;
    // No character XML allows: the equation placeholders hold one.
    let none = read(&p(r#"<w:r><w:t>a</w:t><w:sym w:char="0"/></w:r>"#));
    assert_eq!(
        none.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["TXT-09"]
    );
    let out = read(&p(run));
    assert_eq!(
        out.value,
        vec![Block::Paragraph(vec![Inline::Text("a-b•".into())])]
    );
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["TXT-09"]
    );
}

#[test]
fn txt_10_emoji_are_kept() {
    assert_eq!(md(&p(&r("ok 🎉 :tada:"))), "ok 🎉 :tada:\n");
}

#[test]
fn txt_11_empty_paragraphs_are_dropped() {
    let body = [p(""), p(&r("   ")), p(&r("text")), p("<w:r/>")].concat();
    assert_eq!(md(&body), "text\n");
}

// ---- Links ----

#[test]
fn lnk_01_internal_links_use_metadata_bookmarks() {
    let metadata = EmbeddedMetadata {
        bookmarks: vec![Bookmark {
            slug: "mon-titre".into(),
            name: "_Heading_1".into(),
        }],
        ..EmbeddedMetadata::default()
    };
    let link = r#"<w:hyperlink w:anchor="_Heading_1"><w:r><w:t>see</w:t></w:r></w:hyperlink>"#;
    let (out, _) = read_with(&p(link), Some(&metadata));
    assert_eq!(emit_markdown(&out.value).value, "[see](#mon-titre)\n");
}

#[test]
fn lnk_01_plain_mode_derives_the_slug_from_the_heading() {
    let heading = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Titre1"/></w:pPr><w:bookmarkStart w:id="0" w:name="_Toc42"/>{}<w:bookmarkEnd w:id="0"/></w:p>"#,
        r("Sécurité réseau")
    );
    let link = r#"<w:hyperlink w:anchor="_Toc42"><w:r><w:t>go</w:t></w:r></w:hyperlink>"#;
    let unknown = r#"<w:hyperlink w:anchor="nowhere"><w:r><w:t>lost</w:t></w:r></w:hyperlink>"#;
    let out = read(&[heading, p(link), p(unknown)].concat());
    assert_eq!(
        emit_markdown(&out.value).value,
        "# Sécurité réseau\n\n[go](#sécurité-réseau)\n\nlost\n"
    );
    assert_eq!(out.warnings[0].id, "LNK-01");
}

#[test]
fn lnk_04_and_05_external_links_keep_formatting_and_odd_urls() {
    let link = r#"<w:hyperlink r:id="rId4"><w:r><w:rPr><w:rStyle w:val="Hyperlink"/><w:b/></w:rPr><w:t>site</w:t></w:r></w:hyperlink>"#;
    assert_eq!(md(&p(link)), "[**site**](<https://example.org/a b>)\n");
}

/// A tooltip is the link title, on one line; an empty one is no title.
#[test]
fn link_titles_come_from_tooltips_on_one_line() {
    let title = |tooltip: &str| {
        let link = format!(
            r#"<w:hyperlink r:id="rId4" w:tooltip="{tooltip}"><w:r><w:t>site</w:t></w:r></w:hyperlink>"#
        );
        match &read(&p(&link)).value[..] {
            [Block::Paragraph(inlines)] => match &inlines[..] {
                [Inline::Link { title, .. }] => title.clone(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(title("Tip"), Some("Tip".into()));
    assert_eq!(title(" cell&#10;&#10;tip\t"), Some("cell tip".into()));
    assert_eq!(title(""), None);
    assert_eq!(title(" &#10; "), None);
}

#[test]
fn lnk_06_ref_fields_link_to_headings_else_keep_text() {
    let heading = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Titre1"/></w:pPr><w:bookmarkStart w:id="0" w:name="_Ref1"/>{}</w:p>"#,
        r("Scope")
    );
    let field = |name: &str| {
        p(&format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> REF {name} \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r("Scope")
        ))
    };
    assert_eq!(
        md(&[heading.clone(), field("_Ref1")].concat()),
        "# Scope\n\n[Scope](#scope)\n"
    );
    assert_eq!(
        md(&[heading, field("_Ref9")].concat()),
        "# Scope\n\nScope\n"
    );
}

#[test]
fn lnk_07_hyperlink_fields_are_links() {
    let body = p(&format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> HYPERLINK "https://example.org/x" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        r("old link")
    ));
    assert_eq!(md(&body), "[old link](https://example.org/x)\n");
}

#[test]
fn lnk_09_plain_addresses_are_kept_readable() {
    assert_eq!(
        md(&p(&r("see https://example.org/a_b and me@example.org"))),
        "see https://example.org/a_b and me@example.org\n"
    );
}

#[test]
fn htm_02_inline_comments_are_restored() {
    let hidden = r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>&lt;!-- c --&gt;</w:t></w:r>"#;
    assert_eq!(
        md(&p(&format!("{}{hidden}{}", r("a "), r(" b")))),
        "a <!-- c --> b\n"
    );
}

#[test]
fn htm_02_a_comment_over_several_lines_is_one_comment() {
    let hidden =
        r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>&lt;!--one</w:t><w:br/><w:t>two--&gt;</w:t></w:r>"#;
    let out = read(&p(hidden));
    assert_eq!(out.value, vec![Block::Comment("one\ntwo".into())]);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn footnotes_are_read_at_their_reference() {
    let reference = r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#;
    assert_eq!(
        md(&p(&format!("{}{reference}", r("text")))),
        "text[^1]\n\n[^1]: The note.\n"
    );
}

#[test]
fn lnk_01_word_toc_entries_give_no_warning() {
    let field = |instr: &str, result: &str| {
        format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {instr} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{result}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
        )
    };
    let entry = |anchor: &str, text: &str, page: &str| {
        format!(
            r#"<w:hyperlink w:anchor="{anchor}" w:history="1">{}<w:r><w:tab/></w:r>{}</w:hyperlink>"#,
            r(text),
            field(&format!("PAGEREF {anchor} \\h"), &r(page))
        )
    };
    let toc_start = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    let body = [
        ps("Titre1", &r("Contents")),
        p(&format!("{toc_start}{}", entry("_Toc1", "One", "3"))),
        p(&entry("_Toc2", "Two", "4")),
        p(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#),
        p(&r("after")),
    ]
    .concat();
    let out = read(&body);
    assert_eq!(out.warnings, []);
    assert_eq!(
        out.value,
        vec![
            Block::Heading {
                level: 1,
                content: vec![Inline::Text("Contents".into())]
            },
            Block::Toc,
            Block::Paragraph(vec![Inline::Text("after".into())]),
        ]
    );
}
