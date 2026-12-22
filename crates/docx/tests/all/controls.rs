//! Fields read from Word content controls and from `formwork:` marks (TPL-24 to TPL-27,
//! STUDY-74 §1.1): each control type inspects, fills and reads back. Also a version table
//! whose rows sit in a repeating section, with date pickers (TPL-37).

use std::path::Path;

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

/// The controls template with fields of several values: `owner` (a plain text control)
/// and `project` (a text place) one per line, `summary` (a rich text control) and `code`
/// (a text place) separated by commas, and `access` (two checkboxes).
fn several_values() -> (Profile, String) {
    let mut profile = inspect(&controls_template()).unwrap().value;
    for (key, join) in [
        ("owner", None),
        ("project", None),
        ("summary", Some(Join::Comma)),
        ("code", Some(Join::Comma)),
        ("access", None),
    ] {
        let field = profile.fields.get_mut(key).unwrap();
        (field.multiple, field.join) = (true, join);
    }
    let markdown = MARKDOWN
        .replace("owner: Jane Roe\n", "owner:\n  - Jane Roe\n  - John Roe\n")
        .replace("project: Orbis\n", "project: [Orbis, Atlas]\n")
        .replace("summary: Short summary\n", "summary: [Short, Long]\n")
        .replace("code: C-7\n", "code: [C-7, C-8]\n")
        .replace("access: Restricted\n", "access: [Open, Restricted]\n");
    (profile, markdown)
}

#[test]
fn tpl_41_several_values_fill_and_read_back_as_a_list() {
    let (profile, markdown) = several_values();
    let (output, warnings) = convert(profile.clone(), controls_template(), &markdown);
    assert_eq!(ids(&warnings), ["TPL-26"], "{warnings:?}");
    let document = part(&output, "word/document.xml");
    let br = r#"</w:t><w:br/><w:t xml:space="preserve">"#;
    for shown in [
        format!(">Jane Roe{br}John Roe<"),
        format!("Project: Orbis{br}Atlas<"),
        ">Short, Long<".to_owned(),
        "Code: C-7, C-8<".to_owned(),
    ] {
        assert!(document.contains(&shown), "{shown} not in {document}");
    }
    // The plain text control takes several lines; both boxes are checked.
    assert!(
        document.contains(r#"<w:text w:multiLine="1"/>"#),
        "{document}"
    );
    assert_eq!(document.matches(r#"<w14:checked w14:val="1"/>"#).count(), 2);

    // An unedited document reads back as written.
    let (back_markdown, warnings) = back(&output, &profile);
    assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
    assert!(
        back_markdown.contains("project: [Orbis, Atlas]\n"),
        "{back_markdown}"
    );

    // Values edited in Word come back as lists, split as each field joins them.
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml
            .replace("John Roe<", "Joe Roe<")
            .replace(&format!("Orbis{br}Atlas<"), &format!("Orbis{br}Titan<"))
            .replace(">Short, Long<", ">Short, Longer<")
            .replace("C-7, C-8<", "C-7, C-9<")
            .replacen(
                r#"<w14:checked w14:val="1"/>"#,
                r#"<w14:checked w14:val="0"/>"#,
                1,
            ),
        _ => xml,
    });
    let (back_markdown, _) = back(&edited, &profile);
    for lines in [
        "owner:\n  - Jane Roe\n  - Joe Roe\n",
        "project:\n  - Orbis\n  - Titan\n",
        "summary:\n  - Short\n  - Longer\n",
        "code:\n  - C-7\n  - C-9\n",
        "access:\n  - Restricted\n",
    ] {
        assert!(
            back_markdown.contains(lines),
            "{lines} not in {back_markdown}"
        );
    }
}

#[test]
fn tpl_41_each_date_of_a_list_edited_in_word_comes_back_iso() {
    let (mut profile, markdown) = several_values();
    for key in ["project", "code"] {
        profile.fields.get_mut(key).unwrap().format = Some("dd/MM/yyyy".into());
    }
    let dates = "[2026-01-02, 2026-03-04]";
    let markdown = markdown
        .replace("[Orbis, Atlas]", dates)
        .replace("[C-7, C-8]", dates);
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let br = r#"<w:br/><w:t xml:space="preserve">"#;
    // The second date of each list, typed again in Word.
    let typed = |second: &str| {
        edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml
                .replace(&format!("{br}04/03/2026<"), &format!("{br}{second}<"))
                .replace(", 04/03/2026<", &format!(", {second}<")),
            _ => xml,
        })
    };
    let (back_markdown, _) = back(&typed("06/05/2026"), &profile);
    for key in ["project", "code"] {
        let lines = format!("{key}:\n  - 2026-01-02\n  - 2026-05-06\n");
        assert!(
            back_markdown.contains(&lines),
            "{lines} not in {back_markdown}"
        );
    }

    // A value that is no date keeps the embedded dates, with a warning.
    let (back_markdown, warnings) = back(&typed("someday"), &profile);
    let bad = warnings
        .iter()
        .filter(|w| w.text.key() == "WRD-11.bad-date");
    assert_eq!(bad.count(), 2, "{warnings:?}");
    let kept = format!("code: {dates}\n");
    assert!(back_markdown.contains(&kept), "{back_markdown}");

    // Punctuation alone is an invalid date edit, not a cleared field.
    for edit in [",", ", ,"] {
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace("02/01/2026, 04/03/2026<", &format!("{edit}<")),
            _ => xml,
        });
        let (markdown, warnings) = back(&edited, &profile);
        assert!(
            warnings.iter().any(|w| w.text.key() == "WRD-11.bad-date"),
            "{warnings:?}"
        );
        assert!(markdown.contains(&kept), "{markdown}");
    }
}

