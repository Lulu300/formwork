//! The fixed texts of a template (SPEC §10, "Template texts", TPL-31 to TPL-35): listed
//! line by line with their tokens, edited without breaking fields, marks, text boxes or
//! tracked changes, and the places of the profile they name renamed with them. All
//! content is made up.

use crate::common;

use common::controls::{docx, p, r};
use common::marks::{MARKDOWN, marks_profile, template};
use common::{ACME_FR, acme, convert, part};
use formwork_core::profile::{Field, Target};
use formwork_core::template_text::{TemplateText, TextEdit, TextPart};
use formwork_core::{Error, Profile};
use formwork_docx::{
    EditedTemplate, RenamedPlace, edit_template_texts, inspect, mark, template_texts,
};

/// The marks template marked, with its profile targeting the marks.
fn marked() -> (Vec<u8>, Profile) {
    let marked = mark(&template(), &marks_profile(), "fr").unwrap().value;
    let mut profile = marks_profile();
    for (key, target) in &marked.targets {
        profile.fields[key].target = Some(target.clone());
    }
    (marked.template, profile)
}

/// A complex Word field with the code `code`, showing `shown`.
fn field(code: &str, shown: &str) -> String {
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {code} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>{shown}</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#
    )
}

/// A text box showing `text` in DrawingML, and `fallback` in its VML copy (TPL-33).
fn text_box(text: &str, fallback: &str) -> String {
    format!(
        r#"<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wps:wsp><wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx></wps:wsp></w:drawing></mc:Choice><mc:Fallback><w:pict><v:rect><v:textbox><w:txbxContent>{}</w:txbxContent></v:textbox></v:rect></w:pict></mc:Fallback></mc:AlternateContent></w:r>"#,
        p(&r(text)),
        p(&r(fallback)),
    )
}

/// The cover title, split over runs as Word does, with a bookmark and proofing marks.
const TITLE: &str = r#"<w:p><w:r><w:t xml:space="preserve">Rapport </w:t></w:r><w:bookmarkStart w:id="5" w:name="Top"/><w:proofErr w:type="spellStart"/><w:r><w:rPr><w:b/></w:rPr><w:t>annu</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>el</w:t></w:r><w:proofErr w:type="spellEnd"/><w:bookmarkEnd w:id="5"/></w:p>"#;

/// A cover line with a tracked deletion and insertion (TPL-34).
const TRACKED: &str = r#"<w:p><w:r><w:t xml:space="preserve">Diffusion </w:t></w:r><w:del w:id="1" w:author="Ann" w:date="2026-01-05T00:00:00Z"><w:r><w:delText>interne</w:delText></w:r></w:del><w:ins w:id="2" w:author="Ann" w:date="2026-01-05T00:00:00Z"><w:r><w:t>restreinte</w:t></w:r></w:ins></w:p>"#;

/// A template with a title, a tracked line, Word's TOC control with its title, a version
/// table, a body, a header with a text box and a footer with page numbers.
fn report(fallback: &str) -> Vec<u8> {
    let toc = format!(
        r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>{}<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> TOC \o "1-3" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Introduction</w:t></w:r></w:p><w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:sdtContent></w:sdt>"#,
        p(&r("Sommaire"))
    );
    let row = |cells: [&str; 3]| -> String {
        let cells: String = cells
            .iter()
            .map(|c| format!("<w:tc>{}</w:tc>", p(&r(c))))
            .collect();
        format!("<w:tr>{cells}</w:tr>")
    };
    let table = format!(
        "<w:tbl>{}{}</w:tbl>",
        row(["Version", "Date", "Description"]),
        row(["1.0", "01/2026", "Création"])
    );
    let body = format!(
        "{TITLE}{TRACKED}{toc}{table}{}{}",
        p(&r("{{body}}")),
        p(&r("Sample body text"))
    );
    let header = p(&format!(
        "{}{}",
        text_box("Confidentiel", fallback),
        r("Réf. interne")
    ));
    let footer = p(&format!(
        "{}{}{}{}",
        r("Page "),
        field("PAGE", "1"),
        r(" sur "),
        field("NUMPAGES", "2")
    ));
    docx(&body, &header, &footer)
}

