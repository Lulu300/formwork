//! The version history in a repeating section (TPL-37).

use super::*;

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