#[test]
fn tpl_41_word_edits_respect_a_single_value_source() {
    let (mut profile, markdown) = several_values();
    for key in ["project", "code"] {
        profile.fields.get_mut(key).unwrap().source = Some("version".into());
    }
    let markdown = markdown.replace("title:", "version: \"1,5\"\ntitle:");
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let edit = |from: &str, to: &str| {
        edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace(from, to),
            _ => xml,
        })
    };
    // A recorded separator still applies without the original profile setting: an extra
    // value is not read back, with a warning, and the key keeps its value.
    profile.fields.get_mut("code").unwrap().multiple = false;
    for edited in [
        edit("Code: 1,5<", "Code: 1,5, 2,0<"),
        edit("Project: 1,5<", "Project: 1,5</w:t><w:br/><w:t>2,0<"),
    ] {
        let (markdown, warnings) = back(&edited, &profile);
        assert!(markdown.contains("version: \"1,5\"\n"), "{markdown}");
        let refused = warnings
            .iter()
            .find(|w| w.text.arg("key") == Some("version"))
            .unwrap_or_else(|| panic!("no warning for version in {warnings:?}"));
        assert_eq!(refused.id, "WRD-11");
    }
    let (markdown, _) = back(&edit("Code: 1,5<", "Code: 2,0<"), &profile);
    assert!(markdown.contains("version: \"2,0\"\n"), "{markdown}");

    // The full separator may already occur in a scalar.
    profile.fields.get_mut("code").unwrap().multiple = true;
    let markdown = markdown.replace("2,0", "2,0, draft");
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml.replace("Code: 2,0, draft<", "Code: 2,0, final<"),
        _ => xml,
    });
    let (markdown, _) = back(&edited, &profile);
    assert!(markdown.contains("version: \"2,0, final\"\n"), "{markdown}");
}

#[test]
fn tpl_41_a_value_holding_a_comma_or_a_reserved_key_keeps_its_values() {
    let (mut profile, markdown) = several_values();
    profile.fields.get_mut("project").unwrap().source = Some("subtitle".into());
    let markdown = markdown
        .replace("[C-7, C-8]", r#"["Rate 1,5", Budget]"#)
        .replace("title:", "subtitle: \"Alpha\\nBravo\"\ntitle:");
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml
            .replace("Budget<", "Costs, 2,5<")
            .replace("Bravo<", "Charlie<"),
        _ => xml,
    });
    let (back_markdown, warnings) = back(&edited, &profile);
    // A value typed new with ", " inside is split, and the warning says what was read.
    let split: Vec<&Warning> = warnings
        .iter()
        .filter(|w| w.text.key() == "WRD-11.split")
        .collect();
    assert_eq!(split.len(), 1, "{warnings:?}");
    assert_eq!(
        split[0].message,
        r#"field code: "Rate 1,5, Costs, 2,5" was read as 3 values for code; if one value holds ", ", write it as one value of code in the Markdown front matter"#
    );
    for lines in [
        "code:\n  - Rate 1,5\n  - Costs\n  - 2,5\n",
        "subtitle: \"Alpha\\nCharlie\"\n",
    ] {
        assert!(
            back_markdown.contains(lines),
            "{lines} not in {back_markdown}"
        );
    }

    // The recorded values alone keep theirs whole, without the profile's setting.
    profile.fields.get_mut("code").unwrap().multiple = false;
    let (back_markdown, _) = back(&edited, &profile);
    assert!(back_markdown.contains("  - Rate 1,5\n"), "{back_markdown}");
}

#[test]
fn tpl_41_a_comma_joined_value_holding_a_comma_survives_edits_of_its_neighbours() {
    let (profile, markdown) = several_values();
    let markdown = markdown.replace("[C-7, C-8]", r#"["Paris, France", Lyon]"#);
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    // Unedited: the value stays whole.
    let (unchanged, warnings) = back(&output, &profile);
    assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
    assert!(
        unchanged.contains("code:\n  - Paris, France\n  - Lyon\n")
            || unchanged.contains("code: [\"Paris, France\", Lyon]\n"),
        "{unchanged}"
    );
    // A neighbour edited in Word: the recorded value is still one value.
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml.replace("Paris, France, Lyon<", "Paris, France, Nice<"),
        _ => xml,
    });
    let (back_markdown, warnings) = back(&edited, &profile);
    assert!(
        back_markdown.contains("  - Paris, France\n  - Nice\n"),
        "{back_markdown}"
    );
    // Two values read for two stored: nothing new to doubt.
    assert!(warnings.iter().all(|w| w.text.key() != "WRD-11.split"));
    // An old file without the profile's setting reads as before.
    let mut single = profile;
    single.fields.get_mut("code").unwrap().multiple = false;
    let (back_markdown, _) = back(&edited, &single);
    assert!(back_markdown.contains("Paris, France"), "{back_markdown}");
}

/// What a field typed again in Word gives: its text there, the values read with Formwork's
/// data in the file, and in plain mode; `None` when a list warns that it was split.
type Typed<'a> = (&'a str, Option<&'a [&'a str]>, Option<&'a [&'a str]>);

