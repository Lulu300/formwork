//! Quotes, alerts, lists and code blocks through Word.

use super::*;

/// COD-12: two code blocks in a row read back as two blocks with the same content,
/// without a block for their separator, with and without the stored source, and also
/// without the code bookmarks: the separator splits them. Without the metadata, the
/// languages are lost (COD-04).
#[test]
fn cod_12_adjacent_code_blocks_read_back_as_two_blocks() {
    let package = profile_package();
    let markdown = "```python\nprint(1)\n```\n\n```\nplain\n```\n\n> ```sh\n> a\n> ```\n>\n> ```\n> b\n> ```\n\n- item\n\n  ```\n  c\n  ```\n\n  ```\n  d\n  ```\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let without_languages = markdown.replace("python", "").replace("sh", "");
    let without_bookmarks = edit_parts(&plain(&docx.value), |_, xml| {
        xml.replace("_FormworkCode", "_OtherMark")
    });
    for (bytes, expected) in [
        (docx.value.clone(), markdown),
        (plain(&docx.value), without_languages.as_str()),
        (without_bookmarks, without_languages.as_str()),
    ] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, expected);
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    }
}

/// QUO-05: an alert keeps the code blocks, lists and tables it holds, with and without
/// the stored source, round after round. A quote does the same (QUO-02).
#[test]
fn quo_05_alerts_keep_their_blocks_round_after_round() {
    let package = profile_package();
    for markdown in [
        "> [!NOTE]\n> One block:\n>\n> ```\n> a\n> ```\n",
        "> [!NOTE]\n> Two blocks:\n>\n> ```\n> a\n> ```\n>\n> ```\n> b\n> ```\n",
        "> [!TIP]\n> Mixed:\n>\n> - item\n>\n> | A |\n> | --- |\n> | 1 |\n>\n> Done.\n",
        "> Quote:\n>\n> ```\n> q\n> ```\n>\n> ```\n> r\n> ```\n",
    ] {
        let mut text = markdown.to_owned();
        for _ in 0..3 {
            let docx = markdown_to_docx(&text, Path::new("."), &package, &[], true, None, &Sketch)
                .expect("MD → DOCX");
            let plain_back =
                docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
                    .expect("DOCX → MD");
            assert_eq!(plain_back.value.markdown, markdown);
            text = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
                .expect("DOCX → MD")
                .value
                .markdown;
            assert_eq!(text, markdown);
        }
    }
}

/// QUO-03, LST-06, MTH-01, INL-10: a quote starting with `[!NOTE]`, a task starting with
/// code, a formula starting with a space, nested alerts of one kind, a footnote starting
/// with a table, a code block or a comment, a nested list in an alert, code in a link and
/// a bold formula come back through Word, with and without the stored source. Word drops
/// the space of the formula.
#[test]
fn nested_blocks_and_edge_formulas_come_back_through_word() {
    let package = profile_package();
    for (markdown, plain_back) in [
        ("> \\[!NOTE] x\n", "> \\[!NOTE] x\n"),
        (
            "- [ ]\n\n  ```\n  c\n  ```\n",
            "- [ ]\n\n  ```\n  c\n  ```\n",
        ),
        ("a $` .5`$ b\n", "a $`.5`$ b\n"),
        (
            "> [!NOTE]\n> a\n>\n> > [!NOTE]\n> > b\n",
            "> [!NOTE]\n> a\n>\n> > [!NOTE]\n> > b\n",
        ),
        (
            "Text[^1]\n\n[^1]: | A |\n    | --- |\n    | 1 |\n",
            "Text[^1]\n\n[^1]: | A |\n    | --- |\n    | 1 |\n",
        ),
        (
            "Text[^1]\n\n[^1]: ```\n    code\n    ```\n",
            "Text[^1]\n\n[^1]: ```\n    code\n    ```\n",
        ),
        (
            "Text[^1]\n\n[^1]: <!-- c -->\n\n    Note.\n",
            "Text[^1]\n\n[^1]: <!-- c -->\n\n    Note.\n",
        ),
        (
            "> [!TIP]\n> a\n>\n> - b\n>   - c\n>\n> d\n",
            "> [!TIP]\n> a\n>\n> - b\n>   - c\n>\n> d\n",
        ),
        (
            "See [`code`](https://example.com) and **$x$**.\n",
            // An equation carries no Markdown formatting of its own.
            "See [`code`](https://example.com) and $x$.\n",
        ),
    ] {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let read = |bytes: &[u8]| {
            docx_to_markdown(bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD")
        };
        let plain_read = read(&plain(&docx.value));
        assert_eq!(plain_read.value.markdown, plain_back);
        assert!(plain_read.warnings.is_empty(), "{:?}", plain_read.warnings);
        assert_eq!(read(&docx.value).value.markdown, markdown);
    }
}

/// QUO-05: a document written by Formwork 3.0.1 (main 1f7eee9, synthetic content), whose
/// alerts have no bookmark and whose stored hashes pair each alert with its label and
/// text only. The blocks that fell out of the alerts come back once, after them, with a
/// QUO-05 warning.
#[test]
fn quo_05_a_3_0_1_document_gives_the_blocks_of_its_alerts_once() {
    let package = profile_package();
    let docx = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/quo-05-alerts-written-by-3.0.1.docx"),
    )
    .expect("test DOCX");
    let back = docx_to_markdown(&docx, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    let markdown = &back.value.markdown;
    assert!(
        markdown.ends_with(concat!(
            "> [!NOTE]\n> Two code blocks:\n\n```\nalpha\n```\n\n```\nbeta\n```\n\nAfter.\n\n",
            "- Item\n\n> [!TIP]\n> In a list:\n\n```\ngamma\n```\n",
        )),
        "{markdown}"
    );
    let ids: Vec<_> = back.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["QUO-05"]);
}

