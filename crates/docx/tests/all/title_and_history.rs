//! The title and the version history survive MD → DOCX → MD where the user wrote them:
//! a title from the front matter or from the leading heading (HDG-05), and `history`
//! read back from the version table edited in Word (WRD-11), with the built-in default
//! profile and synthetic Acme templates.

use crate::common;

use std::fs;
use std::ops::Range;
use std::path::Path;

use common::{Sketch, edit_parts, minimal_docx, plain};
use formwork_core::profile::{
    BodyStart, Field, FirstH1, HistoryColumn, HistoryOrder, ProfileStore, Target, VersionTable,
};
use formwork_core::{ProfilePackage, Warning};
use formwork_docx::{document_title, docx_to_markdown, markdown_to_docx, read_metadata};

const MAIN: &str = "word/document.xml";

/// The fixtures of both title forms, and a body-only one.
const TITLE_FIXTURES: [&str; 3] = [
    "fmt/FMT-09-title-from-heading",
    "fmt/FMT-09-title-in-front-matter",
    "hdg/HDG-05-first-h1",
];

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
        .join("input.md");
    fs::read_to_string(path).expect("fixture")
}

fn default_profile() -> ProfilePackage {
    let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no-profiles");
    ProfileStore::new(none)
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value
}

/// A synthetic Acme template: a title control, a version control, a version table whose
/// header is `header` with one sample row, then the `{{body}}` marker.
fn acme_template(header: &[&str]) -> Vec<u8> {
    let cell = |text: &str| {
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:tc>"#
        )
    };
    let row = |cells: Vec<String>| format!("<w:tr>{}</w:tr>", cells.concat());
    let grid = r#"<w:gridCol w:w="2000"/>"#.repeat(header.len());
    let table = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}{}</w:tbl>"#,
        row(header.iter().map(|h| cell(h)).collect()),
        row(header.iter().map(|_| cell("Sample")).collect()),
    );
    let control = |tag: &str, text: &str| {
        format!(
            r#"<w:sdt><w:sdtPr><w:alias w:val="{tag}"/><w:tag w:val="{tag}"/><w:showingPlcHdr/><w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:sdtContent></w:sdt>"#
        )
    };
    minimal_docx(&format!(
        "<w:p><w:r><w:t>Acme Corporation</w:t></w:r></w:p>{}{}{table}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>",
        control("title", "Document title"),
        control("version", "x.y"),
    ))
}

/// An Acme report profile on [`acme_template`]: the version table in `order`, with or
/// without an author column, its dates in `date_format`.
fn acme(order: HistoryOrder, author: bool, date_format: &str) -> ProfilePackage {
    let (header, columns) = if author {
        (
            vec!["Version", "Date", "Author", "Changes"],
            vec![
                HistoryColumn::Version,
                HistoryColumn::Date,
                HistoryColumn::Author,
                HistoryColumn::Changes,
            ],
        )
    } else {
        (
            vec!["Version", "Date", "Changes"],
            vec![
                HistoryColumn::Version,
                HistoryColumn::Date,
                HistoryColumn::Changes,
            ],
        )
    };
    let mut profile = common::profile("acme-report", "Acme report", BodyStart::Marker);
    for key in ["title", "version"] {
        let field = Field {
            target: Some(Target::ContentControl(key.into())),
            ..Field::default()
        };
        profile.fields.insert(key.into(), field);
    }
    profile.version_table = Some(VersionTable {
        header: header.iter().map(|h| (*h).to_owned()).collect(),
        columns,
        date_format: Some(date_format.into()),
        order,
    });
    ProfilePackage::new(profile, acme_template(&header)).expect("profile package")
}

/// The four Acme variants: both orders, with and without an author column, `MM/yyyy`
/// and `dd/MM/yyyy` dates.
fn acme_variants() -> Vec<ProfilePackage> {
    vec![
        acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy"),
        acme(HistoryOrder::NewestFirst, false, "MM/yyyy"),
        acme(HistoryOrder::NewestFirst, true, "dd/MM/yyyy"),
        acme(HistoryOrder::OldestFirst, false, "MM/yyyy"),
    ]
}

