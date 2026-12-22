//! End to end: every Markdown fixture goes Markdown → DOCX → Markdown and keeps its
//! body byte for byte (source reuse, SPEC §8), also once the DOCX is edited.

use crate::common;

use std::fs;
use std::io::{Cursor, Read};
use std::ops::Range;
use std::path::Path;

use common::Sketch;
use common::{Fixture, check_fixtures, edit_parts, plain};
use formwork_core::profile::{BodyStart, FirstH1};
use formwork_core::warning::Location;
use formwork_core::{Output, ProfilePackage};
use formwork_docx::{MarkdownFiles, check, docx_to_markdown, markdown_to_docx, parse_markdown};

/// Front matter fixtures test the front matter, not the body conversion.
const SKIPPED_CATEGORIES: &[&str] = &["fmt"];

#[test]
fn markdown_fixtures_survive_a_docx_round_trip() {
    let package = profile_package();
    check_fixtures(|fixture| {
        let category = fixture.category.as_str();
        if SKIPPED_CATEGORIES.contains(&category) {
            return Ok(());
        }
        round_trip(fixture, &package)
    });
}

/// The layout rules change the Word output only: every fixture reads back as with the
/// layout turned off, with and without the metadata (V4-D3, LAY-01, LAY-12), and none of
/// the sizes they write is taken for one set in Word (TBL-06, IMG-02, MER-01).
#[test]
fn layout_rules_leave_the_round_trip_as_it_is() {
    let off = layout_package(serde_json::json!({ "enabled": false }));
    let layouts = [
        serde_json::json!({
            "tables": { "width": "content", "split_rows": false },
            "headings": { "page_break_before": [1, 2], "page_break_after": [3], "keep_with_next": true },
            "widow_control": true,
            "toc_levels": 5
        }),
        serde_json::json!({
            "tables": { "width": "page", "split_rows": true },
            "headings": {
                "page_break_before": [],
                "page_break_after": [1, 2, 3, 4, 5, 6],
                "keep_with_next": false
            },
            "widow_control": false,
            "toc_levels": 1
        }),
        // The 4.7 picture and table rules are dropped on the way back (LAY-13 to LAY-16).
        serde_json::json!({
            "tables": {
                "cell_padding": { "horizontal": "0.4cm", "vertical": "0.1cm" },
                "borders": "horizontal"
            },
            "images": { "max_width": 40, "align": "center" }
        }),
        // Captions are dropped on the way back, their text giving the titles (LAY-19).
        serde_json::json!({ "images": { "captions": true } }),
        // A list kept with its introduction reads back as any list (LAY-21).
        serde_json::json!({ "lists": { "keep_with_intro": true } }),
    ]
    .map(layout_package);
    check_fixtures(|fixture| {
        if SKIPPED_CATEGORIES.contains(&fixture.category.as_str()) {
            return Ok(());
        }
        let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
        let expected = read_back(fixture, &source, &off)?;
        for package in &layouts {
            let back = read_back(fixture, &source, package)?;
            if back != expected {
                return Err(format!(
                    "{:?} changes the Markdown\nback:\n{back:?}\nwithout:\n{expected:?}",
                    package.profile.layout
                ));
            }
        }
        Ok(())
    });
}

/// The round-trip profile with the `layout` record.
fn layout_package(layout: serde_json::Value) -> ProfilePackage {
    let mut package = profile_package();
    package.profile.layout = serde_json::from_value(layout).expect("layout record");
    package
}

/// The Markdown `source` reads back as after a conversion with `package`, with and without
/// the metadata.
fn read_back(
    fixture: &Fixture,
    source: &str,
    package: &ProfilePackage,
) -> Result<[String; 2], String> {
    let docx = markdown_to_docx(source, &fixture.dir, package, &[], true, None, &Sketch)
        .map_err(|e| format!("MD → DOCX failed: {e}"))?
        .value;
    let markdown = |bytes: &[u8]| {
        let output = docx_to_markdown(bytes, &package.profile, &fixture.dir.join("back.md"))
            .map_err(|e| format!("DOCX → MD failed: {e}"))?;
        let size = |key: &str| {
            matches!(
                key,
                "TBL-06.widths"
                    | "IMG-02.size"
                    | "IMG-02.crop"
                    | "MER-01.resized"
                    | "MER-01.cropped"
            )
        };
        match output.warnings.iter().find(|w| size(w.text.key())) {
            Some(warning) => Err(format!("a size Formwork wrote warns: {warning:?}")),
            None => Ok(output.value.markdown),
        }
    };
    Ok([markdown(&docx)?, markdown(&plain(&docx))?])
}

/// The fixture of LAY-19, its pictures in the body, a quote, an alert and a list item.
fn captions_fixture() -> Fixture {
    common::fixtures()
        .into_iter()
        .find(|fixture| fixture.name == "LAY-19-captions")
        .expect("LAY-19 fixture")
}

