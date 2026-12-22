//! Reader tests on synthetic packages. Each test is named after the pitfall it covers.

mod block;
mod equation;
mod inline;
mod picture;

use super::{ImagePlacer, read_body_at};
use crate::emit_markdown;
use crate::model::{Alignment, Block, Inline, ListKind};
use crate::package::Package;
use formwork_core::diagram::NoRenderer;
use formwork_core::metadata::{Bookmark, Equation, ImageEntry};
use formwork_core::profile::{Body, BodyStart, Options};
use formwork_core::{EmbeddedMetadata, Error, Output, Profile};
use std::io::{Cursor, Write};
use std::path::Path;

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

// ---- Images ----

fn drawing(kind: &str, extra: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:{kind}><wp:docPr id="1" name="Picture 1" descr="A cat" title="Cat"/><a:graphic><a:graphicData><a:blip r:embed="rId5"/>{extra}</a:graphicData></a:graphic></wp:{kind}></w:drawing></w:r>"#
    )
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

// ---- Image placement (SPEC §9) ----

fn hash(data: &[u8]) -> String {
    crate::package::sha256_hex(data)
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

fn math(text: &str) -> String {
    format!("<m:oMath><m:r><m:t>{text}</m:t></m:r></m:oMath>")
}

/// The equation Formwork writes for an inline formula.
fn written(latex: &str) -> String {
    crate::math::to_omml(latex, crate::math::Display::Inline).expect("converts")
}
