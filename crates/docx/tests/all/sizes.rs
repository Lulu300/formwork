//! Sizes a Word document holds and Markdown does not: column widths (TBL-06) and picture
//! sizes (IMG-02, MER-01) warn when they are not those Formwork writes, and never on a
//! document it wrote.

use crate::common;

use std::path::Path;

use common::libreoffice::{libreoffice, soffice};
use common::{default_package, edit_parts, minimal_docx, plain};
use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult};
use formwork_core::message::Language;
use formwork_core::profile::BodyStart;
use formwork_core::{ProfilePackage, Warning};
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

/// A table whose last two columns no row tells apart, which Word and LibreOffice join.
const MERGED: &str = "<table><tr><td rowspan=\"3\">a</td><td colspan=\"3\">b</td></tr><tr><td>c</td><td colspan=\"2\">d e f</td></tr><tr><td>g</td><td colspan=\"2\">h</td></tr></table>";

/// A renderer that draws every diagram taller than the page.
struct Tall;

impl DiagramRenderer for Tall {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="2500"/>"#;
        requests
            .iter()
            .map(|_| DiagramResult::Svg {
                svg: svg.into(),
                notes: Vec::new(),
            })
            .collect()
    }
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

/// `markdown` converted with the built-in profile and this `layout` record, on a page whose
/// top margin is smaller than its header, which LibreOffice changes.
fn convert(markdown: &str, layout: serde_json::Value) -> Vec<u8> {
    let default = default_package();
    let template = default.template.expect("a Word template");
    let narrow = edit_parts(&template, |_, xml| {
        xml.replace(r#"w:top="1440" w:right"#, r#"w:top="567" w:right"#)
    });
    assert_ne!(narrow, template);
    let mut package = ProfilePackage::new(default.profile, narrow).expect("profile package");
    package.profile.layout = serde_json::from_value(layout).expect("layout record");
    markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Tall)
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

/// The body the no-warning tests convert: pictures, tables and a tall diagram in every
/// container.
fn everything() -> String {
    let blocks = [
        picture(1601, 907),
        picture(123, 67),
        picture(1, 1),
        picture(5000, 2),
        // Its size depends on the fonts: the view box is none of the root's.
        picture(0, 0).replace(
            "%20width='0'%20height='0'/%3E",
            "%3E%3Ctext%20y='30'%3EviewBox%20text%3C/text%3E%3C/svg%3E",
        ),
        table(),
        MERGED.to_owned(),
        "```mermaid\nflowchart LR\n```".to_owned(),
    ]
    .join("\n\n");
    let containers = [
        "", "-", ">", "!", "--", "->", "-!", ">-", ">>", ">!", "!-", "!>", "!!", "!!-", "!!>",
        ">!-", "!!!>",
    ];
    containers
        .map(|kinds| nested(kinds, &format!("Text\n\n{blocks}")))
        .join("\n\nNext\n\n")
        + &format!("\n\nNote[^1].\n\n[^1]: {}\n", picture(1601, 907))
}

/// [`everything`] with tables that fit their content, then with tables over the page and
/// pictures at 40 % of it. The profile that reads has no `max_width`, as when it changed
/// since.
fn everything_converted() -> [Vec<u8>; 2] {
    [
        serde_json::json!({ "tables": { "width": "content" } }),
        serde_json::json!({ "tables": { "width": "page" }, "images": { "max_width": 40 } }),
    ]
    .map(|layout| convert(&everything(), layout))
}

#[test]
fn img_02_tbl_06_mer_01_what_formwork_wrote_gives_no_size_warning() {
    for docx in everything_converted() {
        assert_eq!(size_warnings(&docx), []);
        // Without the metadata, a diagram is a picture as any other.
        assert_eq!(size_warnings(&plain(&docx)), []);
    }
}

#[test]
fn img_02_tbl_06_mer_01_a_libreoffice_save_gives_no_size_warning() {
    let Some(program) = libreoffice() else {
        eprintln!("skipped: LibreOffice not found (set SOFFICE or install it)");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let first = Regex::new(r#"<wp:extent cx="\d+" cy="\d+"/>"#).unwrap();
    for docx in everything_converted() {
        let file = dir.path().join("sizes.docx");
        std::fs::write(&file, &docx).unwrap();
        let saved = soffice(&program, dir.path(), &file, "docx", &dir.path().join("out"));
        let saved = std::fs::read(saved).unwrap();
        assert!(common::part(&saved, "docProps/app.xml").contains("LibreOffice"));
        assert_eq!(size_warnings(&saved), []);
        // A size set in it is still found.
        let resized = edited(&saved, |xml| {
            first
                .replace(xml, r#"<wp:extent cx="3000000" cy="1000000"/>"#)
                .into_owned()
        });
        assert_eq!(keys(&size_warnings(&resized)), ["IMG-02.size"]);
    }
    // LibreOffice writes the crop of a bitmap again, in its own terms, and adds none.
    let banner = "![b](../../tests/fixtures/torture/wide-banner.png)";
    let docx = convert(&[banner; 3].join("\n\n"), serde_json::json!({}));
    let docx = cropped(&docx, [r#"l="10000" t="5000""#, "", r#"r="0""#]);
    let file = dir.path().join("crops.docx");
    std::fs::write(&file, &docx).unwrap();
    let saved = soffice(&program, dir.path(), &file, "docx", &dir.path().join("out"));
    let warnings = size_warnings(&std::fs::read(saved).unwrap());
    assert_eq!(keys(&warnings), ["IMG-02.crop"]);
    assert_eq!(warnings[0].text.arg("count"), Some("1"));
}

#[test]
fn tbl_06_columns_word_joins_give_no_warning() {
    // As Word saves a table over the page whose last two columns no row tells apart.
    let cell = |width: u32| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr><w:p/></w:tc>"#)
    };
    let table = |widths: [u32; 3]| {
        let row = format!("<w:tr>{}</w:tr>", widths.map(cell).concat());
        minimal_docx(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/></w:tblPr>{row}{row}</w:tbl><w:p/>"#
        ))
    };
    assert_eq!(size_warnings(&table([2256, 2256, 4512])), []);
    assert_eq!(
        keys(&size_warnings(&table([2000, 2000, 5026]))),
        ["TBL-06.widths"]
    );
    // One and two inches, which are no shares of this A4 page.
    assert_eq!(
        keys(&size_warnings(&table([1440, 1440, 2880]))),
        ["TBL-06.widths"]
    );
}

/// A document with a table of these rows as Word saved them: each cell by its `w:tcW`,
/// automatic for 0, and the columns it spans.
fn saved(table_width: &str, rows: &[&[(u32, u32)]]) -> Vec<u8> {
    let cell = |&(width, span): &(u32, u32)| {
        let kind = if width == 0 { "auto" } else { "dxa" };
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="{kind}"/><w:gridSpan w:val="{span}"/></w:tcPr><w:p/></w:tc>"#
        )
    };
    let rows: String = rows
        .iter()
        .map(|row| format!("<w:tr>{}</w:tr>", row.iter().map(cell).collect::<String>()))
        .collect();
    minimal_docx(&format!(
        r#"<w:tbl><w:tblPr><w:tblW {table_width}/><w:tblLayout w:type="autofit"/></w:tblPr>{rows}</w:tbl><w:p/>"#
    ))
}

const AUTO_WIDTH: &str = r#"w:w="0" w:type="auto""#;

#[test]
fn tbl_06_one_column_set_in_word_warns() {
    // `Columns(1).Width = 191`, on automatic widths then on equal shares.
    let content: &[(u32, u32)] = &[(3820, 1), (0, 1), (0, 1)];
    let page: &[(u32, u32)] = &[(3820, 1), (3008, 1), (3008, 1)];
    for docx in [
        saved(r#"w:w="10420" w:type="dxa""#, &[content, content]),
        saved(r#"w:w="5455" w:type="pct""#, &[page, page]),
    ] {
        assert_eq!(keys(&size_warnings(&docx)), ["TBL-06.widths"]);
    }
}

#[test]
fn tbl_06_widths_in_whole_centimetres_warn() {
    // 4, 5 and 8 cm on A4 with 2 cm margins: 17 shares of the page.
    let row: &[(u32, u32)] = &[(2268, 1), (2835, 1), (4535, 1)];
    let docx = saved(r#"w:w="9638" w:type="dxa""#, &[row, row]);
    assert_eq!(keys(&size_warnings(&docx)), ["TBL-06.widths"]);
}

#[test]
fn tbl_06_rounded_shares_that_change_the_width_of_a_row_warn() {
    // One column narrowed to about an eighteenth, then a sixth, of the page.
    for width in [500, 1502] {
        let row: &[(u32, u32)] = &[(width, 1), (3008, 1), (3008, 1)];
        let docx = saved(r#"w:w="5000" w:type="pct""#, &[row, row]);
        assert_eq!(keys(&size_warnings(&docx)), ["TBL-06.widths"], "{width}");
    }
}

#[test]
fn tbl_06_a_table_word_only_saved_gives_no_warning() {
    let auto: &[(u32, u32)] = &[(0, 1), (0, 1), (0, 1)];
    let page: &[(u32, u32)] = &[(3008, 1), (3008, 1), (3008, 1)];
    for docx in [
        saved(AUTO_WIDTH, &[auto, auto]),
        saved(r#"w:w="5000" w:type="pct""#, &[page, page]),
    ] {
        assert_eq!(size_warnings(&docx), []);
    }
}

#[test]
fn tbl_06_cells_joined_in_word_give_no_warning() {
    let auto: &[(u32, u32)] = &[(0, 1), (0, 1), (0, 1)];
    let joined: &[(u32, u32)] = &[(0, 2), (0, 1)];
    let page: &[(u32, u32)] = &[(3008, 1), (3008, 1), (3008, 1)];
    let two: &[(u32, u32)] = &[(6016, 2), (3008, 1)];
    // The first two columns joined in every row, which Word makes one.
    let one: &[(u32, u32)] = &[(6015, 1), (3008, 1)];
    for docx in [
        saved(AUTO_WIDTH, &[auto, joined]),
        saved(AUTO_WIDTH, &[&[(0, 1), (0, 1)]]),
        saved(r#"w:w="5004" w:type="pct""#, &[page, two]),
        saved(r#"w:w="5004" w:type="pct""#, &[one, one]),
    ] {
        assert_eq!(size_warnings(&docx), []);
    }
}

/// Two columns joined in every row, among three, four and five: `Cell.Merge` leaves a last
/// column of 8 twips, which the first row spans, and a selection does not.
#[test]
fn tbl_06_columns_joined_in_every_row_in_word_give_no_warning() {
    let merged: [&[&[(u32, u32)]]; 5] = [
        &[&[(6012, 1), (3011, 2)], &[(6012, 1), (3003, 1)]],
        &[&[(3007, 1), (6016, 2)], &[(3007, 1), (6008, 1)]],
        &[
            &[(4508, 1), (2253, 1), (2262, 2)],
            &[(4508, 1), (2253, 1), (2254, 1)],
        ],
        &[
            &[(2254, 1), (2255, 1), (4514, 2)],
            &[(2254, 1), (2255, 1), (4506, 1)],
        ],
        &[
            &[(1803, 1), (3605, 1), (1805, 1), (1812, 2)],
            &[(1803, 1), (3605, 1), (1805, 1), (1803, 1)],
        ],
    ];
    for rows in merged {
        let docx = saved(r#"w:w="5004" w:type="pct""#, rows);
        assert_eq!(size_warnings(&docx), [], "{rows:?}");
    }
    let selected: [&[(u32, u32)]; 3] = [
        &[(6011, 1), (3005, 1)],
        &[(3006, 1), (6010, 1)],
        &[(1804, 1), (3606, 1), (1803, 1), (1803, 1)],
    ];
    for row in selected {
        let docx = saved(r#"w:w="5000" w:type="pct""#, &[row, row]);
        assert_eq!(size_warnings(&docx), [], "{row:?}");
    }
}

#[test]
fn tbl_06_cells_split_in_word_give_no_warning() {
    let auto: &[(u32, u32)] = &[(0, 1), (0, 1), (0, 1)];
    let split: &[(u32, u32)] = &[(0, 1), (0, 1), (0, 1), (0, 1)];
    // One cell of the middle column in two, then the whole column.
    let page: &[(u32, u32)] = &[(3006, 1), (3005, 2), (3005, 1)];
    let halves: &[(u32, u32)] = &[(3006, 1), (1502, 1), (1503, 1), (3005, 1)];
    for docx in [
        saved(AUTO_WIDTH, &[auto, split]),
        saved(r#"w:w="5000" w:type="pct""#, &[page, halves]),
        saved(r#"w:w="5000" w:type="pct""#, &[halves, halves]),
    ] {
        assert_eq!(size_warnings(&docx), []);
    }
}

#[test]
fn tbl_06_columns_added_in_word_give_no_warning() {
    let auto: &[(u32, u32)] = &[(0, 1), (0, 1), (0, 1), (0, 1)];
    let page: &[(u32, u32)] = &[(3006, 1), (3005, 1), (3005, 1), (3005, 1)];
    for docx in [
        saved(AUTO_WIDTH, &[auto, auto]),
        saved(r#"w:w="6666" w:type="pct""#, &[page, page]),
    ] {
        assert_eq!(size_warnings(&docx), []);
    }
}

#[test]
fn sizes_out_of_range_are_read_without_overflow() {
    const HUGE: &str = "4294967295";
    let docx = convert(
        &format!("- {}\n\n{}\n\n{MERGED}\n", picture(200, 100), table()),
        serde_json::json!({ "tables": { "width": "page" } }),
    );
    let sides =
        Regex::new(r#"(w:(?:left|right|top|bottom)|cx|cy|<w:(?:gridCol|tcW|tblW) w:w)="-?\d+""#)
            .unwrap();
    for (value, layout) in [
        (HUGE, "fixed"),
        (HUGE, "autofit"),
        ("-2147483648", "autofit"),
        ("2147483647", "fixed"),
    ] {
        let broken = edited(&docx, |xml| {
            sides
                .replace_all(xml, format!(r#"$1="{value}""#))
                .replace(r#""autofit""#, &format!(r#""{layout}""#))
        });
        assert_ne!(broken, docx);
        let _ = size_warnings(&broken);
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

fn three_pictures() -> Vec<u8> {
    let markdown = [picture(1601, 907), picture(200, 100), picture(203, 101)].join("\n\n") + "\n";
    convert(&markdown, serde_json::json!({}))
}

/// `docx` with the source rectangle of its first pictures given these sides.
fn cropped(docx: &[u8], sides: [&str; 3]) -> Vec<u8> {
    let xml = common::part(docx, "word/document.xml");
    let mut parts = xml.split("<a:stretch>");
    let mut out = parts.next().unwrap().to_owned();
    for (index, part) in parts.enumerate() {
        if let Some(sides) = sides.get(index) {
            out += &format!("<a:srcRect {sides}/>");
        }
        out += "<a:stretch>";
        out += part;
    }
    assert!(out.matches("<a:srcRect").count() == 3);
    edited(docx, |_| out.clone())
}

#[test]
fn img_02_pictures_cropped_in_word_give_one_warning() {
    let docx = three_pictures();
    let sides = [r#"l="10000" r="5000""#, r#"b="25%""#, r#"l="0" t="0""#];
    let changed = cropped(&docx, sides);
    // A crop makes the picture smaller, and somebody may have resized it too.
    let smaller = edited(&changed, |xml| {
        xml.replace(r#"cx="1905000" cy="952500""#, r#"cx="1905000" cy="714375""#)
    });
    for docx in [&changed, &smaller, &plain(&smaller)] {
        let warnings = size_warnings(docx);
        assert_eq!(keys(&warnings), ["IMG-02.crop"]);
        assert_eq!(warnings[0].text.arg("count"), Some("2"));
        assert!(warnings[0].location.is_some());
    }
    let french = size_warnings(&changed)[0].text.render(Language::Fr);
    assert!(french.ends_with("images concernées : 2"), "{french}");
    // One picture cropped and another resized: one warning of each kind.
    let both = edited(&changed, |xml| {
        xml.replace(
            r#"cx="1933575" cy="962025""#,
            r#"cx="3867150" cy="1924050""#,
        )
    });
    assert_eq!(keys(&size_warnings(&both)), ["IMG-02.size", "IMG-02.crop"]);
}

#[test]
fn img_02_a_source_rectangle_that_crops_nothing_gives_no_warning() {
    let docx = three_pictures();
    for sides in [
        ["", r#"l="0" t="0" r="0" b="0""#, r#"l="0%" b="0.0%""#],
        [r#"l="-3" r="7""#, r#"l="""#, r#"t="none""#],
    ] {
        assert_eq!(size_warnings(&cropped(&docx, sides)), []);
    }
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
    // Word works these out itself, or shares the page evenly, or nothing tells who set
    // them.
    assert!(!warned(table("autofit", [2000, 7000], [auto, auto])));
    assert!(!warned(table("autofit", [2000, 7000], [dxa, more])));
    assert!(!warned(table("fixed", [2000, 7000], [quarter, rest])));
}
