//! A template replaced by the same document translated: the targets its texts lack are
//! found at the same position (TPL-22), and English placeholders are detected as their
//! French forms are. On the synthetic Acme pair.

use crate::common;

use common::{ACME_EN, ACME_FR, acme, acme_body, minimal_docx};
use formwork_core::profile::Target;
use formwork_docx::{MatchedTarget, inspect, match_targets};

fn target(text: &str) -> Target {
    text.parse().unwrap()
}

/// The targets of the French Acme fields, as `inspect` proposes them.
fn french_targets() -> Vec<Target> {
    [
        "text:TITRE",
        "text:x.yz",
        "text:Prénom NOM et rôle",
        "text:JJ/MM/AAAA",
        "choice:Accessibilité",
    ]
    .map(target)
    .to_vec()
}

/// What `match_targets` finds of the French targets in `new`: the target, and whether it
/// was found by position.
fn found_in(new: &[u8]) -> Vec<Option<(String, bool)>> {
    let targets = french_targets();
    match_targets(&acme(&ACME_FR), new, &targets, &targets)
        .unwrap()
        .into_iter()
        .map(|found| found.map(|f| (f.target.to_string(), f.by_position)))
        .collect()
}

#[test]
fn tpl_22_inspect_proposes_the_same_fields_in_both_languages() {
    let fields = |texts| {
        let proposal = inspect(&acme(texts)).unwrap().value;
        proposal
            .fields
            .into_iter()
            .map(|(key, field)| (key, field.target.unwrap().to_string(), field.format))
            .collect::<Vec<_>>()
    };
    let date = |format: &str| Some(format.to_owned());
    assert_eq!(
        fields(&ACME_FR),
        [
            ("title".into(), "text:TITRE".into(), None),
            ("version".into(), "text:x.yz".into(), date("x.yz")),
            ("nom-et-role".into(), "text:Prénom NOM et rôle".into(), None),
            ("date".into(), "text:JJ/MM/AAAA".into(), date("dd/MM/yyyy")),
            ("accessibilite".into(), "choice:Accessibilité".into(), None),
        ]
    );
    assert_eq!(
        fields(&ACME_EN),
        [
            ("title".into(), "text:TITLE".into(), None),
            ("version".into(), "text:x.yz".into(), date("x.yz")),
            (
                "name-and-title".into(),
                "text:First Name LAST NAME and Title".into(),
                None
            ),
            ("date".into(), "text:YYYY-MM-DD".into(), date("yyyy-MM-dd")),
            ("access-level".into(), "choice:Access level".into(), None),
        ]
    );
}

#[test]
fn tpl_22_english_dates_and_names_are_placeholders() {
    let docx = minimal_docx(
        r#"<w:p><w:r><w:t>Month: YYYY-MM</w:t></w:r></w:p><w:p><w:r><w:t>Reviewer: First name Last name</w:t></w:r></w:p><w:p><w:r><w:t>Le AAAA-MM-JJ</w:t></w:r></w:p><w:p><w:r><w:t>{{body}}</w:t></w:r></w:p>"#,
    );
    let proposal = inspect(&docx).unwrap().value;
    let found: Vec<(&str, String, Option<&str>)> = proposal
        .fields
        .iter()
        .map(|(key, field)| {
            let target = field.target.as_ref().unwrap().to_string();
            (key.as_str(), target, field.format.as_deref())
        })
        .collect();
    assert_eq!(
        found,
        [
            ("month", "text:YYYY-MM".into(), Some("yyyy-MM")),
            ("reviewer", "text:First name Last name".into(), None),
            ("le", "text:AAAA-MM-JJ".into(), Some("yyyy-MM-dd")),
        ]
    );
}

#[test]
fn tpl_22_a_translated_template_keeps_every_place_by_position() {
    let targets = french_targets();
    let found = match_targets(&acme(&ACME_FR), &acme(&ACME_EN), &targets, &targets).unwrap();
    let by_text = |text: &str| MatchedTarget {
        target: target(text),
        by_position: false,
        options: Vec::new(),
        format: None,
    };
    let by_position = |text: &str, options: &[&str], format: Option<&str>| MatchedTarget {
        target: target(text),
        by_position: true,
        options: options.iter().map(|o| o.to_string()).collect(),
        format: format.map(str::to_owned),
    };
    assert_eq!(
        found,
        [
            Some(by_position("text:TITLE", &[], None)),
            Some(by_text("text:x.yz")),
            Some(by_position(
                "text:First Name LAST NAME and Title",
                &[],
                None
            )),
            Some(by_position("text:YYYY-MM-DD", &[], Some("yyyy-MM-dd"))),
            Some(by_position("choice:Access level", &ACME_EN.options, None)),
        ]
    );
    // And back: the English targets find the French places.
    let english = [
        "text:TITLE",
        "text:First Name LAST NAME and Title",
        "choice:Access level",
    ]
    .map(target);
    let back = match_targets(&acme(&ACME_EN), &acme(&ACME_FR), &english, &english).unwrap();
    let back: Vec<String> = back
        .into_iter()
        .map(|f| f.unwrap().target.to_string())
        .collect();
    assert_eq!(
        back,
        [
            "text:TITRE",
            "text:Prénom NOM et rôle",
            "choice:Accessibilité"
        ]
    );
}

