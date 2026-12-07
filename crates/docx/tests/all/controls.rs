//! Fields read from Word content controls and from `formwork:` marks (TPL-24 to TPL-27,
//! STUDY-74 §1.1): each control type inspects, fills and reads back.

use crate::common;

use common::controls::{
    BODY_MARKER, REPEATING, checkbox, controls_footer, controls_header, controls_template, date,
    docx, p, r, sdt_run,
};
use common::{back, convert, edit_parts, ids, part};
use formwork_core::profile::{BodyStart, Field, Target};
use formwork_docx::{PlaceKind, inspect, template_places};

const MARKDOWN: &str = r#"---
title: Acme plan
summary: Short summary
issued: 2026-03-04
due: 2026-03-04
day: 2026-03-04
status: Final
audience: Public
access: Restricted
owner: Jane Roe
reviewer: John Doe
author: Ann Lee
approver: Max Bell
department: Research
item: First line
ows-client: Globex
doc-ref: REF-042
classification: Restricted
project: Orbis
code: C-7
---

Text.
"#;

/// A field as inspected: key, target, format, label and options.
type Row<'a> = (
    &'a str,
    String,
    Option<&'a str>,
    Option<&'a str>,
    &'a [String],
);

#[test]
fn tpl_27_every_control_type_inspects_with_its_settings() {
    let output = inspect(&controls_template()).unwrap();
    assert_eq!(ids(&output.warnings), ["TPL-24"]);
    assert_eq!(output.warnings[0].text.arg("key"), Some("items"));
    let profile = output.value;
    assert_eq!(profile.body.start, BodyStart::Marker);
    let fields: Vec<Row> = profile
        .fields
        .iter()
        .map(|(key, f)| {
            (
                key.as_str(),
                f.target.as_ref().unwrap().to_string(),
                f.format.as_deref(),
                f.label.as_deref(),
                f.options.as_slice(),
            )
        })
        .collect();
    let s = |items: &[&str]| items.iter().map(|i| i.to_string()).collect::<Vec<_>>();
    let none: &[String] = &[];
    let (status, audience) = (
        s(&["Draft", "Final", "Archived"]),
        s(&["Internal", "Public"]),
    );
    let open = s(&["Open", "Restricted"]);
    let expected: Vec<Row> = vec![
        ("title", "cc:title".into(), None, None, none),
        ("summary", "cc:summary".into(), None, Some("Summary"), none),
        (
            "issued",
            "cc:issued".into(),
            Some("dd/MM/yyyy"),
            Some("Issue date"),
            none,
        ),
        (
            "due",
            "cc:due".into(),
            Some("M/d/yyyy"),
            Some("Due date"),
            none,
        ),
        (
            "day",
            "cc:day".into(),
            Some("EEEE d MMMM yyyy"),
            Some("Day"),
            none,
        ),
        ("status", "cc:status".into(), None, None, &status),
        (
            "audience",
            "cc:audience".into(),
            None,
            Some("Audience"),
            &audience,
        ),
        ("owner", "cc:Owner".into(), None, Some("Owner"), none),
        (
            "reviewer",
            "cc:reviewer".into(),
            None,
            Some("Reviewer"),
            none,
        ),
        ("author", "cc:formwork:author".into(), None, None, none),
        (
            "approver",
            "cc:approver".into(),
            None,
            Some("Approver"),
            none,
        ),
        ("department", "cc:department".into(), None, None, none),
        ("item", "cc:item".into(), None, Some("Item"), none),
        (
            "ows-client",
            "cc:ows_Client".into(),
            None,
            Some("Client"),
            none,
        ),
        (
            "doc-ref",
            "cc:doc-ref".into(),
            None,
            Some("Reference"),
            none,
        ),
        (
            "classification",
            "cc:classification".into(),
            None,
            Some("Classification"),
            &open,
        ),
        ("project", "text:{{project}}".into(), None, None, none),
        ("code", "text:{{formwork:code}}".into(), None, None, none),
        (
            "access",
            "choice:Access".into(),
            None,
            Some("Access"),
            &open,
        ),
    ];
    assert_eq!(fields, expected);
    assert_eq!(profile.fields["access"].default, Some("Open".into()));
    // A container is no place either; the controls inside a repeating section are.
    let places = template_places(&controls_template()).unwrap();
    let controls: Vec<String> = places
        .iter()
        .filter(|place| place.kind == PlaceKind::Control)
        .map(|place| place.target.to_string())
        .collect();
    assert!(controls.contains(&"cc:item".to_owned()));
    assert!(!controls.contains(&"cc:items".to_owned()));
}

