//! Reader tests on synthetic packages. Each test is named after the pitfall it covers.

use std::io::{Cursor, Write};
use std::path::Path;

use formwork_core::metadata::{Bookmark, Equation, ImageEntry};
use formwork_core::profile::{Body, BodyStart, Options};
use formwork_core::{EmbeddedMetadata, Error, Output, Profile};

use super::{ImagePlacer, read_body_at};
use crate::emit_markdown;
use crate::model::{Alignment, Block, Inline, ListKind};
use crate::package::Package;
use formwork_core::diagram::NoRenderer;

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PNG: &[u8] = b"\x89PNG-one";
const PNG_TEMPLATE: &[u8] = b"\x89PNG-template-logo";

fn style(id: &str, name: &str, extra: &str) -> String {
    format!(r#"<w:style w:styleId="{id}"><w:name w:val="{name}"/>{extra}</w:style>"#)
}

fn numbering_style(num: u32) -> String {
    format!(r#"<w:pPr><w:numPr><w:numId w:val="{num}"/></w:numPr></w:pPr>"#)
}

fn styles_part() -> String {
    let styles = [
        style("Normal", "Normal", ""),
        style("Titre1", "heading 1", ""),
        style("Titre2", "heading 2", ""),
        style("Heading7", "heading 7", ""),
        style("CodeBlock", "Code Block", ""),
        style("CodeChar", "Code Char", ""),
        style("ListBullet", "List Bullet", &numbering_style(1)),
        style("ListNumber", "List Number", &numbering_style(2)),
        style("Quote", "Quote", ""),
        style("CalloutNote", "Callout Note", ""),
        style("Rule", "Horizontal Rule", ""),
        style(
            "Hyperlink",
            "Hyperlink",
            "<w:rPr><w:u w:val=\"single\"/></w:rPr>",
        ),
        style("NormalWeb", "Normal (Web)", ""),
        style("Strong", "Strong", "<w:rPr><w:b/></w:rPr>"),
    ];
    format!("<w:styles {NS}>{}</w:styles>", styles.concat())
}

fn numbering_part() -> String {
    let level = |format: &str, n: u32| {
        format!(r#"<w:lvl w:ilvl="{n}"><w:start w:val="1"/><w:numFmt w:val="{format}"/></w:lvl>"#)
    };
    let abstract_num = |id: u32, format: &str| {
        format!(
            r#"<w:abstractNum w:abstractNumId="{id}">{}{}</w:abstractNum>"#,
            level(format, 0),
            level(format, 1)
        )
    };
    format!(
        r#"<w:numbering {NS}>{}{}<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="1"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="3"/></w:lvlOverride></w:num><w:num w:numId="4"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#,
        abstract_num(0, "bullet"),
        abstract_num(1, "decimal"),
    )
}

fn zip_of(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn rel(id: &str, ty: &str, target: &str, external: bool) -> String {
    let mode = if external {
        r#" TargetMode="External""#
    } else {
        ""
    };
    format!(r#"<Relationship Id="{id}" Type="{REL}/{ty}" Target="{target}"{mode}/>"#)
}

/// A package with styles, numbering, one footnote, a link, and two images.
fn package() -> Package {
    package_without(&[])
}

/// The same package without some parts; relationships to them stay, dangling.
fn package_without(missing: &[&str]) -> Package {
    let rels = [
        rel("rId1", "styles", "styles.xml", false),
        rel("rId2", "numbering", "numbering.xml", false),
        rel("rId3", "footnotes", "footnotes.xml", false),
        rel("rId4", "hyperlink", "https://example.org/a b", true),
        rel("rId5", "image", "media/image1.png", false),
        rel("rId6", "image", "media/logo.png", false),
    ]
    .concat();
    let footnotes = format!(
        r#"<w:footnotes {NS}><w:footnote w:id="0"/><w:footnote w:id="1"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> The note.</w:t></w:r></w:p></w:footnote><w:footnote w:id="2"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> With </w:t></w:r><m:oMath><m:r><m:t>x=1</m:t></m:r></m:oMath></w:p></w:footnote></w:footnotes>"#
    );
    let parts: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", b"<Types/>".to_vec()),
        (
            "_rels/.rels",
            format!(
                r#"<Relationships>{}</Relationships>"#,
                rel("rId1", "officeDocument", "word/document.xml", false)
            )
            .into_bytes(),
        ),
        (
            "word/document.xml",
            format!("<w:document {NS}><w:body/></w:document>").into_bytes(),
        ),
        (
            "word/_rels/document.xml.rels",
            format!("<Relationships>{rels}</Relationships>").into_bytes(),
        ),
        ("word/styles.xml", styles_part().into_bytes()),
        ("word/numbering.xml", numbering_part().into_bytes()),
        ("word/footnotes.xml", footnotes.into_bytes()),
        ("word/media/image1.png", PNG.to_vec()),
        ("word/media/logo.png", PNG_TEMPLATE.to_vec()),
    ];
    let parts: Vec<_> = parts
        .into_iter()
        .filter(|(name, _)| !missing.contains(name))
        .collect();
    Package::open(&zip_of(&parts)).unwrap()
}

fn profile() -> Profile {
    Profile {
        id: "test".into(),
        name: "Test".into(),
        template: Some("t.docx".into()),
        output_name: None,
        body: Body {
            start: BodyStart::AfterToc,
        },
        fields: Default::default(),
        version_table: None,
        styles: Default::default(),
        options: Options::default(),
        typography: Default::default(),
        layout: Default::default(),
        page_numbers: Default::default(),
        align_proofing: false,
        option_aliases: Default::default(),
        linked_properties: Default::default(),
    }
}

/// The blocks of `body`, read as the whole main document of `package`.
fn read_body(
    package: &Package,
    body: &str,
    profile: &Profile,
    metadata: Option<&EmbeddedMetadata>,
    placer: &mut ImagePlacer,
) -> Result<Output<Vec<Block>>, Error> {
    read_body_at(package, body, 0..body.len(), profile, metadata, placer)
}

fn read_with(body: &str, metadata: Option<&EmbeddedMetadata>) -> (Output<Vec<Block>>, ImagePlacer) {
    let mut placer = ImagePlacer::new(Path::new("out/doc.md"), vec![]);
    let out = read_body(&package(), body, &profile(), metadata, &mut placer).unwrap();
    (out, placer)
}

fn read(body: &str) -> Output<Vec<Block>> {
    read_with(body, None).0
}

/// The Markdown a body gives.
fn md(body: &str) -> String {
    emit_markdown(&read(body).value).value
}

fn ids(body: &str) -> Vec<&'static str> {
    read(body).warnings.iter().map(|w| w.id).collect()
}

fn p(inner: &str) -> String {
    format!("<w:p>{inner}</w:p>")
}

fn ps(style: &str, inner: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{inner}</w:p>"#)
}

fn r(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn rp(props: &str, text: &str) -> String {
    format!(r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn li(num: u32, level: u32, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{num}"/></w:numPr></w:pPr>{}</w:p>"#,
        r(text)
    )
}

fn cell(text: &str) -> String {
    format!("<w:tc>{}</w:tc>", p(&r(text)))
}

fn row(cells: &[&str], header: bool) -> String {
    let props = if header {
        "<w:trPr><w:tblHeader/></w:trPr>"
    } else {
        ""
    };
    format!(
        "<w:tr>{props}{}</w:tr>",
        cells.iter().map(|c| cell(c)).collect::<String>()
    )
}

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

// ---- Headings ----

#[test]
fn hdg_06_empty_headings_of_a_formwork_document_come_back() {
    let body = [ps("Titre1", ""), ps("Titre2", &r(" "))].concat();
    let metadata = EmbeddedMetadata::default();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(emit_markdown(&out.value).value, "#\n\n##\n");
    // Elsewhere an empty heading paragraph is only spacing.
    assert_eq!(md(&body), "");
}

#[test]
fn hdg_01_heading_7_becomes_level_6() {
    let out = read(&ps("Heading7", &r("Deep")));
    assert_eq!(
        out.value,
        vec![Block::Heading {
            level: 6,
            content: vec![Inline::Text("Deep".into())]
        }]
    );
    assert_eq!(out.warnings[0].id, "HDG-01");
}

#[test]
fn hdg_02_localized_style_ids_are_matched_by_name() {
    assert_eq!(md(&ps("Titre1", &r("Intro"))), "# Intro\n");
    assert_eq!(md(&ps("Titre2", &r("Sub"))), "## Sub\n");
}

#[test]
fn hdg_03_fake_headings_stay_paragraphs() {
    let body = p(&rp(r#"<w:b/><w:sz w:val="40"/>"#, "Big title"));
    assert_eq!(md(&body), "**Big title**\n");
}

// ---- Lists ----

#[test]
fn lst_02_and_03_kind_start_and_nesting_come_from_numbering() {
    let body = [li(3, 0, "three"), li(3, 1, "child"), li(3, 0, "four")].concat();
    let blocks = read(&body).value;
    let [Block::List(list)] = blocks.as_slice() else {
        panic!("one list expected: {blocks:?}")
    };
    assert_eq!(list.kind, ListKind::Ordered { start: 3 });
    assert_eq!(list.items.len(), 2);
    assert!(
        matches!(&list.items[0].content[1], Block::List(child) if child.kind == ListKind::Ordered { start: 1 })
    );
    assert_eq!(md(&body), "3. three\n   1. child\n4. four\n");
}

#[test]
fn lst_03_list_styles_carry_the_numbering() {
    let body = [ps("ListBullet", &r("a")), ps("ListBullet", &r("b"))].concat();
    assert_eq!(md(&body), "- a\n- b\n");
}

#[test]
fn lst_04_continuation_paragraphs_join_the_item() {
    let continued = r#"<w:p><w:pPr><w:ind w:left="720"/></w:pPr><w:r><w:t>more</w:t></w:r></w:p>"#;
    let code = r#"<w:p><w:pPr><w:pStyle w:val="CodeBlock"/><w:ind w:left="720"/></w:pPr><w:r><w:t>x = 1</w:t></w:r></w:p>"#;
    let body = [
        li(4, 0, "item"),
        continued.into(),
        code.into(),
        li(4, 0, "next"),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "- item\n\n  more\n\n  ```\n  x = 1\n  ```\n\n- next\n"
    );
}

#[test]
fn lst_06_task_glyphs_become_task_markers() {
    let body = [li(4, 0, "☐ todo"), li(4, 0, "☑ done")].concat();
    assert_eq!(md(&body), "- [ ] todo\n- [x] done\n");
}

#[test]
fn lst_06_check_box_controls_give_the_task_state() {
    // The state comes from `w14:checked`, an `ST_OnOff` value, whatever glyph the control shows.
    let item = |checked: &str, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="4"/></w:numPr></w:pPr><w:sdt><w:sdtPr><w14:checkbox>{checked}</w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>x</w:t></w:r></w:sdtContent></w:sdt>{}</w:p>"#,
            r(&format!(" {text}"))
        )
    };
    let body = [
        item(r#"<w14:checked w14:val="1"/>"#, "one"),
        item(r#"<w14:checked w14:val="on"/>"#, "on"),
        item("<w14:checked/>", "bare"),
        item(r#"<w14:checked w14:val="0"/>"#, "zero"),
        item(r#"<w14:checked w14:val="off"/>"#, "off"),
        item("", "none"),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "- [x] one\n- [x] on\n- [x] bare\n- [ ] zero\n- [ ] off\n- [ ] none\n"
    );
}

#[test]
fn quo_02_quote_paragraphs_with_numbering_are_list_items_of_the_quote() {
    let item = |text: &str, extra: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:ind w:left="1440" w:hanging="360"/></w:pPr>{extra}{}</w:p>"#,
            r(text)
        )
    };
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("text")].concat(),
        ),
        item("a", ""),
        item("b", &mark_end(1)),
    ]
    .concat();
    assert_eq!(md(&body), "> text\n>\n> - a\n> - b\n");
    // Outside a quote range, the paragraph stays a quote paragraph.
    assert_eq!(md(&item("a", "")), "> a\n");

    // A level beyond Word's last one reads as the last one (LST-03).
    let deep = item("a", "").replace(r#"w:ilvl w:val="0""#, r#"w:ilvl w:val="3000000""#);
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("text")].concat(),
        ),
        deep,
        p(&mark_end(1)),
    ]
    .concat();
    assert_eq!(md(&body), "> text\n>\n> - a\n");

    // A negative indent counts as none.
    let negative = item("a", "").replace(r#"w:left="1440""#, r#"w:left="-2147483648""#);
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("text")].concat(),
        ),
        negative,
        p(&mark_end(1)),
    ]
    .concat();
    assert_eq!(md(&body), "> text\n>\n> - a\n");
}