#[test]
fn tpl_41_a_known_value_holding_a_comma_comes_back_whole() {
    const PARIS: &str = "Paris, France";
    const OSLO: &str = "Oslo, Norway";
    const NICE: &str = "Nice, Côte d'Azur";
    const ROME: &str = "Rome, Italy";
    let (mut profile, markdown) = several_values();
    profile.fields.insert("places".into(), Field::default());
    profile.fields["places"].target = Some(Target::Property("Keywords".into()));
    for key in ["summary", "places"] {
        let field = &mut profile.fields[key];
        (field.multiple, field.join) = (true, Some(Join::Comma));
        field.options = ["Paris", "Lyon", PARIS].map(str::to_owned).to_vec();
        field.default = Some(ROME.into());
        let aliases = profile.option_aliases.entry(key.into()).or_default();
        aliases.insert(NICE.into(), "Lyon".into());
    }
    let list = r#"["Oslo, Norway", Lyon]"#;
    let markdown = markdown
        .replace("[Short, Long]", list)
        .replace("title:", &format!("places: {list}\ntitle:"));
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let cases: [Typed; 9] = [
        // Untouched: only plain mode has to split it, and says so.
        ("Oslo, Norway, Lyon", Some(&[OSLO, "Lyon"]), None),
        // A neighbour edited, added, removed or moved.
        ("Oslo, Norway, Bergen", Some(&[OSLO, "Bergen"]), None),
        (
            "Paris, France, Oslo, Norway, Lyon",
            Some(&[PARIS, OSLO, "Lyon"]),
            None,
        ),
        ("Lyon, Oslo, Norway", Some(&["Lyon", OSLO]), None),
        ("Oslo, Norway", Some(&[OSLO]), None),
        // An option, an alias as Word types its apostrophe, and the default.
        (
            "Paris, Paris, France, Nice, Côte d’Azur, Rome, Italy",
            Some(&["Paris", PARIS, "Nice, Côte d’Azur", ROME]),
            Some(&["Paris", PARIS, "Nice, Côte d’Azur", ROME]),
        ),
        ("Paris, France, Bergen", Some(&[PARIS, "Bergen"]), None),
        // Values typed new: one or two, Formwork cannot tell.
        ("Bern, Switzerland", None, None),
        ("Lyon, Oslo, Norway, Bern, Switzerland", None, None),
    ];
    for (typed, recorded, plain_mode) in cases {
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" | "docProps/core.xml" => {
                assert!(xml.contains(">Oslo, Norway, Lyon<"), "{name}: {xml}");
                xml.replace(">Oslo, Norway, Lyon<", &format!(">{typed}<"))
            }
            _ => xml,
        });
        for (docx, expected) in [(edited.clone(), recorded), (plain(&edited), plain_mode)] {
            let (markdown, warnings) = back(&docx, &profile);
            let front_matter = parse(&markdown).unwrap().value.0;
            for key in ["summary", "places"] {
                let split = warnings
                    .iter()
                    .any(|w| w.text.key().ends_with(".split") && w.text.arg("field") == Some(key));
                let read = front_matter.items(key);
                assert_eq!(split, expected.is_none(), "{key}: {typed}: {warnings:?}");
                if let Some(expected) = expected {
                    assert_eq!(read, expected, "{key}: {typed}");
                }
            }
        }
    }
}

/// Plain mode reads a default as the document shows it, typeset (TYP-04) or as written
/// when typography was off, so an untouched one is not written, whatever holds it.
#[test]
fn wrd_09_an_untouched_default_changed_by_typography_is_not_written() {
    let mut profile = inspect(&controls_template()).unwrap().value;
    let property = Some(Target::Property("Keywords".into()));
    profile.fields.insert("places".into(), Field::default());
    profile.fields["places"].target = property;
    for key in ["summary", "author", "places"] {
        let field = &mut profile.fields[key];
        (field.multiple, field.join) = (key != "author", Some(Join::Comma));
        field.default = Some("Wait..., here\nSay \"yes\"".into());
    }
    for (key, default) in [
        ("author", "Ann O'Neil, Max Bell"),
        ("owner", "Say \"yes\": it's 1234,5 on 2026-01-02..."),
        ("due", "2026-01-02"),
        ("access", "Restricted"),
        ("status", "Final"),
    ] {
        profile.fields[key].default = Some(default.into());
    }
    for lang in ["fr", "en"] {
        for typography in [true, false] {
            let mut made_with = profile.clone();
            made_with.typography.enabled = typography;
            let family = FamilyPackage::single(made_with, lang.into(), controls_template());
            let package = family.resolve(None).unwrap().value;
            let markdown = "---\ntitle: Plan\n---\n\nText.\n";
            let base = Path::new(".");
            let output = markdown_to_docx(markdown, base, &package, &[], false, None, &Sketch);
            let docx = output.unwrap().value;
            let shown = part(&docx, "docProps/core.xml");
            assert_eq!(shown.contains("Wait…, here, Say"), typography, "{shown}");
            let (markdown, _) = back(&plain(&docx), &profile);
            assert_eq!(
                markdown, "# Plan\n\nText.\n",
                "{lang}, typography {typography}"
            );
            // An edit is still read.
            let edited = edit_parts(&plain(&docx), |name, xml| match name {
                "docProps/core.xml" => xml.replace(", here", ", there"),
                _ => xml,
            });
            let (markdown, _) = back(&edited, &profile);
            assert!(markdown.contains("places:"), "{markdown}");
            assert!(!markdown.contains("summary:"), "{markdown}");
        }
    }
}

