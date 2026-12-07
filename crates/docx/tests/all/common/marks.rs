//! A synthetic French template with every case of the marking prototype (STUDY-74 §1.3):
//! a placeholder split over two runs after a bold label, two signature cells with the
//! same placeholder, dates in two formats, a list, legacy `[ ]` boxes split across runs,
//! checkbox controls, a placeholder in the header, and a control bound to SharePoint.
//! [`legacy_box`] makes the boxes of `AUTOTEXTLIST` fields, which are left unmarked. The profile that marks it, and the values of a document made
//! from it. All content is made up.

#![allow(dead_code, reason = "each test binary uses a few of the helpers")]

use formwork_core::Profile;
use formwork_core::profile::{Field, Target};

use super::controls::{NAMESPACES, checkbox, docx, p, r};
use super::{edit_parts, profile};

/// The part roots of the template: `w14` ignorable, `w15` not declared, as in a template
/// saved by Word 2010.
const ROOT: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" mc:Ignorable="w14""#;

/// The control bound to a SharePoint column, which marking never touches (R6). Its
/// binding declares every prefix of its XPath, as SharePoint writes it: LibreOffice 7.3
/// cannot load a document with custom XML whose binding uses an undeclared prefix.
pub const SHAREPOINT: &str = r#"<w:sdt><w:sdtPr><w:alias w:val="Client"/><w:tag w:val="ows_Client"/><w:id w:val="5101"/><w:dataBinding w:prefixMappings="xmlns:ns0='http://schemas.microsoft.com/office/2006/metadata/properties' xmlns:ns3='a7d2c6e4-5b1f-4c3a-9e8d-1f2a3b4c5d6e'" w:xpath="/ns0:properties[1]/documentManagement[1]/ns3:Client[1]" w:storeItemID="{6C1B0A51-7A0B-4C2E-9E43-3B0D7A1C5E11}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Client name</w:t></w:r></w:sdtContent></w:sdt>"#;

/// A legacy `AUTOTEXTLIST` box; the unchecked one is split across runs, as Word does.
pub fn legacy_box(checked: bool) -> String {
    let shown = if checked {
        r("[X]")
    } else {
        format!("{}{}{}", r("["), r(" "), r("]"))
    };
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> AUTOTEXTLIST \s "Case" \t "Cocher" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{shown}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
    )
}

/// A table cell 4500 twips wide, shaded, holding a centred paragraph of `text`.
fn signature_cell(text: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="E7EEF7"/></w:tcPr><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:tc>"#
    )
}

/// The body of the template.
pub fn body() -> String {
    let signatures = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
        signature_cell("Rédacteur"),
        signature_cell("Approbateur"),
        signature_cell("Prénom NOM et rôle"),
        signature_cell("Prénom NOM et rôle"),
    );
    [
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/><w:sz w:val="40"/></w:rPr><w:t>TITRE</w:t></w:r></w:p>"#.to_owned(),
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : </w:t></w:r><w:r><w:rPr><w:color w:val="1F4E79"/></w:rPr><w:t>x.</w:t></w:r><w:r><w:rPr><w:color w:val="1F4E79"/></w:rPr><w:t>yz</w:t></w:r></w:p>"#.to_owned(),
        p(&r("Date d’application : JJ/MM/AAAA")),
        p(&r("Fait à Lyon, le XX juin 2026.")),
        p(&r("Statut : [Statut]")),
        signatures,
        p(&format!(
            "{}{}{}{}{}",
            r("Accessibilité : "),
            r("[X] Libre "),
            r("["),
            r(" "),
            r("] Groupe [ ] Limitée")
        )),
        p(&format!(
            "{}{}{}{}{}",
            r("Diffusion : "),
            plain_checkbox(true),
            r(" Interne "),
            plain_checkbox(false),
            r(" Externe")
        )),
        p(&format!("{}{SHAREPOINT}", r("Client : "))),
        p(&r("{{body}}")),
    ]
    .concat()
}

/// A checkbox control without tag, as Word inserts it.
fn plain_checkbox(checked: bool) -> String {
    let tagged = checkbox("x", checked);
    let start = tagged.find("<w:tag").expect("a tag");
    let end = start + tagged[start..].find("/>").expect("closed tag") + 2;
    format!("{}{}", &tagged[..start], &tagged[end..])
}

