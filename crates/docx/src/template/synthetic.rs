//! Tests on a synthetic template that reproduces every TPL structure: cover table with
//! `TITRE` and `Version : x.yz`, a placeholder used twice, a date placeholder in a header,
//! legacy checkbox fields, a signatures table holding the version history, and a TOC
//! content control followed by sample body content. All content is made up.
//! [`look`] holds a second template whose look comes from direct formatting, and
//! [`headings`] one whose headings are numbered by their styles.

mod bake;
mod binding;
mod body_style;
mod field_results;
mod first_heading;
mod headings;
mod layout_report;
mod layout_rules;
mod look;
mod math;
mod no_styles;
mod page_numbers;
mod places;
mod property_links;
mod read_back;
mod toc_break;

use std::io::{Cursor, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

use formwork_core::front_matter::{self, resolve_fields};
use formwork_core::profile::{BodyStart, HistoryColumn, HistoryOrder, Target, VersionTable};
use formwork_core::{FrontMatter, Profile, ProfilePackage, Warning};

use super::fill::{Context, fill};
use super::props;
use super::toc;
use super::xml::{paragraphs, parse};
use crate::package::Package;
use crate::write::{TocEntry, TocPiece};
use crate::{inspect, markdown_to_docx, read_metadata};
use formwork_core::diagram::NoRenderer;

const NAMESPACES: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn p(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

fn cell(content: &str) -> String {
    format!(r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{content}</w:tc>"#)
}

fn row(cells: &[&str]) -> String {
    let cells: String = cells.iter().map(|c| cell(c)).collect();
    format!("<w:tr>{cells}</w:tr>")
}

fn table(columns: usize, rows: &[String]) -> String {
    let grid = r#"<w:gridCol w:w="3000"/>"#.repeat(columns);
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>"#,
        rows.concat()
    )
}

/// A complex field with its code and displayed result runs.
fn field(code: &str, result: &str) -> String {
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">{code}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{result}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
    )
}

/// A legacy `AUTOTEXTLIST` checkbox; the unchecked box is split across runs, as Word does.
fn legacy_box(checked: bool) -> String {
    let result = if checked {
        run("[X]")
    } else {
        format!("{}{}{}", run("["), run(" "), run("]"))
    };
    field(r#" AUTOTEXTLIST \s "Case" \t "Cocher" "#, &result)
}

fn document() -> String {
    let version = r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : </w:t></w:r><w:r><w:t>x.</w:t></w:r><w:r><w:t>yz</w:t></w:r></w:p>"#;
    let boxes = format!(
        "<w:p>{}{}{}{}{}{}</w:p>",
        legacy_box(true),
        run(" Libre "),
        legacy_box(false),
        run(" Groupe "),
        legacy_box(false),
        run(" Limitée")
    );
    let client = format!(
        "<w:p>{}</w:p>",
        field(
            r#" DOCPROPERTY  Client  \* MERGEFORMAT "#,
            &run("Client name")
        )
    );
    let subtitle = r#"<w:sdt><w:sdtPr><w:alias w:val="Subtitle"/><w:tag w:val="subtitle"/><w:showingPlcHdr/></w:sdtPr><w:sdtContent><w:p><w:r><w:rPr><w:rStyle w:val="Textedelespacerserv"/></w:rPr><w:t>Click here</w:t></w:r></w:p></w:sdtContent></w:sdt>"#;
    let cover = table(
        2,
        &[
            row(&[&p("TITRE"), &p("")]),
            row(&[version, &p("")]),
            row(&[&p("Rédacteur"), &p("Prénom NOM")]),
            row(&[&p("Approbateur"), &p("Prénom NOM")]),
            row(&[&p("Accessibilité"), &boxes]),
            row(&[&p("Client"), &client]),
            row(&[&p("Sous-titre"), subtitle]),
        ],
    );
    let signatures = table(
        3,
        &[
            row(&[&p("Rôle"), &p("Nom"), &p("Visa")]),
            row(&[&p("Rédacteur"), &p(""), &p("")]),
            row(&[&p("Version"), &p("Date"), &p("Suivi des versions")]),
            row(&[&p("1.00"), &p("01/26"), &p("Création")]),
            row(&[&p("1.01"), &p("02/26"), &p("Relecture")]),
        ],
    );
    let toc = format!(
        r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent><w:p><w:pPr><w:pStyle w:val="TOCHeading"/></w:pPr>{}</w:p><w:p><w:pPr><w:pStyle w:val="TM1"/></w:pPr><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-2" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}</w:p><w:p><w:pPr><w:pStyle w:val="TM1"/></w:pPr>{}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:sdtContent></w:sdt>"#,
        run("Sommaire"),
        run("Sample entry 1"),
        run("Sample entry 2"),
    );
    let sample = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Titre1"/></w:pPr>{}</w:p>{}"#,
        run("Titre 1"),
        p("Texte normal")
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{cover}{signatures}{toc}{sample}<w:sectPr><w:headerReference w:type="default" r:id="rId2"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"#
    )
}

fn styles() -> String {
    let style = |kind: &str, id: &str, name: &str| {
        format!(r#"<w:style w:type="{kind}" w:styleId="{id}"><w:name w:val="{name}"/></w:style>"#)
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault></w:docDefaults>{}{}{}{}{}{}</w:styles>"#,
        style("paragraph", "Normal", "Normal"),
        style("paragraph", "Titre1", "heading 1"),
        style("paragraph", "Titre2", "heading 2"),
        style("paragraph", "TM1", "toc 1"),
        style("paragraph", "TOCHeading", "TOC Heading"),
        style("character", "Textedelespacerserv", "Placeholder Text"),
    )
}

/// The synthetic template as `.docx` bytes.
fn template() -> Vec<u8> {
    template_with(&document())
}

/// The synthetic template with another main document.
fn template_with(document: &str) -> Vec<u8> {
    build(document, &styles(), None)
}

/// A template package from its main document, styles and numbering parts; it also holds
/// the header, the properties and a foreign custom XML part.
fn build(document: &str, styles: &str, numbering: Option<&str>) -> Vec<u8> {
    let (numbering_type, numbering_rel) = match numbering {
        Some(_) => (
            r#"<Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/>"#,
            format!(r#"<Relationship Id="rId4" Type="{REL}/numbering" Target="numbering.xml"/>"#),
        ),
        None => ("", String::new()),
    };
    let content_types = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>{numbering_type}<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/custom.xml" ContentType="application/vnd.openxmlformats-officedocument.custom-properties+xml"/></Types>"#
    );
    let root_rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="{REL}/custom-properties" Target="docProps/custom.xml"/></Relationships>"#
    );
    let document_rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rId3" Type="{REL}/customXml" Target="../customXml/item1.xml"/>{numbering_rel}</Relationships>"#
    );
    let header = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr {NAMESPACES}><w:p>{}{}</w:p><w:p>{}{}</w:p></w:hdr>"#,
        run("Date : "),
        run("XX juin 2026"),
        run("Date : "),
        run("JJ/MM/AAAA")
    );
    let core = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>Corporate template</dc:title><dc:creator>Template Author</dc:creator><cp:lastModifiedBy>Template Author</cp:lastModifiedBy><cp:revision>42</cp:revision><cp:lastPrinted>2019-01-01T00:00:00Z</cp:lastPrinted><dcterms:created xsi:type="dcterms:W3CDTF">2019-01-01T00:00:00Z</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">2019-02-01T00:00:00Z</dcterms:modified></cp:coreProperties>"#;
    let custom = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="2" name="Client"><vt:lpwstr>Client name</vt:lpwstr></property></Properties>"#;
    let sharepoint = r#"<?xml version="1.0" encoding="UTF-8"?><ct:contentTypeSchema xmlns:ct="urn:example:sharepoint"/>"#;
    let mut parts: Vec<(&str, &str)> = vec![
        ("[Content_Types].xml", &content_types),
        ("_rels/.rels", &root_rels),
        ("word/document.xml", document),
        ("word/_rels/document.xml.rels", &document_rels),
        ("word/styles.xml", styles),
        ("word/header1.xml", &header),
        ("docProps/core.xml", core),
        ("docProps/custom.xml", custom),
        ("customXml/item1.xml", sharepoint),
    ];
    parts.extend(numbering.map(|xml| ("word/numbering.xml", xml)));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const FRONT_MATTER: &str = r#"---