/// Ordinary prose for paragraphs typed in Word: every letter of a URL shows up in it.
const PROSE: [&str; 4] = [
    "The platform services team keeps the shared build agents, the package registry and the deployment pipelines running for every product group at Acme.",
    "Last quarter an expired certificate on the registry stopped every build for two hours; the fix was quick, but nobody had checked the expiry dates.",
    "Deployments now follow a weekly schedule: changes are frozen on Wednesday, verified on Thursday and released on Friday morning with a rollback plan.",
    "Monitoring covers queue lengths, job durations and disk usage, and each alert links to a runbook that explains the first checks to make.",
];

/// QUO-05: paragraphs added in Word, elsewhere or right after a remote image, short or
/// a page long, never take the image's source away: it keeps its URL (IMG-08). Only a
/// container (an alert, a quote, a list) can lose blocks that read back after it.
#[test]
fn quo_05_paragraphs_added_in_word_leave_a_remote_image_as_written() {
    let short =
        "![logo](https://example.com/logo.png)\n\nMiddle paragraph.\n\nClosing paragraph.\n";
    let long = "Intro.\n\n![Overview](https://cdn.acme.example/images/platform-overview.png)\n\nClosing paragraph.\n";
    let page: Vec<&str> = PROSE.iter().copied().cycle().take(12).collect();
    let cases: [(&str, &str, Vec<&str>); 5] = [
        (short, "Closing paragraph.", vec!["a"]),
        (short, "Closing paragraph.", vec!["logo"]),
        (short, "logo", vec!["logo"]),
        (short, "logo", PROSE.to_vec()),
        (long, "Overview", page),
    ];
    for (markdown, after, typed) in cases {
        let back = edited(markdown, |xml| {
            let at = paragraph(&xml, after).end;
            let new: String = typed
                .iter()
                .map(|text| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"))
                .collect();
            format!("{}{new}{}", &xml[..at], &xml[at..])
        });
        let image = markdown
            .lines()
            .find(|line| line.starts_with("!["))
            .expect("image line");
        assert!(
            back.value.markdown.contains(&format!("{image}\n")),
            "{}",
            back.value.markdown
        );
        assert!(
            back.warnings.iter().all(|w| w.id != "QUO-05"),
            "{:?}",
            back.warnings
        );
    }
}

/// QUO-05: a paragraph typed in Word right after a quote that ends with a remote image,
/// and starting with that image's URL, leaves the quote as written: the text a container
/// lost must be whole read blocks, which that paragraph is not (FIX-17 R5-1).
#[test]
fn quo_05_a_typed_paragraph_starting_with_a_lost_url_leaves_the_quote_as_written() {
    let markdown = "> A quote with a remote image:\n>\n> ![Logo](https://cdn.acme.example/logo.png)\n\nAfter.\n";
    let typed = "https://cdn.acme.example/logo.png is where the logo now lives.";
    let back = edited(markdown, |xml| {
        let at = paragraph(&xml, "After.").start;
        let new = format!("<w:p><w:r><w:t>{typed}</w:t></w:r></w:p>");
        format!("{}{new}{}", &xml[..at], &xml[at..])
    });
    assert_eq!(
        back.value.markdown,
        markdown.replace("\nAfter.", &format!("\n{typed}\n\nAfter."))
    );
    assert!(
        back.warnings.iter().all(|w| w.id != "QUO-05"),
        "{:?}",
        back.warnings
    );
}

/// QUO-05: an alert or a quote in a list item reads back after the list, once, with a
/// QUO-02 warning: Word cannot hold it there. Source reuse restores it unchanged.
#[test]
fn quo_05_an_alert_or_a_quote_in_a_list_item_comes_back_once_with_a_warning() {
    let package = profile_package();
    for (markdown, expected) in [
        (
            "- item\n\n  > [!NOTE]\n  > In a list:\n  >\n  > ```\n  > x\n  > ```\n",
            "- item\n\n> [!NOTE]\n> In a list:\n\n```\nx\n```\n",
        ),
        (
            "- item\n\n  > Quoted:\n  >\n  > ```\n  > y\n  > ```\n",
            "- item\n\n> Quoted:\n\n```\ny\n```\n",
        ),
    ] {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
        let back = docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        assert_eq!(back.value.markdown, expected);
        assert!(
            back.warnings.iter().any(|w| w.id == "QUO-02"),
            "{:?}",
            back.warnings
        );
    }
}

/// LST-04: a table or a heading in a list item reads back after the list. Unchanged, source
/// reuse restores it; edited, it stays there with a LST-04 warning, not QUO-05.
#[test]
fn lst_04_a_table_or_heading_in_a_list_item_is_restored_or_warned() {
    let package = profile_package();
    let markdown = "- The table:\n\n  | Key | Value |\n  |-----|-------|\n  | a   | 1     |\n\n- # Heading in an item\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    let edited = edited(markdown, |xml| xml.replace(">Value<", ">Worth<"));
    assert!(
        edited.value.markdown.contains("\n| Key | Worth |"),
        "{}",
        edited.value.markdown
    );
    let ids: Vec<_> = edited.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["LST-04"]);
}

