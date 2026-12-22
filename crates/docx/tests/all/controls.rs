//! Fields read from Word content controls and from `formwork:` marks (TPL-24 to TPL-27,
//! STUDY-74 §1.1): each control type inspects, fills and reads back. Also a version table
//! whose rows sit in a repeating section, with date pickers (TPL-37).

mod marked;
mod repeating;
mod several_values;

use crate::common;
use common::controls::{
    BODY_MARKER, REPEATING, checkbox, controls_footer, controls_header, controls_template, date,
    docx, p, r, repeating_history, repeating_history_template, sdt_run, word_history_item,
    word_section,
};
use common::{Sketch, back, convert, edit_parts, ids, part, plain};
use formwork_core::front_matter::parse;
use formwork_core::profile::{BodyStart, Field, HistoryOrder, Join, Profile, Target};
use formwork_core::{FamilyPackage, Warning};
use formwork_docx::{PlaceKind, inspect, markdown_to_docx, template_places};
use std::path::Path;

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
#[expect(
    clippy::too_many_lines,
    reason = "mostly the literal table of expected results"
)]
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
    // TPL-41: only a drop-down list is flagged, as it holds one item; a combo box takes
    // any text.
    let drop_downs: Vec<String> = places
        .iter()
        .filter(|place| place.drop_down)
        .map(|place| place.target.to_string())
        .collect();
    assert_eq!(drop_downs, ["cc:status", "cc:classification"]);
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
fn tpl_25_an_alias_names_the_option_of_a_drop_down_list() {
    let template = controls_template();
    let mut profile = inspect(&template).unwrap().value;
    profile
        .option_aliases
        .entry("status".into())
        .or_default()
        .insert("Brouillon".into(), "Draft".into());
    let markdown = MARKDOWN.replace("status: Final", "status: brouillon");
    let (output, warnings) = convert(profile, template, &markdown);
    assert_eq!(ids(&warnings), ["TPL-26"], "{warnings:?}");
    let document = part(&output, "word/document.xml");
    assert!(document.contains(">Draft<") && !document.contains("rouillon"));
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

#[test]
fn wrd_11_two_fields_of_one_key_edited_differently_warn_and_the_first_wins() {
    let mut profile = inspect(&controls_template()).unwrap().value;
    // `reviewer` shows the summary too: two controls read one key.
    profile.fields.get_mut("reviewer").unwrap().source = Some("summary".into());
    let (output, _) = convert(profile.clone(), controls_template(), MARKDOWN);
    let edit = |first: &str, second: &str| {
        edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml
                .replacen(">Short summary<", &format!(">{first}<"), 1)
                .replacen(">Short summary<", &format!(">{second}<"), 1),
            _ => xml,
        })
    };

    let (markdown, warnings) = back(&edit("Summary A", "Summary B"), &profile);
    let conflicts: Vec<&Warning> = warnings
        .iter()
        .filter(|w| w.text.key() == "WRD-11.conflict")
        .collect();
    assert_eq!(conflicts.len(), 1, "{warnings:?}");
    let kept = if markdown.contains("summary: Summary A\n") {
        ("Summary A", "Summary B")
    } else {
        assert!(markdown.contains("summary: Summary B\n"), "{markdown}");
        ("Summary B", "Summary A")
    };
    assert_eq!(
        conflicts[0].message,
        format!(
            r#"field reviewer was edited differently in Word at several places: summary takes the first, "{}", and not "{}""#,
            kept.0, kept.1
        )
    );

    // The same edit in both places is no conflict.
    let (markdown, warnings) = back(&edit("Summary A", "Summary A"), &profile);
    assert!(markdown.contains("summary: Summary A\n"), "{markdown}");
    assert!(warnings.iter().all(|w| w.text.key() != "WRD-11.conflict"));
}
