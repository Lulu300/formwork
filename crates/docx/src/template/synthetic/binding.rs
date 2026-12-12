//! Tests of content controls bound to custom XML (TPL-19): the synthetic template's
//! subtitle control gets a `w:dataBinding` to a made-up custom XML part.

use std::path::Path;

use formwork_core::ProfilePackage;

use super::{FRONT_MATTER, document, part, template_with};
use crate::inspect;
use crate::package::{Package, REL_BASE, REL_CUSTOM_XML};
use crate::{docx_to_markdown, markdown_to_docx};
use formwork_core::diagram::NoRenderer;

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
        &NoRenderer,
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
        &NoRenderer,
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

/// A content control titled `title` and tagged `tag`, bound to the node `xpath` of the
/// store `store_id` through the prefixes `mappings`, showing `text`, in its own paragraph.
fn bound_control(tag: &str, store_id: &str, mappings: &str, xpath: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:sdt><w:sdtPr><w:alias w:val="{tag}"/><w:tag w:val="{tag}"/><w:dataBinding w:prefixMappings="{mappings}" w:xpath="{xpath}" w:storeItemID="{store_id}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>{text}</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    )
}

/// The subtitle copy of the header: bound to the node of the cover's subtitle control.
fn subtitle_copy(text: &str) -> String {
    let mappings = "xmlns:ns0='urn:example:meta'";
    bound_control(
        "subtitle",
        STORE_ID,
        mappings,
        "/ns0:meta[1]/ns0:subtitle[1]",
        text,
    )
}

/// `docx` with `paragraph` added at the end of its header.
pub(super) fn with_header_paragraph(docx: &[u8], paragraph: &str) -> Vec<u8> {
    let mut package = Package::open(docx).unwrap();
    let header =
        part(&package, "word/header1.xml").replace("</w:hdr>", &format!("{paragraph}</w:hdr>"));
    package.set_part("word/header1.xml", header.into_bytes());
    package.save().unwrap()
}

/// The template whose subtitle control has a bound copy in the header, and the profile
/// `inspect` gives it.
fn two_copies_template() -> (Vec<u8>, ProfilePackage) {
    let template = with_header_paragraph(&template(STORE_ID), &subtitle_copy("Old subtitle"));
    let profile = inspect(&template).unwrap().value;
    let package = ProfilePackage::new(profile, template.clone()).unwrap();
    (template, package)
}

/// `docx` with the first `from` of each part replaced by its text: `(part, from, to)`.
pub(super) fn edited(docx: &[u8], edits: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut package = Package::open(docx).unwrap();
    for (name, from, to) in edits {
        let xml = part(&package, name);
        assert!(xml.contains(from), "{name} lacks {from}");
        package.set_part(name, xml.replacen(from, to, 1).into_bytes());
    }
    package.save().unwrap()
}

/// The Formwork output of [`two_copies_template`]: both copies and the store show
/// "Module facturation", which the field record holds too.
fn two_copies_output() -> (Vec<u8>, ProfilePackage) {
    let (template, package) = two_copies_template();
    let (output, warnings) = convert(template);
    assert_eq!(warnings, []);
    (output.save().unwrap(), package)
}