/// LST-04: an item that starts with a heading or a table is an empty numbered paragraph in
/// Word, read as that item. Unchanged, the list comes back as written; edited, the heading
/// or table comes back after the item, the later items as another list, with a warning.
/// An item that starts with code or a sublist keeps it, also edited.
#[test]
fn lst_04_an_item_that_starts_with_another_block_comes_back_as_that_item() {
    let package = profile_package();
    let code = "- ```\n  code\n  ```\n- second\n";
    let sublist = "- - nested\n  - more\n- second\n";
    let cases = [
        (
            "- ## Heading item\n\n  Text.\n\n- second\n".to_owned(),
            "-\n\n## Heading item\n\nText.\n\n- second, edited\n".to_owned(),
            vec!["LST-04"],
        ),
        (
            "1. | k |\n   |---|\n   | v |\n2. second\n".to_owned(),
            "1.\n\n| k |\n| --- |\n| v |\n\n1. second, edited\n".to_owned(),
            vec!["LST-04"],
        ),
        (
            code.to_owned(),
            code.replace("second", "second, edited"),
            vec![],
        ),
        (
            sublist.to_owned(),
            sublist.replace("second", "second, edited"),
            vec![],
        ),
    ];
    for (markdown, expected, warned) in cases {
        let docx = markdown_to_docx(
            &markdown,
            Path::new("."),
            &package,
            &[],
            true,
            None,
            &Sketch,
        )
        .expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
        let edited = edited(&markdown, |xml| xml.replace(">second<", ">second, edited<"));
        assert_eq!(edited.value.markdown, expected);
        let ids: Vec<_> = edited.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, warned, "{markdown}");
    }
}

/// LST-04, TXT-11: an empty numbered paragraph left in Word, at the end of a list or in
/// place of an emptied item, is spacing: only one followed by a block inside its item
/// starts that item.
#[test]
fn lst_04_an_empty_numbered_paragraph_left_in_word_is_dropped() {
    let markdown = "- a\n- b\n- c\n\nAfter.\n";
    let edited = edited(markdown, |mut xml| {
        let last = paragraph(&xml, ">c<");
        let empty = regex::Regex::new(r"(?s)<w:r>.*?</w:r>").expect("regex");
        let trailing = empty.replace_all(&xml[last.clone()], "").into_owned();
        xml.insert_str(last.end, &trailing);
        let mut xml = xml.replace(">a<", ">a2<");
        let middle = paragraph(&xml, ">b<");
        let emptied = empty.replace_all(&xml[middle.clone()], "").into_owned();
        xml.replace_range(middle, &emptied);
        xml
    });
    assert_eq!(edited.value.markdown, "- a2\n- c\n\nAfter.\n");
    assert!(edited.warnings.is_empty(), "{:?}", edited.warnings);
}

