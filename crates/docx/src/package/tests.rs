//! Tests of reading and writing DOCX packages.

use super::metadata::DS_NAMESPACE;
use super::relationships::{DOCUMENT_MAIN, TEMPLATE_MAIN};
use super::*;
use formwork_core::EmbeddedMetadata;
use formwork_core::metadata::NAMESPACE;

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

fn zip_of(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (name, data) in parts {
        w.start_file(*name, o).unwrap();
        w.write_all(data.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// An archive that repeats a part name opens with one part of that name: the zip
/// reader keeps the data of the last entry.
#[test]
fn a_repeated_part_name_gives_one_part() {
    let mut bytes = zip_of(&[
        (CONTENT_TYPES, "<Types/>"),
        ("word/a.xml", "first"),
        ("word/b.xml", "second"),
    ]);
    // Rename `word/b.xml` to `word/a.xml` in its local and central headers.
    let from = b"word/b.xml";
    while let Some(at) = bytes.windows(from.len()).position(|w| w == from) {
        bytes[at + 5] = b'a';
    }
    let package = Package::open(&bytes).unwrap();
    assert_eq!(package.part("word/a.xml"), Some(&b"second"[..]));
    assert_eq!(package.parts.len(), 2);
}

/// The message of opening `parts` with one megabyte a part and two in all.
fn open_past_cap(parts: &[(&str, &str)]) -> String {
    let budget = Budget::new(MEGABYTE, 2 * MEGABYTE);
    Package::open_within(&zip_of(parts), budget)
        .unwrap_err()
        .to_string()
}

/// A part that declares more than the cap of one part fails, naming the part and the
/// cap. (`formwork_core::archive` tests a part that unpacks past what it declares.)
#[test]
fn a_part_past_the_cap_fails_naming_it() {
    let big = "0".repeat(MEGABYTE as usize + 1);
    let message = open_past_cap(&[(CONTENT_TYPES, "<Types/>"), ("word/big.xml", &big)]);
    assert!(
        message.contains("word/big.xml is larger than 1 MB unpacked"),
        "{message}"
    );
}

/// Parts within the cap of one part each still fail past the cap of all the parts.
#[test]
fn parts_past_the_total_cap_fail_naming_the_last() {
    let one = "0".repeat(MEGABYTE as usize);
    let message = open_past_cap(&[
        (CONTENT_TYPES, "<Types/>"),
        ("word/a.xml", &one),
        ("word/b.xml", &one),
    ]);
    assert!(
        message.contains("word/b.xml takes the parts of the file past 2 MB unpacked"),
        "{message}"
    );
}

fn rel(id: &str, ty: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{REL_BASE}/{ty}" Target="{target}"/>"#)
}

/// A tiny package with a localized heading style, numbering and a SharePoint part.
fn sample() -> Vec<u8> {
    let doc_rels = format!(
        r#"<Relationships xmlns="x">{}{}{}{}</Relationships>"#,
        rel("rId1", "styles", "styles.xml"),
        rel("rId2", "numbering", "numbering.xml"),
        rel("rId3", "customXml", "../customXml/item1.xml"),
        rel("rId4", "header", "header1.xml"),
    );
    let styles = format!(
        r#"<w:styles {W}><w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/></w:style><w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>"#
    );
    let numbering = format!(
        r#"<w:numbering {W}><w:abstractNum w:abstractNumId="3"/><w:num w:numId="1"><w:abstractNumId w:val="3"/></w:num></w:numbering>"#
    );
    let root_rels = format!(
        r#"<Relationships xmlns="x">{}</Relationships>"#,
        rel("rId1", "officeDocument", "word/document.xml")
    );
    zip_of(&[
        (
            CONTENT_TYPES,
            r#"<Types xmlns="x"><Default Extension="xml" ContentType="application/xml"/></Types>"#,
        ),
        (ROOT_RELS, &root_rels),
        ("word/document.xml", "<w:document/>"),
        ("word/_rels/document.xml.rels", &doc_rels),
        ("word/styles.xml", &styles),
        ("word/numbering.xml", &numbering),
        ("word/header1.xml", "<w:hdr/>"),
        (
            "customXml/item1.xml",
            r#"<sp:contentTypeSchema xmlns:sp="urn:sharepoint"/>"#,
        ),
    ])
}

#[test]
fn unchanged_round_trip_keeps_every_part() {
    let original = Package::open(&sample()).unwrap();
    let again = Package::open(&original.save().unwrap()).unwrap();
    assert_eq!(original.parts, again.parts);
}

#[test]
fn metadata_round_trip_keeps_foreign_custom_xml() {
    let mut pkg = Package::open(&sample()).unwrap();
    assert_eq!(pkg.metadata().unwrap(), None);
    let meta = EmbeddedMetadata {
        schema_version: 1,
        front_matter: "title: \"A & B\" <x>".into(),
        source: "```\ncode ]]> & <tag>\n```\n".into(),
        ..Default::default()
    };
    pkg.set_metadata(&meta).unwrap();
    let saved = Package::open(&pkg.save().unwrap()).unwrap();
    assert_eq!(saved.metadata().unwrap(), Some(meta.clone()));
    assert_eq!(
        saved.part_str("customXml/item1.xml"),
        Some(r#"<sp:contentTypeSchema xmlns:sp="urn:sharepoint"/>"#)
    );
    let content_types = saved.part_str(CONTENT_TYPES).unwrap();
    assert!(
        content_types.contains(
            r#"<Override PartName="/customXml/item2.xml" ContentType="application/xml"/>"#
        )
    );
    assert!(content_types.contains(r#"<Override PartName="/customXml/itemProps2.xml" ContentType="application/vnd.openxmlformats-officedocument.customXmlProperties+xml"/>"#));
    let doc_rels = saved.part_str("word/_rels/document.xml.rels").unwrap();
    assert!(doc_rels.contains(&format!(
        r#"Type="{REL_CUSTOM_XML}" Target="../customXml/item2.xml""#
    )));
    let item_rels = saved.part_str("customXml/_rels/item2.xml.rels").unwrap();
    assert!(item_rels.contains(&format!(
        r#"Type="{REL_BASE}/customXmlProps" Target="itemProps2.xml""#
    )));
    let props = saved.part_str("customXml/itemProps2.xml").unwrap();
    assert!(props.contains(&format!(r#"xmlns:ds="{DS_NAMESPACE}""#)));
    assert!(props.contains(&format!(r#"ds:uri="{NAMESPACE}""#)));

    // A second write with another value replaces the part instead of adding one.
    let mut again = saved;
    let changed = EmbeddedMetadata {
        source: "other".into(),
        ..meta
    };
    again.set_metadata(&changed).unwrap();
    assert_eq!(again.metadata().unwrap(), Some(changed));
    let formwork_parts = again
        .part_names()
        .filter(|n| n.starts_with("customXml/item") && n.ends_with(".xml"))
        .filter(|n| again.part_str(n).is_some_and(|x| x.contains("<formwork ")))
        .count();
    assert_eq!(formwork_parts, 1);
}

#[test]
fn self_closing_roots_accept_children() {
    let rels = expand_empty_root(r#"<?xml version="1.0"?><Relationships xmlns="x" />"#);
    assert_eq!(
        rels,
        r#"<?xml version="1.0"?><Relationships xmlns="x"></Relationships>"#
    );
    let styles = insert_before_root_end("<w:styles/>", "<w:style/>").unwrap();
    assert_eq!(styles, "<w:styles><w:style/></w:styles>");
    let kept = insert_before_root_end("<a><b/></a>", "<c/>").unwrap();
    assert_eq!(kept, "<a><b/><c/></a>");
}

#[test]
fn resolves_relationships_of_the_main_document() {
    let pkg = Package::open(&sample()).unwrap();
    assert_eq!(pkg.main_document().unwrap(), "word/document.xml");
    let headers = pkg
        .relationships_of_type("word/document.xml", &format!("{REL_BASE}/header"))
        .unwrap();
    assert_eq!(headers[0].target, "word/header1.xml");
    assert_eq!(
        relative_target("word/document.xml", "customXml/item2.xml"),
        "../customXml/item2.xml"
    );
}

#[test]
fn finds_style_by_builtin_name_not_id() {
    let mut pkg = Package::open(&sample()).unwrap();
    assert_eq!(
        pkg.find_style_id("Heading 1").unwrap().as_deref(),
        Some("Titre1")
    );
    assert_eq!(pkg.find_style_id("heading 2").unwrap(), None);
    pkg.add_style(
        r#"<w:style w:type="paragraph" w:styleId="Titre2"><w:name w:val="heading 2"/></w:style>"#,
    )
    .unwrap();
    assert_eq!(
        pkg.find_style_id("heading 2").unwrap().as_deref(),
        Some("Titre2")
    );
}

#[test]
fn numbering_instance_restarts_a_list() {
    let mut pkg = Package::open(&sample()).unwrap();
    assert_eq!(pkg.add_numbering_instance_at(3, 0, 5).unwrap(), 2);
    assert_eq!(pkg.add_numbering_instance_at(3, 2, 1).unwrap(), 3);
    let xml = pkg.part_str("word/numbering.xml").unwrap();
    assert!(xml.contains(
        r#"<w:num w:numId="2"><w:abstractNumId w:val="3"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/>"#
    ));
    assert!(xml.contains(r#"<w:lvlOverride w:ilvl="2"><w:startOverride w:val="1"/>"#));
    assert!(pkg.add_numbering_instance_at(9, 0, 1).is_err());
}

#[test]
fn template_main_part_is_declared_a_document() {
    let types = |main: &str| {
        format!(
            r#"<Types xmlns="x"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/styles.xml" ContentType="s"/>
<Override PartName="/word/document.xml" ContentType="{main}"/></Types>"#
        )
    };
    let mut pkg = Package::open(&sample()).unwrap();
    pkg.set_part(CONTENT_TYPES, types(TEMPLATE_MAIN).into_bytes());
    pkg.declare_document().unwrap();
    assert_eq!(pkg.part_str(CONTENT_TYPES).unwrap(), types(DOCUMENT_MAIN));
    // A document, or a type out of scope such as a macro-enabled template, stays.
    let macro_template = "application/vnd.ms-word.template.macroEnabledTemplate.main+xml";
    for main in [DOCUMENT_MAIN, macro_template] {
        pkg.set_part(CONTENT_TYPES, types(main).into_bytes());
        pkg.declare_document().unwrap();
        assert_eq!(pkg.part_str(CONTENT_TYPES).unwrap(), types(main));
    }
}

#[test]
fn rejects_legacy_doc_and_garbage() {
    let doc = [&OLE_MAGIC[..], &[0; 16]].concat();
    assert!(
        matches!(Package::open(&doc), Err(e @ Error::Unsupported(_)) if e.to_string().contains("encrypted"))
    );
    assert!(matches!(Package::open(b"not a zip"), Err(Error::Docx(_))));
}

/// Documents store these hashes: their form must not change.
#[test]
fn a_hash_is_the_sha_256_in_lowercase_hex() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