#[test]
fn tpl_38_a_markdown_conversion_fills_a_bound_copy_without_tag_or_title() {
    let mappings = "xmlns:ns0='urn:example:meta'";
    let unnamed = format!(
        r#"<w:p><w:sdt><w:sdtPr><w:dataBinding w:prefixMappings="{mappings}" w:xpath="/ns0:meta[1]/ns0:subtitle[1]" w:storeItemID="{STORE_ID}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Sample text</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    );
    let (output, warnings) = convert(with_header_paragraph(&template(STORE_ID), &unnamed));
    assert_eq!(warnings, []);
    let header = part(&output, HEADER);
    assert!(header.contains(">Module facturation</w:t>") && !header.contains("Sample text"));
    assert!(part(&output, ITEM).contains("<subtitle>Module facturation</subtitle>"));
}

/// FLD-04, TPL-38: a `STYLEREF` that reads an unnamed bound copy gets the synced value as
/// its stored result, not the template's sample text.
#[test]
fn fld_04_a_result_reads_the_bound_copy_after_the_sync() {
    let mappings = "xmlns:ns0='urn:example:meta'";
    let copy = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="CopyStyle"/></w:pPr><w:sdt><w:sdtPr><w:dataBinding w:prefixMappings="{mappings}" w:xpath="/ns0:meta[1]/ns0:subtitle[1]" w:storeItemID="{STORE_ID}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Sample text</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    );
    let field = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> STYLEREF "Copy Style" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>stale</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
    let template = with_header_paragraph(&template(STORE_ID), field);
    let mut package = Package::open(&template).unwrap();
    let document = part(&package, DOCUMENT).replacen("<w:body>", &format!("<w:body>{copy}"), 1);
    package.set_part(DOCUMENT, document.into_bytes());
    let styles = part(&package, "word/styles.xml").replace(
        "</w:styles>",
        r#"<w:style w:type="paragraph" w:styleId="CopyStyle"><w:name w:val="Copy Style"/></w:style></w:styles>"#,
    );
    package.set_part("word/styles.xml", styles.into_bytes());
    let (output, warnings) = convert(package.save().unwrap());
    assert_eq!(warnings, []);
    let header = part(&output, HEADER);
    assert!(header.contains(">Module facturation</w:t>") && !header.contains("Sample text"));
    assert!(!header.contains(">stale<"), "{header}");
}

const OLD: &str = ">Module facturation<";
const HEADER: &str = "word/header1.xml";
const DOCUMENT: &str = "word/document.xml";

/// The TPL-38 warnings among `warnings`.
fn tpl_38(warnings: &[formwork_core::Warning]) -> Vec<&formwork_core::Warning> {
    warnings.iter().filter(|w| w.id == "TPL-38").collect()
}

/// What the PDF copy of `docx` holds: the subtitle texts of the cover and the header and
/// the stored value, with the copy's warnings.
fn pdf_copy_of(docx: &[u8]) -> ([String; 3], Vec<formwork_core::Warning>) {
    let copy = crate::pdf_copy(docx).unwrap();
    let package = Package::open(&copy.value.expect("a copy")).unwrap();
    let text = |name: &str, from: &str| {
        let xml = part(&package, name);
        let at = xml.find(from).unwrap() + from.len();
        let open = at + xml[at..].find("<w:t>").or(xml[at..].find("<w:t ")).unwrap();
        let start = open + xml[open..].find('>').unwrap() + 1;
        xml[start..start + xml[start..].find('<').unwrap()].to_owned()
    };
    let stored = part(&package, ITEM);
    let stored = stored
        .split("<subtitle>")
        .nth(1)
        .unwrap()
        .split('<')
        .next()
        .unwrap();
    let texts = [
        text(DOCUMENT, r#"w:val="subtitle""#),
        text(HEADER, r#"w:val="subtitle""#),
        stored.to_owned(),
    ];
    (texts, copy.warnings)
}

#[test]
fn tpl_38_a_clean_file_gives_no_warning_and_no_pdf_copy() {
    let (output, package) = two_copies_output();
    let back = docx_to_markdown(&output, &package.profile, Path::new("b.md")).unwrap();
    assert_eq!(
        tpl_38(&back.warnings),
        Vec::<&formwork_core::Warning>::new()
    );
    let copy = crate::pdf_copy(&output).unwrap();
    assert!(copy.value.is_none() && copy.warnings.is_empty());
}

#[test]
fn tpl_38_an_edit_on_the_cover_wins_over_the_old_header_copy() {
    // LibreOffice writes the header's old value back to the store last.
    let (output, package) = two_copies_output();
    let docx = edited(&output, &[(DOCUMENT, OLD, ">Module paiement<")]);
    let back = docx_to_markdown(&docx, &package.profile, Path::new("b.md")).unwrap();
    assert!(back.value.markdown.contains("subtitle: Module paiement\n"));
    let synced = tpl_38(&back.warnings);
    assert_eq!(synced.len(), 1, "{:#?}", back.warnings);
    assert_eq!(synced[0].text.arg("new"), Some(r#""Module paiement""#));
    assert_eq!(synced[0].text.arg("old"), Some(r#""Module facturation""#));
    assert!(back.warnings.iter().any(|w| w.id == "WRD-11"));
    let (texts, warnings) = pdf_copy_of(&docx);
    assert_eq!(texts, ["Module paiement"; 3].map(str::to_owned));
    assert_eq!(warnings, synced.into_iter().cloned().collect::<Vec<_>>());
}

#[test]
fn tpl_38_a_new_stored_value_wins_over_copies_that_all_show_the_old_one() {
    let (output, package) = two_copies_output();
    let docx = edited(&output, &[(ITEM, "Module facturation", "Module paiement")]);
    let back = docx_to_markdown(&docx, &package.profile, Path::new("b.md")).unwrap();
    assert!(back.value.markdown.contains("subtitle: Module paiement\n"));
    assert_eq!(tpl_38(&back.warnings).len(), 1);
    let (texts, _) = pdf_copy_of(&docx);
    assert_eq!(texts, ["Module paiement"; 3].map(str::to_owned));
}

#[test]
fn tpl_38_two_different_edits_warn_with_both_and_keep_the_cover_one() {
    let (output, package) = two_copies_output();
    let docx = edited(
        &output,
        &[
            (DOCUMENT, OLD, ">Module paiement<"),
            (HEADER, OLD, ">Module relances<"),
        ],
    );
    let back = docx_to_markdown(&docx, &package.profile, Path::new("b.md")).unwrap();
    assert!(back.value.markdown.contains("subtitle: Module paiement\n"));
    let conflict = tpl_38(&back.warnings);
    assert_eq!(conflict.len(), 1);
    assert_eq!(
        conflict[0].text.arg("values"),
        Some(r#""Module paiement", "Module relances""#)
    );
    let (texts, _) = pdf_copy_of(&docx);
    assert_eq!(texts, ["Module paiement"; 3].map(str::to_owned));
}

#[test]
fn tpl_38_an_onlyoffice_edit_of_one_copy_wins_in_a_file_without_record() {
    // ONLYOFFICE leaves the store and the other copy as they were; the template has no
    // Formwork record, so the stored value is the one last written.
    let (template, _) = two_copies_template();
    let docx = edited(
        &template,
        &[
            (DOCUMENT, "<w:showingPlcHdr/>", ""),
            (DOCUMENT, ">Click here<", ">Old subtitle<"),
        ],
    );
    let clean = crate::pdf_copy(&docx).unwrap();
    assert!(clean.value.is_none(), "{:#?}", clean.warnings);
    let docx = edited(&docx, &[(DOCUMENT, ">Old subtitle<", ">8.8<")]);
    let (texts, warnings) = pdf_copy_of(&docx);
    assert_eq!(texts, ["8.8"; 3].map(str::to_owned));
    let synced = tpl_38(&warnings);
    assert_eq!(synced.len(), 1);
    assert_eq!(synced[0].text.arg("old"), Some(r#""Old subtitle""#));
    // The file itself is not changed.
    let cover = Package::open(&docx).unwrap();
    assert!(part(&cover, HEADER).contains(">Old subtitle<"));
}

#[test]
fn tpl_38_a_control_bound_to_the_core_title_syncs_the_property() {
    let mappings = "xmlns:ns0='http://purl.org/dc/elements/1.1/' xmlns:ns1='http://schemas.openxmlformats.org/package/2006/metadata/core-properties'";
    let title = |text: &str| {
        let xpath = "/ns1:coreProperties[1]/ns0:title[1]";
        bound_control(
            "Doc title",
            super::super::binding::CORE_STORE_ID,
            mappings,
            xpath,
            text,
        )
    };
    // In a file without record, a title edited on the control (LibreOffice does not
    // write it back) goes to the property.
    let plain = with_header_paragraph(&template(STORE_ID), &title("New title"));
    let copy = crate::pdf_copy(&plain).unwrap();
    assert_eq!(tpl_38(&copy.warnings).len(), 1, "{:#?}", copy.warnings);
    let package = Package::open(&copy.value.unwrap()).unwrap();
    assert!(part(&package, "docProps/core.xml").contains("<dc:title>New title</dc:title>"));

    // In a Formwork output, a control no field fills shows the title Formwork wrote to
    // the property (TPL-12), silently.
    let (output, _) = two_copies_output();
    let docx = with_header_paragraph(&output, &title("Corporate template"));
    let copy = crate::pdf_copy(&docx).unwrap();
    assert_eq!(copy.warnings, []);
    let package = Package::open(&copy.value.unwrap()).unwrap();
    assert!(part(&package, HEADER).contains(">Spécifications</w:t>"));
    assert!(part(&package, "docProps/core.xml").contains("<dc:title>Spécifications</dc:title>"));
}

/// SharePoint's properties part as an ONLYOFFICE save leaves it (TPL-39), shared with the
/// integration tests.
const BROKEN_PROPERTIES: &str = include_str!("../../../tests/all/common/broken-properties.xml");
/// The custom XML part of the synthetic template that stands for SharePoint's.
const SHAREPOINT: &str = "customXml/item1.xml";

/// The synthetic template, without bound controls, with `xml` as its SharePoint part.
fn with_sharepoint(xml: &str) -> Vec<u8> {
    let mut package = Package::open(&super::template()).unwrap();
    package.set_part(SHAREPOINT, xml.as_bytes().to_vec());
    package.save().unwrap()
}

#[test]
fn tpl_39_a_sharepoint_part_without_its_root_is_repaired_in_every_copy() {
    let broken = with_sharepoint(BROKEN_PROPERTIES);
    assert!(!crate::package::namespaces_hold(BROKEN_PROPERTIES));
    let check = crate::broken_properties_warning(&broken).unwrap().unwrap();
    assert_eq!(
        (check.id, check.text.arg("parts")),
        ("TPL-39", Some(SHAREPOINT))
    );
    let repaired = |package: &Package| {
        let xml = package.part_str(SHAREPOINT).unwrap().to_owned();
        assert!(crate::package::namespaces_hold(&xml), "{xml}");
        assert!(xml.starts_with(r#"<?xml version="1.0" encoding="utf-8"?><p:properties xmlns:p="#));
        assert!(xml.ends_with("</documentManagement></p:properties>"));
    };

    let copy = crate::pdf_copy(&broken).unwrap();
    let ids: Vec<&str> = copy.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TPL-39"]);
    repaired(&Package::open(&copy.value.unwrap()).unwrap());
    // The file itself is not changed.
    assert!(!crate::package::namespaces_hold(
        Package::open(&broken)
            .unwrap()
            .part_str(SHAREPOINT)
            .unwrap()
    ));

    let (output, warnings) = convert(broken);
    assert!(warnings.iter().any(|w| w.id == "TPL-39"), "{warnings:#?}");
    repaired(&output);
}

#[test]
fn tpl_39_a_part_that_lost_its_root_but_still_reads_is_left_alone() {
    let readable = BROKEN_PROPERTIES.replace(r#" xsi:nil="true""#, "");
    let template = with_sharepoint(&readable);
    assert_eq!(crate::broken_properties_warning(&template).unwrap(), None);
    assert!(crate::pdf_copy(&template).unwrap().value.is_none());
    let (output, warnings) = convert(template);
    assert!(warnings.iter().all(|w| w.id != "TPL-39"));
    assert_eq!(output.part_str(SHAREPOINT), Some(readable.as_str()));
}