/// QUO-02: Word moves the start bookmark of a quote that starts with a table into the
/// table's first cell. The quote still holds the table, with or without the metadata,
/// and once edited.
#[test]
fn quo_02_a_quote_that_starts_with_a_table_keeps_it_after_a_word_save() {
    let package = profile_package();
    let markdown = "Before.\n\n> | k | l |\n> | --- | --- |\n> | v | w |\n>\n> After the table.\n\nBetween.\n\n> | x |\n> | --- |\n> | y |\n\nOutside.\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let start = regex::Regex::new(
        r#"(?s)(<w:bookmarkStart w:id="\d+" w:name="_FormworkQuote\d+"/>)(<w:tbl>.*?<w:p>(?:<w:pPr>.*?</w:pPr>)?)"#,
    )
    .expect("regex");
    let saved = edit_parts(&docx.value, |name, xml| match name {
        "word/document.xml" => start.replace_all(&xml, "$2$1").into_owned(),
        _ => xml,
    });
    assert_ne!(saved, docx.value, "no quote bookmark before a table");
    for bytes in [saved.clone(), plain(&saved)] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    }
    let edited = edit_parts(&saved, |name, xml| match name {
        "word/document.xml" => xml.replace(">w<", ">z<"),
        _ => xml,
    });
    let back =
        docx_to_markdown(&edited, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown.replace("| w |", "| z |"));
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// QUO-05: an alert inside a quote keeps its code block, with and without the metadata.
#[test]
fn quo_05_an_alert_in_a_quote_keeps_its_blocks() {
    let package = profile_package();
    let markdown = "> Outer:\n>\n> > [!CAUTION]\n> > Inner:\n> >\n> > ```\n> > z\n> > ```\n>\n> Outer again.\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    for bytes in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    }
}

/// QUO-05: in an alert, a paragraph that reads like the label after a code block is
/// text, not a label: it stays unchanged, after an edit, without the metadata, and in a
/// plain Word file without the bookmarks, where only a bold label starts an alert there.
#[test]
fn quo_05_a_label_like_paragraph_after_code_in_an_alert_stays() {
    let package = profile_package();
    let markdown = "> [!WARNING]\n> Intro.\n>\n> ```\n> x\n> ```\n>\n> Warning\n>\n> Last.\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    for bytes in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
    }
    let edited = edited(markdown, |xml| xml.replace(">Last.<", ">Last Z.<"));
    assert_eq!(edited.value.markdown, markdown.replace("Last.", "Last Z."));
    let bare = edit_parts(&plain(&docx.value), |_, xml| {
        xml.replace("_FormworkAlert", "_OtherMark")
    });
    let back = docx_to_markdown(&bare, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(
        back.value.markdown,
        "> [!WARNING]\n> Intro.\n\n```\nx\n```\n\n> [!WARNING]\n> Warning\n>\n> Last.\n"
    );
}

/// QUO-01 is warned only when a quote is re-read: an alert in a list item, re-read after
/// the list, leaves the restored nested quote silent; unchanged, the alert is restored too
/// (QUO-02).
#[test]
fn quo_01_is_not_warned_when_only_an_alert_is_re_read() {
    let package = profile_package();
    let markdown = "> Outer\n>\n> > Inner\n\n- item\n\n  > [!NOTE]\n  > In a list.\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    // Edited, the alert is re-read after the list; the nested quote stays restored.
    let edited = edited(markdown, |xml| {
        xml.replace(">In a list.<", ">In a list, edited.<")
    });
    assert!(
        edited.value.markdown.starts_with("> Outer\n>\n> > Inner\n"),
        "{}",
        edited.value.markdown
    );
    let ids: Vec<_> = edited.warnings.iter().map(|w| w.id).collect();
    assert!(!ids.contains(&"QUO-01"), "{ids:?}");
    assert!(ids.contains(&"QUO-02"), "{ids:?}");
}

/// QUO-01 and IMG-08 next to each other: a flattened nested quote and a remote image read
/// back differently from their source, yet an unchanged round trip gives the source.
#[test]
fn a_nested_quote_before_a_remote_image_comes_back_as_written() {
    let package = profile_package();
    let markdown =
        "> The logo comes next.\n>\n> > A nested quote.\n\n![logo](https://example.com/logo.png)\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
}

