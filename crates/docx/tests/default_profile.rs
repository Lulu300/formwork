//! The default profile of `profiles/default/`: a generator that builds its template and
//! settings in code, and the checks that the committed files match it (WP-13).
//!
//! Run with `FORMWORK_REGENERATE=1` to rewrite the committed files, then
//! `scripts/default-previews.sh` to render the previews shipped with them.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use common::Sketch;
use common::check_fixtures;
use formwork_core::FamilyPackage;
use formwork_core::family::template_lang;
use formwork_core::layout::{MAX_TOC_LEVELS, TocLevels};
use formwork_core::profile::{
    Body, BodyStart, FirstH1, HistoryColumn, Profile, ProfileStore, Target,
};
use formwork_docx::default_styles;
use formwork_docx::{inspect, markdown_to_docx, parse_markdown};
use quick_xml::Reader;
use quick_xml::events::Event;
use zip::write::SimpleFileOptions;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
/// Text width of an A4 page with 2.54 cm margins, in twips.
const TEXT_WIDTH: u32 = 9026;
/// Fixtures whose model changes on purpose in a round trip. They still convert without TPL-15.
const LOSSY: &[&str] = &[
    // Word has no nested quotes; remote images are not fetched (see `docx_round_trip.rs`).
    "QUO-01-", "IMG-08-",
    // The template numbers its headings, so manual numbers are stripped (HDG-04).
    "HDG-04-",
    // The template has its own TOC, so the `<!-- toc -->` marker is not written (FTR-15).
    "FTR-15-",
];

fn profile_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles/default")
}

// ---- Document ----

fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn paragraph(style: &str, content: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{content}</w:p>"#)
}

/// Properties of a content control showing its placeholder.
fn control_properties(tag: &str, alias: &str, kind: &str) -> String {
    format!(
        r#"<w:sdtPr><w:alias w:val="{alias}"/><w:tag w:val="{tag}"/><w:showingPlcHdr/>{kind}</w:sdtPr>"#
    )
}

const PLACEHOLDER_RUN: &str = r#"<w:rPr><w:rStyle w:val="PlaceholderText"/></w:rPr>"#;

/// A content control holding a placeholder run, to sit inside a paragraph.
fn inline_control(tag: &str, alias: &str, kind: &str, placeholder: &str) -> String {
    format!(
        "<w:sdt>{}<w:sdtContent><w:r>{PLACEHOLDER_RUN}<w:t>{placeholder}</w:t></w:r></w:sdtContent></w:sdt>",
        control_properties(tag, alias, kind)
    )
}

/// A content control holding a whole paragraph in `style`.
fn block_control(tag: &str, alias: &str, style: &str, placeholder: &str) -> String {
    format!(
        "<w:sdt>{}<w:sdtContent><w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r>{PLACEHOLDER_RUN}<w:t>{placeholder}</w:t></w:r></w:p></w:sdtContent></w:sdt>",
        control_properties(tag, alias, "<w:text/>")
    )
}

/// A cover line: a bold label and the control of one field.
fn cover_line(label: &str, tag: &str, kind: &str, placeholder: &str) -> String {
    let label =
        format!(r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">{label}: </w:t></w:r>"#);
    paragraph(
        "Normal",
        &format!("{label}{}", inline_control(tag, tag, kind, placeholder)),
    )
}

fn version_table() -> String {
    let widths = [1200, 1600, 2000, TEXT_WIDTH - 4800];
    let cell = |width: u32, text: &str, header: bool| {
        let (shade, look) = if header {
            (
                r#"<w:shd w:val="clear" w:color="auto" w:fill="1B6B63" w:themeFill="accent1"/>"#,
                r#"<w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr>"#,
            )
        } else {
            ("", "")
        };
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>{shade}</w:tcPr><w:p><w:pPr><w:spacing w:after="0"/></w:pPr><w:r>{look}<w:t>{text}</w:t></w:r></w:p></w:tc>"#
        )
    };
    let row = |texts: [&str; 4], header: bool| {
        let cells: String = widths
            .iter()
            .zip(texts)
            .map(|(width, text)| cell(*width, text, header))
            .collect();
        let repeat = if header {
            "<w:trPr><w:tblHeader/></w:trPr>"
        } else {
            ""
        };
        format!("<w:tr>{repeat}{cells}</w:tr>")
    };
    let grid: String = widths
        .iter()
        .map(|width| format!(r#"<w:gridCol w:w="{width}"/>"#))
        .collect();
    format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="{TEXT_WIDTH}" w:type="dxa"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}{}</w:tbl>"#,
        row(["Version", "Date", "Author", "Changes"], true),
        row(["0.1", "01/01/2026", "Author name", "First draft"], false),
    )
}

