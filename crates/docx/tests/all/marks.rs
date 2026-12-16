//! Fields marked in the template (TPL-28, TPL-29, STUDY-74 §1.3): every case of the
//! prototype marks, fills and reads back; marking keeps the look, unmarking gives the
//! template back, and re-marking follows the profile.

use crate::common;

use std::sync::LazyLock;

use common::marks::{
    EDITS, MARKDOWN, SHAREPOINT, field, legacy_box, marks_profile, template, text,
};
use common::{back, convert, edit_parts, ids, minimal_docx, part, plain};
use formwork_core::Profile;
use formwork_core::profile::Target;
use formwork_docx::{Marked, inspect, mark, remark, unmark};
use regex::Regex;

/// The marked template of [`marks_profile`], and its profile with the targets marking gave.
fn marked() -> (Marked, Profile) {
    let output = mark(&template(), &marks_profile(), "fr").unwrap();
    assert!(output.warnings.is_empty(), "{:?}", output.warnings);
    let marked = output.value;
    let mut profile = marks_profile();
    for (key, target) in &marked.targets {
        profile.fields[key].target = Some(target.clone());
    }
    (marked, profile)
}

/// Each character of the runs of a part, with the properties of its run; a paragraph end
/// shows as a line break without properties.
fn look(xml: &str) -> Vec<(char, String)> {
    static RUN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<w:r(?:\s[^>]*)?>(.*?)</w:r>|</w:p>").unwrap());
    static PROPS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<w:rPr>.*?</w:rPr>").unwrap());
    static TEXT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<w:t(?:\s[^>]*)?>(.*?)</w:t>").unwrap());
    let mut out = Vec::new();
    for run in RUN.captures_iter(xml) {
        let Some(content) = run.get(1) else {
            out.push(('\n', String::new()));
            continue;
        };
        let props = PROPS.find(content.as_str()).map_or("", |m| m.as_str());
        for text in TEXT.captures_iter(content.as_str()) {
            out.extend(text[1].chars().map(|c| (c, props.to_owned())));
        }
    }
    out
}

/// The `w:body` of the main document of `docx`.
fn body(docx: &[u8]) -> String {
    let document = part(docx, "word/document.xml");
    document[document.find("<w:body>").unwrap()..].to_owned()
}

/// `xml` with every content control id left out, as `<w:id/>`.
fn without_ids(xml: &str) -> String {
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<w:id w:val="-?\d+"/>"#).unwrap());
    ID.replace_all(xml, "<w:id/>").into_owned()
}

/// The text of a part, a line per paragraph.
fn plain_text(xml: &str) -> String {
    look(xml).into_iter().map(|(c, _)| c).collect()
}

/// The tags of the content controls of a part, in order.
fn tags(xml: &str) -> Vec<String> {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<w:tag w:val="([^"]*)"/>"#).unwrap());
    TAG.captures_iter(xml).map(|c| c[1].to_owned()).collect()
}

