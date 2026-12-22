//! Tests of the body writer: one per construct and per pitfall ID, plus every
//! `tests/fixtures/ftr` body written into a synthetic package.

mod container;
mod inline;
mod picture;
mod table;

use super::*;
use crate::model::{AlertKind, List};
use crate::model::{Alignment, ListItem, ListKind, Table};
use formwork_core::Profile;
use formwork_core::diagram::NoRenderer;
use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

const M: &str = crate::math::NAMESPACE;

// ---- Helpers ----

fn zip_of(parts: &[(&str, String)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A minimal synthetic DOCX: `Normal`, a French `heading 1` and an optional
/// extra style; no numbering, no footnotes; A4 page with 2.5 cm margins.
fn package_with_styles(extra_styles: &str) -> Package {
    let ct = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let bytes = zip_of(&[
        (
            "[Content_Types].xml",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{ct}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{ct}.styles+xml"/><Override PartName="/word/fontTable.xml" ContentType="{ct}.fontTable+xml"/></Types>"#
            ),
        ),
        (
            "_rels/.rels",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{rel}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
        (
            "word/_rels/document.xml.rels",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{rel}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{rel}/fontTable" Target="fontTable.xml"/></Relationships>"#
            ),
        ),
        (
            "word/document.xml",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}" xmlns:r="{rel}"><w:body><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1417" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
            ),
        ),
        (
            "word/styles.xml",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="{W}"><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/></w:style>{extra_styles}</w:styles>"#
            ),
        ),
        (
            "word/fontTable.xml",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:fonts xmlns:w="{W}"><w:font w:name="Calibri"/></w:fonts>"#
            ),
        ),
    ]);
    Package::open(&bytes).unwrap()
}

fn package() -> Package {
    package_with_styles("")
}

fn profile() -> Profile {
    serde_json::from_value(serde_json::json!({
        "id": "test",
        "name": "Test",
        "template": "test.docx",
        "body": { "start": "replace-all" }
    }))
    .unwrap()
}

/// Writes `blocks` into `package`, checks the body is well-formed and returns it.
fn write_into(
    blocks: &[Block],
    package: &mut Package,
    profile: &Profile,
    base: &Path,
) -> Output<WrittenBody> {
    let out = write_body(blocks, package, profile, base, None, &NoRenderer, "en").unwrap();
    well_formed(&format!(
        r#"<w:body xmlns:w="{W}" xmlns:w14="{W14}" xmlns:m="{M}">{}</w:body>"#,
        out.value.xml
    ));
    out
}

/// Writes `blocks` into a fresh synthetic package.
fn write(blocks: &[Block]) -> (Output<WrittenBody>, Package) {
    let mut package = package();
    let out = write_into(blocks, &mut package, &profile(), Path::new("."));
    (out, package)
}

fn xml_of(blocks: &[Block]) -> String {
    write(blocks).0.value.xml
}

fn ids(out: &Output<WrittenBody>) -> Vec<&'static str> {
    out.warnings.iter().map(|w| w.id).collect()
}

fn part(package: &Package, name: &str) -> String {
    let xml = package
        .part_str(name)
        .unwrap_or_else(|| panic!("missing {name}"));
    well_formed(xml);
    xml.to_owned()
}

/// Panics unless `xml` is well-formed with every prefix bound to a namespace.
fn well_formed(xml: &str) {
    let mut reader = NsReader::from_str(xml);
    let mut depth = 0usize;
    loop {
        let event = reader
            .read_event()
            .unwrap_or_else(|e| panic!("malformed XML: {e}\n{xml}"));
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let (ns, _) = reader.resolver().resolve_element(e.name());
                assert!(
                    !matches!(ns, ResolveResult::Unknown(_)),
                    "unbound element prefix in {xml}"
                );
                for attr in e.attributes() {
                    let attr = attr.unwrap();
                    if attr.key.as_ref().starts_with("xmlns") {
                        continue;
                    }
                    let (ns, _) = reader.resolver().resolve_attribute(attr.key);
                    assert!(
                        !matches!(ns, ResolveResult::Unknown(_)),
                        "unbound attribute prefix in {xml}"
                    );
                }
                if matches!(event, Event::Start(_)) {
                    depth += 1;
                }
            }
            Event::End(_) => depth -= 1,
            Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(depth, 0, "unclosed elements in {xml}");
}