fn table_of_contents() -> String {
    let heading = paragraph("TOCHeading", &run("Table of Contents"));
    let entry = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="TOC1"/></w:pPr><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}</w:p>"#,
        run("Update this field in Word to list the headings.")
    );
    let end = r#"<w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
    format!(
        r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>{heading}{entry}{end}</w:sdtContent></w:sdt>"#
    )
}

fn document() -> String {
    let date = r#"<w:date><w:dateFormat w:val="dd/MM/yyyy"/><w:lid w:val="en-GB"/><w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date>"#;
    let marker = format!(
        r#"<w:sdt><w:sdtPr><w:alias w:val="Body"/><w:tag w:val="formwork:body"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        paragraph("Normal", &run("The document body replaces this control."))
    );
    let page_break = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;
    let body = [
        block_control("title", "Title", "Title", "Document title"),
        block_control("subtitle", "Subtitle", "Subtitle", "Document subtitle"),
        cover_line("Author", "author", "<w:text/>", "Author name"),
        cover_line("Date", "date", date, "Click to choose a date"),
        cover_line("Version", "version", "<w:text/>", "Version number"),
        cover_line("Status", "status", "<w:text/>", "Draft, review or final"),
        page_break.to_owned(),
        paragraph("TOCHeading", &run("Version history")),
        version_table(),
        paragraph("Normal", ""),
        table_of_contents(),
        marker,
    ]
    .concat();
    format!(
        r#"{DECLARATION}<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{body}<w:sectPr><w:headerReference w:type="default" r:id="rId3"/><w:footerReference w:type="default" r:id="rId4"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/><w:titlePg/></w:sectPr></w:body></w:document>"#
    )
}

/// The title on the right of the header; the cover page has none (`titlePg`).
fn header() -> String {
    let title = inline_control("title", "Title", "<w:text/>", "Document title");
    let content = format!("<w:r><w:tab/></w:r><w:r><w:tab/></w:r>{title}");
    format!(
        r#"{DECLARATION}<w:hdr xmlns:w="{W}">{}</w:hdr>"#,
        paragraph("Header", &content)
    )
}

/// The page number on the right of the footer.
fn footer() -> String {
    let page = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let content = format!("<w:r><w:tab/></w:r><w:r><w:tab/></w:r>{page}");
    format!(
        r#"{DECLARATION}<w:ftr xmlns:w="{W}">{}</w:ftr>"#,
        paragraph("Footer", &content)
    )
}

// ---- Styles and numbering ----

/// The header row of the table style: bold text on a light tint of the accent color, over
/// an accent rule. Tables mark their first row with `w:tblLook w:firstRow="1"`.
const TABLE_HEADER: &str = r#"<w:tblStylePr w:type="firstRow"><w:rPr><w:b/><w:bCs/></w:rPr><w:tcPr><w:tcBorders><w:bottom w:val="single" w:sz="12" w:space="0" w:color="1B6B63" w:themeColor="accent1"/></w:tcBorders><w:shd w:val="clear" w:color="auto" w:fill="D1E1E0" w:themeFill="accent1" w:themeFillTint="33"/></w:tcPr></w:tblStylePr>"#;

/// A style Formwork has no default for, and the base styles every template needs.
fn style(kind: &str, id: &str, name: &str, body: &str) -> String {
    let based = if kind == "paragraph" && id != "Normal" {
        r#"<w:basedOn w:val="Normal"/><w:next w:val="Normal"/>"#
    } else {
        ""
    };
    let default = match id {
        "Normal" | "DefaultParagraphFont" | "TableNormal" => r#" w:default="1""#,
        _ => "",
    };
    format!(
        r#"<w:style w:type="{kind}"{default} w:styleId="{id}"><w:name w:val="{name}"/>{based}{body}</w:style>"#
    )
}

