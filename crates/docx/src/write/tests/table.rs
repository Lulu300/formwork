//! Tables in the body.

use super::*;

#[test]
fn tbl_10_an_empty_paragraph_separates_two_tables() {
    let table = Block::Table(Table {
        alignments: vec![Alignment::None],
        header: vec![vec![text("A")]],
        rows: vec![],
    });
    let xml = xml_of(&[table.clone(), table.clone(), para(vec![text("x")]), table]);
    assert_eq!(count(&xml, "</w:tbl><w:p></w:p><w:tbl>"), 1);
    assert_eq!(count(&xml, "</w:tbl><w:tbl>"), 0);
    assert_eq!(count(&xml, "</w:tbl><w:p>"), 2);
}

#[test]
fn tbl_10_the_separator_stays_outside_the_quote_bookmarks() {
    let table = Block::Table(Table {
        alignments: vec![Alignment::None],
        header: vec![vec![text("A")]],
        rows: vec![],
    });
    let quote = Block::Quote(vec![table.clone()]);
    for blocks in [
        vec![quote.clone(), table.clone()],
        vec![quote.clone(), quote.clone()],
    ] {
        let xml = xml_of(&blocks);
        assert_eq!(count(&xml, "</w:tbl><w:tbl>"), 0, "{xml}");
        // The first quote's range is closed before the separator, the next one opens after.
        let (before, after) = xml.split_once("<w:p></w:p>").expect("separator");
        assert!(
            before.ends_with(r#"</w:tbl><w:bookmarkEnd w:id="1"/>"#),
            "{xml}"
        );
        let next = after
            .strip_prefix("<w:bookmarkStart")
            .or(after.strip_prefix("<w:tbl>"));
        assert!(next.is_some(), "{xml}");
    }
}

#[test]
fn table_uses_the_profile_table_style() {
    let table = Block::Table(Table {
        alignments: vec![Alignment::None, Alignment::None],
        header: vec![vec![text("A")], vec![text("B")]],
        rows: vec![vec![vec![text("1")]]],
    });
    let (out, package) = write(&[table]);
    let xml = &out.value.xml;
    assert!(xml.starts_with(r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/>"#));
    // The short row is padded with an empty cell.
    assert_eq!(count(xml, "<w:tc>"), 4);
    assert_eq!(count(xml, r#"<w:pStyle w:val="Normal"/>"#), 4);
    assert!(part(&package, "word/styles.xml").contains(r#"<w:name w:val="Table Grid"/>"#));
}

#[test]
fn tbl_05_columns_keep_their_alignment() {
    let xml = xml_of(&[Block::Table(Table {
        alignments: vec![
            Alignment::Left,
            Alignment::Center,
            Alignment::Right,
            Alignment::None,
        ],
        header: vec![
            vec![text("a")],
            vec![text("b")],
            vec![text("c")],
            vec![text("d")],
        ],
        rows: vec![],
    })]);
    assert!(xml.contains(r#"<w:jc w:val="left"/>"#));
    assert!(xml.contains(r#"<w:jc w:val="center"/>"#));
    assert!(xml.contains(r#"<w:jc w:val="right"/>"#));
    assert_eq!(count(&xml, "<w:jc "), 3);
}

/// A table with the header `header` and one body row per item of `rows`.
fn table_of(header: &[&str], rows: &[&[&str]]) -> Block {
    let cells = |row: &[&str]| row.iter().map(|c| vec![text(c)]).collect();
    Block::Table(Table {
        alignments: vec![Alignment::None; header.len()],
        header: cells(header),
        rows: rows.iter().map(|row| cells(row)).collect(),
    })
}

#[test]
fn tbl_06_page_tables_span_the_text_width() {
    let table = table_of(&["a", "b"], &[]);
    let xml = xml_with_layout(
        std::slice::from_ref(&table),
        serde_json::json!({ "tables": { "width": "page" } }),
    );
    assert!(xml.contains(r#"<w:tblW w:w="5000" w:type="pct"/>"#));
    // (11906 - 2 × 1417) / 2 twips.
    assert_eq!(count(&xml, r#"<w:gridCol w:w="4536"/>"#), 2);
    assert_eq!(count(&xml, r#"<w:tcW w:w="4536" w:type="dxa"/>"#), 2);
    // A layout turned off writes the same.
    assert_eq!(
        xml_with_layout(&[table], serde_json::json!({ "enabled": false })),
        xml
    );
}

#[test]
fn tbl_06_indented_page_tables_keep_the_right_margin() {
    let table = table_of(&["a", "b"], &[]);
    let xml = xml_with_layout(
        &[Block::Quote(vec![table])],
        serde_json::json!({ "tables": { "width": "page" } }),
    );
    // Text width 9072 twips minus one 720-twip quote level.
    assert!(xml.contains(r#"<w:tblW w:w="8352" w:type="dxa"/><w:tblInd w:w="720" w:type="dxa"/>"#));
    assert_eq!(count(&xml, r#"<w:gridCol w:w="4176"/>"#), 2);
}

#[test]
fn lay_04_tables_fit_their_content_by_default() {
    let xml = xml_of(&[table_of(&["Key", "Value"], &[&["Speed", "12"]])]);
    assert!(xml.contains(r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="autofit"/>"#));
    // Word fits the cells itself; LibreOffice draws the estimated grid.
    assert_eq!(count(&xml, r#"<w:tcW w:w="0" w:type="auto"/>"#), 4);
    assert!(!xml.contains(r#"w:type="dxa""#));
    assert!(
        xml.contains(r#"<w:tblGrid><w:gridCol w:w="1050"/><w:gridCol w:w="1050"/></w:tblGrid>"#)
    );
    // Rows split as the table style says.
    assert!(!xml.contains("cantSplit"));
}

#[test]
fn lay_04_indented_tables_keep_their_indent_and_fit_the_room_left() {
    let long = "word ".repeat(400);
    let table = table_of(&["Name", "Description"], &[&["A", &long]]);
    let xml = xml_of(&[Block::Quote(vec![table])]);
    assert!(xml.contains(r#"<w:tblW w:w="0" w:type="auto"/><w:tblInd w:w="720" w:type="dxa"/>"#));
    // 9072 - 720 twips: "Name" keeps its text, "Description" takes the rest.
    assert!(xml.contains(r#"<w:gridCol w:w="900"/><w:gridCol w:w="7452"/>"#));
}

#[test]
fn lay_04_a_picture_column_is_as_wide_as_its_picture() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("icon.png"), png(64, 64)).unwrap();
    let picture = vec![Inline::Image {
        src: "icon.png".into(),
        alt: "Icon".into(),
        title: None,
    }];
    let table = Block::Table(Table {
        alignments: vec![Alignment::None; 2],
        header: vec![vec![text("Icon")], vec![text("Caption")]],
        rows: vec![vec![picture, vec![text("A short caption")]]],
    });
    let out = write_into(&[table], &mut package(), &profile(), dir.path());
    // 64 px = 960 twips, plus the cell padding; the caption keeps its line.
    assert!(
        out.value
            .xml
            .contains(r#"<w:tblGrid><w:gridCol w:w="1260"/><w:gridCol w:w="2550"/></w:tblGrid>"#)
    );
}

#[test]
fn lay_split_rows_keeps_every_row_on_one_page() {
    let table = table_of(&["h"], &[&["1"], &["2"]]);
    let whole = xml_with_layout(
        std::slice::from_ref(&table),
        serde_json::json!({ "tables": { "split_rows": false } }),
    );
    assert_eq!(count(&whole, "<w:cantSplit/>"), 3);
    assert!(whole.contains("<w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>"));
    let split = xml_with_layout(
        &[table],
        serde_json::json!({ "tables": { "split_rows": true } }),
    );
    assert_eq!(count(&split, r#"<w:cantSplit w:val="0"/>"#), 3);
}

#[test]
fn tbl_07_header_row_repeats() {
    let xml = xml_of(&[Block::Table(Table {
        alignments: vec![Alignment::None],
        header: vec![vec![text("h")]],
        rows: vec![vec![vec![text("1")]], vec![vec![text("2")]]],
    })]);
    assert_eq!(count(&xml, "<w:tblHeader/>"), 1);
    assert!(xml.contains(r#"<w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc>"#));
}

#[test]
fn tbl_09_html_tables_merge_cells() {
    let html = concat!(
        "<table>\n<tr><th colspan=\"2\">h</th></tr>\n",
        "<tr><td rowspan=\"2\" align=\"center\">tall</td><td>a</td></tr>\n",
        "<tr><td>b</td></tr>\n</table>"
    );
    let (out, _) = write(&[Block::Html(html.into())]);
    assert_eq!(ids(&out), ["TPL-15"], "only the missing table style");
    let xml = out.value.xml;
    assert_eq!(count(&xml, "<w:tr>"), 3);
    assert_eq!(count(&xml, "<w:tblHeader/>"), 1);
    assert!(xml.contains(r#"<w:tcW w:w="0" w:type="auto"/><w:gridSpan w:val="2"/></w:tcPr>"#));
    assert!(xml.contains(r#"<w:vMerge w:val="restart"/></w:tcPr><w:p><w:pPr><w:pStyle w:val="Normal"/><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">tall"#));
    // The row below continues the merge, with an empty paragraph.
    assert!(xml.contains(r#"<w:vMerge/></w:tcPr><w:p><w:pPr><w:pStyle w:val="Normal"/><w:jc w:val="center"/></w:pPr></w:p></w:tc>"#));
}

/// A table style whose first-row formatting rules the header, as the built-in one does.
const RULED_TABLE_STYLE: &str = concat!(
    r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:tblPr><w:tblBorders>"#,
    r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
    r#"</w:tblBorders></w:tblPr><w:tblStylePr w:type="firstRow"><w:tcPr><w:tcBorders>"#,
    r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="1B6B63"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>"#,
);

/// Two header rows: `Item` spans both, `Price` spans the two columns over `Net` and `Gross`.
const TWO_ROW_HEADER: &str = concat!(
    "<table>\n<tr><th rowspan=\"2\">Item</th><th colspan=\"2\">Price</th></tr>\n",
    "<tr><th>Net</th><th>Gross</th></tr>\n",
    "<tr><td>Pen</td><td>1.00</td><td>1.20</td></tr>\n</table>"
);

/// The `w:tcPr` of each cell of `xml`, in order.
fn cell_properties(xml: &str) -> Vec<&str> {
    xml.split("<w:tcPr>")
        .skip(1)
        .map(|cell| &cell[..cell.find("</w:tcPr>").expect("closed w:tcPr")])
        .collect()
}

#[test]
fn tbl_11_libreoffice_gets_one_rule_under_a_two_row_header() {
    let mut package = package_with_styles(RULED_TABLE_STYLE);
    let out = write_into(
        &[Block::Html(TWO_ROW_HEADER.into())],
        &mut package,
        &profile(),
        Path::new("."),
    );
    let cells = cell_properties(&out.value.xml);
    let thin = r#"<w:tcBorders><w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#;
    let rule = r#"<w:tcBorders><w:bottom w:val="single" w:sz="12" w:space="0" w:color="1B6B63"/></w:tcBorders>"#;
    // Row 1: `Item` goes on below, `Price` sits inside the header.
    assert!(!cells[0].contains("tcBorders"), "{}", cells[0]);
    assert!(cells[1].ends_with(thin), "{}", cells[1]);
    // Row 2: the rest of `Item` gets the rule; the style rules `Net` and `Gross`.
    assert!(cells[2].ends_with(rule), "{}", cells[2]);
    assert!(cells[3..].iter().all(|c| !c.contains("tcBorders")));
}

#[test]
fn tbl_11_borders_take_the_body_prefix_whatever_the_styles_part_uses() {
    let style = RULED_TABLE_STYLE
        .replace("<w:style ", &format!(r#"<x:style xmlns:x="{W}" "#))
        .replace("w:", "x:");
    let mut package = package_with_styles(&style);
    let out = write_into(
        &[Block::Html(TWO_ROW_HEADER.into())],
        &mut package,
        &profile(),
        Path::new("."),
    );
    let cells = cell_properties(&out.value.xml);
    assert!(
        cells[1].ends_with(r#"<w:tcBorders><w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#),
        "{}",
        cells[1]
    );
    assert!(!out.value.xml.contains("x:"));
}

#[test]
fn tbl_11_one_row_headers_and_unruled_styles_get_no_cell_borders() {
    let one_row = "<table>\n<tr><th>A</th><th>B</th></tr>\n<tr><td>1</td><td>2</td></tr>\n</table>";
    let mut ruled = package_with_styles(RULED_TABLE_STYLE);
    let out = write_into(
        &[Block::Html(one_row.into())],
        &mut ruled,
        &profile(),
        Path::new("."),
    );
    assert!(!out.value.xml.contains("tcBorders"));
    // Without a table style, Formwork adds one without a header rule (TPL-15).
    assert!(!xml_of(&[Block::Html(TWO_ROW_HEADER.into())]).contains("tcBorders"));
}

/// A table style named `Table Grid`, the profile's, with `tbl_pr` and `extra`.
fn table_style(tbl_pr: &str, extra: &str) -> String {
    format!(
        r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:tblPr>{tbl_pr}</w:tblPr>{extra}</w:style>"#
    )
}

/// The body of `blocks` in a package whose styles part holds `styles`, with `layout`.
fn tables_with_layout(blocks: &[Block], layout: serde_json::Value, styles: &str) -> String {
    let profile = profile_with_layout(layout);
    write_into(
        blocks,
        &mut package_with_styles(styles),
        &profile,
        Path::new("."),
    )
    .value
    .xml
}

#[test]
fn lay_15_cell_padding_writes_the_sides_that_are_set_on_each_table() {
    let table = table_of(&["a", "b"], &[&["1", "2"]]);
    let padding = |value: serde_json::Value| {
        let layout = serde_json::json!({ "tables": { "cell_padding": value } });
        tables_with_layout(std::slice::from_ref(&table), layout, "")
    };
    // 0.5 cm = 283 twips, 0.1 cm = 57; in the schema order, after the layout.
    let xml = padding(serde_json::json!({ "horizontal": "0.5cm", "vertical": "0.1cm" }));
    assert!(xml.contains(concat!(
        r#"<w:tblLayout w:type="autofit"/><w:tblCellMar><w:top w:w="57" w:type="dxa"/>"#,
        r#"<w:left w:w="283" w:type="dxa"/><w:bottom w:w="57" w:type="dxa"/>"#,
        r#"<w:right w:w="283" w:type="dxa"/></w:tblCellMar><w:tblLook"#
    )));
    // A pair left unset is not written; `0` is a value.
    let xml = padding(serde_json::json!({ "vertical": "0" }));
    assert!(xml.contains(
        r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/></w:tblCellMar>"#
    ));
    // Merged tables take it too, and a record without it writes the 4.6 table.
    let merged = Block::Html(TWO_ROW_HEADER.into());
    let layout = serde_json::json!({ "tables": { "cell_padding": { "horizontal": "0.2cm" } } });
    assert!(tables_with_layout(&[merged], layout, "").contains("<w:tblCellMar><w:left"));
    assert!(!padding(serde_json::json!({})).contains("tblCellMar"));
}

#[test]
fn lay_16_default_borders_go_on_tables_whose_style_draws_none() {
    let table = table_of(&["a", "b"], &[&["1", "2"]]);
    let borders = |kind: &str, styles: &str| {
        let layout = serde_json::json!({ "tables": { "borders": kind } });
        tables_with_layout(std::slice::from_ref(&table), layout, styles)
    };
    let bare = table_style("", "");
    let grid = borders("grid", &bare);
    let thin = r#"w:val="single" w:sz="4" w:space="0" w:color="auto""#;
    assert!(grid.contains(&format!(
        r#"<w:tblW w:w="0" w:type="auto"/><w:tblBorders><w:top {thin}/><w:left {thin}/><w:bottom {thin}/><w:right {thin}/><w:insideH {thin}/><w:insideV {thin}/></w:tblBorders><w:tblLayout"#
    )));
    let lines = borders("horizontal", &bare);
    assert!(lines.contains(&format!(
        r#"<w:tblBorders><w:top {thin}/><w:left w:val="nil"/><w:bottom {thin}/><w:right w:val="nil"/><w:insideH {thin}/><w:insideV w:val="nil"/></w:tblBorders>"#
    )));
    // Borders set to `nil` draw nothing.
    let nil = table_style(r#"<w:tblBorders><w:top w:val="nil"/></w:tblBorders>"#, "");
    assert!(borders("grid", &nil).contains("<w:tblBorders><w:top w:val=\"single\""));
    // A style with borders, in its table or in a conditional format, keeps its own; so
    // does the style Formwork adds when the template lacks it.
    assert!(!borders("grid", RULED_TABLE_STYLE).contains("<w:tblBorders>"));
    let conditional = table_style(
        "",
        r#"<w:tblStylePr w:type="firstRow"><w:tcPr><w:tcBorders><w:bottom w:val="single"/></w:tcBorders></w:tcPr></w:tblStylePr>"#,
    );
    assert!(!borders("grid", &conditional).contains("<w:tblBorders>"));
    assert!(!borders("grid", "").contains("<w:tblBorders>"));
    // Along `w:basedOn`, and without the key nothing changes.
    let base = table_style(&format!("<w:tblBorders><w:top {thin}/></w:tblBorders>"), "");
    let child = r#"<w:style w:type="table" w:styleId="Child"><w:name w:val="Child"/><w:basedOn w:val="TableGrid"/></w:style>"#;
    let layout = serde_json::json!({ "tables": { "borders": "grid" } });
    let profile = Profile {
        styles: [(StyleRole::Table, "Child".to_owned())].into(),
        ..profile_with_layout(layout)
    };
    let mut package = package_with_styles(&format!("{base}{child}"));
    let out = write_into(
        std::slice::from_ref(&table),
        &mut package,
        &profile,
        Path::new("."),
    );
    assert!(!out.value.xml.contains("<w:tblBorders>"));
    assert_eq!(
        tables_with_layout(std::slice::from_ref(&table), serde_json::json!({}), &bare),
        xml_with_layout(std::slice::from_ref(&table), serde_json::json!({}))
    );
}

#[test]
fn lay_09_unset_width_and_split_rows_follow_the_table_style() {
    let table = table_of(&["a", "b"], &[&["1", "2"]]);
    let write = |layout: serde_json::Value, styles: &str| {
        tables_with_layout(std::slice::from_ref(&table), layout, styles)
    };
    let unset = serde_json::json!({});
    // A style with neither a 100 % width nor `w:cantSplit` writes the table as before:
    // it fits its content and its rows may split, as an explicit `content` writes it.
    let plain = table_style(r#"<w:tblW w:w="0" w:type="auto"/>"#, "");
    let fitted = write(unset.clone(), &plain);
    assert_eq!(
        fitted,
        write(
            serde_json::json!({ "tables": { "width": "content" } }),
            &plain
        )
    );
    assert_eq!(fitted, write(unset.clone(), ""));
    assert!(fitted.contains(r#"<w:tblW w:w="0" w:type="auto"/>"#));
    assert!(!fitted.contains("cantSplit"));
    // A full-width style gives the table `page` writes, on every engine (LibreOffice
    // reads no width from a style); the strict `100%` form counts too.
    let page = write(serde_json::json!({ "tables": { "width": "page" } }), &plain);
    for width in [r#"w:w="5000" w:type="pct""#, r#"w:w="100%" w:type="pct""#] {
        let full = table_style(&format!("<w:tblW {width}/>"), "");
        assert_eq!(write(unset.clone(), &full), page, "{width}");
        // An explicit rule wins over the style.
        let content = serde_json::json!({ "tables": { "width": "content" } });
        assert_eq!(write(content, &full), fitted, "{width}");
    }
    // A style that keeps rows whole: each row gets `w:cantSplit`, as `split_rows: false`
    // writes it; `split_rows: true` still lets them split.
    let whole = table_style("", "<w:trPr><w:cantSplit/></w:trPr>");
    let kept = write(unset, &whole);
    assert_eq!(count(&kept, "<w:cantSplit/>"), 2);
    let no_split = serde_json::json!({ "tables": { "split_rows": false } });
    assert_eq!(kept, write(no_split, &whole));
    let split = write(
        serde_json::json!({ "tables": { "split_rows": true } }),
        &whole,
    );
    assert_eq!(count(&split, r#"<w:cantSplit w:val="0"/>"#), 2);
}

#[test]
fn tbl_11_default_borders_add_no_cell_borders_to_a_two_row_header() {
    let layout = serde_json::json!({ "tables": { "borders": "grid" } });
    let xml = tables_with_layout(
        &[Block::Html(TWO_ROW_HEADER.into())],
        layout,
        &table_style("", ""),
    );
    assert!(xml.contains("<w:tblBorders>"));
    assert!(!xml.contains("tcBorders"));
}

/// The alignment of each cell of the first table in `xml`, row by row: its `w:jc`, if any.
fn cell_alignments(xml: &str) -> Vec<Vec<Option<String>>> {
    xml.split("<w:tr>")
        .skip(1)
        .map(|row| {
            row.split("<w:tc>")
                .skip(1)
                .map(|cell| first_attr(cell, "jc", "val"))
                .collect()
        })
        .collect()
}

#[test]
fn lay_20_number_columns_are_right_aligned_unless_the_markdown_aligns_them() {
    let mut table = table_of(
        &["Item", "Amount", "Mixed", "Left", "Rate"],
        &[
            &["Licences", "1 234,50 €", "12", "1,234.50", "12 %"],
            &["Support", "-", "n/a", "1.234,50", ""],
            &["Training", "(300)", "7", "8", "3,5 %"],
        ],
    );
    let Block::Table(Table { alignments, .. }) = &mut table else {
        unreachable!()
    };
    alignments[3] = Alignment::Left;
    let blocks = [table];
    let on = serde_json::json!({ "tables": { "align_numbers": true } });
    let right = Some("right".to_owned());
    let left = Some("left".to_owned());
    let row = |cells: [&Option<String>; 5]| cells.map(Clone::clone).to_vec();
    // The header cell of an aligned column is aligned too; a dash or an empty cell does
    // not count, a text does, and `:--` wins.
    assert_eq!(
        cell_alignments(&xml_with_layout(&blocks, on)),
        vec![row([&None, &right, &None, &left, &right]); 4]
    );
    let off = cell_alignments(&xml_with_layout(&blocks, serde_json::json!({})));
    assert_eq!(off, vec![row([&None, &None, &None, &left, &None]); 4]);
    // A column with no number at all, only empty cells, stays as it is.
    let empty = table_of(&["A", "B"], &[&["", "1"]]);
    let on = serde_json::json!({ "tables": { "align_numbers": true } });
    let xml = xml_with_layout(&[empty], on);
    assert_eq!(
        cell_alignments(&xml),
        vec![vec![None, right.clone()], vec![None, right]]
    );
}