/// An edited list next to an unchanged nested quote: the quote comes back nested, and
/// no QUO-01 warning says otherwise.
#[test]
fn quo_01_no_warning_when_the_flattened_quote_is_restored() {
    let back = edited("* aaa\n* ccc\n\n> outer\n>\n> > inner\n", |xml| {
        xml.replace(">ccc<", ">ddd<")
    });
    assert_eq!(
        back.value.markdown,
        "- aaa\n- ddd\n\n> outer\n>\n> > inner\n"
    );
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// Without source reuse, a quote inside a list item is not restored; the warning names
/// that loss (QUO-02), not nested quotes (QUO-01). A top-level quote after a list is told
/// apart from it.
#[test]
fn a_quote_inside_a_list_item_warns_with_quo_02() {
    let package = profile_package();
    let warnings = |markdown: &str| {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let back = docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        back.warnings.iter().map(|w| w.id).collect::<Vec<_>>()
    };
    assert_eq!(warnings("- a\n\n  > q\n- b\n"), ["QUO-02"]);
    assert_eq!(warnings("- x\n\n  > - y\n"), ["QUO-02"]);
    assert!(warnings("- x\n\n> a\n").is_empty());
    assert_eq!(warnings("- x\n\n> > b\n>\n> c\n"), ["QUO-01"]);
    assert_eq!(warnings("- x\n\n> a\n>\n> > b\n"), ["QUO-01"]);
    // Read back split around the quote of its middle item, the list is restored by
    // source reuse, with nothing twice.
    let docx = markdown_to_docx(
        "- a\n\n  > q\n- b\n",
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD → DOCX");
    let read = |docx: &[u8]| {
        docx_to_markdown(docx, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD")
            .value
            .markdown
    };
    assert_eq!(read(&docx.value), "- a\n\n  > q\n- b\n");
}

/// Task boxes are clickable controls that read back as tasks (LST-06), a list in a quote
/// reads back as part of the quote (QUO-02), and a hidden thematic break is still `---` (BRK-01).
#[test]
fn task_boxes_quoted_lists_and_hidden_breaks_round_trip() {
    let mut package = profile_package();
    package.profile.options.thematic_break = Some(formwork_core::profile::ThematicBreak::Hidden);
    let markdown = "- [x] done\n- [ ] todo\n\n> text\n>\n> - a\n> - b\n\n---\n\nend\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let mut zip = zip::ZipArchive::new(Cursor::new(docx.value.clone())).expect("zip");
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .expect("document")
        .read_to_string(&mut xml)
        .expect("UTF-8 part");
    assert_eq!(xml.matches("<w14:checkbox>").count(), 2);
    assert!(xml.contains("xmlns:w14=") && xml.contains(r#"mc:Ignorable="w14""#));
    assert!(xml.contains(r#"<w:pStyle w:val="Quote"/><w:numPr>"#));
    assert!(xml.contains("<w:rPr><w:vanish/></w:rPr></w:pPr></w:p>"));
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    assert_eq!(
        parse_markdown(&back.value.markdown).value,
        parse_markdown(markdown).value,
        "{}",
        back.value.markdown
    );
}

/// Without source reuse, a quote nested in a quote still warns with QUO-01 when the quote
/// holds lists (QUO-02).
#[test]
fn nested_quotes_around_lists_warn_with_quo_01() {
    let package = profile_package();
    for markdown in [
        "> - a\n>   > q\n",
        "> - a\n>\n>   > q\n>\n> c\n",
        "> > - a\n",
        "> - a\n>\n> > q\n",
    ] {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let back = docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        let ids: Vec<_> = back.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["QUO-01"], "{markdown:?}");
    }
    // A plain continuation paragraph of a quoted item is not a nested quote.
    let docx = markdown_to_docx(
        "> - a\n>\n>   more\n",
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// LAY-21: the `w:keepNext` and `w:keepLines` of a list kept with its introduction never
/// reach the Markdown.
#[test]
fn lay_21_a_list_kept_with_its_intro_reads_back_as_without() {
    let fixture = fixture_named("LAY-21-list-intro");
    let source = fs::read_to_string(fixture.input()).unwrap();
    let on = layout_package(serde_json::json!({ "lists": { "keep_with_intro": true } }));
    let off = layout_package(serde_json::json!({}));
    let back = read_back(&fixture, &source, &on).unwrap();
    assert_eq!(back[0], source);
    assert_eq!(back, read_back(&fixture, &source, &off).unwrap());
}