/// Links a Formwork default style to its numbering: headings to the multilevel list,
/// list styles to their own, gives headings the accent color, and sets the header row of
/// tables apart.
fn native(style: String) -> String {
    if style.contains(r#"w:styleId="TableGrid""#) {
        return style.replace("</w:style>", &format!("{TABLE_HEADER}</w:style>"));
    }
    for level in 1..=6 {
        if style.contains(&format!(r#"w:styleId="Heading{level}""#)) {
            let numbering = format!(
                r#"<w:keepLines/><w:numPr><w:ilvl w:val="{}"/><w:numId w:val="1"/></w:numPr>"#,
                level - 1
            );
            return style.replace("<w:keepLines/>", &numbering).replace(
                "<w:b/><w:sz",
                r#"<w:b/><w:color w:val="1B6B63" w:themeColor="accent1"/><w:sz"#,
            );
        }
    }
    for (id, num_id) in [("ListBullet", 2), ("ListNumber", 3)] {
        if style.contains(&format!(r#"w:styleId="{id}""#)) {
            return style.replace(
                "<w:pPr>",
                &format!(r#"<w:pPr><w:numPr><w:numId w:val="{num_id}"/></w:numPr>"#),
            );
        }
    }
    style
}

fn styles() -> String {
    let fonts = |theme: &str| {
        format!(
            r#"<w:rFonts w:asciiTheme="{theme}" w:hAnsiTheme="{theme}" w:eastAsiaTheme="{theme}" w:cstheme="{theme}"/>"#
        )
    };
    let accent = r#"<w:color w:val="1B6B63" w:themeColor="accent1"/>"#;
    let grey = r#"<w:color w:val="595959"/>"#;
    let tabs = format!(
        r#"<w:tabs><w:tab w:val="center" w:pos="{}"/><w:tab w:val="right" w:pos="{TEXT_WIDTH}"/></w:tabs>"#,
        TEXT_WIDTH / 2
    );
    let hidden = r#"<w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/>"#;
    let own = [
        style("paragraph", "Normal", "Normal", "<w:qFormat/>"),
        style(
            "character",
            "DefaultParagraphFont",
            "Default Paragraph Font",
            r#"<w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/>"#,
        ),
        style(
            "table",
            "TableNormal",
            "Normal Table",
            &format!(
                r#"{hidden}<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr>"#
            ),
        ),
        style(
            "paragraph",
            "Title",
            "Title",
            &format!(
                r#"<w:uiPriority w:val="10"/><w:qFormat/><w:pPr><w:spacing w:before="2400" w:after="120" w:line="240" w:lineRule="auto"/><w:contextualSpacing/></w:pPr><w:rPr>{}{accent}<w:sz w:val="64"/><w:szCs w:val="64"/></w:rPr>"#,
                fonts("majorHAnsi")
            ),
        ),
        style(
            "paragraph",
            "Subtitle",
            "Subtitle",
            &format!(
                r#"<w:uiPriority w:val="11"/><w:qFormat/><w:pPr><w:spacing w:after="480"/></w:pPr><w:rPr>{grey}<w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr>"#
            ),
        ),
        style(
            "paragraph",
            "TOCHeading",
            "TOC Heading",
            &format!(
                r#"<w:uiPriority w:val="39"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="120"/></w:pPr><w:rPr><w:b/>{accent}<w:sz w:val="32"/></w:rPr>"#
            ),
        ),
        style(
            "paragraph",
            "Caption",
            "Caption",
            &format!(
                r#"<w:uiPriority w:val="35"/><w:qFormat/><w:pPr><w:spacing w:before="60" w:after="200" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:i/>{grey}<w:sz w:val="18"/></w:rPr>"#
            ),
        ),
        style(
            "paragraph",
            "Header",
            "header",
            &format!(
                r#"{hidden}<w:pPr>{tabs}<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr>{grey}<w:sz w:val="18"/></w:rPr>"#
            ),
        ),
        style(
            "paragraph",
            "Footer",
            "footer",
            &format!(
                r#"{hidden}<w:pPr>{tabs}<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr>{grey}<w:sz w:val="18"/></w:rPr>"#
            ),
        ),
        style(
            "character",
            "PlaceholderText",
            "Placeholder Text",
            r#"<w:uiPriority w:val="99"/><w:semiHidden/><w:rPr><w:color w:val="808080"/></w:rPr>"#,
        ),
    ];
    let formwork: String = default_styles(&blank_profile())
        .into_iter()
        .map(native)
        .collect();
    format!(
        r#"{DECLARATION}<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>{}<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-GB" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>{}{formwork}</w:styles>"#,
        fonts("minorHAnsi"),
        own.concat(),
    )
}

/// Three lists: numbered headings (`1.`, `1.1.`…), bullets and numbers.
fn numbering() -> String {
    let heading_levels: String = (0..9)
        .map(|i| {
            let text: String = (1..=i + 1).map(|n| format!("%{n}.")).collect();
            let style = if i < 6 {
                format!(r#"<w:pStyle w:val="Heading{}"/>"#, i + 1)
            } else {
                String::new()
            };
            let indent = 432 + 144 * i.min(5);
            format!(
                r#"<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="decimal"/>{style}<w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{indent}" w:hanging="{indent}"/></w:pPr></w:lvl>"#
            )
        })
        .collect();
    let list_levels = |ordered: bool, style: &str| -> String {
        (0..9)
            .map(|i| {
                let (format, text) = if ordered {
                    (["decimal", "lowerLetter", "lowerRoman"][i % 3], format!("%{}.", i + 1))
                } else {
                    ("bullet", ["•", "◦", "▪"][i % 3].to_owned())
                };
                let style = if i == 0 {
                    format!(r#"<w:pStyle w:val="{style}"/>"#)
                } else {
                    String::new()
                };
                format!(
                    r#"<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="{format}"/>{style}<w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="360"/></w:pPr></w:lvl>"#,
                    720 * (i + 1)
                )
            })
            .collect()
    };
    let abstract_num = |id: u32, kind: &str, levels: &str| {
        format!(
            r#"<w:abstractNum w:abstractNumId="{id}"><w:multiLevelType w:val="{kind}"/>{levels}</w:abstractNum>"#
        )
    };
    format!(
        r#"{DECLARATION}<w:numbering xmlns:w="{W}">{}{}{}<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num></w:numbering>"#,
        abstract_num(0, "multilevel", &heading_levels),
        abstract_num(1, "hybridMultilevel", &list_levels(false, "ListBullet")),
        abstract_num(2, "hybridMultilevel", &list_levels(true, "ListNumber")),
    )
}

/// A neutral Office theme: one font family and one accent color.
fn theme() -> String {
    let colors: String = [
        ("dk1", "000000"),
        ("lt1", "FFFFFF"),
        ("dk2", "44546A"),
        ("lt2", "E7E6E6"),
        ("accent1", "1B6B63"),
        ("accent2", "595959"),
        ("accent3", "7F7F7F"),
        ("accent4", "A6A6A6"),
        ("accent5", "BFBFBF"),
        ("accent6", "D9D9D9"),
        ("hlink", "0563C1"),
        ("folHlink", "954F72"),
    ]
    .map(|(name, value)| format!(r#"<a:{name}><a:srgbClr val="{value}"/></a:{name}>"#))
    .concat();
    let font = r#"<a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/>"#;
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let line = r#"<a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#;
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!(
        r#"{DECLARATION}<a:theme xmlns:a="{A}" name="Formwork"><a:themeElements><a:clrScheme name="Formwork">{colors}</a:clrScheme><a:fontScheme name="Formwork"><a:majorFont>{font}</a:majorFont><a:minorFont>{font}</a:minorFont></a:fontScheme><a:fmtScheme name="Formwork"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{line}{line}{line}</a:lnStyleLst><a:effectStyleLst>{effect}{effect}{effect}</a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
    )
}

fn settings() -> String {
    format!(
        r#"{DECLARATION}<w:settings xmlns:w="{W}"><w:zoom w:percent="100"/><w:defaultTabStop w:val="720"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
    )
}

fn core_properties() -> String {
    format!(
        r#"{DECLARATION}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>Formwork default template</dc:title><dcterms:created xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:modified></cp:coreProperties>"#
    )
}

// ---- Package ----

fn relationships(entries: &[(&str, &str, &str)]) -> String {
    let entries: String = entries
        .iter()
        .map(|(id, kind, target)| {
            format!(r#"<Relationship Id="{id}" Type="{kind}" Target="{target}"/>"#)
        })
        .collect();
    format!(
        r#"{DECLARATION}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{entries}</Relationships>"#
    )
}

fn content_types() -> String {
    let word = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let overrides: String = [
        ("/word/document.xml", format!("{word}.document.main+xml")),
        ("/word/styles.xml", format!("{word}.styles+xml")),
        ("/word/numbering.xml", format!("{word}.numbering+xml")),
        ("/word/settings.xml", format!("{word}.settings+xml")),
        ("/word/header1.xml", format!("{word}.header+xml")),
        ("/word/footer1.xml", format!("{word}.footer+xml")),
        (
            "/word/theme/theme1.xml",
            "application/vnd.openxmlformats-officedocument.theme+xml".to_owned(),
        ),
        (
            "/docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml".to_owned(),
        ),
    ]
    .map(|(part, kind)| format!(r#"<Override PartName="{part}" ContentType="{kind}"/>"#))
    .concat();
    format!(
        r#"{DECLARATION}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}</Types>"#
    )
}

/// A zip with the parts in the given order, stored, dated 1980-01-01 and marked as made on
/// Unix (the zip crate marks it with the current OS) so that the same parts always give the
/// same bytes.
fn zip_of(parts: &[(&str, String)]) -> Vec<u8> {
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default())
        .system(zip::System::Unix);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        zip.start_file(*name, options).expect("zip entry");
        zip.write_all(data.as_bytes()).expect("zip write");
    }
    zip.finish().expect("zip finish").into_inner()
}

/// The default template as `.docx` bytes.
fn template() -> Vec<u8> {
    let rel = |kind: &str| format!("{R}/{kind}");
    let package_rel =
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
    zip_of(&[
        ("[Content_Types].xml", content_types()),
        (
            "_rels/.rels",
            relationships(&[
                ("rId1", &rel("officeDocument"), "word/document.xml"),
                ("rId2", package_rel, "docProps/core.xml"),
            ]),
        ),
        ("docProps/core.xml", core_properties()),
        ("word/document.xml", document()),
        (
            "word/_rels/document.xml.rels",
            relationships(&[
                ("rId1", &rel("styles"), "styles.xml"),
                ("rId2", &rel("numbering"), "numbering.xml"),
                ("rId3", &rel("header"), "header1.xml"),
                ("rId4", &rel("footer"), "footer1.xml"),
                ("rId5", &rel("settings"), "settings.xml"),
                ("rId6", &rel("theme"), "theme/theme1.xml"),
            ]),
        ),
        ("word/styles.xml", styles()),
        ("word/numbering.xml", numbering()),
        ("word/settings.xml", settings()),
        ("word/header1.xml", header()),
        ("word/footer1.xml", footer()),
        ("word/theme/theme1.xml", theme()),
    ])
}

// ---- Profile ----

fn blank_profile() -> Profile {
    Profile {
        id: "default".into(),
        name: "Default".into(),
        template: Some("template.docx".into()),
        output_name: None,
        body: Body {
            start: BodyStart::Marker,
        },
        fields: Default::default(),
        version_table: None,
        styles: Default::default(),
        options: Default::default(),
        typography: Default::default(),
        layout: Default::default(),
        page_numbers: Default::default(),
        option_aliases: Default::default(),
    }
}

/// What `inspect` proposes for `template`, named `default`, with a required title.
fn profile_of(template: &[u8]) -> Profile {
    let proposed = inspect(template).expect("inspect").value;
    let mut profile = Profile {
        body: proposed.body,
        fields: proposed.fields,
        version_table: proposed.version_table,
        ..blank_profile()
    };
    profile
        .fields
        .get_mut("title")
        .expect("title field")
        .required = true;
    // Its keys are all reserved: the app names them in its own language, not with the
    // English titles of the controls (TPL-27).
    for field in profile.fields.values_mut() {
        field.label = None;
    }
    profile
}

/// `profile.yaml` as written by the profile package writer: format 2, with one variant in
/// the template language (`en`).
fn profile_yaml(profile: &Profile) -> Vec<u8> {
    let template = template();
    let package = FamilyPackage::single(profile.clone(), template_lang(&template), template);
    let mut archive = zip::ZipArchive::new(Cursor::new(package.to_bytes().expect("package")))
        .expect("package zip");
    let mut yaml = Vec::new();
    archive
        .by_name("profile.yaml")
        .expect("profile.yaml")
        .read_to_end(&mut yaml)
        .expect("read yaml");
    yaml
}

/// The package a profile folder holds: `profile.yaml` and `template.docx`.
fn package_of(yaml: &[u8], template: &[u8]) -> FamilyPackage {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [("profile.yaml", yaml), ("template.docx", template)] {
        zip.start_file(name, SimpleFileOptions::default())
            .expect("zip entry");
        zip.write_all(data).expect("zip write");
    }
    let bytes = zip.finish().expect("zip finish").into_inner();
    FamilyPackage::from_bytes(&bytes).expect("profile package")
}

// ---- Tests ----

/// The committed files are the generator output; `FORMWORK_REGENERATE=1` rewrites them.
#[test]
fn committed_files_match_the_generator() {
    let template = template();
    let generated = [
        ("template.docx", template.clone()),
        ("profile.yaml", profile_yaml(&profile_of(&template))),
    ];
    for (name, bytes) in generated {
        let path = profile_dir().join(name);
        if std::env::var_os("FORMWORK_REGENERATE").is_some() {
            fs::write(&path, &bytes).expect("write generated file");
        } else {
            let committed = fs::read(&path).unwrap_or_default();
            assert!(
                committed == bytes,
                "profiles/default/{name} differs from the generator; run with FORMWORK_REGENERATE=1"
            );
        }
    }
}

/// Fails when the shipped previews, rendered from the profile of hash `recorded`, do not
/// show the built-in profile of hash `built_in`. The message names the script to run.
fn check_shipped_previews(recorded: Option<&str>, built_in: &str) -> Result<(), String> {
    if recorded == Some(built_in) {
        return Ok(());
    }
    Err(format!(
        "profiles/default/previews/ were rendered from profile hash {}, but the built-in \
         profile has hash {built_in}; run scripts/default-previews.sh",
        recorded.unwrap_or("(none)")
    ))
}

#[test]
fn the_staleness_check_fails_on_another_hash() {
    assert_eq!(check_shipped_previews(Some("abc"), "abc"), Ok(()));
    for recorded in [Some("abd"), None] {
        let error = check_shipped_previews(recorded, "abc").unwrap_err();
        assert!(error.contains("scripts/default-previews.sh"), "{error}");
    }
}

/// The shipped previews show the committed profile, and every image in their folder is
/// built into Formwork.
#[test]
fn the_shipped_previews_match_the_built_in_profile() {
    let built_in = ProfileStore::new(profile_dir().join("none"))
        .load("default")
        .expect("built-in default");
    assert!(built_in.warnings.is_empty(), "{:?}", built_in.warnings);
    let previews = &built_in.previews["en"];
    let hash = built_in.word_hash().expect("hash");
    if let Err(error) = check_shipped_previews(previews.record.hash.as_deref(), &hash) {
        panic!("{error}");
    }
    let folder = profile_dir().join("previews/en");
    let images = fs::read_dir(&folder)
        .expect("previews folder")
        .filter(|entry| {
            let path = entry.as_ref().expect("entry").path();
            path.extension().is_some_and(|extension| extension == "png")
        })
        .count();
    assert_eq!(
        images,
        previews.images.len(),
        "{} holds {images} images, Formwork embeds {}: update DEFAULT_PREVIEW_IMAGES in \
         crates/core/src/family.rs",
        folder.display(),
        previews.images.len()
    );
}

#[test]
fn inspect_proposes_the_committed_mapping() {
    let committed = ProfileStore::new(profile_dir().join("none"))
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    let proposed = inspect(committed.word_template().unwrap()).expect("inspect");
    assert!(proposed.warnings.is_empty(), "{:?}", proposed.warnings);
    let proposed = proposed.value;
    let profile = committed.profile;
    assert_eq!(proposed.body, profile.body);
    assert_eq!(profile.body.start, BodyStart::Marker);
    assert_eq!(proposed.version_table, profile.version_table);
    let table = profile.version_table.as_ref().expect("version table");
    assert_eq!(table.header, ["Version", "Date", "Author", "Changes"]);
    assert_eq!(
        table.columns,
        [
            HistoryColumn::Version,
            HistoryColumn::Date,
            HistoryColumn::Author,
            HistoryColumn::Changes
        ]
    );
    let targets = |profile: &Profile| -> Vec<(String, Option<Target>)> {
        profile
            .fields
            .iter()
            .map(|(key, field)| (key.clone(), field.target.clone()))
            .collect()
    };
    assert_eq!(targets(&proposed), targets(&profile));
    let keys: Vec<_> = profile.fields.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["title", "subtitle", "author", "date", "version", "status"]
    );
    assert_eq!(
        profile.fields["title"].target,
        Some(Target::ContentControl("title".into()))
    );
    let required: Vec<_> = profile
        .fields
        .iter()
        .filter(|(_, field)| field.required)
        .map(|(key, _)| key.as_str())
        .collect();
    assert_eq!(required, ["title"]);
}

/// The generator and the committed profile read back as one package.
#[test]
fn committed_profile_loads() {
    let yaml = fs::read(profile_dir().join("profile.yaml")).expect("profile.yaml");
    let template = fs::read(profile_dir().join("template.docx")).expect("template.docx");
    let package = package_of(&yaml, &template);
    assert!(yaml.starts_with(b"format_version: 2\n"));
    assert_eq!(package.family.id, "default");
    assert_eq!(package.family.name, "Default");
    assert_eq!(package.family.variants.keys().collect::<Vec<_>>(), ["en"]);
}

/// Every part is well-formed XML, every relationship target exists, and every part
/// has a content type.
#[test]
fn the_template_is_a_valid_package() {
    let mut archive = zip::ZipArchive::new(Cursor::new(template())).expect("zip");
    let mut parts = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).expect("entry");
        let mut text = String::new();
        file.read_to_string(&mut text).expect("UTF-8 part");
        parts.push((String::from_utf8_lossy(file.name_raw()).into_owned(), text));
    }
    let names: BTreeSet<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
    let mut problems = Vec::new();
    let mut overrides = BTreeSet::new();
    for (name, text) in &parts {
        let mut reader = Reader::from_str(text);
        loop {
            match reader.read_event() {
                Ok(Event::Eof) => break,
                Err(error) => {
                    problems.push(format!("{name}: {error}"));
                    break;
                }
                Ok(Event::Empty(e) | Event::Start(e)) => {
                    let attr = |key: &str| {
                        e.attributes()
                            .flatten()
                            .find(|a| a.key.as_ref() == key)
                            .map(|a| a.value.into_owned())
                    };
                    if e.local_name().as_ref() == "Override" {
                        overrides.extend(attr("PartName"));
                    }
                    if e.local_name().as_ref() == "Relationship" {
                        let target = attr("Target").unwrap_or_default();
                        let base = name
                            .strip_suffix(".rels")
                            .map(|source| source.replace("_rels/", ""))
                            .unwrap_or_default();
                        let dir = base.rsplit_once('/').map_or("", |(dir, _)| dir);
                        let path = if dir.is_empty() {
                            target.clone()
                        } else {
                            format!("{dir}/{target}")
                        };
                        if !names.contains(path.as_str()) {
                            problems.push(format!("{name}: target {path} is missing"));
                        }
                    }
                }
                Ok(_) => {}
            }
        }
    }
    for (name, _) in parts.iter().filter(|(name, _)| !name.ends_with(".rels")) {
        let path = format!("/{name}");
        if name != "[Content_Types].xml" && !overrides.contains(&path) {
            problems.push(format!("{name}: no content type override"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The store serves the built-in default, which converts the whole fixture corpus without
/// adding a style or numbering (TPL-15), and keeps the model in a round trip.
#[test]
fn fixtures_convert_with_the_default_profile() {
    let mut package = ProfileStore::new(profile_dir().join("none"))
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    // A leading `# Title` would move to the front matter title (HDG-05): keep bodies whole.
    package.profile.options.first_h1 = Some(FirstH1::Keep);
    check_fixtures(|fixture| {
        if fixture.category == "fmt" {
            return Ok(());
        }
        let source = fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
        let docx = markdown_to_docx(&source, &fixture.dir, &package, &[], true, None, &Sketch)
            .map_err(|e| format!("MD → DOCX failed: {e}"))?;
        if let Some(warning) = docx.warnings.iter().find(|w| w.id == "TPL-15") {
            return Err(warning.message.clone());
        }
        if LOSSY.iter().any(|name| fixture.name.starts_with(name)) {
            return Ok(());
        }
        let back = formwork_docx::docx_to_markdown(
            &docx.value,
            &package.profile,
            &fixture.dir.join("back.md"),
        )
        .map_err(|e| format!("DOCX → MD failed: {e}"))?;
        let (before, after) = (
            parse_markdown(&source).value,
            parse_markdown(&back.value.markdown).value,
        );
        if before == after {
            Ok(())
        } else {
            Err(format!("model changed\nback:\n{}", back.value.markdown))
        }
    });
}

/// A table converted with the built-in profile has a header row set apart: its style makes
/// the first row bold, shaded and ruled, and the table turns that row on.
#[test]
fn a_table_header_row_stands_apart() {
    let package = ProfileStore::new(profile_dir().join("none"))
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    let markdown = "| Name | Value |\n|---|---|\n| a | 1 |\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD to DOCX");
    let mut archive = zip::ZipArchive::new(Cursor::new(docx.value)).expect("zip");
    let mut part = |name: &str| {
        let mut text = String::new();
        archive
            .by_name(name)
            .expect(name)
            .read_to_string(&mut text)
            .expect("UTF-8 part");
        text
    };
    let document = part("word/document.xml");
    let body_table = &document[document.rfind("<w:tbl>").expect("body table")..];
    assert!(body_table.starts_with(r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/>"#));
    assert!(body_table.contains(r#"w:firstRow="1""#));
    let styles = part("word/styles.xml");
    let start = styles
        .find(r#"<w:style w:type="table" w:styleId="TableGrid">"#)
        .expect("table style");
    let style = &styles[start..start + styles[start..].find("</w:style>").expect("style end")];
    let header = &style[style
        .find(r#"<w:tblStylePr w:type="firstRow">"#)
        .expect("header")..];
    for property in ["<w:b/>", "<w:shd ", "<w:bottom "] {
        assert!(header.contains(property), "{property} missing: {header}");
    }
}

/// The template has a style for every TOC level, so a deeper TOC gives no TPL-15.
#[test]
fn a_toc_of_every_level_needs_no_style_from_formwork() {
    let mut package = ProfileStore::new(profile_dir().join("none"))
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    package.profile.layout.toc_levels = Some(TocLevels::try_from(MAX_TOC_LEVELS).unwrap());
    let markdown: String = (1..=6)
        .map(|level| format!("{} Level {level}\n\nText.\n\n", "#".repeat(level)))
        .collect();
    let docx = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &Sketch,
    )
    .expect("MD to DOCX");
    let ids: Vec<&str> = docx.warnings.iter().map(|w| w.id).collect();
    assert!(!ids.contains(&"TPL-15"), "{:?}", docx.warnings);
}

/// A conversion fills the cover, the header title and the table of contents.
#[test]
fn a_conversion_fills_the_template() {
    let package = ProfileStore::new(profile_dir().join("none"))
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    let values: Vec<(String, String)> = [("title", "My Title"), ("author", "Jane Doe")]
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .into();
    let docx = markdown_to_docx(
        "# Intro\n\nText.\n",
        Path::new("."),
        &package,
        &values,
        false,
        None,
        &Sketch,
    )
    .expect("MD to DOCX");
    // Only the fields without a value warn.
    assert!(
        docx.warnings.iter().all(|w| w.id == "TPL-01"),
        "{:?}",
        docx.warnings
    );
    let mut archive = zip::ZipArchive::new(Cursor::new(docx.value)).expect("zip");
    let mut part = |name: &str| {
        let mut text = String::new();
        archive
            .by_name(name)
            .expect(name)
            .read_to_string(&mut text)
            .expect("UTF-8 part");
        text
    };
    let document = part("word/document.xml");
    assert!(document.contains("My Title") && document.contains("Jane Doe"));
    assert!(!document.contains("Document title"));
    assert!(
        document.matches("Intro").count() >= 2,
        "heading and TOC entry"
    );
    assert!(part("word/header1.xml").contains("My Title"));
}

/// ENC-01: a template whose XML parts start with a byte order mark (some tools write one)
/// is inspected and filled exactly as the same template without it. 4.0.0 placed every
/// edit three bytes early in such a template: it broke the XML, or panicked inside a
/// multi-byte character.
#[test]
fn enc_01_a_template_with_byte_order_marks_converts_as_one_without() {
    let package = ProfileStore::new(profile_dir().join("none"))
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    let template = package.word_template().expect("Word template");
    let with_bom = common::edit_parts(template, |name, xml| {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            // A no-break space, as in "Version\u{a0}:", lands where a shifted edit splits it.
            format!(
                "\u{feff}{}",
                xml.replace(
                    "</w:body>",
                    "<w:p><w:r><w:t>Version\u{a0}: 1</w:t></w:r></w:p></w:body>"
                )
            )
        } else {
            xml
        }
    });
    let plain = common::edit_parts(template, |_, xml| {
        xml.replace(
            "</w:body>",
            "<w:p><w:r><w:t>Version\u{a0}: 1</w:t></w:r></w:p></w:body>",
        )
    });
    let proposed = |template: &[u8]| inspect(template).expect("inspect").value;
    assert_eq!(proposed(&with_bom), proposed(&plain));
    let convert = |template: Vec<u8>| {
        let mut package = package.clone();
        package.template = Some(template);
        let markdown = "---\ntitle: Acme report\n---\n# Scope\n\nCafé, déjà vu\u{a0}!\n";
        markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD to DOCX")
            .value
    };
    let document = |docx: Vec<u8>| {
        let mut archive = zip::ZipArchive::new(Cursor::new(docx)).expect("zip");
        let mut text = String::new();
        archive
            .by_name("word/document.xml")
            .expect("document")
            .read_to_string(&mut text)
            .expect("UTF-8 part");
        text
    };
    assert_eq!(document(convert(with_bom)), document(convert(plain)));
}
