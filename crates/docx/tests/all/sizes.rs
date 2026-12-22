//! Sizes a Word document holds and Markdown does not: column widths (TBL-06) and picture
//! sizes (IMG-02, MER-01) warn when they are not those Formwork writes, and never on a
//! document it wrote.

use crate::common;

use std::path::Path;

use common::{Sketch, default_package, edit_parts, minimal_docx, plain};
use formwork_core::Warning;
use formwork_core::message::Language;
use formwork_core::profile::BodyStart;
use formwork_docx::markdown_to_docx;
use regex::{Captures, Regex};

/// A picture `width` by `height` pixels, held by the Markdown itself.
fn picture(width: u32, height: u32) -> String {
    format!(
        "![p](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='{width}'%20height='{height}'/%3E)"
    )
}

/// A table whose columns want different widths, with a formula and a picture.
fn table() -> String {
    format!(
        "| Key | Value | Notes |\n| --- | --- | --- |\n| $x^2+\\frac{{a}}{{b}}$ | b | {} |\n| `k` | {} | c |",
        "a long text ".repeat(20),
        picture(203, 101)
    )
}

/// `text` in the containers `kinds`, outermost first: `-` a list item, `>` a quote, `!` an
/// alert.
fn nested(kinds: &str, text: &str) -> String {
    kinds.chars().rev().fold(text.to_owned(), |inner, kind| {
        let (first, rest, inner) = match kind {
            '-' => ("- ", "  ", inner),
            '>' => ("> ", "> ", inner),
            _ => ("> ", "> ", format!("[!NOTE]\n{inner}")),
        };
        format!("{first}{}", inner.replace('\n', &format!("\n{rest}")))
    })
}

/// `markdown` converted with the built-in profile and this `layout` record.
fn convert(markdown: &str, layout: serde_json::Value) -> Vec<u8> {
    let mut package = default_package();
    package.profile.layout = serde_json::from_value(layout).expect("layout record");
    markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX")
        .value
}

/// The warnings about sizes that `docx` gives, read with the built-in profile.
fn size_warnings(docx: &[u8]) -> Vec<Warning> {
    let (_, warnings) = common::back(docx, &default_package().profile);
    let mut sizes = warnings;
    sizes.retain(|w| matches!(w.id, "TBL-06" | "IMG-02" | "MER-01"));
    sizes
}

fn keys(warnings: &[Warning]) -> Vec<&'static str> {
    warnings.iter().map(|w| w.text.key()).collect()
}

/// `docx` with its main document changed by `edit`.
fn edited(docx: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
    edit_parts(docx, |name, xml| match name {
        "word/document.xml" => edit(&xml),
        _ => xml,
    })
}