#[test]
fn tpl_28_every_case_of_the_prototype_is_marked() {
    let (marked, _) = marked();
    let cc = |key: &str| Target::ContentControl(format!("formwork:{key}"));
    let expected: Vec<(String, Target)> = [
        ("access", Target::Choice("Accessibilité".into())),
        ("approver", cc("approver")),
        ("author", cc("author")),
        ("date", cc("date")),
        ("diffusion", Target::Choice("Diffusion".into())),
        ("ref", cc("ref")),
        ("signed", cc("signed")),
        ("status", cc("status")),
        ("title", cc("title")),
        ("version", cc("version")),
    ]
    .into_iter()
    .map(|(key, target)| (key.to_owned(), target))
    .collect();
    assert_eq!(marked.targets.into_iter().collect::<Vec<_>>(), expected);

    let document = without_ids(&part(&marked.template, "word/document.xml"));
    // `w15` is declared and ignorable, next to `w14`.
    assert!(
        document.contains(r#"xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml""#)
    );
    assert!(document.contains(r#"mc:Ignorable="w14 w15""#));
    // The placeholder runs only, each with its properties; the bold label stays out.
    assert!(document.contains(r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : </w:t></w:r><w:sdt><w:sdtPr><w:rPr><w:color w:val="1F4E79"/></w:rPr><w:alias w:val="Version"/><w:tag w:val="formwork:version"/><w:id/><w15:appearance w15:val="hidden"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:rPr><w:color w:val="1F4E79"/></w:rPr><w:t>x.</w:t></w:r><w:r><w:rPr><w:color w:val="1F4E79"/></w:rPr><w:t>yz</w:t></w:r></w:sdtContent></w:sdt></w:p>"#), "{document}");
    // A run split inside its text.
    assert!(document.contains(r#"<w:t xml:space="preserve">Date d’application : </w:t></w:r><w:sdt><w:sdtPr><w:alias w:val="Date d’application"/><w:tag w:val="formwork:date"/>"#));
    // Dates pick in the variant language, in the field's format.
    assert!(document.contains(r#"<w:date><w:dateFormat w:val="dd/MM/yyyy"/><w:lid w:val="fr-FR"/><w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date></w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve">JJ/MM/AAAA</w:t></w:r>"#));
    assert!(document.contains(r#"<w:dateFormat w:val="d MMMM yyyy"/><w:lid w:val="fr-FR"/>"#));
    assert!(document.contains(r#"<w:dropDownList><w:listItem w:displayText="Brouillon" w:value="Brouillon"/><w:listItem w:displayText="Final" w:value="Final"/></w:dropDownList></w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve">[Statut]</w:t></w:r>"#));
    // Whole cell paragraphs: one mark each, the cell and paragraph as they were.
    assert!(document.contains(r#"<w:shd w:val="clear" w:color="auto" w:fill="E7EEF7"/></w:tcPr><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:sdt><w:sdtPr><w:rPr><w:i/></w:rPr><w:alias w:val="Rédacteur"/><w:tag w:val="formwork:author"/>"#));
    // The legacy boxes and their option texts in one container without a type, the
    // label outside (D5).
    assert!(document.contains(r#"<w:t xml:space="preserve">Accessibilité : </w:t></w:r><w:sdt><w:sdtPr><w:alias w:val="access"/><w:tag w:val="formwork:access"/><w:id/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve">[X] Libre </w:t></w:r>"#), "{document}");
    assert!(document.contains(
        r#"<w:t xml:space="preserve">] Groupe [ ] Limitée</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    ));
    // Each checkbox control is tagged and hidden (STUDY-74 §7).
    let hidden_box = r#"<w:alias w:val="diffusion"/><w:tag w:val="formwork:diffusion"/><w:id/><w15:appearance w15:val="hidden"/><w14:checkbox>"#;
    assert_eq!(document.matches(hidden_box).count(), 2);
    let header = part(&marked.template, "word/header1.xml");
    assert_eq!(tags(&header), ["formwork:ref"]);
    assert!(header.contains(r#"mc:Ignorable="w14 w15""#));
    // The footer has no place: it stays as it was.
    assert_eq!(
        part(&marked.template, "word/footer1.xml"),
        part(&template(), "word/footer1.xml")
    );
    assert_eq!(
        tags(&document),
        [
            "formwork:title",
            "formwork:version",
            "formwork:date",
            "formwork:signed",
            "formwork:status",
            "formwork:author",
            "formwork:approver",
            "formwork:access",
            "formwork:diffusion",
            "formwork:diffusion",
            "ows_Client"
        ]
    );
}

#[test]
fn tpl_28_marking_keeps_every_character_and_its_run_properties() {
    let (marked, _) = marked();
    for name in ["word/document.xml", "word/header1.xml"] {
        assert_eq!(
            look(&part(&marked.template, name)),
            look(&part(&template(), name)),
            "{name}"
        );
    }
}

#[test]
fn tpl_28_a_sharepoint_bound_control_is_untouched() {
    let mut profile = marks_profile();
    profile.fields.insert(
        "client".into(),
        field(text("Client name", None), None, &[], None),
    );
    profile.fields.insert(
        "ows-client".into(),
        field(Target::ContentControl("ows_Client".into()), None, &[], None),
    );
    let output = mark(&template(), &profile, "fr").unwrap();
    assert_eq!(ids(&output.warnings), ["TPL-28"]);
    assert_eq!(output.warnings[0].text.arg("key"), Some("client"));
    assert!(!output.value.targets.contains_key("client"));
    assert!(!output.value.targets.contains_key("ows-client"));
    let document = part(&output.value.template, "word/document.xml");
    assert!(document.contains(&format!(
        "<w:t xml:space=\"preserve\">Client : </w:t></w:r>{SHAREPOINT}</w:p>"
    )));
}

/// TPL-30: the SharePoint binding declares its prefixes, so the template is silent; the
/// same binding without `ns3` declared is named with that prefix.
#[test]
fn tpl_30_only_an_undeclared_binding_prefix_warns() {
    assert_eq!(formwork_docx::binding_warning(&template()).unwrap(), None);
    let undeclared = edit_parts(&template(), |_, xml| {
        xml.replace(" xmlns:ns3='a7d2c6e4-5b1f-4c3a-9e8d-1f2a3b4c5d6e'", "")
    });
    let warning = formwork_docx::binding_warning(&undeclared)
        .unwrap()
        .unwrap();
    assert_eq!(warning.id, "TPL-30");
    assert_eq!(warning.text.arg("controls"), Some("Client (ns3)"));
}

#[test]
fn tpl_28_every_case_fills_and_reads_back() {
    let (marked, profile) = marked();
    // With the targets marking gave, and with the `text:` targets of before.
    for profile in [profile, marks_profile()] {
        let (output, warnings) = convert(profile.clone(), marked.template.clone(), MARKDOWN);
        assert!(warnings.is_empty(), "{warnings:?}");
        let document = part(&output, "word/document.xml");
        // LibreOffice 7.3 cannot load a document with custom XML (the Formwork metadata)
        // whose data binding uses an undeclared prefix: the SharePoint binding declares
        // `ns3`, and the output keeps it as written.
        assert!(SHAREPOINT.contains("xmlns:ns3=") && SHAREPOINT.contains("/ns3:Client"));
        assert!(document.contains(SHAREPOINT));
        for (shown, ..) in EDITS {
            let part_name = if shown.contains("REF") {
                "word/header1.xml"
            } else {
                "word/document.xml"
            };
            assert!(
                part(&output, part_name).contains(shown),
                "{shown} not in the output"
            );
        }
        // The values stay in their marks (D4), the boxes are ticked.
        assert!(document.contains(r#"<w:tag w:val="formwork:status"/>"#));
        assert!(
            plain_text(&document).contains("Accessibilité : [ ] Libre [X] Groupe [ ] Limitée\n")
        );
        assert!(plain_text(&document).contains("Diffusion : ☐ Interne ☒ Externe\n"));
        let (markdown, warnings) = back(&output, &profile);
        assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
        assert!(markdown.contains("access: Groupe\n"), "{markdown}");

        let edited = edit_parts(&output, |_, mut xml| {
            for (shown, edited, _) in EDITS {
                xml = xml.replace(shown, edited);
            }
            xml.replace(
                r#"<w14:checked w14:val="1"/>"#,
                r#"<w14:checked w14:val="2"/>"#,
            )
            .replace(
                r#"<w14:checked w14:val="0"/>"#,
                r#"<w14:checked w14:val="1"/>"#,
            )
            .replace(
                r#"<w14:checked w14:val="2"/>"#,
                r#"<w14:checked w14:val="0"/>"#,
            )
        });
        let (markdown, _) = back(&edited, &profile);
        for (.., line) in EDITS {
            assert!(markdown.contains(line), "{line} not in {markdown}");
        }
        assert!(markdown.contains("diffusion: Interne\n"), "{markdown}");
    }
}

#[test]
fn tpl_28_a_marked_template_inspects_by_its_marks() {
    let (marked, profile) = marked();
    let inspected = inspect(&marked.template).unwrap().value;
    for (key, field) in &profile.fields {
        let found = &inspected.fields[key];
        assert_eq!(found.target, field.target, "{key}");
    }
    assert_eq!(
        inspected.fields["date"].format.as_deref(),
        Some("dd/MM/yyyy")
    );
    assert_eq!(
        inspected.fields["signed"].format.as_deref(),
        Some("d MMMM yyyy")
    );
    assert_eq!(inspected.fields["status"].options, ["Brouillon", "Final"]);
}

#[test]
fn tpl_29_unmark_gives_the_template_back() {
    let (marked, _) = marked();
    let plain = unmark(&marked.template).unwrap();
    // Every character with its run properties; the controls are gone, but those of
    // other tools, and the runs marking split are joined again. Runs joined that were
    // apart in the template have the same properties: only the label of the boxes.
    assert_eq!(
        body(&plain),
        body(&template()).replace(
            r#"Accessibilité : </w:t></w:r><w:r><w:t xml:space="preserve">[X]"#,
            "Accessibilité : [X]"
        )
    );
    assert_eq!(
        look(&part(&plain, "word/document.xml")),
        look(&part(&template(), "word/document.xml"))
    );
    let header = part(&plain, "word/header1.xml");
    assert_eq!(&header[header.find("<w:p>").unwrap()..], {
        let original = part(&template(), "word/header1.xml");
        original[original.find("<w:p>").unwrap()..].to_owned()
    });
    // Nothing else to take off; the body marker and other tools' controls stay.
    assert_eq!(unmark(&plain).unwrap(), plain);
    let marker = r#"<w:sdt><w:sdtPr><w:tag w:val="formwork:body"/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>x</w:t></w:r></w:p></w:sdtContent></w:sdt>"#;
    let docx = minimal_docx(marker);
    assert_eq!(unmark(&docx).unwrap(), docx);
}

#[test]
fn tpl_29_marking_twice_or_re_marking_changes_nothing() {
    let (marked, profile) = marked();
    let again = mark(&marked.template, &marks_profile(), "fr").unwrap();
    assert!(again.warnings.is_empty(), "{:?}", again.warnings);
    assert_eq!(again.value, marked);
    for profile in [&profile, &marks_profile()] {
        let output = remark(&marked.template, profile, "fr").unwrap();
        assert!(output.warnings.is_empty(), "{:?}", output.warnings);
        assert_eq!(output.value.template, marked.template);
        assert_eq!(output.value.targets, marked.targets);
    }
}

#[test]
fn tpl_29_remark_retags_rewrites_and_moves_marks() {
    let (marked, mut profile) = marked();
    // A renamed key keeps the target of its marks, which take the new key.
    let version = profile.fields.shift_remove("version").unwrap();
    profile.fields.insert("release".into(), version);
    profile.fields["date"].format = Some("d MMMM yyyy".into());
    profile.fields["status"].options = vec!["Brouillon".into(), "Validé".into()];
    profile.fields["title"].label = Some("Titre du document".into());
    // `signed` moves to another text; `ref` is disabled; `author` is gone.
    profile.fields["signed"].target = Some(text("Lyon", None));
    profile.fields["ref"].disabled = true;
    profile.fields.shift_remove("author");
    let output = remark(&marked.template, &profile, "fr").unwrap();
    assert!(output.warnings.is_empty(), "{:?}", output.warnings);
    let remarked = output.value;
    assert_eq!(
        remarked.targets["release"],
        Target::ContentControl("formwork:release".into())
    );
    assert_eq!(
        remarked.targets["signed"],
        Target::ContentControl("formwork:signed".into())
    );
    assert!(!remarked.targets.contains_key("ref"));
    let document = part(&remarked.template, "word/document.xml");
    assert_eq!(
        tags(&document),
        [
            "formwork:title",
            "formwork:release",
            "formwork:date",
            "formwork:signed",
            "formwork:status",
            "formwork:approver",
            "formwork:access",
            "formwork:diffusion",
            "formwork:diffusion",
            "ows_Client"
        ]
    );
    assert!(document.contains(r#"<w:alias w:val="Titre du document"/>"#));
    assert!(document.contains(
        r#"<w:dateFormat w:val="d MMMM yyyy"/><w:lid w:val="fr-FR"/><w:storeMappedDataAs"#
    ));
    assert!(document.contains(r#"<w:listItem w:displayText="Validé" w:value="Validé"/>"#));
    // The marks taken off leave their text and look, their runs joined again.
    assert_eq!(
        look(&document),
        look(&part(&template(), "word/document.xml"))
    );
    assert!(document.contains(r#"<w:t xml:space="preserve">Lyon</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t xml:space="preserve">, le XX juin 2026.</w:t></w:r></w:p>"#), "{document}");
    assert!(
        document
            .contains(r#"<w:t xml:space="preserve">Prénom NOM et rôle</w:t></w:r></w:p></w:tc>"#)
    );
    // The disabled field keeps its mark.
    assert_eq!(
        tags(&part(&remarked.template, "word/header1.xml")),
        ["formwork:ref"]
    );
}

#[test]
fn tpl_41_a_field_of_several_values_with_options_is_marked_as_multi_line_text() {
    const MULTI_LINE: &str = r#"<w:text w:multiLine="1"/></w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve">[Statut]</w:t>"#;
    const LIST: &str =
        r#"<w:dropDownList><w:listItem w:displayText="Brouillon" w:value="Brouillon"/>"#;
    let status = |template: &[u8]| {
        let document = part(template, "word/document.xml");
        let start = document
            .find(r#"<w:tag w:val="formwork:status"/>"#)
            .unwrap();
        document[start..start + document[start..].find("</w:sdt>").unwrap()].to_owned()
    };
    let mut profile = marks_profile();
    profile.fields["status"].multiple = true;
    let first = mark(&template(), &profile, "fr").unwrap().value;
    assert!(status(&first.template).contains(MULTI_LINE));

    // A drop-down list made earlier turns into text when the field takes several values,
    // and back into a list when it no longer does; a second pass changes nothing.
    let (listed, mut profile) = marked();
    assert!(status(&listed.template).contains(LIST));
    profile.fields["status"].multiple = true;
    let text = remark(&listed.template, &profile, "fr")
        .unwrap()
        .value
        .template;
    assert!(status(&text).contains(MULTI_LINE), "{}", status(&text));
    assert!(!status(&text).contains("w:dropDownList"));
    let again = remark(&text, &profile, "fr").unwrap().value.template;
    assert_eq!(again, text);
    profile.fields["status"].multiple = false;
    let back = remark(&text, &profile, "fr").unwrap().value.template;
    assert!(status(&back).contains(LIST), "{}", status(&back));

    // One line separated by commas keeps a single-line text control.
    profile.fields["status"].multiple = true;
    profile.fields["status"].join = Some(formwork_core::profile::Join::Comma);
    let comma = remark(&listed.template, &profile, "fr")
        .unwrap()
        .value
        .template;
    assert!(
        status(&comma).contains("<w:text/></w:sdtPr>"),
        "{}",
        status(&comma)
    );
}

#[test]
fn tpl_41_a_date_field_of_several_values_is_marked_as_multi_line_text() {
    // The properties of the mark of `signed`, a date field.
    let signed = |template: &[u8]| {
        let document = part(template, "word/document.xml");
        let start = document
            .find(r#"<w:tag w:val="formwork:signed"/>"#)
            .unwrap();
        document[start..start + document[start..].find("</w:sdtPr>").unwrap()].to_owned()
    };
    let mut profile = marks_profile();
    profile.fields["signed"].multiple = true;
    let first = mark(&template(), &profile, "fr").unwrap().value;
    assert!(signed(&first.template).ends_with(r#"<w:text w:multiLine="1"/>"#));

    // A date picker made earlier turns into text, and back into a date picker.
    let (picker, mut profile) = marked();
    assert!(signed(&picker.template).contains("<w:date>"));
    profile.fields["signed"].multiple = true;
    let text = remark(&picker.template, &profile, "fr")
        .unwrap()
        .value
        .template;
    assert!(
        signed(&text).ends_with(r#"<w:text w:multiLine="1"/>"#),
        "{}",
        signed(&text)
    );
    assert_eq!(remark(&text, &profile, "fr").unwrap().value.template, text);
    profile.fields["signed"].multiple = false;
    let back = remark(&text, &profile, "fr").unwrap().value.template;
    assert!(
        signed(&back).contains(r#"<w:dateFormat w:val="d MMMM yyyy"/>"#),
        "{}",
        signed(&back)
    );
}

#[test]
fn tpl_41_multiple_on_a_single_value_source_keeps_the_date_picker() {
    // A hand-written `multiple: true` on a field that reads `date` changes nothing.
    let mut profile = marks_profile();
    profile.fields["signed"].source = Some("date".into());
    profile.fields["signed"].multiple = true;
    let first = mark(&template(), &profile, "fr").unwrap().value;
    let document = part(&first.template, "word/document.xml");
    let start = document
        .find(r#"<w:tag w:val="formwork:signed"/>"#)
        .unwrap();
    assert!(
        document[start..start + document[start..].find("</w:sdtPr>").unwrap()].contains("<w:date>")
    );
    // A save that marks again leaves it as it is.
    let again = remark(&first.template, &profile, "fr")
        .unwrap()
        .value
        .template;
    assert_eq!(again, first.template);
}

#[test]
fn tpl_29_a_place_split_into_its_own_field_retags_its_mark() {
    let mut profile = marks_profile();
    profile.fields.shift_remove("approver");
    profile.fields["author"].target = Some(text("Prénom NOM et rôle", None));
    let first = mark(&template(), &profile, "fr").unwrap().value;
    let document = part(&first.template, "word/document.xml");
    assert_eq!(
        document
            .matches(r#"<w:tag w:val="formwork:author"/>"#)
            .count(),
        2
    );

    profile.fields["author"].target = first.targets.get("author").cloned();
    profile.fields.insert(
        "approver".into(),
        field(
            text("Prénom NOM et rôle", Some(2)),
            None,
            &[],
            Some("Approbateur"),
        ),
    );
    let output = remark(&first.template, &profile, "fr").unwrap();
    assert!(output.warnings.is_empty(), "{:?}", output.warnings);
    let document = part(&output.value.template, "word/document.xml");
    assert_eq!(
        document
            .matches(r#"<w:tag w:val="formwork:author"/>"#)
            .count(),
        1
    );
    assert!(
        document.contains(r#"<w:alias w:val="Approbateur"/><w:tag w:val="formwork:approver"/>"#)
    );
    assert_eq!(
        output.value.targets["approver"],
        Target::ContentControl("formwork:approver".into())
    );
}

/// A checkbox control tagged like a text mark, as a hand-tagged template can have: the
/// places listing does not number it, so neither does `cc:formwork:<key>#n`.
#[test]
fn tpl_29_numbered_marks_skip_a_checkbox_with_the_same_tag() {
    let mut profile = marks_profile();
    profile.fields.shift_remove("approver");
    profile.fields["author"].target = Some(text("Prénom NOM et rôle", None));
    let first = mark(&template(), &profile, "fr").unwrap().value;
    let checkbox = r#"<w:p><w:sdt><w:sdtPr><w:tag w:val="formwork:author"/><w14:checkbox xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w14:checked w14:val="0"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>X</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
    let tagged = edit_parts(&first.template, |name, xml| match name {
        "word/document.xml" => xml.replacen("<w:body>", &format!("<w:body>{checkbox}"), 1),
        _ => xml,
    });

    let control = |n: usize| Some(Target::ContentControl(format!("formwork:author#{n}")));
    profile.fields["author"].target = control(1);
    profile.fields.insert(
        "approver".into(),
        field(control(2).unwrap(), None, &[], Some("Approbateur")),
    );
    let output = remark(&tagged, &profile, "fr").unwrap();
    assert!(output.warnings.is_empty(), "{:?}", output.warnings);
    let document = part(&output.value.template, "word/document.xml");
    // The checkbox is no place `#1` counts: no field claims it, so marking takes its tag
    // off, and the two text controls are the first and the second.
    let first_control = &document[document.find("<w:sdt>").unwrap()..];
    let first_control = &first_control[..first_control.find("</w:sdt>").unwrap()];
    assert!(first_control.contains("w14:checkbox") && !first_control.contains("formwork:"));
    for key in ["author", "approver"] {
        let tag = format!(r#"<w:tag w:val="formwork:{key}"/>"#);
        assert_eq!(document.matches(&tag).count(), 1, "{key}");
    }
}

#[test]
fn tpl_28_places_that_cannot_be_marked_warn() {
    let repeating = r#"<w:sdt><w:sdtPr><w:id w:val="1"/><w15:repeatingSection/></w:sdtPr><w:sdtContent><w:sdt><w:sdtPr><w:id w:val="2"/><w15:repeatingSectionItem/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>NOM</w:t></w:r></w:p></w:sdtContent></w:sdt></w:sdtContent></w:sdt>"#;
    let across = r#"<w:p><w:r><w:t xml:space="preserve">Page CODE</w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
    let template = minimal_docx(&format!(
        "{repeating}{across}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>"
    ));
    let mut profile = common::profile("t", "T", formwork_core::profile::BodyStart::Marker);
    profile
        .fields
        .insert("name".into(), field(text("NOM", None), None, &[], None));
    profile
        .fields
        .insert("code".into(), field(text("CODE1", None), None, &[], None));
    let output = mark(&template, &profile, "fr").unwrap();
    let keys: Vec<(&str, Option<&str>)> = output
        .warnings
        .iter()
        .map(|w| (w.text.key(), w.text.arg("key")))
        .collect();
    assert_eq!(
        keys,
        [
            ("TPL-28.repeating", Some("name")),
            ("TPL-28.split", Some("code"))
        ]
    );
    assert!(output.value.targets.is_empty());
    assert_eq!(output.value.template, template);
}

#[test]
fn tpl_28_boxes_made_by_autotextlist_fields_stay_unmarked() {
    // R7: LibreOffice shows such boxes with other spacing inside a container.
    let boxes = format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">Accessibilité : </w:t></w:r>{}<w:r><w:t xml:space=\"preserve\"> Libre </w:t></w:r>{}<w:r><w:t xml:space=\"preserve\"> Groupe</w:t></w:r></w:p>",
        legacy_box(true),
        legacy_box(false)
    );
    let template = minimal_docx(&format!(
        "{boxes}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>"
    ));
    let mut profile = common::profile("t", "T", formwork_core::profile::BodyStart::Marker);
    let access = field(
        Target::Choice("Accessibilité".into()),
        None,
        &["Libre", "Groupe"],
        None,
    );
    profile.fields.insert("access".into(), access);
    let output = mark(&template, &profile, "fr").unwrap();
    assert_eq!(ids(&output.warnings), ["TPL-28"]);
    assert_eq!(output.warnings[0].text.key(), "TPL-28.field-boxes");
    assert!(output.value.targets.is_empty());
    assert_eq!(output.value.template, template);
    // The group is still found by its label.
    let (docx, warnings) = convert(profile, template, "---\naccess: Groupe\n---\n\nTexte.\n");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(plain_text(&part(&docx, "word/document.xml")).contains("[ ] Libre [X] Groupe"));
}

#[test]
fn wrd_09_plain_mode_reads_the_marked_fields() {
    let (marked, profile) = marked();
    let (output, _) = convert(profile.clone(), marked.template.clone(), MARKDOWN);
    let (markdown, warnings) = back(&plain(&output), &profile);
    assert_eq!(
        markdown,
        "---
author:
  - Ann Lee
  - rédactrice
date: 2026-03-04
version: \"1.02\"
status: Final
signed: 2026-06-12
approver: Max Bell, directeur
access: Groupe
diffusion: Externe
ref: REF-0042
---

# Plan Acme

Texte.
"
    );
    // The author holding a comma cannot be told from two authors.
    assert_eq!(keys(&warnings), ["WRD-09.split"]);

    // Two options checked for one value: the field is left out.
    let both = edit_parts(&plain(&output), |_, xml| {
        xml.replace(
            r#"<w14:checked w14:val="0"/>"#,
            r#"<w14:checked w14:val="1"/>"#,
        )
    });
    let (markdown, warnings) = back(&both, &profile);
    assert!(!markdown.contains("diffusion:"), "{markdown}");
    assert_eq!(keys(&warnings), ["WRD-09.split", "WRD-09.several-options"]);

    // Unmarked, the places in the text cannot be found without their record; the title
    // comes from the Title property.
    let unmarked = marks_profile();
    let (output, _) = convert(unmarked.clone(), template(), MARKDOWN);
    let (markdown, warnings) = back(&plain(&output), &unmarked);
    assert_eq!(
        markdown,
        "---\naccess: Groupe\ndiffusion: Externe\n---\n\n# Plan Acme\n\nTexte.\n"
    );
    assert_eq!(keys(&warnings), ["WRD-09.text-fields"]);
    assert_eq!(
        warnings[0].text.arg("fields"),
        Some("version, date, signed, status, author, approver, ref")
    );
}

/// The catalog keys of `warnings`, in order.
fn keys(warnings: &[formwork_core::Warning]) -> Vec<&'static str> {
    warnings.iter().map(|w| w.text.key()).collect()
}