title: Spécifications
subtitle: Module facturation
author: Jean Dupont
date: 2026-10-20
version: "1.2"
lang: fr-FR
history:
  - { version: "1.2", date: 2026-10-20, author: Marie Martin, changes: Ajout sécurité }
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: Création }
redacteur: Jean Dupont
approbateur: Marie Martin
accessibilite: Groupe
client: ACME & Co
---
"#;

/// 2026-10-31T14:13:20Z.
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_793_456_000)
}

fn headings() -> Vec<TocEntry> {
    [(1, "Introduction"), (2, "Scope"), (3, "Details")]
        .into_iter()
        .enumerate()
        .map(|(i, (level, text))| TocEntry {
            level,
            content: vec![TocPiece::Text(text.into())],
            bookmark: format!("_Toc{i}"),
        })
        .collect()
}

fn front_matter() -> FrontMatter {
    front_matter::parse(FRONT_MATTER).unwrap().value.0
}

fn profile() -> Profile {
    inspect(&template()).unwrap().value
}

/// The template filled from [`FRONT_MATTER`].
fn filled() -> Package {
    let profile = profile();
    let fm = front_matter();
    let fields = resolve_fields(&profile, &fm, &[], false, "und")
        .unwrap()
        .value;
    let mut package = Package::open(&template()).unwrap();
    let warnings = fill(
        &mut package,
        &Context {
            profile: &profile,
            front_matter: &fm,
            authors: "Jean Dupont",
            fields: &fields,
            date_lang: fm.lang.as_deref(),
            lang: "und",
            explicit_lang: None,
            now: now(),
        },
    )
    .unwrap()
    .warnings;
    assert_eq!(warnings, []);
    package
}

