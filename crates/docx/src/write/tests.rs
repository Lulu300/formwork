//! Tests of the body writer: one per construct and per pitfall ID, plus every
//! `tests/fixtures/ftr` body written into a synthetic package.

use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;

use formwork_core::Profile;
use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

use super::*;
use crate::model::{AlertKind, List};
use crate::model::{Alignment, ListItem, ListKind, Table};
use formwork_core::diagram::NoRenderer;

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

#[test]
fn data_uri_images_are_embedded() {
    use base64::Engine;
    let uri = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png(2, 2))
    );
    let (out, _) = write(&[image(&uri)]);
    assert!(out.value.xml.contains("<w:drawing>"));
    assert_eq!(out.value.images.len(), 1);
}

#[test]
fn missing_image_keeps_its_alt_text() {
    let (out, _) = write(&[image("nowhere/missing.png")]);
    assert!(out.value.xml.contains(">Alt</w:t>"));
    assert_eq!(ids(&out), ["IMG-01"]);
    assert!(out.value.images.is_empty());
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

#[test]
fn htm_01_html_that_is_not_one_table_stays_text() {
    let (out, _) = write(&[Block::Html(
        "<table><tr><td>a</td></tr></table><p>b</p>".into(),
    )]);
    assert_eq!(ids(&out), ["HTM-01"]);
    assert!(!out.value.xml.contains("<w:tbl>"));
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

/// The paragraphs of a body, each without its closing tag.
fn paragraphs(xml: &str) -> Vec<&str> {
    xml.split_terminator("</w:p>").collect()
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
fn img_01_paths_are_decoded_and_normalized() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("my images")).unwrap();
    fs::write(dir.path().join("my images/a b.png"), png(3, 2)).unwrap();
    let mut package = package();
    let out = write_into(
        &[image(r"my%20images\a b.png")],
        &mut package,
        &profile(),
        dir.path(),
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(out.value.images[0].path, r"my%20images\a b.png");
    assert!(out.value.xml.contains("<w:drawing>"));
}

#[test]
fn img_02_images_keep_native_size_capped_to_text_width() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("small.png"), png(10, 20)).unwrap();
    fs::write(dir.path().join("wide.png"), png(2000, 100)).unwrap();
    let out = write_into(
        &[image("small.png"), image("wide.png")],
        &mut package(),
        &profile(),
        dir.path(),
    );
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<wp:extent cx="95250" cy="190500"/>"#));
    // Text width 9072 twips = 5 760 720 EMU; height scaled by the same ratio.
    assert!(xml.contains(r#"<wp:extent cx="5760720" cy="288036"/>"#));
}

/// The body of `blocks` written with the `layout` record, pictures read from `dir`.
fn pictures_with_layout(
    blocks: &[Block],
    layout: serde_json::Value,
    styles: &str,
    dir: &Path,
) -> String {
    let profile = profile_with_layout(layout);
    write_into(blocks, &mut package_with_styles(styles), &profile, dir)
        .value
        .xml
}

#[test]
fn lay_13_max_width_caps_pictures_at_a_share_of_the_text_width() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("small.png"), png(10, 20)).unwrap();
    fs::write(dir.path().join("wide.png"), png(2000, 100)).unwrap();
    let blocks = [image("small.png"), image("wide.png")];
    let layout = serde_json::json!({ "images": { "max_width": 50 } });
    let xml = pictures_with_layout(&blocks, layout, "", dir.path());
    // A narrower picture keeps its size; the wide one gets half of 5 760 720 EMU, with
    // its proportions.
    assert!(xml.contains(r#"<wp:extent cx="95250" cy="190500"/>"#));
    assert!(xml.contains(r#"<wp:extent cx="2880360" cy="144018"/>"#));
    // An inline picture in a text paragraph is capped too.
    let inline = para(vec![
        text("See "),
        Inline::Image {
            src: "wide.png".into(),
            alt: "Alt".into(),
            title: None,
        },
    ]);
    let layout = serde_json::json!({ "images": { "max_width": 50 } });
    let xml = pictures_with_layout(&[inline], layout, "", dir.path());
    assert!(xml.contains(r#"<wp:extent cx="2880360" cy="144018"/>"#));
    // 100 % is the IMG-02 cap, and a profile without the key writes the same.
    let full = serde_json::json!({ "images": { "max_width": 100 } });
    let plain = serde_json::json!({});
    assert_eq!(
        pictures_with_layout(&blocks, full, "", dir.path()),
        pictures_with_layout(&blocks, plain, "", dir.path())
    );
}

#[test]
fn lay_14_picture_paragraphs_take_the_alignment_unless_their_style_gives_it() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(10, 20)).unwrap();
    let align = |value: &str| serde_json::json!({ "images": { "align": value } });
    let centred = |blocks: &[Block], value: &str, styles: &str| {
        pictures_with_layout(blocks, align(value), styles, dir.path())
    };
    let xml = centred(&[image("a.png")], "center", "");
    assert!(xml.contains(r#"<w:pPr><w:pStyle w:val="Normal"/><w:jc w:val="center"/></w:pPr>"#));
    // A picture among text, or one that could not be read, keeps its paragraph as it was.
    let among = para(vec![
        text("See "),
        Inline::Image {
            src: "a.png".into(),
            alt: "Alt".into(),
            title: None,
        },
    ]);
    assert!(!centred(&[among, image("missing.png")], "center", "").contains("<w:jc "));
    // In a table cell the column alignment stays (TBL-05).
    let picture = vec![Inline::Image {
        src: "a.png".into(),
        alt: "Alt".into(),
        title: None,
    }];
    let cell = Block::Table(Table {
        alignments: vec![Alignment::Left],
        header: vec![vec![text("h")]],
        rows: vec![vec![picture]],
    });
    let xml = centred(&[cell], "center", "");
    assert_eq!(count(&xml, r#"<w:jc w:val="left"/>"#), 2);
    assert!(!xml.contains(r#"w:val="center""#));
    // A style that already gives the alignment writes nothing (LAY-05); another one does.
    let quote = || vec![Block::Quote(vec![image("a.png")])];
    let styled = r#"<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:pPr><w:jc w:val="center"/></w:pPr></w:style>"#;
    assert!(!centred(&quote(), "center", styled).contains("<w:jc "));
    assert!(centred(&quote(), "right", styled).contains(r#"<w:jc w:val="right"/>"#));
    // `left` is the default of a style without `w:jc`.
    assert!(!centred(&[image("a.png")], "left", "").contains("<w:jc "));
}

#[test]
fn img_04_svg_gets_a_png_fallback_and_others_become_png() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("logo.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("photo.webp"),
        encoded(::image::ImageFormat::WebP, 4),
    )
    .unwrap();
    fs::write(
        dir.path().join("scan.tiff"),
        encoded(::image::ImageFormat::Tiff, 5),
    )
    .unwrap();
    fs::write(dir.path().join("old.pnm"), "P6\n1 1\n255\n\0\0\0").unwrap();
    let mut package = package();
    let out = write_into(
        &[
            image("logo.svg"),
            image("photo.webp"),
            image("scan.tiff"),
            image("old.pnm"),
        ],
        &mut package,
        &profile(),
        dir.path(),
    );
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rId4"/>"#));
    assert!(xml.contains(r#"<wp:extent cx="381000" cy="190500"/>"#));
    let media: Vec<&str> = package
        .part_names()
        .filter(|n| n.starts_with("word/media/"))
        .collect();
    assert_eq!(media.iter().filter(|n| n.ends_with(".png")).count(), 3);
    assert_eq!(media.iter().filter(|n| n.ends_with(".svg")).count(), 1);
    for name in &media {
        let data = package.part(name).unwrap();
        if name.ends_with(".png") {
            assert_eq!(
                ::image::guess_format(data).unwrap(),
                ::image::ImageFormat::Png
            );
        }
    }
    let content_types = part(&package, "[Content_Types].xml");
    assert!(content_types.contains(r#"ContentType="image/svg+xml""#));
    assert_eq!(ids(&out), ["IMG-04"]);
    assert!(xml.ends_with(r#"<w:t xml:space="preserve">Alt</w:t></w:r></w:p>"#));
    assert_eq!(out.value.images.len(), 3);
}

#[test]
fn img_05_alt_text_and_title_go_into_doc_pr() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(1, 1)).unwrap();
    let out = write_into(
        &[para(vec![Inline::Image {
            src: "a.png".into(),
            alt: "A \"red\" square".into(),
            title: Some("Title & more".into()),
        }])],
        &mut package(),
        &profile(),
        dir.path(),
    );
    assert!(out.value.xml.contains(
        r#"<wp:docPr id="1" name="Picture 1" descr="A &quot;red&quot; square" title="Title &amp; more"/>"#
    ));
    assert_eq!(out.value.images[0].alt, "A \"red\" square");
}

#[test]
fn img_07_an_image_used_twice_is_embedded_once() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(1, 1)).unwrap();
    fs::write(dir.path().join("copy.png"), png(1, 1)).unwrap();
    let mut package = package();
    let out = write_into(
        &[image("a.png"), image("copy.png")],
        &mut package,
        &profile(),
        dir.path(),
    );
    assert_eq!(
        package
            .part_names()
            .filter(|n| n.starts_with("word/media/"))
            .count(),
        1
    );
    assert_eq!(out.value.images.len(), 1);
    assert_eq!(out.value.images[0].path, "a.png");
    assert_eq!(count(&out.value.xml, r#"r:embed="rId3""#), 2);
    assert!(out.value.xml.contains(r#"<wp:docPr id="2""#));
    let rels = part(&package, "word/_rels/document.xml.rels");
    assert_eq!(count(&rels, "/image\""), 1);
}

#[test]
fn img_07_an_image_in_body_and_footnote_shares_one_media_part() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(1, 1)).unwrap();
    let picture = Inline::Image {
        src: "a.png".into(),
        alt: "Alt".into(),
        title: None,
    };
    let mut package = package();
    let out = write_into(
        &[para(vec![
            picture.clone(),
            Inline::Footnote(vec![para(vec![picture])]),
        ])],
        &mut package,
        &profile(),
        dir.path(),
    );
    let media: Vec<&str> = package
        .part_names()
        .filter(|n| n.starts_with("word/media/"))
        .collect();
    assert_eq!(media.len(), 1);
    let file = media[0].trim_start_matches("word/");
    let body_rels = part(&package, "word/_rels/document.xml.rels");
    let footnote_rels = part(&package, "word/_rels/footnotes.xml.rels");
    assert!(body_rels.contains(&format!(r#"Target="{file}""#)));
    assert!(footnote_rels.contains(&format!(r#"Target="{file}""#)));
    assert!(part(&package, "word/footnotes.xml").contains("<w:drawing>"));
    assert_eq!(out.value.images.len(), 1);
    assert_eq!(count(&part(&package, "[Content_Types].xml"), file), 1);
}

#[test]
fn img_08_remote_images_are_not_fetched() {
    let (out, _) = write(&[image("https://example.com/a.png")]);
    assert_eq!(ids(&out), ["IMG-08"]);
    assert!(out.value.xml.contains(">Alt</w:t>"));
    assert!(!out.value.xml.contains("<w:drawing>"));
}

#[test]
fn img_10_path_case_is_resolved_without_case() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("Img")).unwrap();
    fs::write(dir.path().join("Img/Logo.png"), png(1, 1)).unwrap();
    let out = write_into(
        &[image("img/logo.png")],
        &mut package(),
        &profile(),
        dir.path(),
    );
    assert!(out.value.xml.contains("<w:drawing>"));
    assert_eq!(ids(&out), ["IMG-10"]);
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

#[test]
fn img_07_a_repeated_picture_is_read_and_embedded_once() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(4, 2)).unwrap();
    let blocks = [
        image("a.png"),
        image("a.png"),
        image("missing.png"),
        image("missing.png"),
    ];
    let mut package = package();
    let out = write_into(&blocks, &mut package, &profile(), dir.path());
    assert_eq!(count(&out.value.xml, "<w:drawing>"), 2);
    assert_eq!(out.value.images.len(), 1);
    // A picture that cannot be read warns at each use, as `check` reports each.
    assert_eq!(ids(&out), ["IMG-01", "IMG-01"]);
    let media = package
        .part_names()
        .filter(|n| n.starts_with("word/media/"))
        .count();
    assert_eq!(media, 1);
}

/// A picture paragraph of `src` with the title `title`.
fn titled(src: &str, title: &str) -> Block {
    para(vec![Inline::Image {
        src: src.into(),
        alt: "Alt".into(),
        title: Some(title.into()),
    }])
}

/// The body `blocks` make with captions on, in a variant of the language `lang` with its
/// default typography, the extra styles `styles` and the other picture rules `images`.
fn captioned(
    blocks: &[Block],
    lang: &str,
    styles: &str,
    images: serde_json::Value,
    dir: &Path,
) -> Output<WrittenBody> {
    let mut images = images;
    images["captions"] = true.into();
    let profile = profile_with_layout(serde_json::json!({ "images": images }));
    let rules = formwork_core::typography::TypographyRules::defaults(lang);
    let typographer = Typographer::new(rules, lang).value;
    let mut package = package_with_styles(styles);
    write_body(
        blocks,
        &mut package,
        &profile,
        dir,
        Some(&typographer),
        &NoRenderer,
        lang,
    )
    .unwrap()
}

#[test]
fn lay_19_a_titled_picture_gets_a_numbered_caption_in_a_hidden_bookmark() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(10, 20)).unwrap();
    let among = para(vec![
        text("See "),
        Inline::Image {
            src: "a.png".into(),
            alt: "Alt".into(),
            title: Some("Among text".into()),
        },
    ]);
    let blocks = [
        titled("a.png", "First"),
        image("a.png"),
        among,
        titled("a.png", "It's second"),
    ];
    let out = captioned(&blocks, "en", "", serde_json::json!({}), dir.path());
    let xml = &out.value.xml;
    // The caption style comes from the Formwork defaults when the template lacks it.
    assert_eq!(ids(&out), ["TPL-15"]);
    let (open, close) = field_runs("SEQ Figure \\* ARABIC", "");
    let id = |n: &str| {
        let at = xml
            .find(&format!(r#"" w:name="_FormworkCaption{n}"/>"#))
            .unwrap();
        let start = xml[..at].rfind('"').unwrap() + 1;
        xml[start..at].to_owned()
    };
    let first = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Caption"/></w:pPr><w:bookmarkStart w:id="{}" w:name="_FormworkCaption1"/><w:r><w:t xml:space="preserve">Figure </w:t></w:r>{open}<w:r><w:t xml:space="preserve">1</w:t></w:r>{close}<w:r><w:t xml:space="preserve">: First</w:t></w:r><w:bookmarkEnd w:id="{}"/></w:p>"#,
        id("1"),
        id("1")
    );
    assert!(xml.contains(&first), "{xml}");
    // Pictures without a title or among text get none and are not counted; the title is
    // typeset (TYP-01).
    assert!(xml.contains(r#"<w:t xml:space="preserve">: It’s second</w:t>"#));
    assert!(xml.contains("_FormworkCaption2") && !xml.contains("_FormworkCaption3"));
    // Each captioned picture keeps with its caption.
    assert_eq!(count(xml, "<w:keepNext/>"), 2);
    // A template's own caption style is used as it is.
    let style =
        r#"<w:style w:type="paragraph" w:styleId="Legende"><w:name w:val="Caption"/></w:style>"#;
    let own = captioned(&blocks, "en", style, serde_json::json!({}), dir.path());
    assert!(ids(&own).is_empty());
    assert_eq!(count(&own.value.xml, r#"<w:pStyle w:val="Legende"/>"#), 2);
    // Without the rule, or with it off, nothing changes.
    let plain = pictures_with_layout(&blocks, serde_json::json!({}), "", dir.path());
    let off = serde_json::json!({ "images": { "captions": false } });
    assert_eq!(pictures_with_layout(&blocks, off, "", dir.path()), plain);
    assert!(!plain.contains("_FormworkCaption") && !plain.contains("<w:keepNext/>"));
}

#[test]
fn lay_19_the_label_follows_the_language_and_the_caption_the_alignment() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(10, 20)).unwrap();
    let blocks = [titled("a.png", "Titre"), titled("a.png", "Autre")];
    let caption = |lang: &str| captioned(&blocks, lang, "", serde_json::json!({}), dir.path());
    // French typography puts a no-break space before the colon (TYP-01).
    let fr = caption("fr-CA");
    assert!(fr.value.xml.contains(">Figure </w:t>"));
    assert!(
        fr.value
            .xml
            .contains("> SEQ Figure \\* ARABIC </w:instrText>")
    );
    assert!(fr.value.xml.contains(">\u{a0}: Titre</w:t>"));
    for (lang, label) in [("de", "Abbildung"), ("pt-BR", "Figura"), ("nl", "Figuur")] {
        let xml = caption(lang).value.xml;
        assert!(xml.contains(&format!(" SEQ {label} \\* ARABIC ")), "{lang}");
        assert!(xml.contains(&format!(">{label} </w:t>")), "{lang}");
    }
    // Another language gets `Figure` and one warning per document.
    let other = caption("ja");
    assert_eq!(ids(&other), ["LAY-19", "TPL-15"]);
    assert!(other.value.xml.contains(" SEQ Figure \\* ARABIC "));
    // The caption takes `images.align`, as the picture does.
    let align = serde_json::json!({ "align": "center" });
    let centred = captioned(&blocks, "en", "", align, dir.path()).value.xml;
    assert!(centred.contains(r#"<w:pStyle w:val="Caption"/><w:jc w:val="center"/>"#));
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