fn to_docx(markdown: &str, package: &ProfilePackage) -> Vec<u8> {
    let output = markdown_to_docx(markdown, Path::new("."), package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let ids: Vec<&str> = output.warnings.iter().map(|w| w.id).collect();
    assert!(
        !ids.contains(&"FMT-07") && !ids.contains(&"WRD-11"),
        "{:?}",
        output.warnings
    );
    output.value
}

/// The Markdown back from `docx`, and its warnings.
fn back(docx: &[u8], package: &ProfilePackage) -> (String, Vec<Warning>) {
    let output = docx_to_markdown(docx, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    (output.value.markdown, output.warnings)
}

fn keys(warnings: &[Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.text.key()).collect()
}

/// `docx` with its main document edited by `edit`, as Word would save a change.
fn edited(docx: &[u8], edit: impl Fn(String) -> String) -> Vec<u8> {
    let changed = edit_parts(docx, |name, xml| if name == MAIN { edit(xml) } else { xml });
    assert_ne!(changed, docx, "the edit changed nothing");
    changed
}

/// The range of the `<w:tr>` element of `xml` that holds `text`.
fn row_of(xml: &str, text: &str) -> Range<usize> {
    let at = xml
        .find(text)
        .unwrap_or_else(|| panic!("{text} not in the document"));
    let start = xml[..at].rfind("<w:tr>").expect("row start");
    let end = at + xml[at..].find("</w:tr>").expect("row end") + "</w:tr>".len();
    start..end
}

#[test]
fn hdg_05_both_title_forms_round_trip_byte_for_byte() {
    let mut packages = vec![default_profile()];
    packages.extend(acme_variants());
    for package in &packages {
        for name in TITLE_FIXTURES {
            let source = fixture(name);
            let docx = to_docx(&source, package);
            let (markdown, warnings) = back(&docx, package);
            assert_eq!(markdown, source, "{name} with {}", package.profile.id);
            assert!(
                warnings.iter().all(|w| w.id != "WRD-11"),
                "{name}: {warnings:?}"
            );
        }
    }
}

#[test]
fn hdg_05_the_metadata_records_where_the_title_came_from() {
    let package = default_profile();
    let from = |name: &str| {
        let docx = to_docx(&fixture(name), &package);
        let metadata = read_metadata(&docx).unwrap().unwrap();
        (metadata.title_from, metadata.front_matter)
    };
    let (heading, embedded) = from("fmt/FMT-09-title-from-heading");
    assert_eq!(
        serde_json::to_value(heading).unwrap(),
        serde_json::json!("heading")
    );
    // The embedded front matter keeps the user's layout, the resolved title added.
    assert!(
        embedded.starts_with("author: Jean Dupont   # main author\n")
            && embedded.ends_with("title: Mon rapport\n"),
        "{embedded}"
    );
    assert_eq!(from("fmt/FMT-09-title-in-front-matter").0, None);
}

#[test]
fn hdg_05_heading_mode_keeps_the_heading_and_adds_no_title() {
    let mut package = default_profile();
    package.profile.options.first_h1 = Some(FirstH1::Heading);
    let source = fixture("fmt/FMT-09-title-from-heading");
    let docx = to_docx(&source, &package);
    let (markdown, _) = back(&docx, &package);
    assert_eq!(markdown, source);
    // A title changed on the cover goes to `title:`; the body heading keeps its text.
    let docx = edited(&docx, |xml| {
        xml.replacen(">Mon rapport<", ">Rapport final<", 1)
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(
        markdown,
        source.replace("\n---\n\n#", "\ntitle: Rapport final\n---\n\n#")
    );
    assert_eq!(keys(&warnings), ["WRD-11.changed"]);
}

#[test]
fn hdg_05_wrd_11_a_title_changed_on_the_cover_goes_back_to_its_place() {
    let package = default_profile();
    // From the heading: back to the heading, no `title:` key.
    let source = fixture("fmt/FMT-09-title-from-heading");
    let docx = edited(&to_docx(&source, &package), |xml| {
        xml.replacen(">Mon rapport<", ">Rapport final<", 1)
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(
        markdown,
        source.replace("# Mon *rapport*", "# Rapport final")
    );
    assert_eq!(keys(&warnings), ["WRD-11.changed"]);
    // From the front matter: back to the front matter.
    let source = fixture("fmt/FMT-09-title-in-front-matter");
    let docx = edited(&to_docx(&source, &package), |xml| {
        xml.replacen(">Mon rapport<", ">Rapport final<", 1)
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(
        markdown,
        source.replace("title: Mon rapport", "title: Rapport final")
    );
    assert_eq!(keys(&warnings), ["WRD-11.changed"]);
}

#[test]
fn wrd_09_hdg_05_plain_mode_gives_the_title_as_a_heading() {
    for package in [
        default_profile(),
        acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy"),
    ] {
        let source = "# Mon rapport\n\nCorps du rapport.\n";
        let (markdown, _) = back(&plain(&to_docx(source, &package)), &package);
        assert_eq!(markdown, source);
        // A title from the front matter comes back as a heading too.
        let source = "---\ntitle: Mon rapport\n---\n\nCorps du rapport.\n";
        let (markdown, _) = back(&plain(&to_docx(source, &package)), &package);
        assert_eq!(markdown, "# Mon rapport\n\nCorps du rapport.\n");
        // A heading that already shows it is not repeated.
        let mut keep = package.clone();
        keep.profile.options.first_h1 = Some(FirstH1::Keep);
        let source = "---\ntitle: Mon rapport\n---\n\n# Mon rapport\n\nText.\n";
        let (markdown, _) = back(&plain(&to_docx(source, &keep)), &keep);
        assert_eq!(markdown, "# Mon rapport\n\nText.\n");
    }
}

#[test]
fn hdg_05_document_title_is_the_title_a_conversion_uses() {
    let options = default_profile().profile.options;
    let title = |markdown: &str| document_title(markdown, &options).unwrap();
    assert_eq!(
        title("# Mon *rapport*\n\nText.\n").as_deref(),
        Some("Mon rapport")
    );
    assert_eq!(
        title("---\ntitle: Front\n---\n# Heading\n").as_deref(),
        Some("Front")
    );
    assert_eq!(title("Text first.\n\n# Heading\n"), None);
    // The document's own option wins over the profile.
    assert_eq!(
        title("---\nformwork:\n  first_h1: keep\n---\n# Heading\n"),
        None
    );
}

/// A Markdown document with a history in flow style, entries written oldest first.
const HISTORY: &str = r#"---
title: Rapport Acme
version: "1.2"
history:
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: Création }
  - { version: "1.1", date: 2026-10-05, author: Marie Martin, changes: Relecture }
  - { version: "1.2", date: 2026-11-04, author: Jean Dupont, changes: Annexes }
---

Text.
"#;

#[test]
fn wrd_11_history_round_trips_byte_for_byte_with_every_table() {
    let block = HISTORY.replace(
        "  - { version: \"1.1\", date: 2026-10-05, author: Marie Martin, changes: Relecture }\n",
        "  - version: \"1.1\"\n    date: 2026-10-05\n    changes: Relecture\n",
    );
    for package in acme_variants() {
        for source in [HISTORY.to_owned(), block.clone()] {
            let docx = to_docx(&source, &package);
            let record = read_metadata(&docx).unwrap().unwrap().history_table;
            assert_eq!(record.map(|r| r.rows.len()), Some(3));
            let (markdown, warnings) = back(&docx, &package);
            assert_eq!(markdown, source, "{:?}", package.profile.version_table);
            assert_eq!(warnings, []);
        }
    }
}

#[test]
fn wrd_11_rows_added_edited_and_removed_in_word_patch_history() {
    let package = acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy");
    let docx = edited(&to_docx(HISTORY, &package), |xml| {
        // 1.0 removed, 1.1 edited, 1.3 added after 1.2.
        let removed = row_of(&xml, ">1.0<");
        let xml = format!("{}{}", &xml[..removed.start], &xml[removed.end..]);
        let xml = xml.replacen(">Relecture<", ">Relecture client<", 1);
        let last = row_of(&xml, ">Annexes<");
        let added = xml[last.clone()]
            .replace(">1.2<", ">1.3<")
            .replace(">04/11/2026<", ">03/12/2026<")
            .replace(">Jean Dupont<", ">Paul Durand<")
            .replace(">Annexes<", ">Version finale<");
        format!("{}{added}{}", &xml[..last.end], &xml[last.end..])
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(
        markdown,
        HISTORY
            .replace("version: \"1.2\"\nhistory", "version: \"1.3\"\nhistory")
            .replace(
                "  - { version: \"1.0\", date: 2026-09-01, author: Jean Dupont, changes: Création }\n",
                ""
            )
            .replace("changes: Relecture }", "changes: Relecture client }")
            .replace(
                "Annexes }\n",
                "Annexes }\n  - { version: \"1.3\", date: 2026-12-03, author: Paul Durand, changes: Version finale }\n"
            )
    );
    assert_eq!(
        keys(&warnings),
        [
            "WRD-11.history-added",
            "WRD-11.history-edited",
            "WRD-11.history-removed",
            "WRD-11.version-follows"
        ]
    );
    assert_eq!(
        warnings[0].message,
        r#"rows were added to the version table in Word, and history gets them: "1.3""#
    );
    assert_eq!(
        warnings[3].message,
        r#"version "1.2" is lower than the highest history version "1.3": version goes from "1.2" to "1.3""#
    );
}

/// A row added on top of a newest-first `MM/yyyy` table keeps its date as the table shows
/// it, which the next conversion shows the same, without FMT-07.
#[test]
fn wrd_11_a_date_without_a_day_comes_back_as_the_table_shows_it() {
    let package = acme(HistoryOrder::NewestFirst, false, "MM/yyyy");
    let docx = edited(&to_docx(HISTORY, &package), |xml| {
        let top = row_of(&xml, ">Annexes<");
        let added = xml[top.clone()]
            .replace(">1.2<", ">2.0<")
            .replace(">11/2026<", ">12/2026<")
            .replace(">Annexes<", ">Refonte<");
        format!("{}{added}{}", &xml[..top.start], &xml[top.start..])
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(
        keys(&warnings),
        ["WRD-11.history-added", "WRD-11.version-follows"]
    );
    // Oldest first, as the front matter; entries Word left unchanged keep their lines.
    assert!(
        markdown.contains(
            "  - { version: \"1.2\", date: 2026-11-04, author: Jean Dupont, changes: Annexes }\n  - { version: \"2.0\", date: 12/2026, changes: Refonte }\n---"
        ),
        "{markdown}"
    );
    let again = to_docx(&markdown, &package);
    let (round, warnings) = back(&again, &package);
    assert_eq!(round, markdown);
    assert_eq!(warnings, []);
}

#[test]
fn wrd_11_a_moved_table_is_found_by_its_header() {
    let package = acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy");
    let docx = edited(&to_docx(HISTORY, &package), |xml| {
        let table = xml.find("<w:tbl>").expect("table");
        let other =
            "<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Approval</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
        let xml = format!("{}{other}{}", &xml[..table], &xml[table..]);
        xml.replacen(">Annexes<", ">Annexes et index<", 1)
    });
    let (markdown, warnings) = back(&docx, &package);
    assert!(
        markdown.contains("changes: Annexes et index }"),
        "{markdown}"
    );
    assert_eq!(keys(&warnings), ["WRD-11.history-edited"]);
}

#[test]
fn wrd_11_an_unreadable_table_keeps_the_embedded_history() {
    let package = acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy");
    let docx = to_docx(HISTORY, &package);
    let merged = edited(&docx, |xml| {
        let row = row_of(&xml, ">1.1<");
        let cells = xml[row.clone()].replacen(
            r#"<w:tcW w:w="2000" w:type="dxa"/>"#,
            r#"<w:tcW w:w="2000" w:type="dxa"/><w:gridSpan w:val="2"/>"#,
            1,
        );
        format!("{}{cells}{}", &xml[..row.start], &xml[row.end..])
    });
    let bad_date = edited(&docx, |xml| xml.replacen(">05/10/2026<", ">soon<", 1));
    for (docx, key) in [
        (merged, "WRD-11.history-row"),
        (bad_date, "WRD-11.history-date"),
    ] {
        let (markdown, warnings) = back(&docx, &package);
        assert_eq!(markdown, HISTORY);
        assert_eq!(keys(&warnings), [key]);
        assert!(
            warnings[0].message.contains("row 2"),
            "{}",
            warnings[0].message
        );
    }
}

/// French typography changes the title on the cover and the body text, never the title
/// heading given back (TYP-04).
#[test]
fn hdg_05_typ_04_a_typeset_title_heading_comes_back_as_written() {
    let mut package = acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy");
    package.lang = "fr".into();
    let source = "# Rapport : *bilan* « final »\n\nTexte : ici.\n";
    let docx = to_docx(source, &package);
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(markdown, source);
    assert!(warnings.iter().all(|w| w.id != "WRD-11"), "{warnings:?}");
}

/// [`HISTORY`] with its 1.1 entry in block style and a comment above 1.2.
const COMMENTED: &str = r#"---
title: Rapport Acme
version: "1.2"
history:
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: Création }
  - version: "1.1"
    date: 2026-10-05   # approved
    author: Marie Martin
    changes: Relecture

  # reviewed by the client
  - { version: "1.2", date: 2026-11-04, author: Jean Dupont, changes: Annexes }
---

Text.
"#;

/// A version cell changed in Word is the same entry edited: in a table without an author
/// column, the entry keeps its author, its full date and its comments.
#[test]
fn wrd_11_fmt_09_a_version_changed_in_word_edits_its_entry_in_place() {
    let package = acme(HistoryOrder::NewestFirst, false, "MM/yyyy");
    let docx = edited(&to_docx(COMMENTED, &package), |xml| {
        xml.replacen(">1.1<", ">1.1.1<", 1)
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(markdown, COMMENTED.replace("\"1.1\"", "\"1.1.1\""));
    assert_eq!(keys(&warnings), ["WRD-11.history-edited"]);
    assert!(
        warnings[0].message.ends_with(r#"follows them: "1.1.1""#),
        "{warnings:?}"
    );
}

/// Rows swapped in Word are moved entries, kept whole; the front matter keeps its own
/// order, oldest first, against a newest-first table.
#[test]
fn wrd_11_swapped_rows_are_moves_and_the_front_matter_keeps_its_order() {
    let package = acme(HistoryOrder::NewestFirst, true, "dd/MM/yyyy");
    let docx = edited(&to_docx(COMMENTED, &package), |xml| {
        // 1.0 and 1.1 swapped, 1.0 edited: newest first, they read 1.2, 1.0, 1.1.
        let first = row_of(&xml, ">Création<");
        let second = row_of(&xml, ">Relecture<");
        let (one, zero) = (
            &xml[second.clone()],
            xml[first.clone()].replace(">Création<", ">Création du document<"),
        );
        format!("{}{zero}{one}{}", &xml[..second.start], &xml[first.end..])
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(keys(&warnings), ["WRD-11.history-edited"]);
    // The table now reads 1.1 below 1.0, so the front matter lists 1.1 first; the comment
    // above 1.2 stays.
    assert!(
        markdown.contains("history:\n  - version: \"1.1\"\n    date: 2026-10-05   # approved\n    author: Marie Martin\n    changes: Relecture\n  - { version: \"1.0\", date: 2026-09-01, author: Jean Dupont, changes: Création du document }\n\n  # reviewed by the client\n  - { version: \"1.2\""),
        "{markdown}"
    );
}

/// An entry removed in Word leaves its comments, and the warning names what the table did
/// not show of it. A row added at the bottom of a newest-first table goes where its
/// neighbours put it.
#[test]
fn wrd_11_removed_and_added_rows_keep_comments_and_say_what_is_dropped() {
    let package = acme(HistoryOrder::NewestFirst, false, "MM/yyyy");
    let docx = edited(&to_docx(COMMENTED, &package), |xml| {
        let removed = row_of(&xml, ">Relecture<");
        let xml = format!("{}{}", &xml[..removed.start], &xml[removed.end..]);
        let last = row_of(&xml, ">Création<");
        let added = xml[last.clone()]
            .replace(">1.0<", ">0.9<")
            .replace(">09/2026<", ">08/2026<")
            .replace(">Création<", ">Brouillon<");
        format!("{}{added}{}", &xml[..last.end], &xml[last.end..])
    });
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(
        markdown,
        COMMENTED.replace(
            "  - { version: \"1.0\"",
            "  - { version: \"0.9\", date: 08/2026, changes: Brouillon }\n  - { version: \"1.0\""
        )
        .replace(
            "  - version: \"1.1\"\n    date: 2026-10-05   # approved\n    author: Marie Martin\n    changes: Relecture\n",
            ""
        )
    );
    assert_eq!(
        keys(&warnings),
        [
            "WRD-11.history-added",
            "WRD-11.history-removed",
            "WRD-11.history-dropped"
        ]
    );
    assert_eq!(
        warnings[2].message,
        r#"history entry "1.1", removed from the version table in Word, also had author, which the table does not show; they are dropped with it"#
    );
}

#[test]
fn wrd_11_version_follows_the_highest_version_and_is_never_added() {
    let package = acme(HistoryOrder::NewestFirst, false, "MM/yyyy");
    let add_below = |source: &str| {
        edited(&to_docx(source, &package), |xml| {
            let last = row_of(&xml, ">Création<");
            let added = xml[last.clone()].replace(">1.0<", ">1.10<");
            format!("{}{added}{}", &xml[..last.end], &xml[last.end..])
        })
    };
    // A row at the bottom of a newest-first table with the highest version.
    let (markdown, warnings) = back(&add_below(HISTORY), &package);
    assert!(
        markdown.contains("version: \"1.10\"\nhistory"),
        "{markdown}"
    );
    assert_eq!(
        keys(&warnings),
        ["WRD-11.history-added", "WRD-11.version-follows"]
    );
    // Without `version:`, none is added.
    let source = HISTORY.replace("version: \"1.2\"\nhistory", "history");
    let (markdown, warnings) = back(&add_below(&source), &package);
    assert!(!markdown.contains("\nversion:"), "{markdown}");
    assert_eq!(keys(&warnings), ["WRD-11.history-added"]);
}

/// A document written before 4.0.4 has no record of its version table: the profile's
/// table is looked for by its header and read back.
#[test]
fn wrd_11_a_document_without_a_table_record_is_read_back_by_its_header() {
    let package = acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy");
    let docx = to_docx(HISTORY, &package);
    let docx = without_table_record(&docx);
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(markdown, HISTORY);
    assert_eq!(warnings, []);
    let docx = edited(&docx, |xml| {
        let last = row_of(&xml, ">Annexes<");
        let added = xml[last.clone()]
            .replace(">1.2<", ">1.3<")
            .replace(">Annexes<", ">Index<");
        format!("{}{added}{}", &xml[..last.end], &xml[last.end..])
    });
    let (markdown, warnings) = back(&docx, &package);
    assert!(
        markdown.contains("Annexes }\n  - { version: \"1.3\", date: 2026-11-04, author: Jean Dupont, changes: Index }\n"),
        "{markdown}"
    );
    assert_eq!(
        keys(&warnings),
        ["WRD-11.history-added", "WRD-11.version-follows"]
    );
}

/// `docx` with its metadata as Formwork wrote it before 4.0.4: no `history_table`.
fn without_table_record(docx: &[u8]) -> Vec<u8> {
    let mut metadata = read_metadata(docx).unwrap().unwrap();
    metadata.history_table = None;
    let json = serde_json::to_string(&metadata)
        .unwrap()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let changed = edit_parts(docx, |_, xml| {
        if xml.contains(r#"xmlns="urn:formwork:v1""#) {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><formwork xmlns="urn:formwork:v1">{json}</formwork>"#
            )
        } else {
            xml
        }
    });
    assert!(
        read_metadata(&changed)
            .unwrap()
            .unwrap()
            .history_table
            .is_none()
    );
    changed
}

/// The text the cover's version field was filled with.
fn cover_version(docx: &[u8]) -> String {
    let metadata = read_metadata(docx).unwrap().unwrap();
    let field = metadata.fields.iter().find(|f| f.key == "version");
    field.expect("version field").text.clone()
}

/// The cover shows the higher of `version` and the highest `history` version, and DOCX →
/// MD gives `version` that one, so that an update forgotten in one place never shows an
/// old version. No history entry is ever made up.
#[test]
fn fmt_10_wrd_11_the_version_is_the_higher_of_the_cover_and_the_history() {
    let package = acme(HistoryOrder::OldestFirst, true, "dd/MM/yyyy");
    // `version` behind its history: the cover shows 1.2, and DOCX → MD raises `version`.
    let behind = HISTORY.replace("version: \"1.2\"\nhistory", "version: \"1.1\"\nhistory");
    let output = markdown_to_docx(&behind, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    assert_eq!(keys(&output.warnings), ["FMT-10.version-differs"]);
    assert_eq!(cover_version(&output.value), "1.2");
    let (markdown, warnings) = back(&output.value, &package);
    assert_eq!(markdown, HISTORY);
    assert_eq!(keys(&warnings), ["WRD-11.version-follows"]);
    // Without `version`: the cover shows the history's, and none is added back.
    let unversioned = HISTORY.replace("version: \"1.2\"\n", "");
    let docx = to_docx(&unversioned, &package);
    assert_eq!(cover_version(&docx), "1.2");
    assert_eq!(back(&docx, &package), (unversioned.clone(), Vec::new()));
    // A cover version ahead of the history is kept, with a warning; no entry is made up.
    let ahead = |source: &str| {
        let docx = edited(&to_docx(source, &package), |xml| {
            xml.replacen(">1.2<", ">1.4<", 1)
        });
        back(&docx, &package)
    };
    let (markdown, warnings) = ahead(HISTORY);
    assert_eq!(
        markdown,
        HISTORY.replace("version: \"1.2\"\nhistory", "version: \"1.4\"\nhistory")
    );
    assert_eq!(keys(&warnings), ["WRD-11.changed", "WRD-11.version-ahead"]);
    let (markdown, warnings) = ahead(&unversioned);
    assert!(markdown.contains("\nversion: \"1.4\"\n"), "{markdown}");
    assert_eq!(markdown.matches("version: ").count(), 4, "{markdown}");
    // The cover showed the history's version: never `from ""`.
    assert_eq!(
        warnings[0].message,
        r#"field version was changed in Word: version goes from "1.2" to "1.4""#
    );
}

/// A French history with dates written the usual ways (FMT-07).
const NATURAL_DATES: &str = r#"---
lang: fr
version: "1.1"
history:
  - { version: "1.1", date: 03/12/2026, changes: Relecture }
  - { version: "1.0", date: 3 décembre 2025, changes: Création }
---

Texte.
"#;

/// Natural dates sort by the day they mean and show in the table format; unchanged in
/// Word, they come back as written. A date typed the usual way in Word is read too.
#[test]
fn fmt_07_wrd_11_natural_history_dates_sort_and_read_back() {
    let package = acme(HistoryOrder::OldestFirst, false, "dd/MM/yyyy");
    let docx = to_docx(NATURAL_DATES, &package);
    let record = read_metadata(&docx)
        .unwrap()
        .unwrap()
        .history_table
        .unwrap();
    let cells: Vec<&[String]> = record.rows.iter().map(|r| r.cells.as_slice()).collect();
    assert_eq!(
        cells,
        [
            ["1.0", "03/12/2025", "Création"],
            ["1.1", "03/12/2026", "Relecture"]
        ]
    );
    assert_eq!(
        back(&docx, &package),
        (NATURAL_DATES.to_owned(), Vec::new())
    );
    // A row typed in Word as `3 décembre 2026` in a `dd/MM/yyyy` table.
    let docx = edited(&docx, |xml| {
        let last = row_of(&xml, ">Relecture<");
        let added = xml[last.clone()]
            .replace(">1.1<", ">1.2<")
            .replace(">03/12/2026<", ">4 décembre 2026<")
            .replace(">Relecture<", ">Annexes<");
        format!("{}{added}{}", &xml[..last.end], &xml[last.end..])
    });
    let (markdown, warnings) = back(&docx, &package);
    // The front matter runs newest first: the new entry goes on top, its date ISO.
    assert!(
        markdown.contains("history:\n  - { version: \"1.2\", date: 2026-12-04, changes: Annexes }\n  - { version: \"1.1\", date: 03/12/2026"),
        "{markdown}"
    );
    assert_eq!(
        keys(&warnings),
        ["WRD-11.history-added", "WRD-11.version-follows"]
    );
}

/// A table with an empty date format is free text: dates show and come back as written.
#[test]
fn fmt_07_wrd_11_a_free_text_table_date_is_kept_as_written() {
    let package = acme(HistoryOrder::OldestFirst, true, "");
    let docx = to_docx(HISTORY, &package);
    let record = read_metadata(&docx)
        .unwrap()
        .unwrap()
        .history_table
        .unwrap();
    assert_eq!(record.date_format, None);
    assert_eq!(record.rows[0].cells[1], "2026-09-01");
    assert_eq!(back(&docx, &package), (HISTORY.to_owned(), Vec::new()));
    let docx = edited(&docx, |xml| xml.replacen(">2026-11-04<", ">fin 2026<", 1));
    let (markdown, warnings) = back(&docx, &package);
    assert!(
        markdown.contains("date: fin 2026, author: Jean Dupont, changes: Annexes"),
        "{markdown}"
    );
    assert_eq!(keys(&warnings), ["WRD-11.history-edited"]);
    let (round, warnings) = back(&to_docx(&markdown, &package), &package);
    assert_eq!((round, warnings), (markdown, Vec::new()));
}