fn part(package: &Package, name: &str) -> String {
    let xml = package.part_str(name).unwrap().to_owned();
    parse(&xml).unwrap_or_else(|e| panic!("{name} is not well-formed: {e}"));
    xml
}

/// The raw `w:style` element with this id.
fn style_xml(styles: &str, id: &str) -> String {
    let start = styles
        .find(&format!(r#"w:styleId="{id}""#))
        .and_then(|at| styles[..at].rfind("<w:style "))
        .unwrap();
    let end = start + styles[start..].find("</w:style>").unwrap() + "</w:style>".len();
    styles[start..end].to_owned()
}

/// Text of each paragraph of a part.
fn texts(package: &Package, name: &str) -> Vec<String> {
    let xml = part(package, name);
    let root = parse(&xml).unwrap();
    paragraphs(&root, &xml)
        .into_iter()
        .map(|p| p.text)
        .collect()
}

#[test]
fn inspect_proposes_the_expected_mapping() {
    let output = inspect(&template()).unwrap();
    assert_eq!(output.warnings, []);
    let profile = output.value;
    assert_eq!(profile.body.start, BodyStart::AfterToc);
    let fields: Vec<(&str, String, Option<&str>)> = profile
        .fields
        .iter()
        .map(|(key, f)| {
            (
                key.as_str(),
                f.target.as_ref().unwrap().to_string(),
                f.format.as_deref(),
            )
        })
        .collect();
    let text = |s: &str| s.to_owned();
    assert_eq!(
        fields,
        [
            ("subtitle", text("cc:subtitle"), None),
            ("client", text("prop:Client"), None),
            ("title", text("text:TITRE"), None),
            ("version", text("text:x.yz"), Some("x.yz")),
            ("redacteur", text("text:Prénom NOM#1"), None),
            ("approbateur", text("text:Prénom NOM#2"), None),
            ("date", text("text:XX juin 2026"), Some("dd MMMM yyyy")),
            ("date-2", text("text:JJ/MM/AAAA"), Some("dd/MM/yyyy")),
            ("accessibilite", text("choice:Accessibilité"), None),
        ]
    );
    // A renamed duplicate still reads the key it was named after.
    assert_eq!(profile.fields["date"].source, None);
    assert_eq!(profile.fields["date-2"].source.as_deref(), Some("date"));
    let choice = &profile.fields["accessibilite"];
    assert_eq!(choice.options, ["Libre", "Groupe", "Limitée"]);
    assert_eq!(choice.default, Some("Libre".into()));
    assert_eq!(
        profile.version_table,
        Some(VersionTable {
            header: vec!["Version".into(), "Date".into(), "Suivi des versions".into()],
            columns: vec![
                HistoryColumn::Version,
                HistoryColumn::Date,
                HistoryColumn::Changes
            ],
            date_format: Some("MM/yy".into()),
            order: HistoryOrder::OldestFirst,
        })
    );
}

#[test]
fn tpl_01_placeholder_text_is_replaced_across_runs() {
    let texts = texts(&filled(), "word/document.xml");
    assert_eq!(texts[0], "Spécifications");
    assert!(texts.contains(&"Version : 1.2".to_owned()));
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("TITRE") || t.contains("x.yz"))
    );
}

#[test]
fn tpl_02_repeated_placeholder_is_filled_by_occurrence() {
    let texts = texts(&filled(), "word/document.xml");
    let at = |s: &str| texts.iter().position(|t| t == s).unwrap();
    assert_eq!(at("Jean Dupont"), at("Rédacteur") + 1);
    assert_eq!(at("Marie Martin"), at("Approbateur") + 1);
}

#[test]
fn tpl_03_label_keeps_its_formatting() {
    let xml = part(&filled(), "word/document.xml");
    assert!(xml.contains(
        r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : </w:t></w:r><w:r><w:t xml:space="preserve">1.2</w:t></w:r>"#
    ));
}