fn text(s: &str) -> Inline {
    Inline::Text(s.into())
}

fn para(content: Vec<Inline>) -> Block {
    Block::Paragraph(content)
}

fn heading(level: u8, s: &str) -> Block {
    Block::Heading {
        level,
        content: vec![text(s)],
    }
}

fn item(blocks: Vec<Block>) -> ListItem {
    ListItem {
        task: None,
        content: blocks,
    }
}

fn list(kind: ListKind, items: Vec<ListItem>) -> Block {
    Block::List(List { kind, items })
}

fn code(language: Option<&str>, code: &str) -> Block {
    Block::CodeBlock {
        language: language.map(Into::into),
        code: code.into(),
    }
}

fn image(src: &str) -> Block {
    para(vec![Inline::Image {
        src: src.into(),
        alt: "Alt".into(),
        title: None,
    }])
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    ::image::RgbImage::new(width, height)
        .write_to(&mut Cursor::new(&mut bytes), ::image::ImageFormat::Png)
        .unwrap();
    bytes
}

fn encoded(format: ::image::ImageFormat, width: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    ::image::DynamicImage::new_rgba8(width, 3)
        .write_to(&mut Cursor::new(&mut bytes), format)
        .unwrap();
    bytes
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

// ---- Constructs ----

#[test]
fn paragraph_uses_the_body_style() {
    let xml = xml_of(&[para(vec![text("Hello")])]);
    assert_eq!(
        xml,
        r#"<w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:t xml:space="preserve">Hello</w:t></w:r></w:p>"#
    );
}

#[test]
fn hdg_01_headings_use_the_heading_styles() {
    let blocks: Vec<Block> = (1..=6)
        .map(|level| heading(level, &format!("H{level}")))
        .collect();
    let (out, package) = write(&blocks);
    let xml = &out.value.xml;
    // Heading 1 exists in the template under a localized id; the others are added.
    assert!(xml.contains(r#"<w:pStyle w:val="Titre1"/>"#));
    for level in 2..=6 {
        assert!(xml.contains(&format!(r#"<w:pStyle w:val="Heading{level}"/>"#)));
    }
    let styles = part(&package, "word/styles.xml");
    assert!(styles.contains(r#"<w:outlineLvl w:val="5"/>"#));
    assert_eq!(out.value.headings.len(), 6);
    assert_eq!(out.value.headings[5].level, 6);
}

/// The test profile with the `layout` record `layout`.
fn profile_with_layout(layout: serde_json::Value) -> Profile {
    Profile {
        layout: serde_json::from_value(layout).unwrap(),
        ..profile()
    }
}

/// The body `blocks` make with the `layout` record.
fn xml_with_layout(blocks: &[Block], layout: serde_json::Value) -> String {
    let mut package = package();
    let profile = profile_with_layout(layout);
    write_into(blocks, &mut package, &profile, Path::new("."))
        .value
        .xml
}

#[test]
fn lay_toc_levels_set_the_body_toc_depth() {
    let blocks = [
        Block::Toc,
        heading(1, "Intro"),
        heading(2, "Scope"),
        heading(4, "Deep"),
        heading(5, "Deeper"),
    ];
    let xml = xml_with_layout(&blocks, serde_json::json!({ "toc_levels": 4 }));
    assert!(xml.contains(r#" TOC \o &quot;1-4&quot; \h \z \u "#));
    assert!(xml.contains(r#"w:anchor="deep""#));
    assert!(!xml.contains(r#"w:anchor="deeper""#));
    let xml = xml_with_layout(&blocks, serde_json::json!({ "toc_levels": 1 }));
    assert!(xml.contains(r#" TOC \o &quot;1-1&quot; \h \z \u "#));
    assert!(!xml.contains(r#"w:anchor="scope""#));
}

#[test]
fn htm_01_html_that_is_not_one_table_stays_text() {
    let (out, _) = write(&[Block::Html(
        "<table><tr><td>a</td></tr></table><p>b</p>".into(),
    )]);
    assert_eq!(ids(&out), ["HTM-01"]);
    assert!(!out.value.xml.contains("<w:tbl>"));
}

/// The paragraphs of a body, each without its closing tag.
fn paragraphs(xml: &str) -> Vec<&str> {
    xml.split_terminator("</w:p>").collect()
}

#[test]
fn brk_01_thematic_break_is_a_bordered_paragraph() {
    let (out, package) = write(&[Block::ThematicBreak]);
    assert_eq!(
        out.value.xml,
        r#"<w:p><w:pPr><w:pStyle w:val="HorizontalRule"/></w:pPr></w:p>"#
    );
    let styles = part(&package, "word/styles.xml");
    assert!(styles.contains(r#"<w:name w:val="Horizontal Rule"/>"#));
    assert!(styles.contains(r#"<w:pBdr><w:bottom w:val="single""#));
}

#[test]
fn brk_01_a_hidden_thematic_break_vanishes() {
    let mut profile = profile();
    profile.options.thematic_break = Some(ThematicBreak::Hidden);
    let mut package = package();
    let out = write_into(
        &[Block::ThematicBreak],
        &mut package,
        &profile,
        Path::new("."),
    );
    assert_eq!(
        out.value.xml,
        r#"<w:p><w:pPr><w:pStyle w:val="HorizontalRule"/><w:rPr><w:vanish/></w:rPr></w:pPr></w:p>"#
    );
}

#[test]
fn brk_02_page_break() {
    assert_eq!(
        xml_of(&[Block::PageBreak]),
        r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#
    );
}

#[test]
fn enc_04_nfc_paths_find_nfd_file_names() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("e\u{301}te\u{301}.png"), png(1, 1)).unwrap();
    let out = write_into(
        &[image("\u{e9}t\u{e9}.png")],
        &mut package(),
        &profile(),
        dir.path(),
    );
    assert!(out.value.xml.contains("<w:drawing>"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn htm_01_html_blocks_keep_their_text() {
    let (out, _) = write(&[Block::Html(
        "<div>Fish &amp; <b>chips</b></div>\n<p>Two</p>".into(),
    )]);
    assert_eq!(ids(&out), ["HTM-01"]);
    assert!(
        out.value
            .xml
            .contains(r#"<w:t xml:space="preserve">Fish &amp; chips</w:t>"#)
    );
    assert_eq!(count(&out.value.xml, "<w:p>"), 2);
}

#[test]
fn fld_01_toc_field_is_prefilled_with_headings() {
    let (out, package) = write(&[
        Block::Toc,
        heading(1, "Intro"),
        heading(2, "Scope"),
        heading(4, "Deep"),
    ]);
    let xml = &out.value.xml;
    assert!(xml.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="TOC1"/><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9072"/></w:tabs></w:pPr><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o &quot;1-3&quot; \h \z \u </w:instrText>"#));
    assert!(xml.contains(r#"<w:hyperlink w:anchor="intro" w:history="1"><w:r><w:t xml:space="preserve">Intro</w:t></w:r><w:r><w:tab/></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGEREF intro \h </w:instrText>"#));
    assert!(xml.contains(r#"<w:pStyle w:val="TOC2"/>"#));
    assert!(!xml.contains(r#"w:anchor="deep""#));
    assert_eq!(count(xml, r#"w:fldCharType="begin""#), 3);
    assert_eq!(count(xml, r#"w:fldCharType="end""#), 3);
    // The same entries without the field, for a template TOC (TPL-10).
    let entries = toc_entries_xml(&package, &profile(), &out.value.headings, 9).unwrap();
    well_formed(&format!(r#"<w:body xmlns:w="{W}">{entries}</w:body>"#));
    assert_eq!(count(&entries, "<w:p>"), 3);
    assert!(!entries.contains("TOC \\o"));
    assert!(entries.contains(r#"<w:pStyle w:val="TOC1"/>"#));
}

#[test]
fn fld_01_toc_is_dirty_only_when_the_profile_asks() {
    let blocks = [Block::Toc, heading(1, "Intro")];
    let xml_with = |on: Option<bool>| {
        let mut profile = profile();
        profile.options.toc_update_on_open = on;
        write_into(&blocks, &mut package(), &profile, Path::new("."))
            .value
            .xml
    };
    assert_eq!(xml_with(None), xml_with(Some(false)));
    assert!(!xml_with(None).contains("w:dirty"));
    let xml = xml_with(Some(true));
    // Only the TOC field itself, not the PAGEREF fields of its entries.
    assert_eq!(count(&xml, r#"w:dirty="true""#), 1);
    assert!(xml.contains(r#"<w:fldChar w:dirty="true" w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC"#));
}

#[test]
fn tpl_15_missing_styles_come_from_formwork_defaults() {
    let mut profile = profile();
    profile
        .styles
        .insert(StyleRole::Table, "Corporate Table".into());
    let mut package = package();
    let out = write_into(
        &[Block::Table(Table {
            alignments: vec![Alignment::None],
            header: vec![vec![text("h")]],
            rows: vec![],
        })],
        &mut package,
        &profile,
        Path::new("."),
    );
    assert!(
        out.value
            .xml
            .contains(r#"<w:tblStyle w:val="CorporateTable"/>"#)
    );
    let styles = part(&package, "word/styles.xml");
    assert!(styles.contains(
        r#"<w:style w:type="table" w:styleId="CorporateTable"><w:name w:val="Corporate Table"/>"#
    ));
    assert!(styles.contains("<w:tblBorders>"));
    assert_eq!(ids(&out), ["TPL-15"]);
    // A second body reuses the added style instead of adding it again.
    let again = write_into(
        &[para(vec![text("x")])],
        &mut package,
        &profile,
        Path::new("."),
    );
    assert!(again.warnings.is_empty());
    assert_eq!(
        count(&part(&package, "word/styles.xml"), "Corporate Table"),
        1
    );
}

// ---- Fixtures ----

/// Every `tests/fixtures/ftr` body, written into a synthetic package and saved,
/// reopens with a well-formed main document.
#[test]
fn every_ftr_fixture_writes_a_valid_package() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ftr");
    let mut fixtures: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    fixtures.sort();
    assert!(!fixtures.is_empty());
    for dir in fixtures {
        let markdown = fs::read_to_string(dir.join("input.md")).unwrap();
        let blocks = crate::parse_markdown(&markdown).value;
        let mut package = package();
        let out = write_into(&blocks, &mut package, &profile(), &dir);
        let document = package.part_str("word/document.xml").unwrap();
        let at = document.find("<w:sectPr").unwrap();
        let filled = format!("{}{}{}", &document[..at], out.value.xml, &document[at..]);
        package.set_part("word/document.xml", filled.into_bytes());
        let saved = Package::open(&package.save().unwrap()).unwrap();
        let names: Vec<String> = saved.part_names().map(str::to_owned).collect();
        for name in names
            .iter()
            .filter(|n| n.ends_with(".xml") || n.ends_with(".rels"))
        {
            let xml = saved
                .part_str(name)
                .unwrap_or_else(|| panic!("{}: {name} is not UTF-8", dir.display()));
            well_formed(xml);
        }
        assert!(
            saved
                .part_str("word/document.xml")
                .unwrap()
                .contains(&out.value.xml),
            "{}",
            dir.display()
        );
    }
}

// ---- Nesting (WP-94b) ----

/// Writes the blocks `markdown` reads as into a fresh synthetic package.
fn write_markdown(markdown: &str) -> (Output<WrittenBody>, Package) {
    write(&crate::parse_markdown(markdown).value)
}

#[test]
fn fld_01_a_heading_in_a_footnote_is_no_toc_entry() {
    let (out, package) =
        write_markdown("<!-- toc -->\n\n# One[^1]\n\n# Two\n\n[^1]: Note.\n\n    # Inner\n");
    let entries: Vec<&str> = out
        .value
        .headings
        .iter()
        .map(|h| h.bookmark.as_str())
        .collect();
    assert_eq!(entries, ["one", "two"]);
    assert_eq!(count(&out.value.xml, "PAGEREF"), 2);
    let slugs: Vec<&str> = out
        .value
        .bookmarks
        .iter()
        .map(|b| b.slug.as_str())
        .collect();
    assert_eq!(slugs, ["one", "two"]);
    let footnotes = part(&package, "word/footnotes.xml");
    assert!(
        footnotes.contains(r#"<w:pStyle w:val="Titre1"/>"#),
        "{footnotes}"
    );
    assert!(!footnotes.contains("<w:bookmarkStart"), "{footnotes}");
    assert!(!out.value.xml.contains("Inner"));
}