/// A default may name its option in another case, by an alias (TPL-22) or by its position
/// (TPL-06): untouched, it is not written in plain mode; another option picked is.
#[test]
fn wrd_09_an_untouched_default_naming_its_option_another_way_is_not_written() {
    let aliases = [
        ("access", "Limitée", "Restricted"),
        ("access", "Limitée à tous", "Open"),
        ("status", "Brouillon", "Draft"),
        ("status", "Brouillon final", "Final"),
    ];
    let read = |key: &str, default: &str, options: Option<&[&str]>, picked: Option<&str>| {
        let mut profile = inspect(&controls_template()).unwrap().value;
        for (key, alias, option) in aliases {
            let entry = profile.option_aliases.entry(key.into()).or_default();
            entry.insert(alias.into(), option.into());
        }
        let field = &mut profile.fields[key];
        field.default = Some(default.into());
        field.multiple = default.contains('\n');
        if let Some(options) = options {
            field.options = options.iter().map(|&o| o.to_owned()).collect();
        }
        let markdown = "---\ntitle: Plan\n---\n\nText.\n";
        let (mut docx, _) = convert(profile.clone(), controls_template(), markdown);
        if let Some(picked) = picked {
            // The document as another default would make it: what Word shows once picked.
            let mut other = profile.clone();
            other.fields[key].default = Some(picked.into());
            docx = convert(other, controls_template(), markdown).0;
        }
        let (markdown, _) = back(&plain(&docx), &profile);
        let front_matter = parse(&markdown).unwrap().value.0;
        front_matter.items(key).join("|")
    };
    for (key, default) in [
        ("access", "restricted"),
        ("access", "Limitée"),
        ("access", "Limitée\nLimitée à tous"),
        ("status", "Brouillon"),
        ("status", "final"),
    ] {
        assert_eq!(read(key, default, None, None), "", "{key}: {default}");
    }
    // The profile words an option otherwise than the box at its position.
    let worded: Option<&[&str]> = Some(&["Libre", "Restreint"]);
    assert_eq!(read("access", "Restreint", worded, None), "");
    assert_eq!(read("access", "Restreint", worded, Some("Libre")), "Open");
    // The option of the default picked again from the list, as the list writes it.
    assert_eq!(read("status", "final", None, Some("Final")), "");
    // Another option picked, one whose alias starts as the alias of the default too.
    for (key, default, picked, value) in [
        ("access", "restricted", "Open", "Open"),
        ("access", "Limitée", "Limitée à tous", "Open"),
        ("access", "Limitée\nLimitée à tous", "Limitée", "Restricted"),
        ("status", "final", "Archived", "Archived"),
        ("status", "Brouillon", "Brouillon final", "Final"),
    ] {
        let read = read(key, default, None, Some(picked));
        assert_eq!(read, value, "{key}: {default}, then {picked}");
    }
}

/// An edit that names the default in another case or by an alias is read in plain mode,
/// unless it is the item of a closed drop-down list that the default stands for.
#[test]
fn wrd_09_an_edit_close_to_the_default_is_written() {
    // The list also offers `FINAL`, and the field sits in two places.
    let archived = r#"w:displayText="Archived" w:value="Archived""#;
    let template = edit_parts(&controls_template(), |name, xml| {
        let label = xml.find("Status: ").filter(|_| name == "word/document.xml");
        let Some(label) = label else {
            return xml;
        };
        let start = xml[..label].rfind("<w:p>").unwrap();
        let end = label + xml[label..].find("</w:p>").unwrap() + "</w:p>".len();
        let paragraph = xml[start..end].replace(archived, &archived.replace("Archived", "FINAL"));
        [&xml[..start], &paragraph, &paragraph, &xml[end..]].concat()
    });
    // What plain mode writes for `key` once its first and second place show `picked`.
    let read = |key: &str, options: &[&str], default: &str, multiple, picked: [&str; 2]| {
        let mut profile = inspect(&controls_template()).unwrap().value;
        profile.fields.insert("places".into(), Field::default());
        profile.fields["places"].target = Some(Target::Property("Keywords".into()));
        let field = &mut profile.fields[key];
        field.options = options.iter().map(|&o| o.to_owned()).collect();
        (field.default, field.multiple) = (Some(default.into()), multiple);
        let aliases = [
            ("Brouillon", "Draft"),
            ("Publique", "Public"),
            ("Recherche", "Research"),
        ];
        let aliases = aliases.map(|(alias, option)| (alias.to_owned(), option.to_owned()));
        profile
            .option_aliases
            .insert(key.into(), aliases.into_iter().collect());
        let markdown = "---\ntitle: Plan\n---\n\nText.\n";
        let (docx, _) = convert(profile.clone(), template.clone(), markdown);
        let shown = format!(">{default}<");
        let edited = edit_parts(&plain(&docx), |name, xml| match name {
            "word/document.xml" | "docProps/core.xml" => (xml.replacen(&shown, ">\u{1}<", 1))
                .replacen(&shown, &format!(">{}<", picked[1]), 1)
                .replacen('\u{1}', picked[0], 1),
            _ => xml,
        });
        let (markdown, _) = back(&edited, &profile);
        parse(&markdown).unwrap().value.0.items(key).join("|")
    };
    let list = ["Draft", "Final", "FINAL"];
    for (default, picked, written) in [
        ("Final", ["Final", "Final"], ""),
        ("Final", ["FINAL", "FINAL"], "FINAL"),
        ("Final", ["FINAL", "Final"], "FINAL"),
        ("Final", ["Final", "FINAL"], "FINAL"),
        // `final` could be either item.
        ("final", ["final", "final"], ""),
        ("final", ["Final", "Final"], "Final"),
        // One item, in the case of the list: written in one place, not in both.
        ("draft", ["Draft", "Draft"], ""),
        ("draft", ["Draft", "draft"], "Draft"),
        ("draft", ["draft", "Draft"], "Draft"),
    ] {
        let value = read("status", &list, default, false, picked);
        assert_eq!(value, written, "{default}, then {picked:?}");
    }
    // Free text, `options` or not: a combo box, a text control and a property.
    for (key, option, default, edit) in [
        ("audience", "Public", "Public", "PUBLIC"),
        ("audience", "Public", "public", "Public"),
        ("audience", "Public", "Public", "Publique"),
        ("owner", "Jane Roe", "Jane Roe", "JANE ROE"),
        ("places", "Research", "Research", "RESEARCH"),
        ("places", "Research", "research", "Research"),
        ("places", "Research", "Recherche", "Research"),
    ] {
        for multiple in [false, true] {
            let read = |shown| read(key, &["Other", option], default, multiple, [shown; 2]);
            assert_eq!(read(default), "", "{key}: {default}");
            assert_eq!(read(edit), edit, "{key}: {default}, then {edit}");
        }
    }
}