#[test]
fn tpl_04_tpl_05_header_date_uses_its_own_format() {
    let texts = texts(&filled(), "word/header1.xml");
    assert_eq!(texts, ["Date : 20 octobre 2026", "Date : 20/10/2026"]);
}

#[test]
fn tpl_06_legacy_checkboxes_change_display_and_keep_fields() {
    let package = filled();
    let texts = texts(&package, "word/document.xml");
    assert!(texts.contains(&"[ ] Libre [X] Groupe [ ] Limitée".to_owned()));
    let xml = part(&package, "word/document.xml");
    assert_eq!(xml.matches("AUTOTEXTLIST").count(), 3);
}

#[test]
fn tpl_07_history_fills_a_section_of_a_larger_table() {
    let texts = texts(&filled(), "word/document.xml");
    let start = texts.iter().position(|t| t == "Rôle").unwrap();
    assert_eq!(
        texts[start..start + 15],
        [
            "Rôle",
            "Nom",
            "Visa",
            "Rédacteur",
            "",
            "",
            "Version",
            "Date",
            "Suivi des versions",
            "1.0",
            "09/26",
            "Création",
            "1.2",
            "10/26",
            "Ajout sécurité",
        ]
    );
}

#[test]
fn tpl_08_sample_rows_are_replaced_with_their_formatting() {
    let xml = part(&filled(), "word/document.xml");
    assert!(!xml.contains("01/26") && !xml.contains("Relecture"));
    assert!(xml.contains(
        r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t xml:space="preserve">09/26</w:t></w:r></w:p></w:tc>"#
    ));
}

