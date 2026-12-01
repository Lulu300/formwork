//! Writes documents with page numbers in the footer (`page_numbers:`, LAY-06 to LAY-08),
//! made from small synthetic templates with a one-page cover, so that
//! `scripts/libreoffice-check.sh` and `scripts/schema-check.sh` open them. Each has three
//! pages: the cover, which shows no number, then two body pages numbered 2 and 3.
//!
//! Usage: `cargo run -p formwork-docx --example page_numbers -- <folder>`. It writes
//! `page-numbers-cover-section.docx` (the cover in its own section, whose footer the body
//! section inherits), `page-numbers-first-page.docx` (the cover in the body's only
//! section, with a header and a footer) and `page-numbers-rewrite.docx` (a custom
//! "Pg. X – Acme" on the right, rewritten as a centred "Page X of Y").

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::{env, fs};

use formwork_core::diagram::NoRenderer;
use formwork_core::{Profile, ProfilePackage};
use formwork_docx::markdown_to_docx;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MARKDOWN: &str = "# Part one\n\nThe first body page.\n\n<!-- pagebreak -->\n\n# Part two\n\nThe second body page.\n";
const MARKER: &str = "<w:p><w:r><w:t>{{body}}</w:t></w:r></w:p>";
const PAGE_SIZE: &str = r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1417" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/>"#;

fn main() {
    let folder = PathBuf::from(env::args_os().nth(1).expect("usage: page_numbers <folder>"));
    fs::create_dir_all(&folder).expect("create the output folder");
    let cover = format!("{}{}", paragraph("Acme annual report"), page_break());

    // The cover section's footer has no number; the body section shows it too.
    let body = format!(
        "{}<w:p><w:pPr><w:sectPr>{}{PAGE_SIZE}</w:sectPr></w:pPr></w:p>{MARKER}",
        paragraph("Acme annual report"),
        reference("footer", "default", 3)
    );
    let template = docx(&body, "", &[("footer", paragraph("Acme · internal"))]);
    write(
        &folder,
        "page-numbers-cover-section",
        template,
        r#"{ "enabled": true }"#,
        "fr",
    );

    // One section: the cover gets its own first page, without the number.
    let section = format!(
        "{}{}",
        reference("header", "default", 3),
        reference("footer", "default", 4)
    );
    let template = docx(
        &format!("{cover}{MARKER}"),
        &section,
        &[
            ("header", paragraph("Acme")),
            ("footer", paragraph("Acme · internal")),
        ],
    );
    write(
        &folder,
        "page-numbers-first-page",
        template,
        r#"{ "enabled": true, "format": "of_total", "position": "center" }"#,
        "en",
    );

    // The template's own text on the right stop of the footer style.
    let custom = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Footer"/></w:pPr><w:r><w:tab/><w:tab/><w:t xml:space="preserve">Pg. </w:t></w:r>{}<w:r><w:t xml:space="preserve"> – Acme</w:t></w:r></w:p>"#,
        field("PAGE")
    );
    let template = docx(
        &format!("{cover}{MARKER}"),
        &format!(
            "{}{}<w:titlePg/>",
            reference("footer", "default", 3),
            reference("footer", "first", 4)
        ),
        &[("footer", custom), ("footer", paragraph("Acme · cover"))],
    );
    write(
        &folder,
        "page-numbers-rewrite",
        template,
        r#"{ "format": "page_of_total", "position": "center" }"#,
        "en",
    );
}

/// Converts [`MARKDOWN`] with `template` and the `page_numbers` settings into
/// `<folder>/<name>.docx`.
fn write(folder: &Path, name: &str, template: Vec<u8>, settings: &str, lang: &str) {
    let profile: Profile = serde_json::from_value(serde_json::json!({
        "id": name,
        "name": name,
        "template": "template.docx",
        "body": { "start": "marker" },
        "page_numbers": serde_json::from_str::<serde_json::Value>(settings).expect("settings"),
    }))
    .expect("a profile");
    let mut package = ProfilePackage::new(profile, template).expect("a package");
    package.lang = lang.into();
    let output = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .expect("convert");
    fs::write(folder.join(format!("{name}.docx")), output.value).expect("write the document");
}

fn paragraph(text: &str) -> String {
    format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

fn page_break() -> String {
    r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#.to_owned()
}

fn field(code: &str) -> String {
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {code} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#
    )
}

/// A `kind` reference for `page` type pages to the relationship `rId{id}`.
fn reference(kind: &str, page: &str, id: usize) -> String {
    format!(r#"<w:{kind}Reference w:type="{page}" r:id="rId{id}"/>"#)
}

/// A template of main document body `body`, then the last section's properties `section`.
/// The parts, `(kind, content)`, are linked as `rId3`, `rId4`… in order.
fn docx(body: &str, section: &str, parts: &[(&str, String)]) -> Vec<u8> {
    // `w:titlePg` comes after the page size in the section properties.
    let title = if section.contains("<w:titlePg/>") {
        "<w:titlePg/>"
    } else {
        ""
    };
    let references = section.replace("<w:titlePg/>", "");
    let mut overrides = String::new();
    let mut rels = String::new();
    let mut files: Vec<(String, String)> = Vec::new();
    for (index, (kind, content)) in parts.iter().enumerate() {
        let name = format!("{kind}{}.xml", index + 1);
        let root = if *kind == "header" { "w:hdr" } else { "w:ftr" };
        overrides.push_str(&format!(
            r#"<Override PartName="/word/{name}" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#
        ));
        rels.push_str(&format!(
            r#"<Relationship Id="rId{}" Type="{R}/{kind}" Target="{name}"/>"#,
            index + 3
        ));
        files.push((
            format!("word/{name}"),
            format!(r#"<{root} xmlns:w="{W}" xmlns:r="{R}">{content}</{root}>"#),
        ));
    }
    let styles = format!(
        r#"<w:styles xmlns:w="{W}"><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Liberation Sans" w:hAnsi="Liberation Sans"/><w:sz w:val="22"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:pPr><w:tabs><w:tab w:val="center" w:pos="4536"/><w:tab w:val="right" w:pos="9072"/></w:tabs></w:pPr></w:style></w:styles>"#
    );
    files.extend([
        (
            "[Content_Types].xml".to_owned(),
            format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>{overrides}</Types>"#
            ),
        ),
        (
            "_rels/.rels".to_owned(),
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
        (
            "word/_rels/document.xml.rels".to_owned(),
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/styles" Target="styles.xml"/>{rels}</Relationships>"#
            ),
        ),
        ("word/styles.xml".to_owned(), styles),
        (
            "word/document.xml".to_owned(),
            format!(
                r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{body}<w:sectPr>{references}{PAGE_SIZE}{title}</w:sectPr></w:body></w:document>"#
            ),
        ),
    ]);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("a zip entry");
        zip.write_all(content.as_bytes()).expect("write the entry");
    }
    zip.finish().expect("finish the zip").into_inner()
}