/// The profile `inspect` proposes for `template`.
fn proposed(template: &[u8]) -> Profile {
    inspect(template).unwrap().value
}

fn listed(texts: &[TemplateText]) -> Vec<(&str, TextPart, &str)> {
    texts
        .iter()
        .map(|t| (t.id.as_str(), t.part, t.text.as_str()))
        .collect()
}

fn edit(
    template: &[u8],
    profile: &Profile,
    edits: &[(&str, &str)],
) -> (EditedTemplate, Vec<&'static str>) {
    let edits: Vec<TextEdit> = edits
        .iter()
        .map(|(id, text)| TextEdit {
            id: (*id).into(),
            text: (*text).into(),
        })
        .collect();
    let output = edit_template_texts(template, profile, &edits).unwrap();
    let warnings = output.warnings.iter().map(|w| w.id).collect();
    (output.value, warnings)
}

fn usage_error(template: &[u8], profile: &Profile, id: &str, text: &str) -> String {
    let edits = [TextEdit {
        id: id.into(),
        text: text.into(),
    }];
    match edit_template_texts(template, profile, &edits) {
        Err(Error::Usage(text)) => text.render(formwork_core::message::Language::En),
        other => panic!(
            "expected a usage error, got {:?}",
            other.map(|o| o.value.changed)
        ),
    }
}

#[test]
fn the_fixed_texts_are_the_cover_toc_title_version_header_headers_and_footers() {
    let template = report("Confidentiel");
    let texts = template_texts(&template, None, &proposed(&template)).unwrap();
    assert_eq!(
        listed(&texts),
        [
            ("document:0", TextPart::Cover, "Rapport annuel"),
            ("document:1", TextPart::Cover, "Diffusion restreinte"),
            ("document:2", TextPart::Toc, "Sommaire"),
            ("document:5", TextPart::VersionTable, "Version"),
            ("document:6", TextPart::VersionTable, "Date"),
            ("document:7", TextPart::VersionTable, "Description"),
            ("header1:0", TextPart::Header, "{picture}Réf. interne"),
            ("header1:1", TextPart::Header, "Confidentiel"),
            ("footer1:0", TextPart::Footer, "Page {PAGE} sur {NUMPAGES}"),
        ]
    );
    // Without an original, the template is its own original.
    assert!(texts.iter().all(|t| t.original.as_deref() == Some(&t.text)));
    assert_eq!(texts[0].style, "Normal");
}

#[test]
fn tpl_32_marks_places_controls_and_boxes_are_tokens() {
    let (template, profile) = marked();
    let texts = template_texts(&template, Some(&common::marks::template()), &profile).unwrap();
    let text = |id: &str| texts.iter().find(|t| t.id == id).unwrap();
    assert_eq!(text("document:1").text, "Version : {version}");
    assert_eq!(
        text("document:1").original.as_deref(),
        Some("Version : x.yz")
    );
    assert_eq!(text("document:3").text, "Fait à Lyon, le {signed}.");
    assert_eq!(
        text("document:9").text,
        "Accessibilité : {checkbox} Libre {checkbox} Groupe {checkbox} Limitée"
    );
    assert_eq!(text("document:11").text, "Client : {control}");
    assert_eq!(text("header1:0").text, "Réf. : {ref}");
    // A `text:` target unmarked is a token too; the title alone is no line.
    let plain = template_texts(&common::marks::template(), None, &marks_profile()).unwrap();
    assert_eq!(plain[0].text, "Version : {version}");
    assert!(plain.iter().all(|t| t.id != "document:0"));
}

#[test]
fn tpl_31_an_edit_replaces_the_runs_between_tokens_and_keeps_the_field() {
    let (template, profile) = marked();
    let (edited, warnings) = edit(&template, &profile, &[("document:1", "Release: {version}")]);
    assert_eq!(edited.changed, ["document:1"]);
    assert!(warnings.is_empty(), "{warnings:?}");
    let document = part(&edited.template, "word/document.xml");
    assert!(
        document.contains(
            r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Release: </w:t></w:r><w:sdt>"#
        ),
        "{document}"
    );
    let texts = template_texts(&edited.template, None, &profile).unwrap();
    assert_eq!(texts[0].text, "Release: {version}");
    // The mark still fills.
    let (docx, _) = convert(profile, edited.template, MARKDOWN);
    assert!(part(&docx, "word/document.xml").contains(">1.02<"));
}