/// `docx` as LibreOffice saves it: each cell of a table that fits its content gets the
/// width of its column, a twip off, and the size of each picture is rounded to a twip, 23
/// at least.
fn saved_by_libreoffice(docx: &[u8]) -> Vec<u8> {
    let table = Regex::new(r"(?s)<w:tbl>.*?</w:tbl>").unwrap();
    let column = Regex::new(r#"<w:gridCol w:w="(\d+)"/>"#).unwrap();
    let extent = Regex::new(r#"cx="(\d+)" cy="(\d+)""#).unwrap();
    let auto = r#"<w:tcW w:w="0" w:type="auto"/>"#;
    let number = |text: &str| text.parse::<u64>().unwrap();
    edited(docx, |xml| {
        let xml = table.replace_all(xml, |found: &Captures| {
            let widths: Vec<u64> = (column.captures_iter(&found[0]))
                .map(|c| number(&c[1]) + 1)
                .collect();
            let mut cells = widths.iter().cycle();
            let mut xml = found[0].replace(r#""autofit""#, r#""fixed""#);
            while xml.contains(auto) {
                let width = cells.next().unwrap();
                xml = xml.replacen(auto, &format!(r#"<w:tcW w:w="{width}" w:type="dxa"/>"#), 1);
            }
            xml
        });
        extent
            .replace_all(&xml, |c: &Captures| {
                let twips = |side: &str| ((number(side) + 317) / 635).max(23) * 635;
                format!(r#"cx="{}" cy="{}""#, twips(&c[1]), twips(&c[2]))
            })
            .into_owned()
    })
}

#[test]
fn img_02_tbl_06_mer_01_what_formwork_wrote_gives_no_size_warning() {
    let blocks = [
        picture(1601, 907),
        picture(123, 67),
        picture(1, 1),
        table(),
        "```mermaid\nflowchart LR\n```".to_owned(),
    ]
    .join("\n\n");
    let containers = [
        "", "-", ">", "!", "--", "->", "-!", ">-", ">>", ">!", "!-", "!>", "!!", "!!-", "!!>",
        ">!-", "!!!>",
    ];
    let markdown = containers
        .map(|kinds| nested(kinds, &format!("Text\n\n{blocks}")))
        .join("\n\nNext\n\n")
        + &format!("\n\nNote[^1].\n\n[^1]: {}\n", picture(1601, 907));
    // The profile that reads has no `max_width`, as when it changed since.
    for layout in [
        serde_json::json!({ "tables": { "width": "content" } }),
        serde_json::json!({ "tables": { "width": "page" }, "images": { "max_width": 40 } }),
    ] {
        let docx = convert(&markdown, layout);
        assert_eq!(size_warnings(&docx), []);
        let saved = saved_by_libreoffice(&docx);
        assert_ne!(saved, docx);
        assert_eq!(size_warnings(&saved), []);
        // Without the metadata, a diagram is a picture as any other.
        assert_eq!(size_warnings(&plain(&docx)), []);
    }
}

#[test]
fn img_02_pictures_resized_in_word_give_one_warning() {
    let markdown = [picture(1601, 907), picture(200, 100), picture(200, 100)].join("\n\n") + "\n";
    let docx = convert(&markdown, serde_json::json!({}));
    // The two small ones are made half as large, and larger than their native size.
    let mut xml = common::part(&docx, "word/document.xml");
    for (cx, cy) in [(952_500, 476_250), (3_810_000, 1_905_000)] {
        xml = xml.replacen(
            r#"cx="1905000" cy="952500""#,
            &format!(r#"cx="{cx}" cy="{cy}""#),
            2,
        );
    }
    let resized = edited(&docx, |_| xml.clone());
    for docx in [&resized, &plain(&resized)] {
        let warnings = size_warnings(docx);
        assert_eq!(keys(&warnings), ["IMG-02.size"]);
        assert_eq!(warnings[0].text.arg("count"), Some("2"));
        assert!(warnings[0].location.is_some());
    }
    let french = size_warnings(&resized)[0].text.render(Language::Fr);
    assert!(french.ends_with("images concernées : 2"), "{french}");
}

#[test]
fn tbl_06_column_widths_set_in_word_give_one_warning() {
    let table = "| A | B |\n| --- | --- |\n| 1 | 2 |";
    let markdown = format!("{table}\n\nText\n\n{table}\n\nText\n\n{table}\n");
    let cell = Regex::new(r#"<w:tcW w:w="\d+" w:type="(auto|dxa)"/>"#).unwrap();
    for width in ["content", "page"] {
        let docx = convert(
            &markdown,
            serde_json::json!({ "tables": { "width": width } }),
        );
        // Dragging a border writes the widths into the cells of the table; two of three.
        let xml = common::part(&docx, "word/document.xml");
        let body = xml.find(">A<").expect("the first body table");
        let start = xml[..body].rfind("<w:tbl>").unwrap();
        let mut widths = ["2000", "6000"].iter().cycle();
        let dragged = cell.replacen(&xml[start..], 8, |_: &Captures| {
            format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#, widths.next().unwrap())
        });
        let docx = edited(&docx, |_| format!("{}{dragged}", &xml[..start]));
        let warnings = size_warnings(&docx);
        assert_eq!(keys(&warnings), ["TBL-06.widths"], "{width}");
        assert_eq!(warnings[0].text.arg("count"), Some("2"));
        let (back, _) = common::back(&docx, &default_package().profile);
        assert_eq!(back, markdown);
    }
}

#[test]
fn tbl_06_a_table_made_in_word_warns_for_uneven_columns_only() {
    let table = |layout: &str, grid: [u32; 2], cells: [&str; 2]| {
        let cells = cells.map(|w| format!("<w:tc><w:tcPr>{w}</w:tcPr><w:p/></w:tc>"));
        let row = |header: &str| format!("<w:tr>{header}{}</w:tr>", cells.concat());
        format!(
            r#"<w:tbl><w:tblPr><w:tblLayout w:type="{layout}"/></w:tblPr><w:tblGrid>{}</w:tblGrid>{}{}</w:tbl><w:p/>"#,
            grid.map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#)).concat(),
            row("<w:trPr><w:tblHeader/></w:trPr>"),
            row("")
        )
    };
    let (auto, dxa, more) = (
        r#"<w:tcW w:w="0" w:type="auto"/>"#,
        r#"<w:tcW w:w="4500" w:type="dxa"/>"#,
        r#"<w:tcW w:w="4508" w:type="dxa"/>"#,
    );
    let (quarter, rest) = (
        r#"<w:tcW w:w="1250" w:type="pct"/>"#,
        r#"<w:tcW w:w="3750" w:type="pct"/>"#,
    );
    let profile = common::profile("plain", "Plain", BodyStart::ReplaceAll);
    let warned = |table: String| {
        let (_, warnings) = common::back(&minimal_docx(&table), &profile);
        keys(&warnings).contains(&"TBL-06.widths")
    };
    assert!(warned(table("autofit", [4500, 4500], [quarter, rest])));
    assert!(warned(table("fixed", [2000, 7000], ["", ""])));
    // Word works these out itself, or shares the page evenly.
    assert!(!warned(table("autofit", [2000, 7000], [auto, auto])));
    assert!(!warned(table("autofit", [2000, 7000], [dxa, more])));
    assert!(!warned(table("fixed", [4500, 4508], ["", ""])));
}
