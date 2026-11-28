//! Tests of content controls bound to custom XML (TPL-19): the synthetic template's
//! subtitle control gets a `w:dataBinding` to a made-up custom XML part.

use std::path::Path;

use formwork_core::ProfilePackage;

use super::{FRONT_MATTER, document, part, template_with};
use crate::diagram::testing::NoDiagrams;
use crate::inspect;
use crate::package::{Package, REL_BASE, REL_CUSTOM_XML};
use crate::{docx_to_markdown, markdown_to_docx};

const STORE_ID: &str = "{0F0F0F0F-1111-4222-8333-444455556666}";
const ITEM: &str = "customXml/item2.xml";
const BOUND_ITEM: &str = r#"<?xml version="1.0" encoding="UTF-8"?><meta xmlns="urn:example:meta"><subtitle>Old subtitle</subtitle><other>Kept</other></meta>"#;

/// The synthetic template whose subtitle control is bound to `store_id`.
fn template(store_id: &str) -> Vec<u8> {
    let binding = format!(
        r#"<w:showingPlcHdr/><w:dataBinding w:prefixMappings="xmlns:ns0='urn:example:meta'" w:xpath="/ns0:meta[1]/ns0:subtitle[1]" w:storeItemID="{store_id}"/>"#
    );
    let document = document().replace("<w:showingPlcHdr/>", &binding);
    let mut package = Package::open(&template_with(&document)).unwrap();
    let main = package.main_document().unwrap();
    package
        .add_part(
            ITEM,
            "application/xml",
            &main,
            REL_CUSTOM_XML,
            BOUND_ITEM.as_bytes().to_vec(),
        )
        .unwrap();
    let props = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ds:datastoreItem ds:itemID="{STORE_ID}" xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml"/>"#
    );
    package
        .add_part(
            "customXml/itemProps2.xml",
            "application/vnd.openxmlformats-officedocument.customXmlProperties+xml",
            ITEM,
            &format!("{REL_BASE}/customXmlProps"),
            props.into_bytes(),
        )
        .unwrap();
    package.save().unwrap()
}

fn convert(template: Vec<u8>) -> (Package, Vec<formwork_core::Warning>) {
    let profile = inspect(&template).unwrap().value;
    let package = ProfilePackage::new(profile, template).unwrap();
    let markdown = format!("{FRONT_MATTER}\nText.\n");
    let output = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &NoDiagrams,
    )
    .unwrap();
    (Package::open(&output.value).unwrap(), output.warnings)
}

#[test]
fn tpl_19_a_bound_control_keeps_its_binding_and_updates_the_bound_node() {
    let (package, warnings) = convert(template(STORE_ID));
    assert_eq!(warnings, []);
    let document = part(&package, "word/document.xml");
    assert!(document.contains(r#"w:xpath="/ns0:meta[1]/ns0:subtitle[1]""#));
    assert!(document.contains("Module facturation"));
    assert!(!document.contains("Click here") && !document.contains("showingPlcHdr"));
    assert_eq!(
        part(&package, ITEM),
        BOUND_ITEM.replace("Old subtitle", "Module facturation")
    );
}

#[test]
fn tpl_19_a_binding_to_a_missing_store_is_dropped_with_a_warning() {
    let (package, warnings) = convert(template("{00000000-0000-4000-8000-000000000000}"));
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].id, "TPL-19");
    let document = part(&package, "word/document.xml");
    assert!(!document.contains("w:dataBinding") && document.contains("Module facturation"));
    assert_eq!(part(&package, ITEM), BOUND_ITEM);
}

#[test]
fn tpl_19_wrd_11_a_bound_control_is_read_back_from_its_text() {
    let template = template(STORE_ID);
    let profile = inspect(&template).unwrap().value;
    let package = ProfilePackage::new(profile, template).unwrap();
    let markdown = format!("{FRONT_MATTER}\nText.\n");
    let docx = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &NoDiagrams,
    )
    .unwrap();
    let mut edited = Package::open(&docx.value).unwrap();
    let document =
        part(&edited, "word/document.xml").replacen(">Module facturation<", ">Module paiement<", 1);
    edited.set_part("word/document.xml", document.into_bytes());
    // The bound node still holds the old value: the control text wins.
    let back = docx_to_markdown(&edited.save().unwrap(), &package.profile, Path::new("b.md"));
    let markdown = back.unwrap().value.markdown;
    assert!(
        markdown.contains("subtitle: Module paiement\n"),
        "{markdown}"
    );
}