#[test]
fn quo_02_indented_quote_after_a_list_outside_a_quote_range_stays_a_quote() {
    // A quote indented by hand in Word after a plain list is not a list continuation.
    for left in ["720", "1440"] {
        let quote = format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:ind w:left="{left}"/></w:pPr>{}</w:p>"#,
            r("quoted")
        );
        assert_eq!(
            md(&[li(1, 0, "item"), quote].concat()),
            "- item\n\n> quoted\n"
        );
    }
}

#[test]
fn brk_01_hidden_rules_are_still_rules() {
    let rule = r#"<w:p><w:pPr><w:pStyle w:val="Rule"/><w:rPr><w:vanish/></w:rPr></w:pPr></w:p>"#;
    assert_eq!(
        md(&[p(&r("a")), rule.to_owned(), p(&r("b"))].concat()),
        "a\n\n---\n\nb\n"
    );
}

#[test]
fn lst_07_typed_lists_become_real_lists() {
    let body = [p(&r("- one")), p(&r("• two")), p(&r("1) three"))].concat();
    let out = read(&body);
    assert_eq!(
        emit_markdown(&out.value).value,
        "- one\n- two\n\n1. three\n"
    );
    assert!(out.warnings.iter().any(|w| w.id == "LST-07"));
}

#[test]
fn lst_08_mixed_lists_are_split() {
    let body = [li(4, 0, "bullet"), li(2, 0, "number")].concat();
    let blocks = read(&body).value;
    assert!(matches!(blocks.as_slice(), [Block::List(a), Block::List(b)]
        if a.kind == ListKind::Bullet && b.kind == ListKind::Ordered { start: 1 }));
}

#[test]
fn lst_01_each_numbering_instance_is_its_own_list() {
    let body = [li(2, 0, "a"), li(3, 0, "b")].concat();
    assert_eq!(read(&body).value.len(), 2);
}

// ---- Code ----

#[test]
fn cod_02_and_04_code_lines_merge_and_take_the_language() {
    let metadata = EmbeddedMetadata {
        code_languages: vec![Some("rust".into()), None],
        ..EmbeddedMetadata::default()
    };
    let body = [
        ps("CodeBlock", &r("fn main() {")),
        ps("CodeBlock", ""),
        ps("CodeBlock", &r("}")),
        p(&r("between")),
        ps("CodeBlock", &r("plain")),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(
        out.value,
        vec![
            Block::CodeBlock {
                language: Some("rust".into()),
                code: "fn main() {\n\n}".into()
            },
            Block::Paragraph(vec![Inline::Text("between".into())]),
            Block::CodeBlock {
                language: None,
                code: "plain".into()
            },
        ]
    );
    // Without metadata there is no language (COD-04).
    assert!(matches!(
        &read(&body).value[0],
        Block::CodeBlock { language: None, .. }
    ));
}

fn mark_start(id: u32, name: &str) -> String {
    format!(r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/>"#)
}

fn mark_end(id: u32) -> String {
    format!(r#"<w:bookmarkEnd w:id="{id}"/>"#)
}

/// A paragraph in `style` with a direct left indent.
fn indented(style: &str, left: u32, inner: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="{style}"/><w:ind w:left="{left}"/></w:pPr>{inner}</w:p>"#
    )
}

#[test]
fn cod_02_bookmarks_keep_adjacent_code_blocks_apart() {
    let metadata = EmbeddedMetadata {
        code_languages: vec![Some("python".into()), None],
        ..EmbeddedMetadata::default()
    };
    let first = [mark_start(1, "_FormworkCode0"), r("print(1)"), mark_end(1)].concat();
    let second = [mark_start(2, "_FormworkCode1"), r("plain"), mark_end(2)].concat();
    let body = [
        ps("CodeBlock", &first),
        // A line typed in Word after the block has no bookmark: it joins the block.
        ps("CodeBlock", &r("print(2)")),
        ps("CodeBlock", &second),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(
        out.value,
        vec![
            Block::CodeBlock {
                language: Some("python".into()),
                code: "print(1)\nprint(2)".into()
            },
            Block::CodeBlock {
                language: None,
                code: "plain".into()
            },
        ]
    );

    // A block added in Word to a document with code bookmarks gets no language,
    // never the one of the block at its position.
    let metadata = EmbeddedMetadata {
        code_languages: vec![Some("python".into()), Some("rust".into())],
        ..EmbeddedMetadata::default()
    };
    let body = [
        ps("CodeBlock", &first),
        p(&r("between")),
        ps("CodeBlock", &r("typed in Word")),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(
        out.value[2],
        Block::CodeBlock {
            language: None,
            code: "typed in Word".into()
        }
    );

    // A paragraph pasted inside the range splits the block: both halves keep its language.
    let body = [
        ps(
            "CodeBlock",
            &[mark_start(1, "_FormworkCode0"), r("a")].concat(),
        ),
        p(&r("pasted")),
        ps("CodeBlock", &[r("b"), mark_end(1)].concat()),
    ]
    .concat();
    let (out, _) = read_with(&body, Some(&metadata));
    let python = |code: &str| Block::CodeBlock {
        language: Some("python".into()),
        code: code.into(),
    };
    assert_eq!(
        out.value,
        vec![
            python("a"),
            Block::Paragraph(vec![Inline::Text("pasted".into())]),
            python("b"),
        ]
    );

    // The same split happens for code under a list item (LST-04).
    let body = [
        li(4, 0, "item"),
        indented(
            "CodeBlock",
            720,
            &[mark_start(1, "_FormworkCode0"), r("a")].concat(),
        ),
        indented(
            "CodeBlock",
            720,
            &[mark_start(2, "_FormworkCode1"), r("b")].concat(),
        ),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "- item\n\n  ```\n  a\n  ```\n\n  ```\n  b\n  ```\n"
    );
}

#[test]
fn quo_02_quote_bookmarks_keep_lists_and_code_inside_the_quote() {
    let item = |text: &str, extra: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="ListBullet"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:ind w:left="1440" w:hanging="360"/></w:pPr>{extra}{}</w:p>"#,
            r(text)
        )
    };
    let code = [
        mark_start(2, "_FormworkCode0"),
        r("code"),
        mark_end(2),
        mark_end(1),
    ]
    .concat();
    let body = [
        item("one", &mark_start(1, "_FormworkQuote1")),
        item("two", ""),
        indented("CodeBlock", 720, &code),
        p(&r("after")),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "> - one\n> - two\n>\n> ```\n> code\n> ```\n\nafter\n"
    );

    // A nested quote inside the bookmark is still flattened (QUO-01).
    let body = [
        ps(
            "Quote",
            &[mark_start(1, "_FormworkQuote1"), r("outer")].concat(),
        ),
        indented("Quote", 1440, &[r("inner"), mark_end(1)].concat()),
    ]
    .concat();
    let out = read(&body);
    assert_eq!(emit_markdown(&out.value).value, "> outer\n>\n> inner\n");
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["QUO-01"]
    );
}

#[test]
fn lst_06_a_task_in_a_quote_of_a_list_item_keeps_its_box() {
    let task = |id: u32, extra: &str, checked: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:numPr><w:ilvl w:val="1"/><w:numId w:val="4"/></w:numPr></w:pPr>{extra}<w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="{checked}"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>☐</w:t></w:r></w:sdtContent></w:sdt>{}{}</w:p>"#,
            r(" task"),
            if id == 0 { mark_end(1) } else { String::new() },
        )
    };
    let body = [
        li(1, 0, "item"),
        task(1, &mark_start(1, "_FormworkListQuote1"), "0"),
        task(0, "", "1"),
    ]
    .concat();
    let out = read(&body);
    assert_eq!(
        emit_markdown(&out.value).value,
        "- item\n\n> - [ ] task\n> - [x] task\n"
    );
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["QUO-02"]
    );
}