/// The header of the template.
pub fn header() -> String {
    p(&r("Réf. : REF-XXXX"))
}

/// The plain template.
pub fn template() -> Vec<u8> {
    let docx = docx(&body(), &header(), &p(&r("Acme")));
    edit_parts(&docx, |_, xml| xml.replace(NAMESPACES, ROOT))
}

/// A field with this target, and its format, options and label.
pub fn field(target: Target, format: Option<&str>, options: &[&str], label: Option<&str>) -> Field {
    Field {
        target: Some(target),
        format: format.map(str::to_owned),
        options: options.iter().map(|o| o.to_string()).collect(),
        label: label.map(str::to_owned),
        ..Field::default()
    }
}

/// A `text:` target.
pub fn text(placeholder: &str, occurrence: Option<usize>) -> Target {
    Target::Text {
        placeholder: placeholder.into(),
        occurrence,
    }
}

/// The profile of the template, each field on its place in the text.
pub fn marks_profile() -> Profile {
    let mut profile = profile(
        "acme-marks",
        "Acme marks",
        formwork_core::profile::BodyStart::Marker,
    );
    let fields = [
        ("title", field(text("TITRE", None), None, &[], None)),
        (
            "version",
            field(text("x.yz", None), Some("x.yz"), &[], Some("Version")),
        ),
        (
            "date",
            field(
                text("JJ/MM/AAAA", None),
                Some("dd/MM/yyyy"),
                &[],
                Some("Date d’application"),
            ),
        ),
        (
            "signed",
            field(
                text("XX juin 2026", None),
                Some("d MMMM yyyy"),
                &[],
                Some("Signé le"),
            ),
        ),
        (
            "status",
            field(
                text("[Statut]", None),
                None,
                &["Brouillon", "Final"],
                Some("Statut"),
            ),
        ),
        (
            "author",
            field(
                text("Prénom NOM et rôle", Some(1)),
                None,
                &[],
                Some("Rédacteur"),
            ),
        ),
        (
            "approver",
            field(
                text("Prénom NOM et rôle", Some(2)),
                None,
                &[],
                Some("Approbateur"),
            ),
        ),
        (
            "access",
            field(
                Target::Choice("Accessibilité".into()),
                None,
                &["Libre", "Groupe", "Limitée"],
                None,
            ),
        ),
        (
            "diffusion",
            field(
                Target::Choice("Diffusion".into()),
                None,
                &["Interne", "Externe"],
                None,
            ),
        ),
        (
            "ref",
            field(text("REF-XXXX", None), None, &[], Some("Référence")),
        ),
    ];
    for (key, field) in fields {
        profile.fields.insert(key.into(), field);
    }
    profile
}

/// A document for the template, with a value for each field of [`marks_profile`].
pub const MARKDOWN: &str = "---
title: Plan Acme
version: 1.02
date: 2026-03-04
signed: 2026-06-12
status: Final
author: Ann Lee, rédactrice
approver: Max Bell, directeur
access: Groupe
diffusion: Externe
ref: REF-0042
---

Texte.
";

/// The template's values as [`MARKDOWN`] shows them, and as edited in Word, with the
/// front matter line each edit gives back.
pub const EDITS: [(&str, &str, &str); 8] = [
    ("Plan Acme", "Plan Orbis", "title: Plan Orbis\n"),
    (">1.02<", ">1.03<", "version: \"1.03\"\n"),
    (">04/03/2026<", ">05/03/2026<", "date: 2026-03-05\n"),
    (">12 juin 2026<", ">15 juin 2026<", "signed: 2026-06-15\n"),
    (">Final<", ">Brouillon<", "status: Brouillon\n"),
    (
        "Ann Lee, rédactrice",
        "Ann Bell, rédactrice",
        "author: Ann Bell, rédactrice\n",
    ),
    (
        "Max Bell, directeur",
        "Max Stone, directeur",
        "approver: Max Stone, directeur\n",
    ),
    (">REF-0042<", ">REF-0043<", "ref: REF-0043\n"),
];
