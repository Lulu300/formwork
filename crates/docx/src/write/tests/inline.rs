//! Runs, links, footnotes and equations.

use super::*;

#[test]
fn run_formatting_maps_to_run_properties() {
    let xml = xml_of(&[para(vec![
        Inline::Strong(vec![text("b")]),
        Inline::Emphasis(vec![text("i")]),
        Inline::Strikethrough(vec![text("s")]),
    ])]);
    assert!(xml.contains(r#"<w:rPr><w:b/></w:rPr><w:t xml:space="preserve">b</w:t>"#));
    assert!(xml.contains(r#"<w:rPr><w:i/></w:rPr><w:t xml:space="preserve">i</w:t>"#));
    assert!(xml.contains(r#"<w:rPr><w:strike/></w:rPr><w:t xml:space="preserve">s</w:t>"#));
}

#[test]
fn external_link_uses_an_external_relationship() {
    let (out, package) = write(&[para(vec![Inline::Link {
        url: "https://example.com/a?b=1&c=2".into(),
        title: Some("Tip".into()),
        content: vec![text("site")],
    }])]);
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<w:hyperlink r:id="rId3""#));
    assert!(xml.contains(r#"w:tooltip="Tip""#));
    assert!(xml.contains(r#"<w:rStyle w:val="Hyperlink"/>"#));
    let rels = part(&package, "word/_rels/document.xml.rels");
    assert!(rels.contains(r#"Target="https://example.com/a?b=1&amp;c=2" TargetMode="External"/>"#));
}

#[test]
fn footnote_creates_the_footnotes_part() {
    let (out, package) = write(&[para(vec![
        text("Claim"),
        Inline::Footnote(vec![para(vec![
            text("See "),
            Inline::Link {
                url: "https://example.com".into(),
                title: None,
                content: vec![text("this")],
            },
        ])]),
    ])]);
    assert!(out.value.xml.contains(
        r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="1"/></w:r>"#
    ));
    let footnotes = part(&package, "word/footnotes.xml");
    assert!(footnotes.contains(r#"<w:footnote w:type="separator" w:id="-1">"#));
    assert!(footnotes.contains(
        r#"<w:footnote w:id="1"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r>"#
    ));
    // A link inside the footnote is a relationship of the footnotes part.
    let rels = part(&package, "word/_rels/footnotes.xml.rels");
    assert!(rels.contains(r#"Target="https://example.com" TargetMode="External""#));
    assert!(part(&package, "word/_rels/document.xml.rels").contains("footnotes.xml"));
    assert!(part(&package, "[Content_Types].xml").contains("/word/footnotes.xml"));
}

// ---- Pitfalls ----

#[test]
fn inl_01_nested_formatting_is_flattened_into_runs() {
    let xml = xml_of(&[para(vec![Inline::Strong(vec![
        text("a "),
        Inline::Emphasis(vec![text("b")]),
        text(" c"),
    ])])]);
    assert!(xml.contains(r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">a </w:t></w:r><w:r><w:rPr><w:b/><w:i/></w:rPr><w:t xml:space="preserve">b</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve"> c</w:t></w:r>"#));
}

#[test]
fn inl_07_inline_code_with_backticks_is_kept_verbatim() {
    let xml = xml_of(&[para(vec![Inline::Code("a `b` <c>".into())])]);
    assert!(xml.contains(r#"<w:t xml:space="preserve">a `b` &lt;c&gt;</w:t>"#));
}

#[test]
fn inl_08_inline_code_uses_code_char() {
    let (out, package) = write(&[para(vec![Inline::Strong(vec![Inline::Code("x".into())])])]);
    assert!(
        out.value
            .xml
            .contains(r#"<w:rPr><w:rStyle w:val="CodeChar"/><w:b/></w:rPr>"#)
    );
    let styles = part(&package, "word/styles.xml");
    assert!(styles.contains(r#"<w:style w:type="character" w:customStyle="1" w:styleId="CodeChar"><w:name w:val="Code Char"/>"#));
}

#[test]
fn inl_11_underline_subscript_and_superscript_are_run_properties() {
    let xml = xml_of(&[para(vec![
        Inline::Underline(vec![text("u")]),
        Inline::Subscript(vec![text("2")]),
        Inline::Superscript(vec![Inline::Underline(vec![text("e")])]),
    ])]);
    assert!(
        xml.contains(r#"<w:rPr><w:u w:val="single"/></w:rPr><w:t xml:space="preserve">u</w:t>"#)
    );
    assert!(xml.contains(r#"<w:rPr><w:vertAlign w:val="subscript"/></w:rPr>"#));
    // Schema order: u before vertAlign.
    assert!(
        xml.contains(r#"<w:rPr><w:u w:val="single"/><w:vertAlign w:val="superscript"/></w:rPr>"#)
    );
}

#[test]
fn txt_04_hard_break_is_a_w_br() {
    let xml = xml_of(&[para(vec![text("a"), Inline::LineBreak, text("b")])]);
    assert!(xml.contains(r#"<w:t xml:space="preserve">a</w:t></w:r><w:r><w:br/></w:r><w:r>"#));
}

#[test]
fn txt_06_spaces_and_non_breaking_spaces_are_kept() {
    let xml = xml_of(&[para(vec![text("« Bonjour\u{a0}» a\u{202f}:  b ")])]);
    assert!(xml.contains("<w:t xml:space=\"preserve\">« Bonjour\u{a0}» a\u{202f}:  b </w:t>"));
}

#[test]
fn lnk_01_internal_links_target_heading_bookmarks() {
    let link = |url: &str| {
        para(vec![Inline::Link {
            url: url.into(),
            title: None,
            content: vec![text("go")],
        }])
    };
    let (out, _) = write(&[
        link("#details"),
        heading(2, "Details"),
        heading(3, "1. Setup"),
        link("#nowhere"),
    ]);
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<w:hyperlink w:anchor="details" w:history="1">"#));
    assert!(xml.contains(r#"<w:bookmarkStart w:id="1" w:name="details"/>"#));
    assert!(xml.contains(r#"<w:bookmarkEnd w:id="1"/>"#));
    // Bookmark names start with a letter.
    assert_eq!(out.value.bookmarks[1].slug, "1-setup");
    assert_eq!(out.value.bookmarks[1].name, "h_1_setup");
    assert_eq!(ids(&out).iter().filter(|id| **id == "LNK-01").count(), 1);
}

#[test]
fn lnk_01_bookmark_names_are_at_most_40_characters() {
    let long = "A very long heading that goes on and on and on for ever";
    let (out, _) = write(&[heading(2, long), heading(2, long)]);
    let names: Vec<&str> = out
        .value
        .bookmarks
        .iter()
        .map(|b| b.name.as_str())
        .collect();
    assert!(names.iter().all(|n| n.len() <= 40));
    assert_ne!(names[0], names[1]);
}

#[test]
fn lnk_02_accented_headings_keep_the_github_slug() {
    let (out, _) = write(&[heading(2, "Sécurité réseau !")]);
    assert_eq!(out.value.bookmarks[0].slug, "sécurité-réseau-");
    assert_eq!(out.value.bookmarks[0].name, "securite_reseau_");
}

#[test]
fn lnk_03_duplicate_headings_get_numbered_slugs() {
    let (out, _) = write(&[
        heading(2, "Intro"),
        heading(2, "Intro"),
        heading(2, "Intro"),
    ]);
    let slugs: Vec<&str> = out
        .value
        .bookmarks
        .iter()
        .map(|b| b.slug.as_str())
        .collect();
    assert_eq!(slugs, ["intro", "intro-1", "intro-2"]);
    let names: Vec<&str> = out
        .value
        .bookmarks
        .iter()
        .map(|b| b.name.as_str())
        .collect();
    assert_eq!(names, ["intro", "intro_1", "intro_2"]);
}

#[test]
fn lnk_08_relative_markdown_links_are_kept_with_a_warning() {
    let (out, package) = write(&[para(vec![Inline::Link {
        url: "guide.md#setup".into(),
        title: None,
        content: vec![text("guide")],
    }])]);
    assert_eq!(ids(&out), ["TPL-15", "LNK-08"]);
    let rels = part(&package, "word/_rels/document.xml.rels");
    assert!(rels.contains(r#"Target="guide.md#setup" TargetMode="External""#));
}

#[test]
fn ftn_01_footnote_inside_a_footnote_is_written_in_parentheses() {
    let (out, package) = write(&[para(vec![
        text("a"),
        Inline::Footnote(vec![para(vec![
            text("outer"),
            Inline::Footnote(vec![para(vec![text("inner")])]),
        ])]),
    ])]);
    assert!(ids(&out).contains(&"FTN-01"));
    let footnotes = part(&package, "word/footnotes.xml");
    assert!(footnotes.contains(r#"<w:t xml:space="preserve"> (inner)</w:t>"#));
    assert_eq!(count(&footnotes, "<w:footnoteRef/>"), 1);
    assert!(!footnotes.contains("footnoteReference"));
}

#[test]
fn htm_02_comments_become_hidden_text() {
    let xml = xml_of(&[
        Block::Comment(" draft ".into()),
        para(vec![text("a"), Inline::Comment("note".into())]),
    ]);
    assert!(xml.contains(r#"<w:pPr><w:pStyle w:val="Normal"/><w:rPr><w:vanish/></w:rPr></w:pPr><w:r><w:rPr><w:vanish/></w:rPr><w:t xml:space="preserve">&lt;!-- draft --&gt;</w:t>"#));
    assert!(xml.contains(
        r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t xml:space="preserve">&lt;!--note--&gt;</w:t></w:r>"#
    ));
}

#[test]
fn mth_02_formulas_are_word_equations_and_refused_ones_code() {
    let (out, package) = write(&[
        Block::Math("E = mc^2".into()),
        para(vec![text("a "), Inline::Math("x_1".into())]),
        Block::Math(r"\foo{x}".into()),
        para(vec![Inline::Math(r"\bar".into())]),
    ]);
    let xml = &out.value.xml;
    // Display math: its own body paragraph; inline math: an m:oMath among the runs.
    assert!(xml.starts_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><m:oMathPara><m:oMath><m:r>"#
    ));
    assert!(xml.contains(
        r#"<w:t xml:space="preserve">a </w:t></w:r><m:oMath><m:sSub><m:e><m:r><m:t>x</m:t>"#
    ));
    // Refused: kept as code. Parsing warns about them, with their line.
    assert!(
        xml.contains(r#"w:name="_FormworkCode0"/><w:r><w:t xml:space="preserve">\foo{x}</w:t>"#)
    );
    assert!(
        xml.contains(r#"<w:rStyle w:val="CodeChar"/></w:rPr><w:t xml:space="preserve">\bar</w:t>"#)
    );
    assert!(!ids(&out).contains(&"MTH-02"));
    assert_eq!(out.value.code_languages, [Some("latex".to_owned())]);
    // Every formula is recorded, in order.
    let recorded: Vec<(&str, bool, bool)> = out
        .value
        .equations
        .iter()
        .map(|e| (e.latex.as_str(), e.refused, e.fingerprint.is_empty()))
        .collect();
    assert_eq!(
        recorded,
        [
            ("E = mc^2", false, false),
            ("x_1", false, false),
            (r"\foo{x}", true, true),
            (r"\bar", true, true),
        ]
    );
    assert_eq!(
        out.value.equations[1].fingerprint,
        "sSub[](e[]('x') sub[]('1'))"
    );
    // The main part declares the OMML namespace on its root, as Word does.
    assert!(part(&package, "word/document.xml").contains(&format!(r#"<w:document xmlns:m="{M}""#)));
    let (_, plain) = write(&[para(vec![text("$5")])]);
    assert!(!part(&plain, "word/document.xml").contains("xmlns:m"));
}

#[test]
fn mth_02_a_formula_in_a_footnote_declares_the_namespace_there() {
    let (out, package) = write(&[para(vec![
        text("a"),
        Inline::Footnote(vec![para(vec![Inline::Math("y".into())])]),
    ])]);
    assert_eq!(out.value.equations.len(), 1);
    let footnotes = part(&package, "word/footnotes.xml");
    assert!(footnotes.contains(&format!(r#"<w:footnotes xmlns:m="{M}""#)));
    assert!(footnotes.contains("<m:oMath>"));
    assert!(!part(&package, "word/document.xml").contains("xmlns:m"));
}

#[test]
fn mth_02_toc_entries_hold_the_equations_of_headings() {
    let (out, _) = write(&[
        Block::Toc,
        Block::Heading {
            level: 1,
            content: vec![text("Energy "), Inline::Math("E=mc^2".into())],
        },
        Block::Heading {
            level: 2,
            content: vec![Inline::Math(r"\foo".into()), text(" kept")],
        },
    ]);
    let xml = &out.value.xml;
    // The equation is in the entry and in the heading; the refused formula is text.
    assert_eq!(count(xml, "<m:oMath><m:r><m:t>E=m</m:t>"), 2, "{xml}");
    assert_eq!(
        count(xml, r#"<w:t xml:space="preserve">\foo kept</w:t>"#),
        1,
        "{xml}"
    );
    // Only the formulas of the body are recorded, not their TOC copies.
    assert_eq!(out.value.equations.len(), 2);
}

/// The deepest nesting of `<w:hyperlink>` elements in `xml`.
fn hyperlink_depth(xml: &str) -> usize {
    let (mut depth, mut deepest) = (0usize, 0);
    for (at, _) in xml.match_indices("w:hyperlink") {
        if xml[..at].ends_with("</") {
            depth -= 1;
        } else if xml[..at].ends_with('<') {
            depth += 1;
            deepest = deepest.max(depth);
        }
    }
    deepest
}

#[test]
fn inl_10_code_in_a_link_keeps_the_link_look() {
    let (out, _) = write_markdown("[`code`](https://example.com)\n");
    let xml = &out.value.xml;
    assert!(
        xml.contains(
            r#"<w:r><w:rPr><w:rStyle w:val="CodeChar"/><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr><w:t xml:space="preserve">code</w:t></w:r></w:hyperlink>"#
        ),
        "{xml}"
    );
}

#[test]
fn inl_10_a_link_in_a_link_closes_the_outer_hyperlink() {
    let html = r#"<table><tr><td><a href="https://a.example">a <a href="https://b.example">b</a> c</a></td></tr></table>"#;
    let (out, package) = write(&[Block::Html(html.into())]);
    let xml = &out.value.xml;
    assert_eq!(hyperlink_depth(xml), 1, "{xml}");
    assert_eq!(count(xml, "<w:hyperlink "), count(xml, "</w:hyperlink>"));
    for text in [">a </w:t>", ">b</w:t>", "> c</w:t>"] {
        assert!(xml.contains(text), "{text} in {xml}");
    }
    let rels = part(&package, "word/_rels/document.xml.rels");
    assert!(rels.contains("https://b.example"));
    // In Markdown too: the inner link's text keeps its own target.
    let link = |url: &str, content| Inline::Link {
        url: url.into(),
        title: None,
        content,
    };
    let nested = link("#x", vec![link("https://c.example", vec![text("c")])]);
    let xml = xml_of(&[para(vec![nested])]);
    assert_eq!(hyperlink_depth(&xml), 1, "{xml}");
    assert!(
        !xml.contains(r#"w:anchor="x" w:history="1"></w:hyperlink>"#),
        "{xml}"
    );
}

#[test]
fn inl_01_a_formula_takes_the_direct_formatting_around_it() {
    let (out, _) = write_markdown("**$x$** and [$y$](https://example.com)\n");
    let xml = &out.value.xml;
    assert!(
        xml.contains(r#"<m:r><w:rPr><w:b/></w:rPr><m:t>x</m:t></m:r>"#),
        "{xml}"
    );
    // A link's character style stays on the text.
    assert!(xml.contains(r#"<m:oMath><m:r><m:t>y</m:t></m:r></m:oMath></w:hyperlink>"#));
}

#[test]
fn ftn_03_the_number_never_lands_in_a_table_a_comment_or_code() {
    for markdown in [
        "Text[^1]\n\n[^1]: | A |\n    | --- |\n    | 1 |\n",
        "Text[^1]\n\n[^1]: <!-- c -->\n\n    Note.\n",
        "Text[^1]\n\n[^1]: ```\n    code\n    ```\n",
    ] {
        let (_, package) = write_markdown(markdown);
        let footnotes = part(&package, "word/footnotes.xml");
        let note = &footnotes[footnotes.find(r#"<w:footnote w:id="1">"#).unwrap()..];
        // The number has a visible paragraph of its own, first in the note.
        assert!(
            note.starts_with(concat!(
                r#"<w:footnote w:id="1"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr>"#,
                r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r>"#,
                r#"<w:r><w:t xml:space="preserve"> </w:t></w:r></w:p>"#
            )),
            "{markdown}: {note}"
        );
        assert_eq!(count(note, "<w:footnoteRef/>"), 1);
    }
}