/// The LAY-19 fixture converted with captions on in a variant of the language `lang`,
/// edited with `edit` as Word would save it, and read back with and without the metadata, as Markdown and warnings. Without
/// the metadata, the pictures are extracted and the diagram is a picture (MER-01): their
/// source is put back.
fn captions_edited(
    lang: &str,
    edit: impl Fn(String) -> String,
) -> [(String, Vec<&'static str>); 2] {
    let fixture = captions_fixture();
    let mut package = layout_package(serde_json::json!({ "images": { "captions": true } }));
    package.lang = lang.into();
    let source = fs::read_to_string(fixture.input()).unwrap();
    let docx = markdown_to_docx(&source, &fixture.dir, &package, &[], true, None, &Sketch)
        .expect("MD → DOCX")
        .value;
    let changed = edit_parts(&docx, |name, xml| {
        if name == "word/document.xml" {
            edit(xml)
        } else {
            xml
        }
    });
    let back = |docx: &[u8]| {
        let back = docx_to_markdown(docx, &package.profile, &fixture.dir.join("back.md"))
            .expect("DOCX → MD");
        let markdown = back
            .value
            .markdown
            .replace("back_assets/image-001.png", "images/pic.png")
            .replace(
                "![Order flow](back_assets/image-002.svg \"Order flow\")",
                "```mermaid\nflowchart LR\n  accTitle: Order flow\n  A --> B\n```",
            );
        (markdown, back.warnings.iter().map(|w| w.id).collect())
    };
    [back(&changed), back(&plain(&changed))]
}

/// LAY-19: a caption Formwork wrote is no block on the way back, so Markdown → DOCX →
/// Markdown gives the source, in a quote, an alert and a list item too, and whatever the
/// typography did to the caption (TYP-01).
#[test]
fn lay_19_captions_read_back_as_the_titles_they_show() {
    let fixture = captions_fixture();
    let package = layout_package(serde_json::json!({ "images": { "captions": true } }));
    round_trip(&fixture, &package).unwrap();
    let source = fs::read_to_string(fixture.input()).unwrap();
    for lang in ["en", "fr"] {
        for (markdown, warnings) in captions_edited(lang, |xml| xml) {
            assert_eq!(markdown, source, "{lang}");
            assert!(warnings.is_empty(), "{lang}: {warnings:?}");
        }
    }
}

/// LAY-19: a caption edited in Word changes the title, a diagram's `accTitle` included;
/// one that lost its number gives its whole text, and one whose picture was deleted reads
/// as a paragraph, each with a warning.
#[test]
fn lay_19_an_edited_caption_changes_the_title_and_a_lone_one_is_a_paragraph() {
    let source = fs::read_to_string(captions_fixture().input()).unwrap();
    let edited = |xml: String| {
        xml.replace(">: Sales by quarter<", ">: Sales per month<")
            .replace(">: Order flow<", ">: Delivery flow<")
    };
    let [with, _] = captions_edited("en", edited);
    let expected = source
        .replace("Sales by quarter", "Sales per month")
        .replace("accTitle: Order flow", "accTitle: Delivery flow");
    assert_eq!(with.0, expected);
    // The picture of the first caption deleted in Word.
    let without_picture = |xml: String| {
        let at = xml.find(r#"title="Sales by quarter""#).unwrap();
        let start = xml[..at].rfind("<w:drawing>").unwrap();
        let end = at + xml[at..].find("</w:drawing>").unwrap() + "</w:drawing>".len();
        format!("{}{}", &xml[..start], &xml[end..])
    };
    let alone = source.replace(
        "![A chart](images/pic.png \"Sales by quarter\")",
        "Figure 1: Sales by quarter",
    );
    for (markdown, warnings) in captions_edited("en", without_picture) {
        assert_eq!(markdown, alone);
        assert_eq!(warnings, ["LAY-19"]);
    }
    // A caption whose number was deleted in Word gives its whole text, with a warning.
    let without_number = |xml: String| {
        let at = xml.find("_FormworkCaption1").unwrap();
        let start = at
            + xml[at..]
                .find(r#"<w:r><w:fldChar w:fldCharType="begin"/>"#)
                .unwrap();
        let end_tag = r#"<w:fldChar w:fldCharType="end"/></w:r>"#;
        let end = start + xml[start..].find(end_tag).unwrap() + end_tag.len();
        let xml = format!("{}{}", &xml[..start], &xml[end..]);
        xml.replace(">: Sales by quarter<", ">: Report 2024<")
    };
    let reshaped = source.replace("Sales by quarter", "Figure : Report 2024");
    for (markdown, warnings) in captions_edited("en", without_number) {
        assert_eq!(markdown, reshaped);
        assert_eq!(warnings, ["LAY-19"]);
    }
    // A caption made in Word, without the bookmark, is a paragraph, as before 4.7.
    let typed = "\"Sales by quarter\")\n\nFigure 1: Sales by quarter\n\n";
    for (markdown, _) in captions_edited("en", |xml| xml.replace("_FormworkCaption1", "_Ref123")) {
        assert!(markdown.contains(typed), "{markdown}");
    }
}

/// An edited paragraph comes back canonical, and its neighbours keep their source text
/// byte for byte: hard wraps (TXT-05), `*` bullets, a nested quote (QUO-01) and a
/// remote image (IMG-08).
#[test]
fn an_edited_block_comes_back_canonical_and_its_neighbours_as_written() {
    let markdown = "Text wrapped\nby hand.\n\n* one\n* two\n\nChange __this__.\n\n\
                    > outer\n>\n> > inner\n\n![Remote](https://example.com/a.png)\n";
    let back = edited(markdown, |xml| xml.replace(">Change <", ">Changed <"));
    assert_eq!(
        back.value.markdown,
        "Text wrapped\nby hand.\n\n* one\n* two\n\nChanged **this**.\n\n\
         > outer\n>\n> > inner\n\n![Remote](https://example.com/a.png)\n"
    );
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// Inserted, deleted and moved blocks do not shift the others, which keep their source.
#[test]
fn inserted_deleted_and_moved_blocks_leave_the_others_as_written() {
    let markdown = "First\nblock.\n\nSecond\nblock.\n\nThird\nblock.\n\nFourth\nblock.\n";
    let inserted = edited(markdown, |xml| {
        let at = paragraph(&xml, "Third block.").start;
        let new = "<w:p><w:r><w:t>New block.</w:t></w:r></w:p>";
        format!("{}{new}{}", &xml[..at], &xml[at..])
    });
    assert_eq!(
        inserted.value.markdown,
        "First\nblock.\n\nSecond\nblock.\n\nNew block.\n\nThird\nblock.\n\nFourth\nblock.\n"
    );
    let deleted = edited(markdown, |xml| {
        let second = paragraph(&xml, "Second block.");
        format!("{}{}", &xml[..second.start], &xml[second.end..])
    });
    assert_eq!(
        deleted.value.markdown,
        "First\nblock.\n\nThird\nblock.\n\nFourth\nblock.\n"
    );
    let moved = edited(markdown, |xml| {
        let fourth = paragraph(&xml, "Fourth block.");
        let rest = format!("{}{}", &xml[..fourth.start], &xml[fourth.end..]);
        let at = paragraph(&rest, "First block.").start;
        format!("{}{}{}", &rest[..at], &xml[fourth], &rest[at..])
    });
    assert_eq!(
        moved.value.markdown,
        "Fourth\nblock.\n\nFirst\nblock.\n\nSecond\nblock.\n\nThird\nblock.\n"
    );
}

/// TBL-10: two tables in a row read back as two tables with no block between them,
/// with and without the stored source.
#[test]
fn tbl_10_adjacent_tables_read_back_without_a_separator_block() {
    let package = profile_package();
    let markdown = "| A | B |\n| --- | --- |\n| 1 | 2 |\n\n| C | D |\n| --- | --- |\n| 3 | 4 |\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    for bytes in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    }
}

/// TBL-10: the separator after a quoted table is not content either.
#[test]
fn tbl_10_a_table_after_a_quote_reads_back_without_a_separator_block() {
    let package = profile_package();
    let markdown =
        "> | A |\n> | --- |\n\n| B |\n| --- |\n\n> | C |\n> | --- |\n\n> | D |\n> | --- |\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    for bytes in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&bytes, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
    }
}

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

/// MTH-02, MTH-05: a document converted by the built-in profile of 3.0 (synthetic
/// content, no stored formulas), whose placeholders were replaced by hand with OMML as
/// Word writes it: brackets, an integral, a square root and an accent with their
/// characters left out (`m:d`, `m:nary`, `m:rad`, `m:acc`), fractions (`m:f`) and a bold
/// heading equation. Equations sit in a heading, a paragraph, a list item, a table cell,
/// a quote, a footnote and a display paragraph of three, and the TOC entry of the
/// heading holds Word's flattened copy. Every equation comes back as LaTeX that gives
/// it again, so with no warning, a sum with its limits beside it included; the heading's
/// bold is the heading's, not the formula's.
#[test]
fn mth_02_word_equations_of_a_3x_file_come_back_as_latex() {
    let package = common::default_package();
    let docx = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/mth-03-word-equations.docx"),
    )
    .expect("test DOCX");
    let back = docx_to_markdown(&docx, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    let markdown = &back.value.markdown;
    let body = &markdown[markdown.find("# Energy").expect("body")..];
    assert_eq!(
        body,
        "# Energy $E=mc^{2}$\n\nThe roots are $x=\\frac{-b\\pm \\sqrt{\\Delta }}{2a}$ here.\n\n\
         - First item $f\\left(x\\right)+1$\n- Second item\n\n\
         $$\na^{2}+b^{2}=c^{2}\n$$\n\n$$\n\\int_{0}^{1}{f\\left(t\\right)dt}\n$$\n\n\
         $$\n\\sum\\nolimits_{i=1}^{n}i\n$$\n\n\
         | Quantity | Formula |\n| --- | --- |\n| Speed | $v=\\frac{d}{t}$ |\n\n\
         > The area is $\\pi r^{2}$.\n\nA noted line.[^1]\n\n[^1]: Holds when $\\hat{x}\\geq 0$.\n"
    );
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// Formulas in every context, written the way people write them (spaces, `\,`, `$$` on
/// lines of their own), for the MTH-02 round trips below.
const FORMULAS: &str = "# Energy $E = mc^2$\n\n\
    Mass $m_0$ and speed $v = d/t$, force $\\mathbf{F}$ then $F$.\n\n\
    - Item $\\sqrt{x}$\n  1. Nested $\\frac{a}{b}$\n\n\
    | Name | Value |\n| --- | --- |\n| Area | $\\pi r^2$ |\n\n\
    > Quoted $\\hat{x}$.\n>\n> $$a^2 + b^2 = c^2$$\n\n\
    $$\n\\int_0^1 x^2 \\, dx = \\frac{1}{3}\n$$\n\n\
    Refused $\\foo{x}$ stays.\n\nA note[^1].\n\n[^1]: Holds for $\\binom{n}{k}$.\n";

/// MTH-01: amounts such as `12 217 M$` stay text in Word, next to real formulas, and the
/// corpus comes back as written, also from a plain Word file (no metadata).
#[test]
fn mth_01_amounts_stay_text_in_word_and_come_back_as_written() {
    let package = profile_package();
    let source = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/mth/MTH-01-currencies/input.md"),
    )
    .expect("corpus");
    let docx = markdown_to_docx(&source, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let math = |warnings: &[formwork_core::Warning]| {
        warnings
            .iter()
            .any(|w| w.id.starts_with("MTH") || w.id == "INL-04")
    };
    assert!(!math(&docx.warnings), "{:?}", docx.warnings);
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(docx.value.clone()))
        .expect("zip")
        .by_name("word/document.xml")
        .expect("document")
        .read_to_string(&mut xml)
        .expect("UTF-8 part");
    let first = paragraph(&xml, "Montants en M$. Le mat");
    assert!(
        !xml[first].contains("<m:oMath"),
        "the sentence became a formula"
    );
    assert!(xml.contains("12 217 M$ sur 5 ans."));
    // C = n·p, m, x, y, x, r, ]0,1[, ]a,b] and a + b; g is in a footnote.
    assert_eq!(equations_in(&xml).len(), 9);
    for docx in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&docx, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, source);
        assert!(!math(&back.warnings), "{:?}", back.warnings);
    }
}

/// MTH-01: a French open interval is a formula, also after a plain Word round trip,
/// where `` $`]0,1[`$ `` comes back as `$]0,1[$`.
#[test]
fn mth_01_an_open_interval_stays_a_formula_after_a_plain_round_trip() {
    let package = profile_package();
    let equations = |markdown: &str| {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        assert!(docx.warnings.is_empty(), "{:?}", docx.warnings);
        let mut xml = String::new();
        zip::ZipArchive::new(Cursor::new(docx.value.clone()))
            .expect("zip")
            .by_name("word/document.xml")
            .expect("document")
            .read_to_string(&mut xml)
            .expect("UTF-8 part");
        (equations_in(&xml).len(), docx.value)
    };
    let (count, docx) = equations("Pour $`]0,1[`$ et $]a,b]$, soit 5 M$.\n");
    assert_eq!(count, 2);
    let back =
        docx_to_markdown(&plain(&docx), &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    assert_eq!(back.value.markdown, "Pour $]0,1[$ et $]a,b]$, soit 5 M$.\n");
    assert_eq!(equations(&back.value.markdown).0, 2);
}

/// MTH-02: an unchanged document comes back byte for byte, its formulas as written. A
/// plain Word file of it (no metadata) reads every equation as LaTeX that gives it
/// again: converted once more, it reads the same, with no warning.
#[test]
fn mth_02_unchanged_formulas_round_trip_with_and_without_metadata() {
    let package = profile_package();
    let docx = markdown_to_docx(FORMULAS, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, FORMULAS);
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);

    let read_plain = |markdown: &str| {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
            .expect("DOCX → MD")
    };
    let first = read_plain(FORMULAS);
    let ids: Vec<_> = first.warnings.iter().map(|w| w.id).collect();
    assert!(
        !ids.contains(&"MTH-05") && !ids.contains(&"MTH-03"),
        "{ids:?}"
    );
    assert_eq!(
        first.value.markdown,
        "# Energy $E=mc^{2}$\n\n\
         Mass $m_{0}$ and speed $v=d/t$, force $\\mathbf{F}$ then $F$.\n\n\
         - Item $\\sqrt{x}$\n  1. Nested $\\frac{a}{b}$\n\n\
         | Name | Value |\n| --- | --- |\n| Area | $\\pi r^{2}$ |\n\n\
         > Quoted $\\hat{x}$.\n>\n> $$\n> a^{2}+b^{2}=c^{2}\n> $$\n\n\
         $$\n\\int_{0}^{1}x^{2}\u{2009}dx=\\frac{1}{3}\n$$\n\n\
         Refused `\\foo{x}` stays.\n\nA note[^1].\n\n[^1]: Holds for $\\binom{n}{k}$.\n"
    );
    let second = read_plain(&first.value.markdown);
    assert_eq!(second.value.markdown, first.value.markdown);
}

/// MTH-02: equations edited in Word, as the XML of a Word save. The unchanged ones come
/// back byte for byte; an edited one as its LaTeX; a deleted `\mathbf{F}` does not give
/// its LaTeX to the plain `F` after it; a new one reads as LaTeX.
#[test]
fn mth_02_equations_edited_in_word_read_back() {
    let markdown = "Mass $m_0$ and speed $v = d/t$.\n\n\
                    Force $\\mathbf{F}$ then $F$.\n\nEnergy $E = mc^2$.\n";
    // One character changed.
    let changed = edited(markdown, |xml| {
        xml.replace("<m:t>v=d/t</m:t>", "<m:t>v=d/s</m:t>")
    });
    assert_eq!(
        changed.value.markdown,
        "Mass $m_0$ and speed $v=d/s$.\n\nForce $\\mathbf{F}$ then $F$.\n\nEnergy $E = mc^2$.\n"
    );
    assert!(changed.warnings.is_empty(), "{:?}", changed.warnings);
    // An equation deleted before others.
    let deleted = edited(markdown, |xml| {
        let start = xml.find("<m:oMath><m:r><m:rPr><m:sty").expect("bold F");
        let end = start + xml[start..].find("</m:oMath>").expect("end") + "</m:oMath>".len();
        format!("{}{}", &xml[..start], &xml[end..])
    });
    assert_eq!(
        deleted.value.markdown,
        "Mass $m_0$ and speed $v = d/t$.\n\nForce  then $F$.\n\nEnergy $E = mc^2$.\n"
    );
    // A new equation.
    let inserted = edited(markdown, |xml| {
        xml.replace(
            ">Energy </w:t></w:r>",
            ">Energy </w:t></w:r><m:oMath><m:r><m:t>W=</m:t></m:r></m:oMath>",
        )
    });
    assert_eq!(
        inserted.value.markdown,
        "Mass $m_0$ and speed $v = d/t$.\n\nForce $\\mathbf{F}$ then $F$.\n\n\
         Energy $W=$ $E = mc^2$.\n"
    );
}

/// MTH-02: an equation with tracked changes counts as edited and reads as accepted; the
/// others keep their source.
#[test]
fn mth_02_tracked_changes_in_an_equation_read_as_accepted() {
    let markdown = "Speed $v = d/t$.\n\nEnergy $E = mc^2$.\n";
    let back = edited(markdown, |xml| {
        xml.replace(
            "<m:t>v=d/t</m:t></m:r>",
            "<m:t>v=d/</m:t></m:r><m:r><w:del w:id=\"91\" w:author=\"A\"><m:t>t</m:t></w:del></m:r>\
             <m:r><w:ins w:id=\"92\" w:author=\"A\"><m:t>s</m:t></w:ins></m:r>",
        )
    });
    assert_eq!(
        back.value.markdown,
        "Speed $v=d/s$.\n\nEnergy $E = mc^2$.\n"
    );
}

/// MTH-02: refused formulas, kept as code, come back as math when the code is unchanged,
/// inline and as a block.
#[test]
fn mth_02_refused_formulas_come_back_as_formulas() {
    let markdown = "Unknown $\\foo{x}$ and known $x$.\n\n$$\n\\bar{x} \\tag{1}\n$$\n";
    let package = profile_package();
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let refused = docx.warnings.iter().filter(|w| w.id == "MTH-02").count();
    assert_eq!(refused, 2);
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
    // Edited in Word, the paragraph comes back canonical, the formula still as math.
    let edited = edited(markdown, |xml| xml.replace(">Unknown <", ">Unknowns <"));
    assert_eq!(
        edited.value.markdown,
        "Unknowns $\\foo{x}$ and known $x$.\n\n$$\n\\bar{x} \\tag{1}\n$$\n"
    );
}

/// MTH-02: the code of a refused formula is marked when it is written, so that genuine
/// code with the same text stays code, and each refused formula finds its own code.
#[test]
fn mth_02_refused_formulas_keep_their_own_code() {
    let markdown = "Use `\\foo{x}` in code, and math $\\foo{x}$ here.\n\n\
                    ```latex\n\\foo{x}\n```\n\n$$\n\\foo{x}\n$$\n";
    let package = profile_package();
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
    // Rebuilt from the model, the genuine code stays code.
    let edited = edited(markdown, |xml| xml.replace(">Use <", ">Using <"));
    assert_eq!(
        edited.value.markdown,
        "Using `\\foo{x}` in code, and math $\\foo{x}$ here.\n\n\
         ```latex\n\\foo{x}\n```\n\n$$\n\\foo{x}\n$$\n"
    );
}

/// The `<m:oMath>` elements of the main document XML, in order.
fn equations_in(xml: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(start) = xml[from..].find("<m:oMath>").map(|at| from + at) {
        let end = start + xml[start..].find("</m:oMath>").expect("closed") + "</m:oMath>".len();
        out.push(start..end);
        from = end;
    }
    out
}

/// MTH-02: equations are paired with the stored formulas by longest common
/// subsequence, so that a copy and paste or a swap in Word leaves the unchanged
/// equations as written.
#[test]
fn mth_02_unchanged_equations_survive_a_paste_and_a_swap() {
    let markdown = "Intro $y = \\sqrt[3]{x}$.\n\nP1 $\\frac12 + x^2$.\n\n\
                    P2 $\\alpha_1 + \\beta^2$.\n\nP3 $E = mc^2$.\n\nP4 $y = \\sqrt[3]{x}$.\n";
    // P3's equation pasted over the intro's.
    let pasted = edited(markdown, |xml| {
        let equations = equations_in(&xml);
        let copy = &xml[equations[3].clone()];
        format!(
            "{}{copy}{}",
            &xml[..equations[0].start],
            &xml[equations[0].end..]
        )
    });
    assert_eq!(
        pasted.value.markdown,
        "Intro $E=mc^{2}$.\n\nP1 $\\frac12 + x^2$.\n\nP2 $\\alpha_1 + \\beta^2$.\n\n\
         P3 $E = mc^2$.\n\nP4 $y = \\sqrt[3]{x}$.\n"
    );
    assert!(pasted.warnings.is_empty(), "{:?}", pasted.warnings);
    // P1 and P2 swapped: one of them pairs, the other reads as converted.
    let swapped = edited(markdown, |xml| {
        let equations = equations_in(&xml);
        let (one, two) = (equations[1].clone(), equations[2].clone());
        format!(
            "{}{}{}{}{}",
            &xml[..one.start],
            &xml[two.clone()],
            &xml[one.end..two.start],
            &xml[one],
            &xml[two.end..]
        )
    });
    let back = swapped.value.markdown;
    assert!(back.starts_with("Intro $y = \\sqrt[3]{x}$.\n\n"), "{back}");
    assert!(
        back.ends_with("P3 $E = mc^2$.\n\nP4 $y = \\sqrt[3]{x}$.\n"),
        "{back}"
    );
    assert!(
        back.contains("P1 $\\alpha_1 + \\beta^2$.") || back.contains("P2 $\\frac12 + x^2$."),
        "{back}"
    );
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

/// A definition before the first block stays where it was.
#[test]
fn a_leading_definition_comes_back_in_place() {
    let package = profile_package();
    let markdown = "[top]: https://example.com\n\nSee [it][top]\nwrapped.\n\nOther\npara.\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
}

/// Next to an edited block, a block that uses a footnote or a link reference keeps its
/// text, and the definitions it uses come with it: in place when the text around them
/// is kept, else after the body.
#[test]
fn blocks_with_references_keep_their_text_next_to_an_edit() {
    let footnote = edited(
        "Para with a note[^n] and\na wrap.\n\nChange me.\n\n[^n]: The note.\n",
        |xml| xml.replace(">Change me.<", ">Changed me.<"),
    );
    assert_eq!(
        footnote.value.markdown,
        "Para with a note[^n] and\na wrap.\n\nChanged me.\n\n[^n]: The note.\n"
    );
    let link = edited(
        "See [the site][s]\nhere.\n\nChange me.\n\n[s]: https://example.com\n",
        |xml| xml.replace(">Change me.<", ">Changed me.<"),
    );
    assert_eq!(
        link.value.markdown,
        "See [the site][s]\nhere.\n\nChanged me.\n\n[s]: https://example.com\n"
    );
    let in_place = edited(
        "See [it][s]\nhere.\n\n[s]: https://example.com\n\nAlso\nkept.\n\nChange me.\n",
        |xml| xml.replace(">Change me.<", ">Changed me.<"),
    );
    assert_eq!(
        in_place.value.markdown,
        "See [it][s]\nhere.\n\n[s]: https://example.com\n\nAlso\nkept.\n\nChanged me.\n"
    );
}

/// Link titles read back from the tooltip: unchanged blocks keep their text, inline or
/// reference form, and an edited block keeps its title in canonical form.
#[test]
fn link_titles_come_back() {
    let package = profile_package();
    for markdown in [
        "See [the site](https://example.com \"T\")\nhere.\n",
        "See [the site][s]\nhere.\n\n[s]: https://example.com \"T\"\n",
    ] {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
    }
    let changed = edited(
        "Change [the site](https://example.com \"T\") here.\n",
        |xml| xml.replace(">Change <", ">Changed <"),
    );
    assert_eq!(
        changed.value.markdown,
        "Changed [the site](https://example.com \"T\") here.\n"
    );
}

/// A link in a footnote uses the relationships of the footnotes part: it stays a link,
/// even without source reuse.
#[test]
fn a_link_in_a_footnote_reads_back_as_a_link() {
    let package = profile_package();
    let markdown = "Text[^1].\n\n[^1]: Note with [f](https://example.com/f \"F\").\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back = docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
        .expect("DOCX → MD");
    assert_eq!(
        parse_markdown(&back.value.markdown).value,
        parse_markdown(markdown).value,
        "{}",
        back.value.markdown
    );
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

/// A first heading moved to the title leaves the body, and comes back in place with the
/// rest as written, footnote and link definitions included (HDG-05).
#[test]
fn a_heading_moved_to_the_title_comes_back_with_the_rest_as_written() {
    let mut package = profile_package();
    package.profile.options.first_h1 = None;
    let markdown = "# Title\n\nText\nwrapped.[^1] See [it][ref].\n\n[^1]: Note.\n\n[ref]: https://example.com\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
}

/// A file written by 1.0.0 has no block hashes: blocks Word holds as they are still
/// reuse their source, and a nested quote comes back flattened (QUO-01).
#[test]
fn a_1_0_0_metadata_part_still_converts() {
    let package = profile_package();
    let markdown = "Text wrapped\nby hand.\n\n> outer\n>\n> > inner\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let hashes = regex::Regex::new(r"&quot;block_hashes&quot;:\[[^\]]*\]").expect("regex");
    let old = edit_parts(&docx.value, |_, xml| {
        hashes
            .replace(&xml, "&quot;block_hashes&quot;:[]")
            .into_owned()
    });
    assert_ne!(old, docx.value, "no block hashes to remove");
    let back = docx_to_markdown(&old, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(
        back.value.markdown,
        "Text wrapped\nby hand.\n\n> outer\n>\n> inner\n"
    );
    let ids: Vec<_> = back.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["QUO-01"]);
}

/// Code and quote bookmarks in footnotes never share an id with the body ones,
/// `_FormworkBody` included: Word wants bookmark ids unique across parts.
#[test]
fn bookmark_ids_are_unique_across_the_document_and_its_footnotes() {
    let markdown = "Text[^1].\n\n[^1]: Note.\n\n    ```\n    code\n    ```\n\n    > quoted\n";
    let docx = markdown_to_docx(
        markdown,
        Path::new("."),
        &profile_package(),
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD → DOCX");
    let mut zip = zip::ZipArchive::new(Cursor::new(docx.value)).expect("zip");
    let mut names = Vec::new();
    let mut ids = Vec::new();
    for part in ["word/document.xml", "word/footnotes.xml"] {
        let mut xml = String::new();
        zip.by_name(part)
            .expect(part)
            .read_to_string(&mut xml)
            .expect("UTF-8 part");
        for (at, _) in xml.match_indices("<w:bookmarkStart ") {
            let tag = &xml[at..at + xml[at..].find("/>").expect("empty element")];
            let attr = |name: &str| {
                let start = tag.find(&format!(r#"{name}=""#)).expect(name) + name.len() + 2;
                tag[start..start + tag[start..].find('"').expect("quoted")].to_owned()
            };
            ids.push(attr("w:id"));
            names.push(attr("w:name"));
        }
    }
    for name in ["_FormworkBody", "_FormworkCode0", "_FormworkQuote1"] {
        assert!(names.iter().any(|n| n == name), "no {name} in {names:?}");
    }
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{names:?} have ids {ids:?}");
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

/// TXT-12: every character a Word document cannot hold is listed once, also when a
/// character reference gives it, and a later conversion does not list it again.
#[test]
fn txt_12_lists_the_characters_character_references_give() {
    let package = profile_package();
    let warnings = |markdown: &str| {
        markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX")
            .warnings
            .into_iter()
            .filter(|w| w.id == "TXT-12")
            .map(|w| w.message)
            .collect::<Vec<_>>()
    };
    let listed = warnings("a\u{2}b &#1; c &#7; and &#x7;\n");
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert!(listed[0].ends_with("U+0001, U+0002, U+0007"), "{listed:?}");
    assert!(warnings("plain\n").is_empty());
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

/// The extra cells of a long row reach the DOCX (TBL-08), and `convert` and `check`
/// give each warning the same whole-file line, front matter included.
#[test]
fn convert_keeps_extra_cells_and_warns_at_the_lines_check_gives() {
    let markdown = "---\ntitle: T\n---\n\n<span>x</span>\n\n| A | B |\n|---|---|\n| une cellule | deux | trois |\n";
    let docx = markdown_to_docx(
        markdown,
        Path::new("."),
        &profile_package(),
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD → DOCX");
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(docx.value))
        .expect("zip")
        .by_name("word/document.xml")
        .expect("document")
        .read_to_string(&mut xml)
        .expect("UTF-8 part");
    assert!(xml.contains(">trois<"), "extra cell text is lost");

    // Template warnings have no line: only the Markdown ones are compared.
    let located = |warnings: &[formwork_core::Warning]| {
        warnings
            .iter()
            .filter_map(|w| match w.location {
                Some(Location::Line(line)) => Some((w.id, line)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let converted = located(&docx.warnings);
    let checked = located(&check(markdown, &Default::default(), &Sketch).expect("valid document"));
    assert_eq!(converted, [("HTM-01", 5), ("HTM-01", 5), ("TBL-08", 9)]);
    assert_eq!(checked, converted);
}

/// ENC-02: every fixture with CRLF line endings reads as with LF, code blocks included,
/// and its body comes back byte for byte, CRLF kept.
#[test]
fn enc_02_crlf_fixtures_read_as_lf_and_come_back_as_written() {
    let package = profile_package();
    check_fixtures(|fixture| {
        if SKIPPED_CATEGORIES.contains(&fixture.category.as_str()) {
            return Ok(());
        }
        let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
        let crlf = source.replace('\n', "\r\n");
        if parse_markdown(&crlf).value != parse_markdown(&source).value {
            return Err("CRLF line endings change the model".into());
        }
        round_trip_of(fixture, &crlf, &package)
    });
}

/// ENC-02: a CRLF document comes back in CRLF, front matter and edited blocks included.
#[test]
fn enc_02_a_crlf_document_comes_back_in_crlf() {
    let markdown =
        "---\r\ntitle: T\r\n---\r\n\r\nChange this.\r\n\r\n```\r\ncode\r\nlines\r\n```\r\n";
    let back = edited(markdown, |xml| {
        xml.replace(">Change this.<", ">Changed this.<")
    });
    assert_eq!(
        back.value.markdown,
        markdown.replace("Change this", "Changed this")
    );
}

fn round_trip(fixture: &Fixture, package: &ProfilePackage) -> Result<(), String> {
    let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
    round_trip_of(fixture, &source, package)
}

/// Converts `source`, the Markdown of `fixture`, to DOCX and back, and compares bodies.
fn round_trip_of(fixture: &Fixture, source: &str, package: &ProfilePackage) -> Result<(), String> {
    let docx = markdown_to_docx(source, &fixture.dir, package, &[], true, None, &Sketch)
        .map_err(|e| format!("MD → DOCX failed: {e}"))?;
    let back = docx_to_markdown(&docx.value, &package.profile, &fixture.dir.join("back.md"))
        .map_err(|e| format!("DOCX → MD failed: {e}"))?;
    // Every image is still next to the Markdown: none needs writing (SPEC §9).
    let written: Vec<_> = back.value.images.iter().map(|i| &i.path).collect();
    if !written.is_empty() {
        return Err(format!("images to write again: {written:?}"));
    }
    // No equation placeholder (U+0000) is ever left in the Markdown (MTH-02).
    if back.value.markdown.contains('\u{0}') {
        return Err("an equation placeholder is left in the Markdown".into());
    }
    let before = body(source)?;
    let after = body(&back.value.markdown)?;
    if before == after {
        Ok(())
    } else {
        Err(format!(
            "body changed\nback:\n{after:?}\nbefore:\n{before:?}"
        ))
    }
}

/// The body of a Markdown document, after its front matter.
fn body(markdown: &str) -> Result<String, String> {
    let parsed = formwork_core::front_matter::parse(markdown).map_err(|e| e.to_string())?;
    Ok(parsed.value.1.to_owned())
}

/// A profile whose generated body replaces the whole body of a minimal template.
fn profile_package() -> ProfilePackage {
    let mut profile = common::profile("round-trip", "Round trip", BodyStart::ReplaceAll);
    // A leading `# Title` would move to the front matter title (HDG-05): keep bodies whole.
    profile.options.first_h1 = Some(FirstH1::Keep);
    ProfilePackage::new(profile, common::minimal_docx("<w:p/>")).expect("profile package")
}

/// Converts `markdown` to DOCX, edits the main document XML with `edit`, as Word would
/// save a change, and converts the result back.
fn edited(markdown: &str, edit: impl Fn(String) -> String) -> Output<MarkdownFiles> {
    let package = profile_package();
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let changed = edit_parts(&docx.value, |name, xml| {
        if name == "word/document.xml" {
            edit(xml)
        } else {
            xml
        }
    });
    assert_ne!(changed, docx.value, "the edit changed nothing");
    docx_to_markdown(&changed, &package.profile, Path::new("back.md")).expect("DOCX → MD")
}

/// The range of the `<w:p>` element of `xml` that holds `text`.
fn paragraph(xml: &str, text: &str) -> Range<usize> {
    let at = xml.find(text).expect("text in the document");
    let start = xml[..at].rfind("<w:p>").expect("paragraph start");
    let end = at + xml[at..].find("</w:p>").expect("paragraph end") + "</w:p>".len();
    start..end
}

/// HTM-01: a tag that crosses Markdown formatting comes back as written: matching the
/// blocks Word gives back counts their text, not the names of their tags.
#[test]
fn htm_01_a_tag_across_formatting_comes_back_as_written() {
    let package = profile_package();
    for markdown in [
        "<u>a *b</u> c*\n",
        "Before\n\n- <u>a *b</u> c*\n- d\n\nAfter\n",
    ] {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
    }
}

/// The fixture named `name`.
fn fixture_named(name: &str) -> Fixture {
    common::fixtures()
        .into_iter()
        .find(|fixture| fixture.name == name)
        .unwrap_or_else(|| panic!("{name} fixture"))
}

/// LAY-20: number columns read back as Word shows them. An unchanged document gives its
/// Markdown back as written; a table edited in Word, or a file read without its source,
/// gets `---:` on its columns of numbers.
#[test]
fn lay_20_right_aligned_numbers_add_no_markdown_to_an_unchanged_table() {
    let fixture = fixture_named("LAY-20-number-columns");
    let source = fs::read_to_string(fixture.input()).unwrap();
    let package = layout_package(serde_json::json!({ "tables": { "align_numbers": true } }));
    let docx = markdown_to_docx(&source, &fixture.dir, &package, &[], true, None, &Sketch)
        .expect("MD → DOCX")
        .value;
    let back = |docx: &[u8]| {
        docx_to_markdown(docx, &package.profile, &fixture.dir.join("back.md"))
            .expect("DOCX → MD")
            .value
            .markdown
    };
    assert_eq!(back(&docx), source);
    let edited = edit_parts(&docx, |name, xml| match name {
        "word/document.xml" => xml.replace("Licences", "Licenses"),
        _ => xml,
    });
    let edited = back(&edited);
    assert!(edited.contains("| --- | ---: | ---: | --- |"), "{edited}");
    // The other table comes back as written.
    assert!(
        edited.contains("| Region | Units |\n|:---|:---|\n"),
        "{edited}"
    );
    assert!(back(&plain(&docx)).contains("---: |"));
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