#[test]
fn tpl_24_to_26_every_control_type_fills_and_reads_back() {
    let template = controls_template();
    let profile = inspect(&template).unwrap().value;
    let (output, warnings) = convert(profile.clone(), template, MARKDOWN);
    // TPL-26: the `due` control picks dates in English, the variant is French.
    assert_eq!(ids(&warnings), ["TPL-26"], "{warnings:?}");
    assert_eq!(warnings[0].text.arg("key"), Some("due"));
    let document = part(&output, "word/document.xml");
    for shown in [
        "Acme plan",
        "Short summary",
        ">04/03/2026<",
        ">3/4/2026<",
        ">mercredi 4 mars 2026<",
        ">Final<",
        ">Public<",
        ">Jane Roe<",
        ">John Doe<",
        ">Ann Lee<",
        ">Max Bell<",
        ">Research<",
        ">First line<",
        ">Globex<",
        "Project: Orbis",
        "Code: C-7",
    ] {
        assert!(document.contains(shown), "{shown} not in the output");
    }
    // TPL-26: each date control holds its date, as Word sets it when a date is picked.
    assert_eq!(
        document
            .matches(r#"w:fullDate="2026-03-04T00:00:00Z""#)
            .count(),
        3
    );
    assert!(!document.contains("2026-01-15"));
    // Controls of other tools keep their tag (R6).
    assert!(document.contains(r#"<w:tag w:val="ows_Client"/>"#));
    // TPL-24: the repeating section is still one: its item is filled inside it.
    assert!(document.contains(r#"<w15:repeatingSection/></w:sdtPr><w:sdtContent><w:sdt>"#));
    assert!(part(&output, "word/header1.xml").contains(">REF-042<"));
    assert!(part(&output, "word/footer1.xml").contains(">Restricted<"));

    // An unedited document reads back as written.
    let (markdown, warnings) = back(&output, &profile);
    assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
    assert!(markdown.contains("status: Final\n"), "{markdown}");

    // Values edited in Word come back, dates as ISO.
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml
            .replace(">04/03/2026<", ">05/03/2026<")
            .replace(">3/4/2026<", ">3/6/2026<")
            .replace(">mercredi 4 mars 2026<", ">vendredi 6 mars 2026<")
            .replace(">Final<", ">Archived<")
            .replace(">Jane Roe<", ">Joe Bloggs<")
            .replace(">Short summary<", ">Long summary<")
            .replace(">Public<", ">Internal<")
            .replace(">John Doe<", ">Jo Doe<")
            .replace(">Ann Lee<", ">Ann Bell<")
            .replace(">Max Bell<", ">Max Stone<")
            .replace(">Research<", ">Sales<")
            .replace(">First line<", ">Second line<")
            .replace(">Globex<", ">Acme Labs<")
            .replace("Project: Orbis", "Project: Acme")
            .replace("Code: C-7", "Code: C-8")
            .replace(
                r#"<w14:checked w14:val="0"/>"#,
                "<w14:checked w14:val=\"2\"/>",
            )
            .replace(
                r#"<w14:checked w14:val="1"/>"#,
                r#"<w14:checked w14:val="0"/>"#,
            )
            .replace(
                r#"<w14:checked w14:val="2"/>"#,
                r#"<w14:checked w14:val="1"/>"#,
            ),
        "word/header1.xml" => xml.replace(">REF-042<", ">REF-043<"),
        "word/footer1.xml" => xml.replace(">Restricted<", ">Open<"),
        _ => xml,
    });
    let (markdown, _) = back(&edited, &profile);
    for line in [
        "issued: 2026-03-05\n",
        "due: 2026-03-06\n",
        "day: 2026-03-06\n",
        "status: Archived\n",
        "owner: Joe Bloggs\n",
        "access: Open\n",
        "classification: Open\n",
        "summary: Long summary\n",
        "audience: Internal\n",
        "reviewer: Jo Doe\n",
        "Ann Bell",
        "approver: Max Stone\n",
        "department: Sales\n",
        "item: Second line\n",
        "ows-client: Acme Labs\n",
        "project: Acme\n",
        "code: C-8\n",
        "doc-ref: REF-043\n",
    ] {
        assert!(markdown.contains(line), "{line} not in {markdown}");
    }
}

#[test]
fn tpl_24_a_repeating_section_is_left_as_it_is() {
    let template = controls_template();
    let mut profile = inspect(&template).unwrap().value;
    profile.fields.insert(
        "items".into(),
        Field {
            target: Some(Target::ContentControl("items".into())),
            ..Field::default()
        },
    );
    let markdown = MARKDOWN.replace("code: C-7\n", "code: C-7\nitems: Several lines\n");
    let (output, warnings) = convert(profile, template, &markdown);
    assert_eq!(ids(&warnings), ["TPL-24", "TPL-26"], "{warnings:?}");
    let held = warnings.iter().find(|w| w.id == "TPL-24").unwrap();
    assert_eq!(held.text.arg("key"), Some("items"));
    let document = part(&output, "word/document.xml");
    assert!(!document.contains("Several lines"));
    // The section keeps its item, whose own field filled it; no run sits in the section.
    let filled = REPEATING.replace(">First item<", ">First line<");
    assert!(document.contains(&filled), "{document}");
}

#[test]
fn tpl_25_a_value_outside_a_drop_down_list_is_written_with_a_warning() {
    let template = controls_template();
    let profile = inspect(&template).unwrap().value;
    let markdown = MARKDOWN
        .replace("status: Final", "status: Banana")
        .replace("audience: Public", "audience: Everyone");
    let (output, warnings) = convert(profile, template, &markdown);
    assert_eq!(ids(&warnings), ["TPL-25", "TPL-26"], "{warnings:?}");
    let outside = warnings.iter().find(|w| w.id == "TPL-25").unwrap();
    assert_eq!(outside.text.arg("key"), Some("status"));
    let document = part(&output, "word/document.xml");
    assert!(document.contains(">Banana<") && document.contains(">Everyone<"));
}

#[test]
fn tpl_26_a_value_that_is_no_date_drops_the_full_date() {
    let template = controls_template();
    let mut profile = inspect(&template).unwrap().value;
    profile.fields.get_mut("issued").unwrap().format = Some(String::new());
    let markdown = MARKDOWN.replace("issued: 2026-03-04", "issued: Soon");
    let (output, _) = convert(profile, template, &markdown);
    let document = part(&output, "word/document.xml");
    assert!(document.contains(">Soon<"));
    assert_eq!(document.matches("w:fullDate").count(), 2);
}

/// A plain template: a title, a date and a version in text, and a checkbox group.
fn plain_body() -> String {
    [
        p(&r("TITRE")),
        p(&format!("{}{}", r("Date : "), r("JJ/MM/AAAA"))),
        p(&format!("{}{}", r("Version : "), r("x.yz"))),
        p(&r("Accessibilité : [X] Libre [ ] Groupe")),
        p(&r("{{body}}")),
    ]
    .concat()
}

/// The template of [`plain_body`] marked as Formwork marks it (STUDY-74 §1.3): each
/// placeholder in a hidden control tagged `formwork:<key>`, the date as a date picker,
/// the boxes and their texts in one container.
fn marked_body() -> String {
    let hidden = r#"<w15:appearance w15:val="hidden"/>"#;
    let mark = |key: &str, alias: &str, kind: &str, text: &str| {
        sdt_run(
            Some(&format!("formwork:{key}")),
            Some(alias),
            &format!("{hidden}{kind}"),
            text,
        )
    };
    [
        p(&mark("title", "Titre", "<w:text/>", "TITRE")),
        p(&format!(
            "{}{}",
            r("Date : "),
            mark("date", "Date", &date("dd/MM/yyyy", "fr-FR"), "JJ/MM/AAAA")
        )),
        p(&format!(
            "{}{}",
            r("Version : "),
            mark("version", "Version", "<w:text/>", "x.yz")
        )),
        p(&format!(
            "{}{}",
            r("Accessibilité : "),
            mark("accessibilite", "Accessibilité", "", "[X] Libre [ ] Groupe")
        )),
        p(&r("{{body}}")),
    ]
    .concat()
}

/// The fields of a template as (key, target) pairs.
fn mapping(template: &[u8]) -> Vec<(String, String)> {
    inspect(template)
        .unwrap()
        .value
        .fields
        .into_iter()
        .map(|(key, field)| (key, field.target.unwrap().to_string()))
        .collect()
}

#[test]
fn tpl_27_a_marked_copy_gives_each_field_once() {
    let plain = docx(&plain_body(), "", "");
    let pairs = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, t)| (k.to_string(), t.to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        mapping(&plain),
        pairs(&[
            ("title", "text:TITRE"),
            ("date", "text:JJ/MM/AAAA"),
            ("version", "text:x.yz"),
            ("accessibilite", "choice:Accessibilité"),
        ])
    );
    let marked = docx(&marked_body(), "", "");
    assert_eq!(
        mapping(&marked),
        pairs(&[
            ("title", "cc:formwork:title"),
            ("date", "cc:formwork:date"),
            ("version", "cc:formwork:version"),
            ("accessibilite", "choice:Accessibilité"),
        ])
    );
    let profile = inspect(&marked).unwrap().value;
    assert_eq!(profile.fields["date"].format.as_deref(), Some("dd/MM/yyyy"));
    assert_eq!(profile.fields["accessibilite"].options, ["Libre", "Groupe"]);
    // No placeholder place inside a mark either.
    let places = template_places(&marked).unwrap();
    assert!(
        places
            .iter()
            .all(|place| place.kind != PlaceKind::Placeholder),
        "{places:?}"
    );
}

#[test]
fn tpl_27_a_word_saved_marked_copy_inspects_the_same() {
    let marked = marked_body();
    // Word adds rsids, an empty `w:sdtEndPr`, and more ignorable namespaces.
    let saved = marked
        .replace(
            "<w:p>",
            r#"<w:p w:rsidR="00A1B2C3" w:rsidRDefault="00A1B2C3">"#,
        )
        .replace("</w:sdtPr>", "</w:sdtPr><w:sdtEndPr/>");
    let word = edit_parts(&docx(&saved, "", ""), |_, xml| {
        xml.replace(
            r#"mc:Ignorable="w14 w15""#,
            r#"xmlns:w16se="http://schemas.microsoft.com/office/word/2015/wordml/symex" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" mc:Ignorable="w14 w15 w16se wp14""#,
        )
    });
    let original = docx(&marked, "", "");
    assert_eq!(inspect(&word).unwrap(), inspect(&original).unwrap());
    assert_eq!(
        template_places(&word).unwrap(),
        template_places(&original).unwrap()
    );
}

#[test]
fn tpl_27_the_order_of_sdt_properties_does_not_count() {
    let hidden = r#"<w15:appearance w15:val="hidden"/>"#;
    // Word writes the appearance after `w:id`, LibreOffice first.
    let word = format!(
        r#"<w:sdt><w:sdtPr><w:alias w:val="Titre"/><w:tag w:val="formwork:title"/><w:id w:val="1"/>{hidden}<w:text/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        r("TITRE")
    );
    let libreoffice = format!(
        r#"<w:sdt><w:sdtPr>{hidden}<w:alias w:val="Titre"/><w:tag w:val="formwork:title"/><w:id w:val="1"/><w:text/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        r("TITRE")
    );
    let inspected = |control: &str| {
        let body = format!("{}{}", p(control), p(&r("{{body}}")));
        inspect(&docx(&body, "", "")).unwrap().value
    };
    let (a, b) = (inspected(&word), inspected(&libreoffice));
    assert_eq!(a, b);
    // `key_of("Titre")` is `title`, a key the app names itself: no label.
    assert_eq!(a.fields["title"].label, None);
}

#[test]
fn tpl_27_titles_that_only_name_a_reserved_key_give_no_label() {
    // A French template with Word's English document property controls, titled only.
    let control = |alias: &str, text: &str| p(&sdt_run(None, Some(alias), "<w:text/>", text));
    let body = [
        control("Title", "TITLE"),
        control("Author", "AUTHOR"),
        control("Auteur principal", "NAME"),
        control("Référence", "REF"),
        p(&r("{{body}}")),
    ]
    .concat();
    let profile = inspect(&docx(&body, "", "")).unwrap().value;
    let label = |key: &str| profile.fields[key].label.as_deref();
    // The app names `title` and `author` in the user's language.
    assert_eq!(label("title"), None);
    assert_eq!(label("author"), None);
    // A title that says more than the key is kept, with its accents.
    assert_eq!(label("auteur-principal"), Some("Auteur principal"));
    assert_eq!(label("reference"), Some("Référence"));
}

#[test]
fn tpl_27_a_libreoffice_save_keeps_the_body_marker() {
    // LibreOffice moves the block-level body marker into a paragraph, as plain text.
    let inline = r#"<w:p><w:sdt><w:sdtPr><w:tag w:val="formwork:body"/><w:id w:val="7009"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Body goes here</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
    let body = format!("{}{inline}", p(&r("Cover")));
    let template = docx(&body, "", "");
    let profile = inspect(&template).unwrap().value;
    assert_eq!(profile.body.start, BodyStart::Marker);
    let (output, warnings) = convert(profile, template, "# Part\n\nGenerated text.\n");
    assert_eq!(warnings, []);
    let document = part(&output, "word/document.xml");
    assert!(document.contains("Generated text.") && !document.contains("Body goes here"));
    // The block-level marker as Word writes it works as before.
    let block = docx(&format!("{}{BODY_MARKER}", p(&r("Cover"))), "", "");
    assert_eq!(inspect(&block).unwrap().value.body.start, BodyStart::Marker);
}

#[test]
fn tpl_27_checkbox_groups_are_found_by_their_mark_first() {
    // Boxes tagged one by one, as LibreOffice keeps them, under a translated label.
    let boxes = |label: &str| {
        p(&format!(
            "{}{}{}{}{}",
            r(label),
            checkbox("formwork:access", true),
            r(" Open "),
            checkbox("formwork:access", false),
            r(" Restricted")
        ))
    };
    let other = p(&format!(
        "{}{}{}",
        r("Access: "),
        checkbox("formwork:other", false),
        r(" Yes")
    ));
    let template = docx(
        &format!("{}{other}{}", boxes("Niveau : "), p(&r("{{body}}"))),
        "",
        "",
    );
    let profile = inspect(&template).unwrap().value;
    let access = &profile.fields["access"];
    assert_eq!(access.target, Some(Target::Choice("Niveau".into())));
    assert_eq!(access.options, ["Open", "Restricted"]);
    // A field still targets the old label: the mark finds its group, and the group
    // labelled `Access`, marked for another field, is never taken.
    let mut stale = profile.clone();
    stale.fields.get_mut("access").unwrap().target = Some(Target::Choice("Access".into()));
    let markdown = "---\naccess: Restricted\nother: Yes\n---\n\nText.\n";
    let (output, warnings) = convert(stale.clone(), template, markdown);
    assert_eq!(warnings, []);
    let document = part(&output, "word/document.xml");
    let states: Vec<&str> = document
        .match_indices("<w14:checked w14:val=\"")
        .map(|(at, found)| &document[at + found.len()..at + found.len() + 1])
        .collect();
    assert_eq!(states, ["0", "1", "1"]);
    let (markdown, warnings) = back(&output, &stale);
    assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
    assert!(markdown.contains("access: Restricted\n"), "{markdown}");
}

#[test]
fn tpl_27_header_and_footer_controls_keep_their_parts() {
    // The header and the footer alone, without the body controls.
    let template = docx(&p(&r("{{body}}")), &controls_header(), &controls_footer());
    let profile = inspect(&template).unwrap().value;
    let keys: Vec<&str> = profile.fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["doc-ref", "classification"]);
}

/// Controls that share a paragraph or a table row are filled in one pass over the part:
/// each keeps its own value, and the document reads back as written.
#[test]
fn tpl_24_controls_sharing_a_paragraph_or_a_row_each_get_their_value() {
    let text = |tag: &str, shown: &str| sdt_run(Some(tag), Some(tag), "<w:text/>", shown);
    let cell = |content: &str| format!("<w:tc>{}</w:tc>", p(content));
    let row = format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#,
        cell(&text("left", "Left")),
        cell(&text("right", "Right"))
    );
    let body = [
        p(&format!(
            "{}{}{}",
            text("first", "First"),
            r(" and "),
            text("second", "Second")
        )),
        row,
        BODY_MARKER.to_owned(),
    ]
    .concat();
    let template = docx(&body, &p(&r("Header")), &p(&r("Footer")));
    let profile = inspect(&template).unwrap().value;
    let markdown = "---\nfirst: One\nsecond: Two\nleft: Three\nright: Four\n---\n\nText.\n";
    let (output, warnings) = convert(profile.clone(), template, markdown);
    assert!(warnings.is_empty(), "{warnings:?}");
    let document = part(&output, "word/document.xml");
    for shown in [">One<", ">Two<", ">Three<", ">Four<"] {
        assert!(document.contains(shown), "{shown} not in the output");
    }
    let (back, warnings) = back(&output, &profile);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back, markdown);
}