/// Two boxes that differ only by case are two options, by their text or by the `options`
/// of the profile: the exact one is checked, else the first in another case.
#[test]
fn tpl_06_boxes_that_differ_only_by_case_are_two_options() {
    let template = |labels: [&str; 2]| {
        edit_parts(&controls_template(), |name, xml| match name {
            "word/document.xml" => xml
                .replace("> Open <", &format!("> {} <", labels[0]))
                .replace("> Restricted<", &format!("> {}<", labels[1])),
            _ => xml,
        })
    };
    let named = ["Open", "OPEN"];
    // The boxes, the options of the profile, the value written, and the box checked.
    for (labels, options, value, checked) in [
        (named, named, "Open", "Open"),
        (named, named, "OPEN", "OPEN"),
        (named, named, "open", "Open"),
        (["Libre", "Ouvert"], named, "Open", "Libre"),
        (["Libre", "Ouvert"], named, "OPEN", "Ouvert"),
    ] {
        let mut profile = inspect(&template(labels)).unwrap().value;
        let field = &mut profile.fields["access"];
        // `inspect` takes the box the template checks as the default.
        (field.options, field.default) = (options.map(str::to_owned).to_vec(), None);
        let markdown = format!("---\ntitle: Plan\naccess: {value}\n---\n\nText.\n");
        let (docx, warnings) = convert(profile.clone(), template(labels), &markdown);
        assert!(!ids(&warnings).contains(&"TPL-06"), "{warnings:?}");
        let read = |docx: &[u8], profile: &Profile| {
            let front_matter = parse(&back(docx, profile).0).unwrap().value.0;
            front_matter.items("access").join("|")
        };
        // Plain mode reads the box checked, and writes nothing when the default checks it.
        assert_eq!(read(&plain(&docx), &profile), checked, "{value}");
        for default in options {
            profile.fields["access"].default = Some(default.into());
            let same = (default == options[0]) == (checked == labels[0]);
            let written = if same { "" } else { checked };
            let value = read(&plain(&docx), &profile);
            assert_eq!(value, written, "{checked} checked, default {default}");
        }
        // The box read with Formwork's data is checked again by the next conversion.
        profile.fields["access"].default = None;
        let markdown = format!("---\ntitle: Plan\naccess: {checked}\n---\n\nText.\n");
        let (again, _) = convert(profile.clone(), template(labels), &markdown);
        assert_eq!(read(&plain(&again), &profile), checked);
    }
}

/// What the split warning advises works for a list field without `multiple` too.
#[test]
fn fmt_06_an_author_written_as_one_value_stays_whole() {
    let profile = inspect(&controls_template()).unwrap().value;
    let author = |list: &str, from: &str, to: &str| {
        let markdown = MARKDOWN.replace("author: Ann Lee", &format!("author: {list}"));
        let (output, _) = convert(profile.clone(), controls_template(), &markdown);
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace(from, to),
            _ => xml,
        });
        let (markdown, warnings) = back(&edited, &profile);
        let split = warnings.iter().any(|w| w.text.key() == "WRD-11.split");
        (parse(&markdown).unwrap().value.0.author, split)
    };
    let (authors, split) = author("[Ann Lee]", ">Ann Lee<", ">Doe, Jane<");
    assert_eq!((authors.join("|").as_str(), split), ("Doe|Jane", true));
    let (authors, split) = author(r#"["Doe, Jane", Ann Lee]"#, "Ann Lee<", "Max Bell<");
    assert_eq!(
        (authors.join("|").as_str(), split),
        ("Doe, Jane|Max Bell", false)
    );
}