#[test]
fn lst_07_typed_markers_stay_text_in_a_formwork_document() {
    let metadata = EmbeddedMetadata::default();
    let (out, _) = read_with(&p(&r("1. not a list")), Some(&metadata));
    assert_eq!(
        out.value,
        vec![Block::Paragraph(vec![Inline::Text("1. not a list".into())])]
    );
    assert!(out.warnings.is_empty());
}

#[test]
fn cod_05_syntax_colors_are_ignored_silently() {
    let body = ps(
        "CodeBlock",
        &rp(r#"<w:color w:val="0000FF"/><w:b/>"#, "let"),
    );
    let out = read(&body);
    assert_eq!(
        out.value,
        vec![Block::CodeBlock {
            language: None,
            code: "let".into()
        }]
    );
    assert!(out.warnings.is_empty());
}

// ---- Tables ----

fn table(rows: &[String]) -> String {
    format!("<w:tbl>{}</w:tbl>", rows.concat())
}

#[test]
fn tbl_02_and_05_cells_and_alignment() {
    let right =
        r#"<w:tc><w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>9</w:t></w:r></w:p></w:tc>"#;
    let two_paragraphs = format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"900\"/></w:tcPr>{}{}</w:tc>",
        p(&r("l1")),
        p(&r("l2"))
    );
    let body = table(&[
        row(&["Name", "Qty"], true),
        format!("<w:tr>{two_paragraphs}{right}</w:tr>"),
    ]);
    let out = read(&body);
    let [Block::Table(t)] = out.value.as_slice() else {
        panic!("{:?}", out.value)
    };
    assert_eq!(t.alignments, [Alignment::None, Alignment::Right]);
    assert_eq!(
        t.rows[0][0],
        [
            Inline::Text("l1".into()),
            Inline::LineBreak,
            Inline::Text("l2".into())
        ]
    );
    assert!(out.warnings.is_empty());
}

#[test]
fn tbl_04_first_row_becomes_the_header() {
    let out = read(&table(&[row(&["a", "b"], false), row(&["c", "d"], false)]));
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["TBL-04"]
    );
    assert!(matches!(&out.value[0], Block::Table(t) if t.header.len() == 2 && t.rows.len() == 1));
}

#[test]
fn tbl_09_merged_cells_become_an_html_table_without_warning() {
    let merged = format!(
        r#"<w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>{}</w:tc></w:tr>"#,
        p(&r("wide &amp; merged"))
    );
    let out = read(&table(&[row(&["a", "b"], true), merged]));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let [Block::Html(html)] = out.value.as_slice() else {
        panic!()
    };
    assert_eq!(
        html,
        "<table>\n<tr><th>a</th><th>b</th></tr>\n<tr><td colspan=\"2\">wide &amp; merged</td></tr>\n</table>"
    );
}