#[test]
fn tpl_22_a_template_of_another_structure_matches_nothing() {
    // A logo line and a table before the cover move every paragraph and table.
    let before = r#"<w:p><w:r><w:t>Acme</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>Ref</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let shifted = minimal_docx(&acme_body(&ACME_EN, before));
    let version = Some(("text:x.yz".to_owned(), false));
    assert_eq!(found_in(&shifted), [None, version, None, None, None]);

    // Another paragraph style is another place.
    let heading =
        minimal_docx(&acme_body(&ACME_EN, "").replace(r#"w:val="Title""#, r#"w:val="Heading1""#));
    assert_eq!(found_in(&heading)[0], None);

    // A group with another number of boxes is another group.
    let three = common::Acme {
        options: ["Public", "Internal", "Restricted", ""],
        ..ACME_EN
    };
    let three = minimal_docx(&acme_body(&three, "").replace(" [ ] </w:t>", "</w:t>"));
    assert_eq!(found_in(&three)[4], None);
}

#[test]
fn tpl_22_two_places_at_the_position_match_nothing() {
    // The date cell holds a range: two dates where the old template has one.
    let range = common::Acme {
        date: "YYYY-MM-DD – YYYY-MM-DD",
        ..ACME_EN
    };
    let found = found_in(&acme(&range));
    assert_eq!(found[3], None);
    // The other places are still found.
    assert_eq!(found[0], Some(("text:TITLE".to_owned(), true)), "{found:?}");
    assert!(found[2].is_some() && found[4].is_some(), "{found:?}");
}

#[test]
fn tpl_05_a_month_in_words_is_a_date_of_its_own_in_both_languages() {
    let cover = |date: &str, effective: &str| {
        minimal_docx(&format!(
            r#"<w:p><w:r><w:t xml:space="preserve">{date}</w:t></w:r></w:p><w:p><w:r><w:t xml:space="preserve">{effective}</w:t></w:r></w:p><w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>"#
        ))
    };
    let french = cover("Date : JJ/MM/AAAA", "Date d'applicabilité : JJ mois AAAA");
    let english = cover("Date: YYYY-MM-DD", "Effective date: DD Month YYYY");
    let fields = |docx: &[u8]| {
        let proposal = inspect(docx).unwrap().value;
        proposal
            .fields
            .into_iter()
            .map(|(key, field)| (key, field.target.unwrap().to_string(), field.format))
            .collect::<Vec<_>>()
    };
    let words = Some("dd MMMM yyyy".to_owned());
    assert_eq!(
        fields(&french),
        [
            (
                "date".into(),
                "text:JJ/MM/AAAA".into(),
                Some("dd/MM/yyyy".into())
            ),
            (
                "date-applicabilite".into(),
                "text:JJ mois AAAA".into(),
                words.clone()
            ),
        ]
    );
    assert_eq!(
        fields(&english),
        [
            (
                "date".into(),
                "text:YYYY-MM-DD".into(),
                Some("yyyy-MM-dd".into())
            ),
            (
                "effective-date".into(),
                "text:DD Month YYYY".into(),
                words.clone()
            ),
        ]
    );
    // Each date takes the English date at its position, with its format.
    let targets = ["text:JJ/MM/AAAA", "text:JJ mois AAAA"].map(target);
    let found = match_targets(&french, &english, &targets, &targets).unwrap();
    let found: Vec<(String, Option<String>)> = found
        .into_iter()
        .map(|f| f.map(|f| (f.target.to_string(), f.format)).unwrap())
        .collect();
    assert_eq!(
        found,
        [
            ("text:YYYY-MM-DD".into(), Some("yyyy-MM-dd".into())),
            ("text:DD Month YYYY".into(), words),
        ]
    );
}

/// A paragraph of `text` in the paragraph style `style`.
fn styled(style: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

/// A table of rows of cells, each cell a paragraph `(style, text)`.
fn table(rows: &[&[(&str, &str)]]) -> String {
    let rows: String = rows
        .iter()
        .map(|cells| {
            let cells: String = cells
                .iter()
                .map(|(style, text)| format!("<w:tc>{}</w:tc>", styled(style, text)))
                .collect();
            format!("<w:tr>{cells}</w:tr>")
        })
        .collect();
    format!("<w:tbl>{rows}</w:tbl>")
}

#[test]
fn tpl_05_a_value_under_a_value_takes_the_label_on_its_left() {
    // A label/value block, then a signature table whose header row names each column.
    let block = table(&[
        &[("Label", "Groupe"), ("Value", "Achats")],
        &[("Label", "Date d'applicabilité"), ("Value", "JJ mois AAAA")],
    ]);
    let signatures = table(&[
        &[("Value", "Rédigé par"), ("Value", "Vérifié par")],
        &[("Value", "Prénom NOM"), ("Value", "Prénom NOM")],
    ]);
    let docx = minimal_docx(&format!(
        "{block}{signatures}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>"
    ));
    let proposal = inspect(&docx).unwrap().value;
    let keys: Vec<(&str, String)> = proposal
        .fields
        .iter()
        .map(|(key, field)| (key.as_str(), field.target.as_ref().unwrap().to_string()))
        .collect();
    assert_eq!(
        keys,
        [
            ("date-applicabilite", "text:JJ mois AAAA".into()),
            ("redige-par", "text:Prénom NOM#1".into()),
            ("verifie-par", "text:Prénom NOM#2".into()),
        ]
    );
}

#[test]
fn tpl_22_a_fixed_text_outside_tables_is_not_matched_by_position() {
    let french = minimal_docx(&format!(
        "{}{}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>",
        styled("Normal", "Direction Achats"),
        styled("Title", "TITRE")
    ));
    let english = minimal_docx(&format!(
        "{}{}{}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>",
        styled("Normal", "Draft copy"),
        styled("Normal", "Procurement"),
        styled("Title", "TITLE")
    ));
    let targets = [target("text:Direction Achats")];
    let found = match_targets(&french, &english, &targets, &targets).unwrap();
    assert_eq!(found, [None]);
}

#[test]
fn tpl_22_a_target_found_at_its_position_is_no_match() {
    // The new template has one more `x.yz`, and other words around the first.
    let old = minimal_docx(&format!(
        "{}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>",
        styled("Normal", "Version : x.yz")
    ));
    let new = minimal_docx(&format!(
        "{}{}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>",
        styled("Normal", "Edition: x.yz"),
        styled("Normal", "Revision x.yz")
    ));
    let targets = [target("text:x.yz#1")];
    let found = match_targets(&old, &new, &targets, &targets).unwrap();
    let [Some(found)] = &found[..] else {
        panic!("{found:?}");
    };
    assert_eq!(found.target, target("text:x.yz#1"));
    assert!(!found.by_position);
}

#[test]
fn tpl_22_a_drop_down_list_and_a_checkbox_group_take_each_other_s_place() {
    let boxes: String = ACME_EN
        .options
        .iter()
        .enumerate()
        .map(|(i, option)| {
            let mark = if i == 0 { "[X]" } else { "[ ]" };
            format!(r#"<w:r><w:t xml:space="preserve"> {mark} {option}</w:t></w:r>"#)
        })
        .collect();
    let items: String = ACME_EN
        .options
        .iter()
        .map(|option| format!(r#"<w:listItem w:displayText="{option}" w:value="{option}"/>"#))
        .collect();
    let list = format!(
        r#"<w:sdt><w:sdtPr><w:tag w:val="access"/><w:dropDownList>{items}</w:dropDownList></w:sdtPr><w:sdtContent><w:r><w:t>Public</w:t></w:r></w:sdtContent></w:sdt>"#
    );
    let drop_down = minimal_docx(&acme_body(&ACME_EN, "").replace(&boxes, &list));
    let checkboxes = acme(&ACME_FR);
    let found = |old: &[u8], new: &[u8], text: &str| {
        let targets = [target(text)];
        match_targets(old, new, &targets, &targets)
            .unwrap()
            .remove(0)
    };
    let forward = found(&checkboxes, &drop_down, "choice:Accessibilité").unwrap();
    assert_eq!(forward.target, target("cc:access"));
    assert!(forward.by_position);
    assert_eq!(forward.options, ACME_EN.options);
    let back = found(&drop_down, &checkboxes, "cc:access").unwrap();
    assert_eq!(back.target, target("choice:Accessibilité"));
    assert_eq!(back.options, ACME_FR.options);
}