/// The French variant typesets the fields (TYP-04): a value is known as Word shows it too.
#[test]
fn tpl_41_a_known_value_stays_whole_after_typography() {
    const NBSP: char = '\u{a0}';
    const NNBSP: char = '\u{202f}';
    // Each value as written and as shown. The last two hold one pair of quotes together.
    let values = [
        ("Wait..., here", "Wait…, here".to_owned()),
        ("Yes! Now, then", format!("Yes{NNBSP}! Now, then")),
        ("A — B, C", format!("A{NNBSP}; B, C")),
        ("Note: a, b", format!("Note{NBSP}: a, b")),
        ("On 2026-01-02, noon", "On 2 janvier 2026, noon".to_owned()),
        ("Say \"yes, no", format!("Say «{NNBSP}yes, no")),
        ("then\" go, now", format!("then{NNBSP}» go, now")),
    ];
    let written: Vec<String> = values.iter().map(|v| v.0.to_owned()).collect();
    let mut shown: Vec<&str> = values.iter().map(|v| v.1.as_str()).collect();
    shown.push("Bergen");
    let (mut profile, markdown) = several_values();
    let list = format!("summary: {:?}\n", [&written[..], &["Lyon".into()]].concat());
    let markdown = markdown.replace("summary: [Short, Long]\n", &list);
    for lang in ["fr", "en"] {
        let markdown = markdown.replace("title:", &format!("lang: {lang}\ntitle:"));
        let (output, _) = convert(profile.clone(), controls_template(), &markdown);
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace(", Lyon<", ", Bergen<"),
            _ => xml,
        });
        let read = |docx: &[u8], profile: &Profile| {
            let (markdown, warnings) = back(docx, profile);
            let items = parse(&markdown).unwrap().value.0.items("summary");
            let split = warnings.iter().any(|w| w.text.key().ends_with(".split"));
            (items, split)
        };
        let expected: Vec<String> = shown.iter().map(|v| (*v).to_owned()).collect();
        profile.fields["summary"].options = Vec::new();
        assert_eq!(read(&edited, &profile), (expected.clone(), false));
        // Without Formwork's data, the options are known as shown, each typeset alone: the
        // two values that share quotes are cut. The rules are then those of the document
        // language, as nothing says which variant made the file.
        if lang != "fr" {
            continue;
        }
        profile.fields["summary"].options.clone_from(&written);
        let (items, split) = read(&plain(&edited), &profile);
        assert_eq!(items[..5], expected[..5]);
        assert!(split, "{items:?}");
    }
}

#[test]
fn tpl_41_a_checkbox_group_checks_and_reads_back_each_value() {
    let (profile, markdown) = several_values();
    let markdown = markdown.replace("access: [Open, Restricted]\n", "access: [Open, Banana]\n");
    let (output, warnings) = convert(profile.clone(), controls_template(), &markdown);
    // A value no box matches warns; the boxes of the others are checked.
    assert_eq!(ids(&warnings), ["TPL-26", "TPL-41"], "{warnings:?}");
    assert!(warnings.iter().any(|w| w.text.key() == "TPL-41.no-box"));
    let document = part(&output, "word/document.xml");
    assert_eq!(document.matches(r#"<w14:checked w14:val="1"/>"#).count(), 1);
    // Both boxes checked in Word come back as a list of both options.
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml.replace(
            r#"<w14:checked w14:val="0"/>"#,
            r#"<w14:checked w14:val="1"/>"#,
        ),
        _ => xml,
    });
    let (back_markdown, _) = back(&edited, &profile);
    let both = "access:\n  - Open\n  - Restricted\n";
    assert!(back_markdown.contains(both), "{back_markdown}");
}

#[test]
fn tpl_41_a_drop_down_list_gets_the_first_value() {
    let template = controls_template();
    let mut profile = inspect(&template).unwrap().value;
    profile.fields.get_mut("classification").unwrap().multiple = true;
    let markdown = MARKDOWN.replace(
        "classification: Restricted\n",
        "classification: [Restricted, Open]\n",
    );
    let (output, warnings) = convert(profile, template, &markdown);
    assert_eq!(ids(&warnings), ["TPL-26", "TPL-41"], "{warnings:?}");
    let first = warnings.iter().find(|w| w.id == "TPL-41").unwrap();
    assert_eq!(first.text.key(), "TPL-41.first-item");
    let footer = part(&output, "word/footer1.xml");
    assert!(
        footer.contains(">Restricted<") && !footer.contains(">Open<"),
        "{footer}"
    );
}

#[test]
fn tpl_41_a_value_outside_the_options_of_a_text_place_warns() {
    let template = controls_template();
    let mut profile = inspect(&template).unwrap().value;
    profile.fields.get_mut("project").unwrap().options = vec!["Atlas".into(), "Orbis".into()];
    let (output, warnings) = convert(profile.clone(), template.clone(), MARKDOWN);
    assert_eq!(ids(&warnings), ["TPL-26"], "{warnings:?}");
    let markdown = MARKDOWN.replace("project: Orbis", "project: Titan");
    let (outside, warnings) = convert(profile, template, &markdown);
    assert_eq!(ids(&warnings), ["TPL-26", "TPL-41"], "{warnings:?}");
    assert!(part(&output, "word/document.xml").contains("Project: Orbis"));
    assert!(part(&outside, "word/document.xml").contains("Project: Titan"));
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

/// A history for the repeating version table (TPL-37).
const HISTORY: &str = r#"---
history:
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: Création }
  - { version: "1.1", date: 2026-10-05, author: Marie Martin, changes: Relecture }