#[test]
fn tbl_09_vertical_merges_become_row_spans() {
    let cell = |merge: &str, text: &str| {
        format!(r#"<w:tc><w:tcPr>{merge}</w:tcPr>{}</w:tc>"#, p(&r(text)))
    };
    let rows = [
        format!(
            "<w:tr>{}{}</w:tr>",
            cell(r#"<w:vMerge w:val="restart"/>"#, "tall"),
            cell("", "b")
        ),
        format!("<w:tr>{}{}</w:tr>", cell("<w:vMerge/>", ""), cell("", "c")),
        // Text left in a continued cell joins the merged cell.
        format!(
            "<w:tr>{}{}</w:tr>",
            cell(r#"<w:vMerge w:val="continue"/>"#, "more"),
            cell("", "d")
        ),
    ];
    let out = read(&table(&rows));
    let [Block::Html(html)] = out.value.as_slice() else {
        panic!()
    };
    assert_eq!(
        html,
        "<table>\n<tr><td rowspan=\"3\">tall<br>more</td><td>b</td></tr>\n<tr><td>c</td></tr>\n<tr><td>d</td></tr>\n</table>"
    );
}

#[test]
fn tbl_01_nested_tables_and_lists_keep_their_text_in_html() {
    let nested = format!("<w:tr><w:tc>{}</w:tc></w:tr>", table(&[row(&["x"], false)]));
    let out = read(&table(&[nested]));
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["TBL-01"]
    );
    assert!(matches!(&out.value[0], Block::Html(html) if html.contains("<td>x</td>")));

    let with_list = format!("<w:tr><w:tc>{}</w:tc></w:tr>", li(4, 0, "item"));
    assert!(matches!(
        &read(&table(&[with_list])).value[0],
        Block::Html(html) if html.contains("<td>item</td>")
    ));
}

// ---- Quotes, alerts, breaks ----

#[test]
fn quo_01_nested_quotes_are_flattened() {
    let nested = r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:ind w:left="720"/></w:pPr><w:r><w:t>inner</w:t></w:r></w:p>"#;
    let out = read(&[ps("Quote", &r("outer")), nested.into()].concat());
    assert_eq!(emit_markdown(&out.value).value, "> outer\n>\n> inner\n");
    assert_eq!(out.warnings[0].id, "QUO-01");
    assert_eq!(ids(&ps("Quote", &r("alone"))), Vec::<&str>::new());
}

#[test]
fn quo_03_callout_styles_become_alerts() {
    let body = [
        ps("CalloutNote", &rp("<w:b/>", "Note")),
        ps("CalloutNote", &r("Careful.")),
    ]
    .concat();
    assert_eq!(md(&body), "> [!NOTE]\n> Careful.\n");
}

#[test]
fn brk_01_horizontal_rule_style_is_a_thematic_break() {
    assert_eq!(read(&ps("Rule", "")).value, vec![Block::ThematicBreak]);
}

#[test]
fn brk_02_page_breaks() {
    let in_text = p(&format!(
        "{}<w:r><w:br w:type=\"page\"/></w:r>{}",
        r("a"),
        r("b")
    ));
    assert_eq!(
        read(&in_text).value,
        vec![
            Block::Paragraph(vec![Inline::Text("a".into())]),
            Block::PageBreak,
            Block::Paragraph(vec![Inline::Text("b".into())]),
        ]
    );
    assert_eq!(
        read(&p("<w:r><w:br w:type=\"page\"/></w:r>")).value,
        vec![Block::PageBreak]
    );
}

#[test]
fn brk_03_section_breaks_are_dropped_with_a_warning() {
    let body = format!(
        "<w:p><w:pPr><w:sectPr/></w:pPr>{}</w:p>",
        r("end of section")
    );
    let out = read(&body);
    assert_eq!(out.value.len(), 1);
    assert_eq!(out.warnings[0].id, "BRK-03");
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

// ---- Images ----

fn drawing(kind: &str, extra: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:{kind}><wp:docPr id="1" name="Picture 1" descr="A cat" title="Cat"/><a:graphic><a:graphicData><a:blip r:embed="rId5"/>{extra}</a:graphicData></a:graphic></wp:{kind}></w:drawing></w:r>"#
    )
}

#[test]
fn img_03_and_05_inline_and_floating_images_keep_alt_and_title() {
    for kind in ["inline", "anchor"] {
        let (out, placer) = read_with(&p(&drawing(kind, "")), None);
        assert_eq!(
            out.value,
            vec![Block::Paragraph(vec![Inline::Image {
                src: "doc_assets/image-001.png".into(),
                alt: "A cat".into(),
                title: Some("Cat".into()),
            }])]
        );
        assert_eq!(placer.into_files().len(), 1);
    }
}

#[test]
fn img_06_only_images_of_the_body_are_extracted() {
    let (_, placer) = read_with(&p(&r("no image here")), None);
    assert!(placer.into_files().is_empty());
}

#[test]
fn img_09_charts_use_their_fallback_image_or_are_dropped() {
    let chart = |fallback: &str| {
        p(&format!(
            r#"<w:r><mc:AlternateContent><mc:Choice><w:drawing><wp:inline><a:graphic><a:graphicData uri="chart"/></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent></w:r>"#
        ))
    };
    let (out, _) = read_with(
        &chart(r#"<w:pict><v:shape><v:imagedata r:id="rId5"/></v:shape></w:pict>"#),
        None,
    );
    assert!(
        matches!(&out.value[..], [Block::Paragraph(p)] if matches!(p[..], [Inline::Image { .. }]))
    );
    assert!(out.warnings.is_empty());

    let out = read(&chart(""));
    assert!(out.value.is_empty());
    assert_eq!(out.warnings[0].id, "IMG-09");
}

// ---- Content created in Word ----

#[test]
fn wrd_01_tracked_changes_are_resolved() {
    let body = p(&format!(
        r#"{}<w:ins w:id="1">{}</w:ins><w:del w:id="2"><w:r><w:delText>gone</w:delText></w:r></w:del><w:moveFrom w:id="3">{}</w:moveFrom><w:moveTo w:id="4">{}</w:moveTo>"#,
        r("kept "),
        r("added "),
        r("moved-away"),
        r("moved-here")
    ));
    assert_eq!(md(&body), "kept added moved-here\n");
}

#[test]
fn wrd_02_comments_are_removed_without_a_warning() {
    let anchored = |id: u32| {
        p(&format!(
            r#"<w:commentRangeStart w:id="{id}"/>{}<w:commentRangeEnd w:id="{id}"/><w:r><w:commentReference w:id="{id}"/></w:r>"#,
            r("text")
        ))
    };
    let out = read(&[anchored(1), anchored(2)].concat());
    assert_eq!(emit_markdown(&out.value).value, "text\n\ntext\n");
    // The review file records them (SPEC §6.4).
    assert!(out.warnings.is_empty());
}

#[test]
fn wrd_03_text_boxes_become_paragraphs() {
    let boxed = format!(
        r#"<w:r><mc:AlternateContent><mc:Choice><w:drawing><wp:anchor><a:graphic><a:graphicData><wps:wsp xmlns:wps="x"><wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:textbox><w:txbxContent>{}</w:txbxContent></v:textbox></w:pict></mc:Fallback></mc:AlternateContent></w:r>"#,
        p(&r("boxed")),
        p(&r("boxed"))
    );
    let out = read(&[p(&format!("{}{boxed}", r("host"))), p(&r("after"))].concat());
    assert_eq!(emit_markdown(&out.value).value, "host\n\nboxed\n\nafter\n");
    assert_eq!(out.warnings[0].id, "WRD-03");
}

#[test]
fn wrd_04_content_controls_are_unwrapped() {
    let inline = format!(
        "<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>",
        r("inside")
    );
    let block = format!(
        "<w:sdt><w:sdtPr/><w:sdtContent>{}</w:sdtContent></w:sdt>",
        p(&r("block"))
    );
    assert_eq!(md(&[p(&inline), block].concat()), "inside\n\nblock\n");
}

#[test]
fn wrd_05_fields_give_their_result() {
    let body = p(&format!(
        r#"{}<w:fldSimple w:instr=" DATE "><w:r><w:t>3 May</w:t></w:r></w:fldSimple><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> SEQ Figure </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        r("on "),
        r(" #1")
    ));
    assert_eq!(md(&body), "on 3 May #1\n");
}

#[test]
fn wrd_06_hidden_text_is_a_comment_or_dropped() {
    let hidden = |text: &str| format!(r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>{text}</w:t></w:r>"#);
    let out = read(
        &[
            p(&hidden("&lt;!-- note to self --&gt;")),
            p(&format!("{}{}", r("shown"), hidden("secret"))),
        ]
        .concat(),
    );
    assert_eq!(
        out.value,
        vec![
            Block::Comment("note to self".into()),
            Block::Paragraph(vec![Inline::Text("shown".into())]),
        ]
    );
    assert_eq!(
        out.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["WRD-06"]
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
fn wrd_07_foreign_styles_are_normal_paragraphs() {
    assert_eq!(md(&ps("NormalWeb", &r("pasted"))), "pasted\n");
    assert_eq!(md(&ps("UnknownStyle", &r("pasted"))), "pasted\n");
}

#[test]
fn wrd_08_objects_without_a_fallback_image_are_dropped() {
    let object = "<w:r><w:object><v:shape/></w:object></w:r>";
    let out = read(&p(&format!("{}{object}", r("text"))));
    assert_eq!(out.warnings[0].id, "WRD-08");
    let with_image =
        r#"<w:r><w:object><v:shape><v:imagedata r:id="rId5"/></v:shape></w:object></w:r>"#;
    assert!(
        matches!(&read(&p(with_image)).value[..], [Block::Paragraph(p)] if matches!(p[..], [Inline::Image { .. }]))
    );
}

// ---- Fields, notes ----

#[test]
fn fld_01_toc_fields_become_a_toc_block() {
    let entry = |text: &str| ps("Titre1", &r(text));
    let toc = [
        p(r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> TOC \o "1-3" \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#),
        entry("Entry one"),
        entry("Entry two"),
        p(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#),
        p(&r("after")),
    ]
    .concat();
    let blocks = read(&toc).value;
    assert_eq!(
        blocks,
        vec![
            Block::Toc,
            Block::Paragraph(vec![Inline::Text("after".into())])
        ]
    );
}

#[test]
fn footnotes_are_read_at_their_reference() {
    let reference = r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#;
    assert_eq!(
        md(&p(&format!("{}{reference}", r("text")))),
        "text[^1]\n\n[^1]: The note.\n"
    );
}

// ---- Image placement (SPEC §9) ----

fn hash(data: &[u8]) -> String {
    crate::package::sha256_hex(data)
}

#[test]
fn image_placement_follows_the_manifest_and_never_overwrites() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    std::fs::create_dir_all(dir.join("img")).unwrap();
    std::fs::create_dir_all(dir.join("doc_assets")).unwrap();
    std::fs::write(dir.join("img/same.png"), b"same").unwrap();
    std::fs::write(dir.join("doc_assets/far.png"), b"other file").unwrap();
    let entry = |data: &[u8], path: &str| ImageEntry {
        hash: hash(data),
        path: path.into(),
        alt: String::new(),
    };
    let manifest = vec![
        entry(b"same", "img/same.png"),
        entry(b"new", "img/new.png"),
        entry(b"far", "../elsewhere/far.png"),
        entry(b"abs", "/abs/path/abs.png"),
    ];
    let mut placer = ImagePlacer::new(&dir.join("doc.md"), manifest);
    assert_eq!(placer.place("word/media/a.png", b"same"), "img/same.png");
    assert_eq!(placer.place("word/media/c.png", b"new"), "img/new.png");
    assert_eq!(
        placer.place("word/media/d.png", b"far"),
        "doc_assets/far-2.png"
    );
    assert_eq!(
        placer.place("word/media/e.png", b"abs"),
        "doc_assets/abs.png"
    );
    assert_eq!(
        placer.place("word/media/f.jpeg", b"unknown"),
        "doc_assets/image-001.jpeg"
    );
    assert_eq!(placer.place("word/media/a.png", b"same"), "img/same.png");
    // File paths use the OS separator; compare them as paths.
    let written: Vec<_> = placer.into_files().into_iter().map(|f| f.path).collect();
    let expected: Vec<_> = [
        "img/new.png",
        "doc_assets/far-2.png",
        "doc_assets/abs.png",
        "doc_assets/image-001.jpeg",
    ]
    .map(std::path::PathBuf::from)
    .into();
    assert_eq!(written, expected);
}

#[test]
fn image_placement_puts_uris_and_absolute_paths_in_the_assets_folder() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    let png = [PNG_MAGIC, b"inline"].concat();
    // The absolute path exists on disk: it is still outside the Markdown folder.
    let absolute = dir.join("outside.png");
    std::fs::write(&absolute, b"original").unwrap();
    let entry = |data: &[u8], path: &str| ImageEntry {
        hash: hash(data),
        path: path.into(),
        alt: String::new(),
    };
    let manifest = vec![
        entry(&png, "data:image/png;base64,iVBORw0KGgo/AAAA"),
        entry(b"absolute", &absolute.to_string_lossy()),
        entry(b"drive", r"C:\pics\drive.png"),
    ];
    let mut placer = ImagePlacer::new(&dir.join("doc.md"), manifest);
    assert_eq!(
        placer.place("word/media/a.png", &png),
        "doc_assets/image-001.png"
    );
    assert_eq!(
        placer.place("word/media/b.png", b"absolute"),
        "doc_assets/outside.png"
    );
    assert_eq!(
        placer.place("word/media/c.png", b"drive"),
        "doc_assets/drive.png"
    );
    assert_eq!(placer.into_files().len(), 3);
}

/// The magic number of a PNG, which is all format detection reads.
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

#[test]
fn img_04_an_unchanged_image_reuses_its_original_file() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    std::fs::create_dir_all(dir.join("img")).unwrap();
    // The WebP on disk was embedded as PNG: the bytes differ, the image is the same.
    std::fs::write(dir.join("img/photo.webp"), b"RIFF....WEBP").unwrap();
    let converted = [PNG_MAGIC, b"photo"].concat();
    let manifest = vec![ImageEntry {
        hash: hash(&converted),
        path: "img/photo.webp".into(),
        alt: String::new(),
    }];
    let mut placer = ImagePlacer::new(&dir.join("doc.md"), manifest);
    assert_eq!(
        placer.place("word/media/a.png", &converted),
        "img/photo.webp"
    );
    assert!(placer.into_files().is_empty());
}

#[test]
fn img_04_converted_bytes_are_never_written_under_their_original_extension() {
    let converted = [PNG_MAGIC, b"photo"].concat();
    let manifest = vec![ImageEntry {
        hash: hash(&converted),
        path: "img/photo.webp".into(),
        alt: String::new(),
    }];
    let temp = tempfile::tempdir().unwrap();
    let mut placer = ImagePlacer::new(&temp.path().join("doc.md"), manifest);
    assert_eq!(
        placer.place("word/media/a.png", &converted),
        "img/photo.png"
    );
    assert_eq!(placer.into_files()[0].path, Path::new("img/photo.png"));
}

#[test]
fn img_04_the_svg_part_is_read_instead_of_its_png_fallback() {
    let picture = |svg_rid: &str| {
        p(&format!(
            r#"<w:r><w:drawing><wp:inline><wp:docPr id="1" descr="d"/><a:graphic><a:graphicData><a:blip r:embed="rId5"><a:extLst><a:ext><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="{svg_rid}"/></a:ext></a:extLst></a:blip></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        ))
    };
    // `rId6` stands for the SVG part: its hash is the one in the manifest.
    let manifest = vec![ImageEntry {
        hash: hash(PNG_TEMPLATE),
        path: "pics/diagram.svg".into(),
        alt: String::new(),
    }];
    let src = |svg_rid: &str| {
        let mut placer = ImagePlacer::new(Path::new("out/doc.md"), manifest.clone());
        let out = read_body(&package(), &picture(svg_rid), &profile(), None, &mut placer);
        match out.unwrap().value.as_slice() {
            [Block::Paragraph(content)] => match content.as_slice() {
                [Inline::Image { src, .. }] => src.clone(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(src("rId6"), "pics/diagram.svg");
    // A missing SVG part falls back to the PNG.
    assert_eq!(src("rId404"), "doc_assets/image-001.png");
}

// ---- docx_to_markdown ----

fn with_document(body: &str) -> Package {
    let mut package = package();
    let xml = format!(
        r#"<w:document {NS}><w:body>{}<w:bookmarkStart w:id="9" w:name="_FormworkBody"/>{body}<w:bookmarkEnd w:id="9"/><w:sectPr/></w:body></w:document>"#,
        p(&r("cover page text"))
    );
    package.set_part("word/document.xml", xml.into_bytes());
    package
}

fn body_with_image() -> String {
    [
        ps("Titre1", &r("Intro")),
        p(&drawing("inline", "")),
        ps("CodeBlock", &r("x = 1")),
    ]
    .concat()
}

#[test]
fn wrd_09_plain_mode_and_wrd_10_legacy_doc() {
    let package = with_document(&body_with_image());
    let temp = tempfile::tempdir().unwrap();
    let out = crate::docx_to_markdown(
        &package.save().unwrap(),
        &profile(),
        &temp.path().join("doc.md"),
    )
    .unwrap();
    assert_eq!(
        out.value.markdown,
        "# Intro\n\n![A cat](doc_assets/image-001.png \"Cat\")\n\n```\nx = 1\n```\n"
    );
    assert_eq!(out.value.images.len(), 1);
    assert_eq!(
        out.value.images[0].path,
        Path::new("doc_assets/image-001.png")
    );
    assert_eq!(out.value.images[0].data, PNG);

    let legacy = [&[0xD0, 0xCF, 0x11, 0xE0][..], b"rest"].concat();
    let error = crate::docx_to_markdown(&legacy, &profile(), Path::new("doc.md")).unwrap_err();
    assert!(matches!(error, formwork_core::Error::Unsupported(_)));
}

#[test]
fn docx_to_markdown_restores_front_matter_languages_and_image_paths() {
    let mut package = with_document(&body_with_image());
    let metadata = EmbeddedMetadata {
        front_matter: "title: Hello\nversion: \"1.2\"\nclient: ACME".into(),
        code_languages: vec![Some("python".into())],
        images: vec![ImageEntry {
            hash: hash(PNG),
            path: "pics/cat.png".into(),
            alt: "A cat".into(),
        }],
        ..EmbeddedMetadata::default()
    };
    package.set_metadata(&metadata).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let out = crate::docx_to_markdown(
        &package.save().unwrap(),
        &profile(),
        &temp.path().join("doc.md"),
    )
    .unwrap();
    assert_eq!(
        out.value.markdown,
        "---\ntitle: Hello\nversion: \"1.2\"\nclient: ACME\n---\n\n# Intro\n\n![A cat](pics/cat.png \"Cat\")\n\n```python\nx = 1\n```\n"
    );
    // Only the image of the body is extracted, never the template logo (IMG-06).
    let paths: Vec<_> = out.value.images.iter().map(|i| i.path.clone()).collect();
    assert_eq!(paths, [Path::new("pics/cat.png")]);

    // An identical file already on disk is not returned again.
    std::fs::create_dir_all(temp.path().join("pics")).unwrap();
    std::fs::write(temp.path().join("pics/cat.png"), PNG).unwrap();
    let again = crate::docx_to_markdown(
        &package.save().unwrap(),
        &profile(),
        &temp.path().join("doc.md"),
    )
    .unwrap();
    assert!(again.value.images.is_empty());
}

// ---- Round trip ----

#[test]
fn markdown_to_docx_and_back_keeps_the_model() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("cat.png"), tiny_png()).unwrap();
    let markdown = "---\ntitle: Round trip\n---\n\n# Intro\n\nSome **bold** and *italic* text with a [link](https://example.org/x) and a note.[^1]\n\n- one\n  - nested\n- two\n\n1. first\n2. second\n\n| A | B |\n|---|--:|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n\n![A cat](cat.png \"Cat\")\n\n## Details\n\nSee [intro](#intro).\n\n[^1]: The note.\n";
    let mut profile = profile();
    profile.body.start = BodyStart::ReplaceAll;
    let template = with_document("<w:p><w:r><w:t>placeholder</w:t></w:r></w:p>")
        .save()
        .unwrap();
    let package = formwork_core::ProfilePackage::new(profile.clone(), template).unwrap();
    let written = crate::markdown_to_docx(
        markdown,
        dir.path(),
        &package,
        &[],
        false,
        None,
        &NoRenderer,
    )
    .unwrap();
    let back =
        crate::docx_to_markdown(&written.value, &profile, &dir.path().join("back.md")).unwrap();

    let model = |md: &str| {
        let body = formwork_core::front_matter::parse(md)
            .unwrap()
            .value
            .1
            .to_owned();
        crate::parse_markdown(&body).value
    };
    assert_eq!(
        model(&back.value.markdown),
        model(markdown),
        "{}",
        back.value.markdown
    );
    assert!(
        back.value
            .markdown
            .starts_with("---\ntitle: Round trip\n---\n")
    );
    // The image comes back under its original relative path and is already on disk.
    assert!(back.value.markdown.contains("![A cat](cat.png \"Cat\")"));
    assert!(back.value.images.is_empty());
}

/// A valid 1x1 PNG.
fn tiny_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::new_rgb8(1, 1)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

// ---- Robustness and late fixes ----

#[test]
fn tbl_06_manual_column_widths_are_dropped() {
    let sized = |width: u32, text: &str| {
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            p(&r(text))
        )
    };
    let body = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="1234"/><w:gridCol w:w="3766"/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
        sized(1234, "A"),
        sized(3766, "B"),
        sized(1234, "1"),
        sized(3766, "2")
    );
    let out = read(&body);
    assert_eq!(md(&body), "| A | B |\n| --- | --- |\n| 1 | 2 |\n");
    let keys: Vec<_> = out.warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["TBL-06.widths"]);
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

#[test]
fn a_package_without_styles_or_numbering_still_reads() {
    let mut placer = ImagePlacer::new(Path::new("doc.md"), vec![]);
    let body = [
        ps("Titre1", &r("Title")),
        li(1, 0, "item"),
        p(&rp("<w:b/>", "bold")),
    ]
    .concat();
    for missing in [&["word/styles.xml"][..], &["word/numbering.xml"][..]] {
        let package = package_without(missing);
        let out = read_body(&package, &body, &profile(), None, &mut placer).unwrap();
        assert!(out.warnings.is_empty(), "{missing:?}");
        let markdown = emit_markdown(&out.value).value;
        assert!(
            markdown.contains("- item") && markdown.contains("**bold**"),
            "{markdown}"
        );
        assert_eq!(
            markdown.starts_with("# Title"),
            missing[0] == "word/numbering.xml",
            "{markdown}"
        );
    }
}

#[test]
fn toc_content_does_not_use_up_the_once_per_document_warnings() {
    let red = r#"<w:color w:val="FF0000"/>"#;
    let toc_start = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> TOC \o "1-3" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    let body = [
        p(&format!("{toc_start}{}", rp(red, "entry"))),
        p(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#),
        p(&rp(red, "body")),
    ]
    .concat();
    let out = read(&body);
    assert_eq!(
        out.value,
        vec![
            Block::Toc,
            Block::Paragraph(vec![Inline::Text("body".into())])
        ]
    );
    assert_eq!(ids(&body), ["INL-11"]);
}

// ---- Word equations (MTH-02, MTH-03, MTH-05) ----

/// An inline Word equation: `E=mc²` as Word writes it, the square in an `m:sSup`.
const EQUATION: &str = "<m:oMath><m:r><m:t>E=m</m:t></m:r><m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>";

fn math(text: &str) -> String {
    format!("<m:oMath><m:r><m:t>{text}</m:t></m:r></m:oMath>")
}

fn display(equations: &[&str]) -> String {
    let inner: String = equations.iter().map(|e| math(e)).collect();
    format!("<m:oMathPara>{inner}</m:oMathPara>")
}

/// The messages of the warnings with this ID that a body gives.
fn messages(body: &str, metadata: Option<&EmbeddedMetadata>, id: &str) -> Vec<String> {
    read_with(body, metadata)
        .0
        .warnings
        .into_iter()
        .filter(|w| w.id == id)
        .map(|w| w.message)
        .collect()
}

/// Metadata storing formulas as MD → DOCX does: their LaTeX and the fingerprint of
/// their equation, or for a refused one no fingerprint and the mark of its code, when
/// given (none in files written before 4.0).
fn stored(formulas: &[(&str, bool)]) -> EmbeddedMetadata {
    stored_marked(
        &formulas
            .iter()
            .map(|&(l, r)| (l, r, None))
            .collect::<Vec<_>>(),
    )
}

fn stored_marked(formulas: &[(&str, bool, Option<&str>)]) -> EmbeddedMetadata {
    let equations = formulas
        .iter()
        .map(|&(latex, refused, mark)| Equation {
            latex: latex.to_owned(),
            fingerprint: if refused {
                String::new()
            } else {
                crate::math::fingerprint(&written(latex))
            },
            refused,
            code: mark.map(str::to_owned),
        })
        .collect();
    EmbeddedMetadata {
        equations,
        ..EmbeddedMetadata::default()
    }
}

/// The equation Formwork writes for an inline formula.
fn written(latex: &str) -> String {
    crate::math::to_omml(latex, crate::math::Display::Inline).expect("converts")
}

/// The Markdown of a body read with metadata.
fn md_with(body: &str, metadata: &EmbeddedMetadata) -> String {
    emit_markdown(&read_with(body, Some(metadata)).0.value).value
}

#[test]
fn mth_02_inline_equations_read_as_latex() {
    let body = [
        p(&format!("{}{EQUATION}{}", r("Energy "), r(" holds."))),
        p(&format!("{}{}", r("And "), math("a+b"))),
    ]
    .concat();
    assert_eq!(md(&body), "Energy $E=mc^{2}$ holds.\n\nAnd $a+b$\n");
    assert!(ids(&body).is_empty());
}

#[test]
fn mth_02_display_equations_read_as_math_blocks() {
    let body = [p(&display(&["a=b", "c=d"])), p(&r("after"))].concat();
    assert_eq!(md(&body), "$$\na=b\n$$\n\n$$\nc=d\n$$\n\nafter\n");
}

#[test]
fn mth_02_equations_read_back_in_every_context() {
    let note = r#"<w:r><w:footnoteReference w:id="2"/></w:r>"#;
    let cell = |inner: &str| format!("<w:tc>{}</w:tc>", p(inner));
    let body = [
        ps("Titre1", &format!("{}{EQUATION}", r("Energy "))),
        li(1, 0, "item"),
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>{}</w:p>"#,
            display(&["y=2"])
        ),
        ps("Quote", &format!("{}{}", r("Quoted "), math("q=1"))),
        ps("Quote", &display(&["s=3"])),
        format!(
            r#"<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
            cell(&math("v=d")),
            cell(&r("Value")),
            cell(&r("time")),
            cell(&display(&["t=1", "u=2"]))
        ),
        p(&format!("{}{note}", r("Noted"))),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "# Energy $E=mc^{2}$\n\n- item\n- $$\n  y=2\n  $$\n\n> Quoted $q=1$\n>\n> $$\n> s=3\n> $$\n\n\
         | $v=d$ | Value |\n| --- | --- |\n| time | $t=1$ $u=2$ |\n\n\
         Noted[^1]\n\n[^1]: With $x=1$\n"
    );
    assert!(ids(&body).is_empty());
}

/// Word copies a heading's equation into its TOC on update: the TOC stays a TOC block,
/// and the copy uses no stored formula, even when it is the same equation.
#[test]
fn mth_02_toc_copies_of_equations_are_skipped() {
    let toc_start = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> TOC \o "1-3" \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    let energy = written("E = mc^2");
    let body = [
        p(&format!("{toc_start}{}{energy}", r("Energy "))),
        p(&format!("{}{}", r("Sum "), display(&["a+b"]))),
        p(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#),
        ps("Titre1", &format!("{}{energy}", r("Energy "))),
    ]
    .concat();
    let metadata = stored(&[("E = mc^2", false)]);
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(out.value[0], Block::Toc);
    assert_eq!(out.value.len(), 2);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(
        md_with(&body, &metadata),
        "<!-- toc -->\n\n# Energy $E = mc^2$\n"
    );
}

/// Word keeps brackets, operators and radical signs out of the runs' text, and leaves
/// out the default ones: the LaTeX has them.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "mostly the literal table of expected results"
)]
fn mth_02_word_structures_read_as_latex() {
    // Each helper takes the inner XML of its parts.
    let t = |text: &str| format!("<m:r><m:t>{text}</m:t></m:r>");
    let val = |name: &str, value: &str| format!(r#"<m:{name} m:val="{value}"/>"#);
    let brackets = |props: &str, parts: &[String]| {
        let parts: String = parts.iter().map(|p| format!("<m:e>{p}</m:e>")).collect();
        format!("<m:d><m:dPr>{props}<m:ctrlPr/></m:dPr>{parts}</m:d>")
    };
    let nary = |props: &str, sub: &str, sup: &str, body: &str| {
        format!(
            "<m:nary><m:naryPr>{props}</m:naryPr><m:sub>{sub}</m:sub><m:sup>{sup}</m:sup><m:e>{body}</m:e></m:nary>"
        )
    };
    let root = |degree: &str, body: &str| {
        // Word hides the degree of a square root.
        let hide = if degree.is_empty() {
            r#"<m:degHide m:val="1"/>"#
        } else {
            ""
        };
        format!("<m:rad><m:radPr>{hide}</m:radPr><m:deg>{degree}</m:deg><m:e>{body}</m:e></m:rad>")
    };
    let fraction = |props: &str, num: &str, den: &str| {
        format!("<m:f><m:fPr>{props}</m:fPr><m:num>{num}</m:num><m:den>{den}</m:den></m:f>")
    };
    let function = |name: &str, argument: &str| {
        format!(
            r#"<m:func><m:fName><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>{name}</m:t></m:r></m:fName><m:e>{argument}</m:e></m:func>"#
        )
    };
    let equations = [
        // f(x)=sin x+g(a,b): Word's default brackets, its function form, a separator.
        [
            t("f"),
            brackets("", &[t("x")]),
            t("="),
            function("sin", &t("x")),
            t("+g"),
            brackets(&val("sepChr", ","), &[t("a"), t("b")]),
        ]
        .concat(),
        // ∫_0^1 f(t)dt + ∑_(i=1)^n i: the default operator and limits left out.
        [
            nary("", &t("0"), &t("1"), &(t("f") + &brackets("", &[t("t")]))),
            t("dt+"),
            nary(&val("chr", "∑"), &t("i=1"), &t("n"), &t("i")),
        ]
        .concat(),
        // x=(-b±√Δ)/2a, then a cube root.
        [
            t("x="),
            fraction("", &(t("-b±") + &root("", &t("Δ"))), &t("2a")),
            root(&t("3"), &t("8")),
        ]
        .concat(),
        // |y|+⌊w with no closing character, then a binomial coefficient.
        [
            brackets(&(val("begChr", "|") + &val("endChr", "|")), &[t("y")]),
            t("+"),
            brackets(&(val("begChr", "⌊") + &val("endChr", "")), &[t("w")]),
            brackets("", &[fraction(&val("type", "noBar"), &t("n"), &t("k"))]),
        ]
        .concat(),
        // x̂ (the default accent left out), v⃗, an overline.
        [
            format!(
                "<m:acc><m:accPr><m:ctrlPr/></m:accPr><m:e>{}</m:e></m:acc>",
                t("x")
            ),
            format!(
                "<m:acc><m:accPr>{}</m:accPr><m:e>{}</m:e></m:acc>",
                val("chr", "\u{20D7}"),
                t("v")
            ),
            format!(
                "<m:bar><m:barPr>{}</m:barPr><m:e>{}</m:e></m:bar>",
                val("pos", "top"),
                t("AB")
            ),
        ]
        .concat(),
        // A 2×2 matrix in brackets, and the rows of an equation array.
        brackets(
            &(val("begChr", "[") + &val("endChr", "]")),
            &[format!(
                "<m:m><m:mPr/><m:mr><m:e>{}</m:e><m:e>{}</m:e></m:mr><m:mr><m:e>{}</m:e><m:e>{}</m:e></m:mr></m:m>",
                t("1"),
                t("2"),
                t("3"),
                t("4")
            )],
        ) + &format!(
            "<m:eqArr><m:e>{}</m:e><m:e>{}</m:e></m:eqArr>",
            t("y=1"),
            t("z=2")
        ),
    ];
    let body: String = equations
        .iter()
        .map(|equation| p(&format!("<m:oMath>{equation}</m:oMath>")))
        .collect();
    assert_eq!(
        md(&body),
        "$f\\left(x\\right)=\\sin x+g\\left(a,b\\right)$\n\n\
         $\\int_{0}^{1}{f\\left(t\\right)}dt+\\sum_{i=1}^{n}i$\n\n\
         $x=\\frac{-b\\pm \\sqrt{\\Delta }}{2a}\\sqrt[3]{8}$\n\n\
         $\\left|y\\right|+\\left\\lfloor w\\right.\\binom{n}{k}$\n\n\
         $\\hat{x}\\vec{v}\\overline{AB}$\n\n\
         $\\left[\\begin{matrix}1&2\\\\3&4\\end{matrix}\\right]\\begin{gathered}y=1\\\\z=2\\end{gathered}$\n"
    );
    assert!(ids(&body).is_empty(), "{:?}", read(&body).warnings);
}

/// An equation the converter refuses keeps its text, with glyphs Word leaves out of the
/// runs written back, and one warning for the document (MTH-03).
#[test]
fn mth_03_equations_that_cannot_be_read_keep_their_text() {
    let snowman = "<m:oMath><m:acc><m:accPr><m:chr m:val=\"\u{2603}\"/></m:accPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc></m:oMath>";
    let unknown =
        "<m:oMath><m:r><m:t>a</m:t></m:r><m:sth><m:r><m:t>b</m:t></m:r></m:sth></m:oMath>";
    let body = [
        p(&format!("{}{snowman}", r("Hat "))),
        p(&format!(
            "<m:oMathPara>{}{unknown}</m:oMathPara>",
            math("c=d")
        )),
        p(&format!("{}{EQUATION}", r("Fine "))),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "Hat `x\u{2603}`\n\n$$\nc=d\n$$\n\n```math\nab\n```\n\nFine $E=mc^{2}$\n"
    );
    assert_eq!(
        messages(&body, None, "MTH-03"),
        [
            "Word equations that cannot be read as LaTeX are kept as text: 2, the first one `x\u{2603}`"
        ]
    );
}

/// A heading with a display of two equations: its slug joins their LaTeX as its text does.
#[test]
fn mth_02_a_heading_slug_joins_its_equations_as_its_text() {
    let bookmark = r#"<w:bookmarkStart w:id="0" w:name="_Toc2"/><w:bookmarkEnd w:id="0"/>"#;
    let link = r#"<w:hyperlink w:anchor="_Toc2"><w:r><w:t>see</w:t></w:r></w:hyperlink>"#;
    let body = [
        ps("Titre1", &format!("{bookmark}{}", display(&["t=1", "u=2"]))),
        p(link),
    ]
    .concat();
    assert_eq!(md(&body), "# $t=1$ $u=2$\n\n[see](#t1-u2)\n");
}

/// A heading's equation is part of its slug, so links to it still lead there (LNK-01).
/// Word makes the equations of a bold paragraph bold: in a heading, that bold is the
/// heading's.
#[test]
fn mth_02_heading_equations_keep_their_links_and_lose_the_heading_bold() {
    let bold = "<m:oMath><m:r><m:rPr><m:sty m:val=\"bi\"/></m:rPr><m:t>E=m</m:t></m:r><m:sSup><m:e><m:r><m:rPr><m:sty m:val=\"bi\"/></m:rPr><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:rPr><m:sty m:val=\"b\"/></m:rPr><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>";
    let bookmark = r#"<w:bookmarkStart w:id="0" w:name="_Toc1"/><w:bookmarkEnd w:id="0"/>"#;
    let link = r#"<w:hyperlink w:anchor="_Toc1"><w:r><w:t>see</w:t></w:r></w:hyperlink>"#;
    let body = [
        ps("Titre1", &format!("{bookmark}{}{bold}", r("Energy "))),
        p(&format!("{link}{}{bold}", r(" "))),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "# Energy $E=mc^{2}$\n\n[see](#energy-emc2) $\\boldsymbol{E=m}\\boldsymbol{c}^{\\mathbf{2}}$\n"
    );
}

/// Tracked changes inside an equation: it counts as edited, and reads as it would once
/// they are accepted, in Word's two forms (around a run, or inside it) (WRD-01).
#[test]
fn mth_02_tracked_changes_inside_an_equation_are_accepted() {
    let around = r#"<m:oMath><m:r><m:t>x</m:t></m:r><w:del w:id="1" w:author="A"><m:r><m:t>+y</m:t></m:r></w:del><w:ins w:id="2" w:author="A"><m:r><m:t>-z</m:t></m:r></w:ins></m:oMath>"#;
    let inside = r#"<m:oMath><m:r><m:t>t=</m:t></m:r><m:r><w:del w:id="3" w:author="A"><w:rPr/><m:t>1</m:t></w:del></m:r><m:r><w:ins w:id="4" w:author="A"><w:rPr/><m:t>5</m:t></w:ins></m:r></m:oMath>"#;
    let body = [p(around), p(inside)].concat();
    assert_eq!(md(&body), "$x-z$\n\n$t=5$\n");
    // Unchanged otherwise, `x-z` would pair with a stored `x-z`: with revisions, it
    // reads as converted, not as stored.
    let metadata = stored(&[("x - z", false), ("t = 5", false)]);
    assert_eq!(md_with(&body, &metadata), "$x-z$\n\n$t=5$\n");
}

/// An unchanged equation gives back its stored LaTeX; pairing goes by position and
/// fingerprint, so that a deleted equation does not shift the others, and bold tells
/// `\mathbf{F}` from `F` when both are ahead (MTH-02).
#[test]
fn mth_02_unchanged_equations_give_back_their_stored_latex() {
    let metadata = stored(&[
        ("a^2 + b^2", false),
        (r"\mathbf{F}", false),
        ("x", false),
        ("F", false),
        (r"\frac{1}{2}", false),
    ]);
    // `\mathbf{F}` deleted in Word, and a new equation added.
    let body = [
        p(&written("a^2 + b^2")),
        p(&written("x")),
        p(&written("F")),
        p(&math("n+1")),
        p(&written(r"\frac{1}{2}")),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "$a^2 + b^2$\n\n$x$\n\n$F$\n\n$n+1$\n\n$\\frac{1}{2}$\n"
    );
    // A stored formula is used once: a copy of `x` made in Word is converted.
    let twice = [p(&written("x")), p(&written("x"))].concat();
    assert_eq!(md_with(&twice, &metadata), "$x$\n\n$x$\n");
}

/// An edited equation whose LaTeX gives another equation is read anyway, with a
/// warning that names it (MTH-05).
#[test]
fn mth_05_an_equation_the_check_fails_is_kept_with_a_warning() {
    // A linear fraction: Formwork writes `{a}/{b}` as plain runs, not as `m:f`.
    let linear = "<m:oMath><m:f><m:fPr><m:type m:val=\"lin\"/></m:fPr><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath>";
    let body = p(&format!("{}{linear}", r("Ratio ")));
    assert_eq!(md(&body), "Ratio ${a}/{b}$\n");
    assert_eq!(
        messages(&body, None, "MTH-05"),
        [
            r"Word equation `a/b` was read as `{a}/{b}`, which gives a different equation: check the formula"
        ]
    );
    // Limits beside a sum, chosen in Word, are written back as such: no warning.
    let sum = "<m:oMath><m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"subSup\"/></m:naryPr><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:r><m:t>i</m:t></m:r></m:e></m:nary></m:oMath>";
    let body = p(&format!("{}{sum}", r("Total ")));
    assert_eq!(md(&body), "Total $\\sum\\nolimits_{i}^{n}i$\n");
    assert!(ids(&body).is_empty());
}

/// A refused formula, written as code, reads back as the formula when its code is
/// unchanged; a code span or block that is no refused formula stays code (MTH-02).
#[test]
fn mth_02_refused_formulas_come_back_as_math() {
    let metadata = stored(&[(r"\foo{x}", true), ("y", false)]);
    let code = |text: &str| {
        format!(r#"<w:r><w:rPr><w:rStyle w:val="CodeChar"/></w:rPr><w:t>{text}</w:t></w:r>"#)
    };
    let body = [
        p(&format!("{}{}", r("Use "), code(r"\foo{x}"))),
        p(&format!("{}{}", r("And "), code(r"\foo{x}"))),
        p(&written("y")),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "Use $\\foo{x}$\n\nAnd `\\foo{x}`\n\n$y$\n"
    );
}

/// A structure Word deletes under track changes is marked in its control properties,
/// and only its runs are wrapped in `w:del`: it is left out whole (WRD-01).
#[test]
fn mth_02_a_structure_deleted_in_word_is_left_out() {
    let body = p(concat!(
        "<m:oMath><m:acc><m:accPr><m:ctrlPr><w:rPr/></m:ctrlPr></m:accPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc>",
        "<w:del w:id=\"1\" w:author=\"A\"><m:r><m:t>+</m:t></m:r></w:del>",
        "<m:acc><m:accPr><m:chr m:val=\"\u{20d7}\"/><m:ctrlPr><w:del w:id=\"2\" w:author=\"A\"><w:rPr/></w:del></m:ctrlPr></m:accPr>",
        "<m:e><m:r><w:del w:id=\"3\" w:author=\"A\"><m:t>v</m:t></w:del></m:r></m:e></m:acc></m:oMath>"
    ));
    assert_eq!(md(&body), "$\\hat{x}$\n");
    assert!(ids(&body).is_empty(), "{:?}", read(&body).warnings);
}

/// Pairing goes by longest common subsequence: an equation edited to equal a later one
/// does not take that one's place, so the equations in between keep their source.
#[test]
fn mth_02_an_edit_matching_a_later_equation_shifts_nothing() {
    let metadata = stored(&[
        ("y = 1", false),
        (r"\frac12", false),
        (r"\alpha_1", false),
        ("E = mc^2", false),
    ]);
    // The first equation edited in Word into a copy of the last.
    let body = [
        p(&written("E = mc^2")),
        p(&written(r"\frac12")),
        p(&written(r"\alpha_1")),
        p(&written("E = mc^2")),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "$E=mc^{2}$\n\n$\\frac12$\n\n$\\alpha_1$\n\n$E = mc^2$\n"
    );
}

/// Files written before code marks: a refused formula's code is found again by its
/// text, in document order, and each stored formula once.
#[test]
fn mth_02_refused_formulas_without_marks_are_found_in_order() {
    let metadata = stored(&[("a", false), (r"\foo{x}", true)]);
    let code = |text: &str| {
        format!(r#"<w:r><w:rPr><w:rStyle w:val="CodeChar"/></w:rPr><w:t>{text}</w:t></w:r>"#)
    };
    let body = [p(&written("a")), p(&code(r"\foo{x}")), p(&code(r"\foo{x}"))].concat();
    assert_eq!(
        md_with(&body, &metadata),
        "$a$\n\n$\\foo{x}$\n\n`\\foo{x}`\n"
    );
}

/// A refused formula marked at MD → DOCX reads back from its own mark only: genuine
/// code with the same text stays code, and so does marked code changed in Word.
#[test]
fn mth_02_marked_refused_formulas_read_back_from_their_mark_only() {
    let metadata = stored_marked(&[(r"\foo{x}", true, Some("_FormworkMath0"))]);
    let code = |text: &str| {
        format!(r#"<w:r><w:rPr><w:rStyle w:val="CodeChar"/></w:rPr><w:t>{text}</w:t></w:r>"#)
    };
    let marked = |text: &str| {
        format!(
            r#"<w:bookmarkStart w:id="7" w:name="_FormworkMath0"/>{}<w:bookmarkEnd w:id="7"/>"#,
            code(text)
        )
    };
    let body = [
        p(&format!("{}{}", r("Code "), code(r"\foo{x}"))),
        p(&format!("{}{}", r("Math "), marked(r"\foo{x}"))),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "Code `\\foo{x}`\n\nMath $\\foo{x}$\n"
    );
    let changed = p(&format!("{}{}", r("Math "), marked(r"\foo{y}")));
    assert_eq!(md_with(&changed, &metadata), "Math `\\foo{y}`\n");
}

/// Content Word does not write in equations, but which a file may hold, is never lost:
/// a wrapper's text unpairs the equation and keeps it as text (MTH-03), and a `w:sym`
/// is its character.
#[test]
fn mth_02_wrappers_and_symbols_are_not_lost() {
    let metadata = stored(&[("x+1", false)]);
    let wrapped = p(
        "<m:oMath><m:r><m:t>x+1</m:t></m:r><w:customXml><m:r><m:t>Z</m:t></m:r></w:customXml></m:oMath>",
    );
    assert_eq!(md_with(&wrapped, &metadata), "`x+1Z`\n");
    let symbol =
        p("<m:oMath><m:r><m:t>x+1</m:t><w:sym w:font=\"Symbol\" w:char=\"03A9\"/></m:r></m:oMath>");
    assert_eq!(md_with(&symbol, &metadata), "$x+1\\Omega$\n");
}

/// An equation in a table with merged cells, which reads as an HTML table: its cells
/// are written once the equations are settled, so it holds the LaTeX, with or without
/// a stored formula, and never a placeholder (MTH-02, TBL-09).
#[test]
fn mth_02_equations_in_a_merged_table_are_settled() {
    let merged = |inner: &str| {
        format!(
            r#"<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>{}</w:tc></w:tr><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>"#,
            p(&r("Head")),
            p(&format!("{}{inner}", r("cell "))),
            p(&r("other"))
        )
    };
    let body = merged(&written("a + b"));
    for metadata in [EmbeddedMetadata::default(), stored(&[("a + b", false)])] {
        let (mut out, _) = read_with(&body, Some(&metadata));
        assert!(!super::math::holds_placeholder(&mut out.value));
        let Block::Html(html) = &out.value[0] else {
            panic!("{:?}", out.value);
        };
        let latex = if metadata.equations.is_empty() {
            "a+b"
        } else {
            "a + b"
        };
        assert!(html.contains(&format!("cell ${latex}$")), "{html}");
    }
}

/// A code line holds text only: an equation in it, inline or display, keeps its Word
/// text, with MTH-03, and no stored formula is used (MTH-03).
#[test]
fn mth_03_equations_in_code_lines_keep_their_text() {
    let body = [
        ps("CodeBlock", &format!("{}{}", r("let y = "), math("a+b"))),
        ps(
            "CodeBlock",
            &format!("{}{}", r("code line"), display(&["c=d"])),
        ),
        p(&written("x")),
    ]
    .concat();
    let metadata = stored(&[("a+b", false), ("x", false)]);
    assert_eq!(
        md_with(&body, &metadata),
        "```\nlet y = a+b\ncode linec=d\n```\n\n$x$\n"
    );
    assert_eq!(
        messages(&body, Some(&metadata), "MTH-03"),
        ["Word equations that cannot be read as LaTeX are kept as text: 2, the first one `a+b`"]
    );
}

/// When two equations differ only in bold, a swap in Word does not give each the
/// other's LaTeX: a pair with the right styles beats two crossed ones.
#[test]
fn mth_02_a_bold_swap_keeps_each_equation_s_bold() {
    let metadata = stored(&[(r"\mathbf{F} = m a", false), ("F = m a", false)]);
    let body = [p(&written("F = m a")), p(&written(r"\mathbf{F} = m a"))].concat();
    let back = md_with(&body, &metadata);
    let lines: Vec<&str> = back.split("\n\n").collect();
    assert!(!lines[0].contains("mathbf"), "{back}");
    assert!(lines[1].contains("mathbf"), "{back}");
}

/// Among copies of one equation, the one at the stored formula's relative position
/// keeps its stored LaTeX.
#[test]
fn mth_02_the_copy_in_place_keeps_the_stored_latex() {
    let metadata = stored(&[("x", false), ("p + 1", false)]);
    let body = [p(&written("x")), p(&written("p + 1")), p(&written("p + 1"))].concat();
    assert_eq!(md_with(&body, &metadata), "$x$\n\n$p+1$\n\n$p + 1$\n");
}