#[test]
fn tpl_31_mixed_runs_take_the_first_look_and_keep_bookmarks() {
    let template = report("Confidentiel");
    let profile = proposed(&template);
    let (edited, warnings) = edit(&template, &profile, &[("document:0", "Annual report")]);
    assert_eq!(warnings, ["TPL-31"]);
    let document = part(&edited.template, "word/document.xml");
    assert!(
        document.contains(r#"<w:p><w:bookmarkStart w:id="5" w:name="Top"/><w:r><w:t xml:space="preserve">Annual report</w:t></w:r><w:bookmarkEnd w:id="5"/></w:p>"#),
        "{document}"
    );
    // A text left as it is writes nothing.
    let (same, warnings) = edit(&template, &profile, &[("document:0", "Rapport annuel")]);
    assert!(same.changed.is_empty() && warnings.is_empty());
    assert_eq!(same.template, template);
}

#[test]
fn tpl_32_an_edit_keeps_its_tokens_and_adds_no_place() {
    let template = report("Confidentiel");
    let profile = proposed(&template);
    let (edited, _) = edit(
        &template,
        &profile,
        &[("footer1:0", "{PAGE} / {NUMPAGES} {{draft}}")],
    );
    let footer = part(&edited.template, "word/footer1.xml");
    assert!(footer.contains("<w:instrText xml:space=\"preserve\"> PAGE </w:instrText>"));
    assert!(footer.contains(" {draft}</w:t>"), "{footer}");
    let texts = template_texts(&edited.template, None, &profile).unwrap();
    assert_eq!(texts.last().unwrap().text, "{PAGE} / {NUMPAGES} {{draft}}");

    assert_eq!(
        usage_error(
            &template,
            &profile,
            "footer1:0",
            "Page {NUMPAGES} sur {PAGE}"
        ),
        "text footer1:0: the text must keep {PAGE}, {NUMPAGES} in this order"
    );
    assert_eq!(
        usage_error(&template, &profile, "document:9", "x"),
        "the template has no fixed text document:9; list them with profile template texts"
    );
    let plain = common::marks::template();
    assert_eq!(
        usage_error(
            &plain,
            &marks_profile(),
            "document:4",
            "Statut : {status} REF-XXXX"
        ),
        "text document:4: the new text holds REF-XXXX, which field ref fills; it would add a place to that field"
    );
}

#[test]
fn tpl_33_a_text_box_and_its_fallback_copy_change_together() {
    let template = report("Confidentiel");
    let profile = proposed(&template);
    let (edited, warnings) = edit(&template, &profile, &[("header1:1", "Restricted")]);
    assert!(warnings.is_empty(), "{warnings:?}");
    let header = part(&edited.template, "word/header1.xml");
    assert_eq!(header.matches(">Restricted<").count(), 2, "{header}");
    // A fallback that shows another text keeps it.
    let template = report("Ancien texte");
    let (edited, warnings) = edit(&template, &profile, &[("header1:1", "Restricted")]);
    assert_eq!(warnings, ["TPL-33"]);
    let header = part(&edited.template, "word/header1.xml");
    assert!(header.contains(">Restricted<") && header.contains(">Ancien texte<"));
}

#[test]
fn tpl_34_an_edit_accepts_the_tracked_changes_of_its_paragraph() {
    let template = report("Confidentiel");
    let profile = proposed(&template);
    let (edited, warnings) = edit(&template, &profile, &[("document:1", "Diffusion publique")]);
    assert_eq!(warnings, ["TPL-34"]);
    let document = part(&edited.template, "word/document.xml");
    assert!(
        !document.contains("w:del ") && !document.contains("w:ins "),
        "{document}"
    );
    assert!(document.contains(">Diffusion publique<"));
    // Another paragraph's changes stay.
    let (edited, _) = edit(&template, &profile, &[("document:0", "Annual report")]);
    let document = part(&edited.template, "word/document.xml");
    assert!(document.contains("<w:delText>interne</w:delText>"));
}

#[test]
fn tpl_35_a_header_cell_and_a_checkbox_label_rename_their_places() {
    let template = acme(&ACME_FR);
    let profile = proposed(&template);
    let texts = template_texts(&template, None, &profile).unwrap();
    let id = |text: &str| {
        texts
            .iter()
            .find(|t| t.text.starts_with(text))
            .map(|t| t.id.clone())
            .unwrap()
    };
    let group = texts
        .iter()
        .find(|t| t.text.starts_with("Accessibilité"))
        .unwrap();
    assert_eq!(
        group.text,
        "Accessibilité : {checkbox} Libre {checkbox} Groupe {checkbox} Limitée {checkbox} Confidentielle"
    );
    let header = id("Description des modifications");
    let new_group = "Access level: {checkbox} Public {checkbox} Groupe {checkbox} Limitée {checkbox} Confidentielle";
    let (edited, warnings) = edit(
        &template,
        &profile,
        &[(&header, "Description of changes"), (&group.id, new_group)],
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        edited.renamed,
        [
            RenamedPlace::VersionHeader(vec![
                "Version".into(),
                "Date".into(),
                "Description of changes".into()
            ]),
            RenamedPlace::GroupLabel {
                key: "accessibilite".into(),
                label: "Access level".into()
            },
            RenamedPlace::Option {
                key: "accessibilite".into(),
                old: "Libre".into(),
                new: "Public".into()
            },
        ]
    );
}

#[test]
fn tpl_35_the_listing_flags_the_texts_that_rename_a_place() {
    let template = acme(&ACME_FR);
    let profile = proposed(&template);
    let renames = |profile: &Profile| -> Vec<(String, String)> {
        template_texts(&template, None, profile)
            .unwrap()
            .into_iter()
            .filter_map(|t| Some((t.text.split(' ').next()?.to_owned(), t.renames?)))
            .collect()
    };
    let flagged = renames(&profile);
    assert!(
        flagged.contains(&("Accessibilité".into(), "choice:accessibilite".into())),
        "{flagged:?}"
    );
    let header = flagged
        .iter()
        .find(|(_, what)| what == "version_table.header");
    assert!(header.is_some(), "{flagged:?}");
    assert_eq!(flagged.len(), 4, "plain texts stay unflagged: {flagged:?}");

    // An edit finds a group's field by its label (an unmarked group), so a label that is not
    // the target's is no rename, whatever the options.
    let mut other_label = profile.clone();
    other_label.fields.get_mut("accessibilite").unwrap().target =
        Some(Target::Choice("Autre".into()));
    assert!(
        renames(&other_label)
            .iter()
            .all(|(_, what)| what == "version_table.header")
    );
}

#[test]
fn tpl_35_a_marked_group_is_flagged_whatever_its_label() {
    use common::controls::checkbox;
    // Two marked groups in the header: one whose label is not its target's, one with none.
    let header = [
        p(&format!(
            "{}{}{}",
            r("Niveau : "),
            checkbox("formwork:level", false),
            r(" Haut")
        )),
        p(&format!(
            "{}{}",
            checkbox("formwork:solo", false),
            r(" Seul")
        )),
        p(&r("Texte simple")),
    ]
    .concat();
    let template = docx(&p(&r("{{body}}")), &header, "");
    let mut profile = proposed(&template);
    for (key, target) in [("level", "Autre"), ("solo", "Absent")] {
        profile.fields.insert(
            key.into(),
            Field {
                target: Some(Target::Choice(target.into())),
                ..Field::default()
            },
        );
    }
    let flags: Vec<Option<String>> = template_texts(&template, None, &profile)
        .unwrap()
        .into_iter()
        .filter(|t| t.part == TextPart::Header)
        .map(|t| t.renames)
        .collect();
    assert_eq!(
        flags,
        [
            Some("choice:level".into()),
            Some("choice:solo".into()),
            None
        ]
    );
}