---

Text.
"#;

/// The document converted from `markdown` with the repeating version table, its main
/// part, the profile `inspect` gives and the warnings.
fn repeating(markdown: &str) -> (Vec<u8>, String, Profile, Vec<Warning>) {
    let template = repeating_history();
    let profile = inspect(&template).unwrap().value;
    let (output, warnings) = convert(profile.clone(), template, markdown);
    let document = part(&output, "word/document.xml");
    (output, document, profile, warnings)
}

/// `document` with a row added at the end of the repeating section, as Word's + button
/// adds it, its date picked in Word as `picked` (shown text, ISO day) or left empty.
fn added_in_word(document: &str, version: &str, picked: Option<(&str, &str)>) -> String {
    let end = "</w:tr></w:sdtContent></w:sdt></w:sdtContent></w:sdt>";
    let at = document.find(end).expect("section end") + end.len() - "</w:sdtContent></w:sdt>".len();
    let item = word_history_item(900_001, version, "d MMMM yyyy", picked, "Final");
    format!("{}{item}{}", &document[..at], &document[at..])
}

/// The count of `needle` in `text`.
fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

#[test]
fn tpl_37_inspect_finds_the_rows_of_a_repeating_section() {
    let output = inspect(&repeating_history()).unwrap();
    assert!(output.warnings.is_empty(), "{:?}", output.warnings);
    let table = output.value.version_table.expect("version table");
    assert_eq!(table.header, ["Version", "Date", "Author", "Changes"]);
    assert_eq!(table.order, HistoryOrder::OldestFirst);
    // From the date picker, not from the sample text `15 janvier 2026` alone.
    assert_eq!(table.date_format.as_deref(), Some("d MMMM yyyy"));
    // The sample rows hold no field.
    assert!(output.value.fields.is_empty(), "{:?}", output.value.fields);
    // A picker in a Word-only format is mapped as for a field (TPL-26).
    let weekday = repeating_history_template(&word_section(&word_history_item(
        5,
        "1.00",
        "dddd d MMMM yyyy",
        None,
        "First issue",
    )));
    let table = inspect(&weekday).unwrap().value.version_table.unwrap();
    assert_eq!(table.date_format.as_deref(), Some("EEEE d MMMM yyyy"));
}