#[test]
fn tpl_10_toc_keeps_its_control_and_code_and_gets_new_entries() {
    let mut package = Package::open(&template()).unwrap();
    let document = part(&package, "word/document.xml");
    let mut warnings = Vec::new();
    let xml = toc::rebuild(
        &document,
        &mut package,
        &profile(),
        &headings(),
        &mut warnings,
    )
    .unwrap()
    .unwrap();
    assert_eq!(warnings, []);
    let root = parse(&xml).unwrap();
    let texts: Vec<String> = paragraphs(&root, &xml)
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert!(xml.contains(r#"<w:docPartGallery w:val="Table of Contents"/>"#));
    assert!(xml.contains(r#" TOC \o "1-2" \h \z \u "#));
    assert!(!xml.contains("Sample entry"));
    assert!(texts.contains(&"Sommaire".to_owned()));
    assert!(texts.iter().any(|t| t.contains("Introduction")));
    assert!(texts.iter().any(|t| t.contains("Scope")));
    assert!(!texts.iter().any(|t| t.contains("Details")), "depth 2 kept");
    let count = |kind: &str| xml.matches(&format!(r#"w:fldCharType="{kind}""#)).count();
    assert_eq!(count("begin"), count("end"));
}

#[test]
fn fld_01_a_template_toc_is_dirty_only_when_the_profile_asks() {
    let rebuilt = |on: Option<bool>| {
        let mut package = Package::open(&template()).unwrap();
        let document = part(&package, "word/document.xml");
        let mut profile = profile();
        profile.options.toc_update_on_open = on;
        toc::rebuild(
            &document,
            &mut package,
            &profile,
            &headings(),
            &mut Vec::new(),
        )
        .unwrap()
        .unwrap()
    };
    assert!(!rebuilt(None).contains("w:dirty"));
    assert!(!rebuilt(Some(false)).contains("w:dirty"));
    let xml = rebuilt(Some(true));
    assert_eq!(xml.matches(r#"w:dirty="true""#).count(), 1);
    assert!(xml.contains(r#"<w:fldChar w:dirty="true" w:fldCharType="begin"/>"#));
}

#[test]
fn tpl_12_core_properties_are_reset() {
    let core = part(&filled(), "docProps/core.xml");
    for expected in [
        "<dc:title>Spécifications</dc:title>",
        "<dc:subject>Module facturation</dc:subject>",
        "<dc:creator>Jean Dupont</dc:creator>",
        "<cp:lastModifiedBy>Jean Dupont</cp:lastModifiedBy>",
        "<cp:revision>1</cp:revision>",
        r#"<dcterms:created xsi:type="dcterms:W3CDTF">2026-10-20T00:00:00Z</dcterms:created>"#,
        r#"<dcterms:modified xsi:type="dcterms:W3CDTF">2026-10-31T14:13:20Z</dcterms:modified>"#,
    ] {
        assert!(core.contains(expected), "{expected} missing from {core}");
    }
    assert!(!core.contains("Template Author") && !core.contains("lastPrinted"));
}

#[test]
fn tpl_14_default_language_comes_from_lang() {
    let styles = part(&filled(), "word/styles.xml");
    assert!(styles.contains(
        r#"<w:rPr><w:rFonts w:ascii="Arial"/><w:lang w:val="fr-FR" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr>"#
    ));
}

/// Styles proofing in French on `Normal`, a heading and the code style, Dutch on purpose
/// on `Quote`, over English (`en-GB`) document defaults (TPL-14).
fn french_styles() -> String {
    // `attrs` start the `w:style` tag: its type, and `w:default` for `Normal`.
    let style = |attrs: &str, id: &str, name: &str, lang: &str| {
        format!(
            r#"<w:style {attrs} w:styleId="{id}"><w:name w:val="{name}"/><w:rPr><w:lang w:val="{lang}" w:eastAsia="ja-JP"/></w:rPr></w:style>"#
        )
    };
    let paragraph = r#"w:type="paragraph""#;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="en-GB" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault></w:docDefaults>{}{}{}{}</w:styles>"#,
        style(
            r#"w:type="paragraph" w:default="1""#,
            "Normal",
            "Normal",
            "fr-FR"
        ),
        style(paragraph, "Heading1", "heading 1", "fr-FR"),
        style(r#"w:type="character""#, "CodeChar", "Code Char", "fr-FR"),
        style(paragraph, "Quote", "Quote", "nl-NL"),
    )
}

/// The styles part and the warnings after [`props::set_language`] with the asked
/// language `asked` and the variant language `variant`.
fn styles_with_language(asked: Option<&str>, variant: &str) -> (String, Vec<Warning>) {
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body><w:p/></w:body></w:document>"#
    );
    let mut package = Package::open(&build(&body, &french_styles(), None)).unwrap();
    let mut warnings = Vec::new();
    props::set_language(&mut package, &profile(), asked, variant, &mut warnings).unwrap();
    (part(&package, "word/styles.xml"), warnings)
}

/// The `w:lang` values of the styles part, defaults first.
fn languages(asked: Option<&str>, variant: &str) -> Vec<String> {
    styles_with_language(asked, variant)
        .0
        .split(r#"<w:lang w:val=""#)
        .skip(1)
        .map(|rest| rest[..rest.find('"').unwrap()].to_owned())
        .collect()
}

#[test]
fn tpl_14_the_document_language_replaces_the_template_one_in_its_styles() {
    // Defaults, Normal and the heading change; the code style and Dutch `Quote` stay.
    assert_eq!(
        languages(Some("en-US"), "fr"),
        ["en-US", "en-US", "en-US", "fr-FR", "nl-NL"]
    );
    // A bare document language takes the template's tag for it, else its usual region.
    assert_eq!(
        languages(Some("en"), "fr"),
        ["en-GB", "en-GB", "en-GB", "fr-FR", "nl-NL"]
    );
    assert_eq!(
        languages(Some("it"), "fr"),
        ["it-IT", "it-IT", "it-IT", "fr-FR", "nl-NL"]
    );
    // The East Asian language of each style stays.
    let normal = style_xml(&styles_with_language(Some("en-US"), "fr").0, "Normal");
    assert!(normal.contains(r#"<w:lang w:val="en-US" w:eastAsia="ja-JP"/>"#));
}

#[test]
fn tpl_14_without_a_document_language_the_variant_one_applies() {
    // English: the template's own English tag, from the defaults.
    assert_eq!(
        languages(None, "en"),
        ["en-GB", "en-GB", "en-GB", "fr-FR", "nl-NL"]
    );
    // A language the template lacks: its usual region, since Word proofs no bare `de`.
    assert_eq!(
        languages(None, "de"),
        ["de-DE", "de-DE", "de-DE", "fr-FR", "nl-NL"]
    );
    // Polish has a usual region; a language with none known leaves the template as it is.
    assert_eq!(
        languages(None, "pl"),
        ["pl-PL", "pl-PL", "pl-PL", "fr-FR", "nl-NL"]
    );
    // Warned, since Word would proof nothing in a bare `eo`.
    let unchanged = ["en-GB", "fr-FR", "fr-FR", "fr-FR", "nl-NL"];
    for asked in [None, Some("eo")] {
        assert_eq!(languages(asked, "eo"), unchanged);
        let warnings = styles_with_language(asked, "eo").1;
        assert_eq!(
            warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
            ["TPL-14"]
        );
    }
    // The template proofs in the variant language already, or the variant has none.
    assert_eq!(languages(None, "fr"), unchanged);
    assert_eq!(languages(None, "und"), unchanged);
    assert!(styles_with_language(None, "und").1.is_empty());
}

/// A heading style proofing in English, a style that is not proofed and the code style,
/// both in English too (TPL-14).
const ENGLISH_STYLES: [&str; 3] = [
    r#"<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:rPr><w:lang w:val="en-US" w:eastAsia="ja-JP"/></w:rPr></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="Verbatim"><w:name w:val="Verbatim"/><w:rPr><w:noProof/><w:lang w:val="en-US"/></w:rPr></w:style>"#,
    r#"<w:style w:type="character" w:styleId="CodeChar"><w:name w:val="Code Char"/><w:rPr><w:lang w:val="en-US"/></w:rPr></w:style>"#,
];

/// A template proofing in French on `Normal`, with the styles `extra`.
fn french_template(extra: &[&str]) -> Vec<u8> {
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body><w:p/></w:body></w:document>"#
    );
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:lang w:val="fr-FR"/></w:rPr></w:style>{}</w:styles>"#,
        extra.concat()
    );
    build(&body, &styles, None)
}

/// [`profile`] with `align_proofing` set to `align`.
fn aligning(align: bool) -> Profile {
    Profile {
        align_proofing: align,
        ..profile()
    }
}

#[test]
fn tpl_14_styles_in_another_language_warn_until_the_option_aligns_them() {
    let template = french_template(&ENGLISH_STYLES);
    let warning = props::proofing_warning(&template, &aligning(false), "fr")
        .unwrap()
        .unwrap();
    assert_eq!(warning.id, "TPL-14");
    // The code style and the style that is not proofed never count.
    assert_eq!(warning.text.arg("styles"), Some("heading 2"));
    assert_eq!(warning.text.arg("lang"), Some("fr-FR"));
    assert!(
        warning.message.contains("align_proofing"),
        "{}",
        warning.message
    );
    // Silent when every proofed style agrees, and once the option is on.
    let agreeing = french_template(&ENGLISH_STYLES[1..]);
    assert_eq!(
        props::proofing_warning(&agreeing, &aligning(false), "fr").unwrap(),
        None
    );
    assert_eq!(
        props::proofing_warning(&template, &aligning(true), "fr").unwrap(),
        None
    );
    // In an English variant, the French template language is replaced: nothing to say.
    assert_eq!(
        props::proofing_warning(&template, &aligning(false), "en").unwrap(),
        None
    );
}

#[test]
fn tpl_14_align_proofing_gives_the_proofed_styles_the_document_language() {
    let template = french_template(&ENGLISH_STYLES);
    let styles = |align: bool, asked: Option<&str>| {
        let mut package = Package::open(&template).unwrap();
        let mut warnings = Vec::new();
        props::set_language(&mut package, &aligning(align), asked, "fr", &mut warnings).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        part(&package, "word/styles.xml")
    };
    let lang = |styles: &str, id: &str| {
        let style = style_xml(styles, id);
        let at = style.find(r#"<w:lang w:val=""#).unwrap() + r#"<w:lang w:val=""#.len();
        style[at..at + style[at..].find('"').unwrap()].to_owned()
    };
    // Off, as before: the heading keeps the language the template gives it.
    let off = styles(false, None);
    assert_eq!(lang(&off, "Heading2"), "en-US");
    // On, it takes the document language, its East Asian language kept; the style that
    // is not proofed and the code style keep theirs.
    let on = styles(true, None);
    assert!(style_xml(&on, "Heading2").contains(r#"<w:lang w:val="fr-FR" w:eastAsia="ja-JP"/>"#));
    assert_eq!(lang(&on, "Verbatim"), "en-US");
    assert_eq!(lang(&on, "CodeChar"), "en-US");
    // The language asked for the document wins, as for `Normal`.
    let german = styles(true, Some("de"));
    assert_eq!(lang(&german, "Normal"), "de-DE");
    assert_eq!(lang(&german, "Heading2"), "de-DE");
    assert_eq!(lang(&german, "Verbatim"), "en-US");
}

#[test]
fn property_target_sets_the_property_and_refreshes_its_fields() {
    let package = filled();
    let custom = part(&package, "docProps/custom.xml");
    assert!(custom.contains(r#"name="Client"><vt:lpwstr>ACME &amp; Co</vt:lpwstr>"#));
    let texts = texts(&package, "word/document.xml");
    let at = texts.iter().position(|t| t == "Client").unwrap();
    assert_eq!(texts[at + 1], "ACME & Co");
}

#[test]
fn content_control_target_shows_the_value_without_placeholder_look() {
    let xml = part(&filled(), "word/document.xml");
    assert!(xml.contains(
        r#"<w:sdtContent><w:p><w:r><w:t xml:space="preserve">Module facturation</w:t></w:r></w:p></w:sdtContent>"#
    ));
    assert!(!xml.contains("showingPlcHdr"));
}

#[test]
fn missing_targets_warn() {
    let mut profile = profile();
    profile.fields.get_mut("title").unwrap().target = Some(Target::Text {
        placeholder: "NOWHERE".into(),
        occurrence: None,
    });
    let fm = front_matter();
    let fields = resolve_fields(&profile, &fm, &[], false, "und")
        .unwrap()
        .value;
    let mut package = Package::open(&template()).unwrap();
    let warnings = fill(
        &mut package,
        &Context {
            profile: &profile,
            front_matter: &fm,
            authors: "",
            fields: &fields,
            date_lang: fm.lang.as_deref(),
            lang: "und",
            explicit_lang: None,
            now: now(),
        },
    )
    .unwrap()
    .warnings;
    let ids: Vec<&str> = warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TPL-01"]);
}

/// The template filled from `markdown`, with the warnings, `allow_missing` set.
fn filled_from(profile: &Profile, markdown: &str) -> (Package, Vec<Warning>) {
    let fm = front_matter::parse(markdown).unwrap().value.0;
    let fields = resolve_fields(profile, &fm, &[], true, "und")
        .unwrap()
        .value;
    let mut package = Package::open(&template()).unwrap();
    let warnings = fill(
        &mut package,
        &Context {
            profile,
            front_matter: &fm,
            authors: "",
            fields: &fields,
            date_lang: fm.lang.as_deref(),
            lang: "und",
            explicit_lang: None,
            now: now(),
        },
    )
    .unwrap()
    .warnings;
    (package, warnings)
}

#[test]
fn empty_optional_fields_clear_their_placeholder_silently() {
    let markdown = [
        "client: ACME & Co\n",
        "subtitle: Module facturation\n",
        "version: \"1.2\"\n",
    ]
    .iter()
    .fold(FRONT_MATTER.to_owned(), |md, line| md.replace(line, ""));
    let (package, warnings) = filled_from(&profile(), &markdown);
    assert_eq!(warnings, []);
    let texts = texts(&package, "word/document.xml");
    // `text:` keeps its label; `cc:` loses its placeholder; `prop:` is left as it is.
    assert!(texts.contains(&"Version : ".to_owned()), "{texts:?}");
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("x.yz") || t.contains("Click here"))
    );
    assert!(texts.contains(&"Client name".to_owned()));
    assert!(!part(&package, "word/document.xml").contains("showingPlcHdr"));
}

#[test]
fn an_empty_required_field_keeps_its_template_text_with_a_warning() {
    let mut profile = profile();
    profile.fields["title"].required = true;
    let (package, warnings) = filled_from(
        &profile,
        &FRONT_MATTER.replace("title: Spécifications\n", ""),
    );
    let ids: Vec<&str> = warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TPL-01"]);
    assert!(
        warnings[0]
            .message
            .contains("required field title has no value")
    );
    assert!(texts(&package, "word/document.xml").contains(&"TITRE".to_owned()));
}

#[test]
fn inspect_keys_drop_elisions_plurals_and_edge_stop_words() {
    let labels = format!(
        "{}{}",
        table(
            2,
            &[
                row(&[&p("Date d\u{2019}applicabilité"), &p("JJ/MM/AAAA")]),
                row(&[&p("Approbateur(s)"), &p("[Nom]")]),
                row(&[&p("Propriétaire du document"), &p("[Société]")]),
                row(&[&p("The owner of"), &p("[Owner]")]),
            ],
        ),
        p("Ce document est la propriété d'XXX"),
    );
    let document = document().replacen("<w:body>", &format!("<w:body>{labels}"), 1);
    let profile = inspect(&template_with(&document)).unwrap().value;
    for key in [
        "date-applicabilite",
        "approbateurs",
        "proprietaire-du-document",
        "owner",
        "propriete",
    ] {
        assert!(
            profile.fields.contains_key(key),
            "{key}: {:?}",
            profile.fields.keys()
        );
    }
    // The label a key comes from is kept as written, for the form and the starter.
    let label = |key: &str| profile.fields[key].label.clone();
    assert_eq!(
        label("date-applicabilite").as_deref(),
        Some("Date d\u{2019}applicabilité")
    );
    assert_eq!(label("approbateurs").as_deref(), Some("Approbateur(s)"));
    assert_eq!(label("accessibilite").as_deref(), Some("Accessibilité"));
    assert_eq!(label("propriete"), None, "a fragment of a sentence");
    assert_eq!(label("owner"), None);
}

/// TPL-05: a bracket placeholder of several words is a text field, not a date.
#[test]
fn tpl_05_a_bracket_placeholder_of_several_words_is_no_date() {
    let labels = table(
        2,
        &[row(&[&p("Vérificateur"), &p("[Nom du vérificateur]")])],
    );
    let document = document().replacen("<w:body>", &format!("<w:body>{labels}"), 1);
    let profile = inspect(&template_with(&document)).unwrap().value;
    let field = &profile.fields["verificateur"];
    assert_eq!(
        field.target.as_ref().unwrap().to_string(),
        "text:[Nom du vérificateur]"
    );
    assert_eq!(field.format, None);
}

#[test]
fn inspect_skips_the_whole_body_for_replace_all() {
    let document = document();
    let toc_start = document.find("<w:sdt><w:sdtPr><w:docPartObj>").unwrap();
    let toc_end = toc_start + document[toc_start..].find("</w:sdt>").unwrap() + "</w:sdt>".len();
    let without_toc = format!("{}{}", &document[..toc_start], &document[toc_end..]);
    // Without a Heading 1 either, nothing marks where the body starts.
    let without_heading = without_toc.replace(r#"w:val="Titre1""#, r#"w:val="Normal""#);
    let output = inspect(&template_with(&without_heading)).unwrap();
    assert_eq!(output.value.body.start, BodyStart::ReplaceAll);
    assert_eq!(output.warnings[0].id, "TPL-09");
    let keys: Vec<&str> = output.value.fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["date", "date-2"], "only header fields remain");
    assert_eq!(output.value.version_table, None);
}

#[test]
fn tpl_13_foreign_custom_xml_is_untouched() {
    let name = "customXml/item1.xml";
    let before = Package::open(&template())
        .unwrap()
        .part(name)
        .unwrap()
        .to_vec();
    let mut profile = profile();
    profile.id = "synthetic".into();
    let package = ProfilePackage::new(profile, template()).unwrap();
    let markdown = format!("{FRONT_MATTER}\nText.\n");
    let output = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &NoRenderer,
    )
    .unwrap();
    let after = Package::open(&output.value).unwrap();
    assert_eq!(after.part(name), Some(before.as_slice()));
}

#[test]
fn markdown_to_docx_gives_a_package_that_reopens_with_its_metadata() {
    let mut profile = profile();
    profile.id = "synthetic".into();
    profile.template = Some("template.docx".into());
    let package = ProfilePackage::new(profile, template()).unwrap();
    let markdown =
        format!("{FRONT_MATTER}\n# Introduction\n\nGenerated *body*.\n\n## Scope\n\nMore text.\n");
    let output = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &NoRenderer,
    )
    .unwrap();
    assert_eq!(output.warnings, []);

    let docx = Package::open(&output.value).unwrap();
    let document = part(&docx, "word/document.xml");
    let texts = texts(&docx, "word/document.xml");
    assert!(texts.contains(&"Generated body.".to_owned()));
    assert!(
        !texts.contains(&"Texte normal".to_owned()),
        "TPL-09: sample body removed"
    );
    assert!(document.contains(r#"w:name="_FormworkBody""#));
    // Bookmark ids are unique, and the body bookmark comes after every other id.
    let root = parse(&document).unwrap();
    let starts: Vec<(String, u32)> = root
        .descendants()
        .into_iter()
        .filter(|e| e.name == "w:bookmarkStart")
        .map(|e| {
            let id = e.attr(&document, "w:id").unwrap().parse().unwrap();
            (e.attr(&document, "w:name").unwrap(), id)
        })
        .collect();
    let body_id = starts
        .iter()
        .find(|(name, _)| name == "_FormworkBody")
        .unwrap()
        .1;
    assert!(
        starts
            .iter()
            .all(|(name, id)| name == "_FormworkBody" || *id < body_id)
    );
    // TPL-10: the template TOC links to the generated headings.
    let anchors: Vec<String> = root
        .descendants()
        .into_iter()
        .filter(|e| e.name == "w:hyperlink")
        .filter_map(|e| e.attr(&document, "w:anchor"))
        .collect();
    assert_eq!(anchors.len(), 2);
    assert!(
        anchors
            .iter()
            .all(|a| starts.iter().any(|(name, _)| name == a))
    );
    assert!(document.find("Generated").unwrap() > document.find("Table of Contents").unwrap());

    let metadata = read_metadata(&output.value).unwrap().unwrap();
    let reference = metadata.profile.unwrap();
    assert_eq!(reference.id, "synthetic");
    assert_eq!(reference.hash, package.hash);
    assert_eq!(reference.hash.len(), 64);
    assert_eq!(reference.lang.as_deref(), Some(package.lang.as_str()));
    assert!(metadata.front_matter.starts_with("title: Spécifications\n"));
    assert!(!metadata.front_matter.contains("---"));
    assert!(metadata.source.starts_with("\n# Introduction"));
    assert!(metadata.block_hashes.iter().any(|hash| hash.len() == 64));
}