#[test]
fn tpl_37_each_entry_gets_an_item_with_a_working_date_picker() {
    let (_, document, _, warnings) = repeating(HISTORY);
    assert!(warnings.is_empty(), "{warnings:?}");
    // One section, still there for Word's + button, with one item per entry.
    assert_eq!(count(&document, "<w15:repeatingSection/>"), 1);
    assert_eq!(count(&document, "<w15:repeatingSectionItem/>"), 2);
    for gone in [
        "1.00",
        "First issue",
        "Review",
        "Click or tap",
        "showingPlcHdr",
    ] {
        assert!(!document.contains(gone), "{gone} left in {document}");
    }
    assert!(!document.contains("PlaceholderText"), "{document}");
    // Each picker keeps its settings, shows its date in the table format and holds it.
    assert_eq!(
        count(&document, r#"<w:dateFormat w:val="d MMMM yyyy"/>"#),
        2
    );
    for (day, shown) in [
        ("2026-09-01", "1er septembre 2026"),
        ("2026-10-05", "5 octobre 2026"),
    ] {
        let full = format!(r#"<w:date w:fullDate="{day}T00:00:00Z">"#);
        assert_eq!(count(&document, &full), 1, "{day}");
        assert!(document.contains(&format!(">{shown}<")), "{shown}");
    }
    // Every content control has an id of its own.
    let ids: Vec<&str> = document
        .split(r#"<w:sdtPr><w:id w:val=""#)
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect();
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}

#[test]
fn tpl_37_the_rows_of_a_repeating_section_round_trip() {
    let (output, _, profile, _) = repeating(HISTORY);
    let (markdown, warnings) = back(&output, &profile);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(markdown, HISTORY);
}

#[test]
fn tpl_37_a_row_added_in_word_reads_back_with_its_picked_date() {
    let (output, document, profile, _) = repeating(HISTORY);
    let picked = added_in_word(&document, "1.2", Some(("3 décembre 2026", "2026-12-03")));
    let edited = edit_parts(&output, |name, xml| {
        if name == "word/document.xml" {
            picked.clone()
        } else {
            xml
        }
    });
    let (markdown, warnings) = back(&edited, &profile);
    assert_eq!(
        warnings.iter().map(|w| w.text.key()).collect::<Vec<_>>(),
        ["WRD-11.history-added"]
    );
    assert!(
        markdown
            .contains(r#"{ version: "1.2", date: 2026-12-03, author: Jane Roe, changes: Final }"#),
        "{markdown}"
    );
    // A row added without a date picked has no date: the placeholder text is no value.
    let empty = added_in_word(&document, "1.2", None);
    let edited = edit_parts(&output, |name, xml| {
        if name == "word/document.xml" {
            empty.clone()
        } else {
            xml
        }
    });
    let (markdown, warnings) = back(&edited, &profile);
    assert!(
        !markdown.contains("Click or tap"),
        "{markdown} {warnings:?}"
    );
    assert!(
        markdown.contains("version: \"1.2\""),
        "{markdown} {warnings:?}"
    );
}

#[test]
fn tpl_37_the_shown_date_wins_over_the_picked_one() {
    let (output, document, profile, _) = repeating(HISTORY);
    let back_with = |shown: &str| {
        let xml = added_in_word(&document, "1.2", Some((shown, "2026-12-04")));
        let edited = edit_parts(&output, |name, x| {
            if name == "word/document.xml" {
                xml.clone()
            } else {
                x
            }
        });
        back(&edited, &profile)
    };
    // Text and picker differ: the text wins, with a warning.
    let (markdown, warnings) = back_with("3 décembre 2026");
    assert!(markdown.contains("date: 2026-12-03"), "{markdown}");
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["WRD-11.history-added", "TPL-37.date-differs"]);
    // A text that reads as no date takes the picker's day, with a warning.
    let (markdown, warnings) = back_with("bientôt");
    assert!(markdown.contains("date: 2026-12-04"), "{markdown}");
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["WRD-11.history-added", "TPL-37.date-from-picker"]);
}

/// An empty history keeps one empty row in the section, so that Word's + still adds rows:
/// its date picker has no date and shows nothing, and the row reads back as no entry.
#[test]
fn tpl_37_an_empty_history_keeps_one_empty_row() {
    let markdown = "---\ntitle: Plan\n---\n\nText.\n";
    let (output, document, profile, warnings) = repeating(markdown);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(count(&document, "<w15:repeatingSection/>"), 1);
    assert_eq!(count(&document, "<w15:repeatingSectionItem/>"), 1);
    for gone in [
        "1.00",
        "First issue",
        "Jane Roe",
        "Click or tap",
        "showingPlcHdr",
        "PlaceholderText",
        "w:fullDate",
    ] {
        assert!(!document.contains(gone), "{gone} left in {document}");
    }
    assert_eq!(
        count(&document, r#"<w:dateFormat w:val="d MMMM yyyy"/>"#),
        1
    );
    let (back, warnings) = back(&output, &profile);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back, markdown);
    // A row then added in Word with + is read back as usual.
    let added = added_in_word(&document, "1.0", Some(("3 décembre 2026", "2026-12-03")));
    let edited = edit_parts(&output, |name, xml| {
        if name == "word/document.xml" {
            added.clone()
        } else {
            xml
        }
    });
    let (back, warnings) = common::back(&edited, &profile);
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["WRD-11.history-added"]);
    assert!(back.contains("date: 2026-12-03"), "{back}");
}

#[test]
fn tpl_37_a_section_that_cannot_be_used_stays_as_it_is() {
    let item = |id| word_history_item(id, "1.00", "d MMMM yyyy", None, "First issue");
    let row = "<w:tr><w:tc><w:p/></w:tc></w:tr>";
    let two_rows = format!(
        "<w:sdt><w:sdtPr><w:id w:val=\"7\"/><w15:repeatingSectionItem/></w:sdtPr><w:sdtContent>{row}{row}</w:sdtContent></w:sdt>"
    );
    let plain_row =
        "<w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr>";
    for below in [
        word_section(""),
        word_section(&two_rows),
        format!("{}{plain_row}", word_section(&item(9))),
    ] {
        let template = repeating_history_template(&below);
        let output = inspect(&template).unwrap();
        assert!(ids(&output.warnings).contains(&"TPL-37"), "{below}");
        let (docx, warnings) = convert(output.value, template, HISTORY);
        let warned = ids(&warnings);
        assert!(warned.contains(&"TPL-37"), "{warned:?}");
        let document = part(&docx, "word/document.xml");
        // The section is left as it is, and no entry is lost.
        assert!(document.contains(&below[..below.find("<w:sdtContent>").unwrap()]));
        for version in [">1.0<", ">1.1<"] {
            assert!(document.contains(version), "{version} lost");
        }
    }
}

/// A history date picker titled and tagged like a cover field is no place of that field:
/// the rows keep their own dates, and read back the same (TPL-37, principle 8).
#[test]
fn tpl_37_history_rows_are_never_filled_as_fields() {
    let picker = r#"<w:placeholder><w:docPart w:val="DefaultPlaceholder_-1854013437"/>"#;
    let cover = sdt_run(
        Some("Date"),
        Some("Date"),
        &date("dd/MM/yyyy", "fr-FR"),
        "15/01/2026",
    );
    let template = edit_parts(&repeating_history(), |name, xml| {
        if name != "word/document.xml" {
            return xml;
        }
        let titled = format!(r#"<w:alias w:val="Date"/><w:tag w:val="Date"/>{picker}"#);
        xml.replace(picker, &titled).replacen(
            "Acme plan</w:t></w:r>",
            &format!("Acme plan</w:t></w:r>{cover}"),
            1,
        )
    });
    let profile = inspect(&template).unwrap().value;
    let markdown = HISTORY.replace("---\nhistory:", "---\ndate: 2026-12-01\nhistory:");
    let (output, warnings) = convert(profile.clone(), template, &markdown);
    assert!(warnings.is_empty(), "{warnings:?}");
    let document = part(&output, "word/document.xml");
    assert_eq!(count(&document, ">01/12/2026<"), 1, "{document}");
    for shown in [">1er septembre 2026<", ">5 octobre 2026<"] {
        assert!(document.contains(shown), "{shown} not in {document}");
    }
    // Only the cover control keeps the name.
    assert_eq!(count(&document, r#"<w:tag w:val="Date"/>"#), 1);
    let (back, warnings) = back(&output, &profile);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back, markdown);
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
