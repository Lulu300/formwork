//! Field values edited in Word and read back (WRD-11), on the synthetic template plus a
//! signature table labelled from the cells above and a footer. Each test generates a
//! DOCX, edits its XML as Word would, converts it back and checks the front matter.

use std::path::Path;

use formwork_core::front_matter::{self, Value};
use formwork_core::metadata::TextOccurrence;
use formwork_core::profile::{Field, Target};
use formwork_core::{FrontMatter, Profile, ProfilePackage, Warning};

use super::{FRONT_MATTER, document, p, part, row, table, template_with};
use crate::package::{Package, REL_BASE};
use crate::template::checkbox;
use crate::template::xml::{paragraphs, parse, splice};
use crate::{docx_to_markdown, inspect, markdown_to_docx, read_metadata};
use formwork_core::diagram::NoRenderer;

const FOOTER: &str = "word/footer1.xml";

/// The synthetic template with a signature table, whose names take their label from the
/// cell above, and a footer with `Classification : XXX`.
fn template() -> Vec<u8> {
    let signatures = table(
        2,
        &[
            row(&[&p("Vérificateur"), &p("Valideur")]),
            row(&[&p("[Signature]"), &p("[Visa]")]),
        ],
    );
    let toc = "<w:sdt><w:sdtPr><w:docPartObj>";
    let document = document().replacen(toc, &format!("{signatures}{toc}"), 1);
    let mut package = Package::open(&template_with(&document)).unwrap();
    let main = package.main_document().unwrap();
    let footer = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{}</w:ftr>"#,
        p("Classification : XXX")
    );
    let id = package
        .add_part(
            FOOTER,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml",
            &main,
            &format!("{REL_BASE}/footer"),
            footer.into_bytes(),
        )
        .unwrap();
    let xml = part(&package, "word/document.xml").replace(
        "<w:pgSz ",
        &format!(r#"<w:footerReference w:type="default" r:id="{id}"/><w:pgSz "#),
    );
    package.set_part("word/document.xml", xml.into_bytes());
    package.save().unwrap()
}

fn profile_package() -> ProfilePackage {
    let template = template();
    let mut profile = inspect(&template).unwrap().value;
    profile.id = "synthetic".into();
    ProfilePackage::new(profile, template).unwrap()
}

fn markdown() -> String {
    let extra = "verificateur: Paul Durand\nvalideur: Claire Petit\nclassification: Interne\n";
    format!(
        "{}\nGenerated body.\n",
        FRONT_MATTER.replace(
            "client: ACME & Co\n",
            &format!("client: ACME & Co\n{extra}")
        )
    )
}

/// The DOCX generated from [`markdown`], without warnings.
fn generated(package: &ProfilePackage) -> Vec<u8> {
    let output = markdown_to_docx(
        &markdown(),
        Path::new("."),
        package,
        &[],
        false,
        None,
        &NoRenderer,
    )
    .unwrap();
    assert_eq!(output.warnings, []);
    output.value
}

/// The front matter and the WRD-11 warnings of `docx` converted back.
fn back(docx: &[u8], profile: &Profile) -> (FrontMatter, Vec<Warning>) {
    let output = docx_to_markdown(docx, profile, Path::new("back.md")).unwrap();
    let front_matter = front_matter::parse(&output.value.markdown).unwrap().value.0;
    let warnings = output
        .warnings
        .into_iter()
        .filter(|w| w.id == "WRD-11")
        .collect();
    (front_matter, warnings)
}

/// `docx` with each paragraph of `part` whose text is `old` retyped as `new`, in the
/// paragraph's first run, as Word does.
fn retyped(docx: &[u8], part: &str, edits: &[(&str, &str)]) -> Vec<u8> {
    let mut package = Package::open(docx).unwrap();
    let mut xml = super::part(&package, part);
    for (old, new) in edits {
        let root = parse(&xml).unwrap();
        let paragraphs = paragraphs(&root, &xml);
        let paragraph = paragraphs
            .iter()
            .find(|p| p.text == *old)
            .unwrap_or_else(|| panic!("no paragraph {old:?} in {part}"));
        let edits = paragraph.replace(&[(0..old.len(), (*new).to_owned())]);
        xml = splice(&xml, edits);
    }
    package.set_part(part, xml.into_bytes());
    package.save().unwrap()
}

/// `docx` with `old` replaced by `new` once in the raw XML of `part`.
fn replaced(docx: &[u8], part: &str, old: &str, new: &str) -> Vec<u8> {
    let mut package = Package::open(docx).unwrap();
    let xml = super::part(&package, part);
    assert!(xml.contains(old), "{old} not in {part}");
    package.set_part(part, xml.replacen(old, new, 1).into_bytes());
    package.save().unwrap()
}

/// `docx` with the options `chosen` of the group labelled `label` checked, the others unchecked.
fn checked(docx: &[u8], label: &str, chosen: &[usize]) -> Vec<u8> {
    let mut package = Package::open(docx).unwrap();
    let xml = part(&package, "word/document.xml");
    let root = parse(&xml).unwrap();
    let paragraphs = paragraphs(&root, &xml);
    let groups = checkbox::groups(&paragraphs, &xml);
    let group = groups.iter().find(|g| g.label == label).unwrap();
    let edits = checkbox::check(group, chosen, &paragraphs, &xml);
    package.set_part("word/document.xml", splice(&xml, edits).into_bytes());
    package.save().unwrap()
}

fn text(fm: &FrontMatter, key: &str) -> Option<String> {
    match fm.custom.iter().find(|(name, _)| name == key)?.1.clone() {
        Value::Scalar(text) => Some(text),
        _ => None,
    }
}

fn keys(warnings: &[Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.text.key()).collect()
}

#[test]
fn wrd_11_the_record_holds_each_field_and_the_text_around_it() {
    let docx = generated(&profile_package());
    let fields = read_metadata(&docx).unwrap().unwrap().fields;
    let summary: Vec<(&str, &str, &str)> = fields
        .iter()
        .map(|f| (f.key.as_str(), f.source.as_str(), f.text.as_str()))
        .collect();
    assert_eq!(
        summary,
        [
            ("subtitle", "subtitle", "Module facturation"),
            ("client", "client", "ACME & Co"),
            ("title", "title", "Spécifications"),
            ("version", "version", "1.2"),
            ("redacteur", "redacteur", "Jean Dupont"),
            ("approbateur", "approbateur", "Marie Martin"),
            ("verificateur", "verificateur", "Paul Durand"),
            ("valideur", "valideur", "Claire Petit"),
            ("date", "date", "20 octobre 2026"),
            ("date-2", "date", "20/10/2026"),
            ("classification", "classification", "Interne"),
            ("accessibilite", "accessibilite", "Groupe"),
        ]
    );
    let place = |key: &str| fields.iter().find(|f| f.key == key).unwrap().occurrences[0].clone();
    let main = "word/document.xml".to_owned();
    assert_eq!(
        place("version"),
        TextOccurrence {
            part: main.clone(),
            before: "Version : ".into(),
            index: 1,
            count: 1,
            ..TextOccurrence::default()
        }
    );
    // TPL-02: the second `Prénom NOM` is labelled by the cell on its left.
    let approbateur = place("approbateur");
    assert_eq!(
        (approbateur.label.as_str(), approbateur.above),
        ("Approbateur", false)
    );
    let verificateur = place("verificateur");
    assert_eq!(
        (verificateur.label.as_str(), verificateur.above),
        ("Vérificateur", true)
    );
    // Both header dates follow `Date : `: their position tells them apart.
    let (date, date_2) = (place("date"), place("date-2"));
    assert_eq!((date.index, date.count, date_2.index), (1, 2, 2));
    assert_eq!(date.part, "word/header1.xml");
    assert_eq!(place("classification").part, FOOTER);
    let date = fields.iter().find(|f| f.key == "date").unwrap();
    assert_eq!(date.format.as_deref(), Some("dd MMMM yyyy"));
}

#[test]
fn wrd_11_an_unedited_document_gives_the_front_matter_as_before() {
    let package = profile_package();
    let docx = generated(&package);
    let output = docx_to_markdown(&docx, &package.profile, Path::new("back.md")).unwrap();
    assert!(output.warnings.iter().all(|w| w.id != "WRD-11"));
    // Without the record, as before read-back existed.
    let mut without = Package::open(&docx).unwrap();
    let mut metadata = without.metadata().unwrap().unwrap();
    metadata.fields.clear();
    without.set_metadata(&metadata).unwrap();
    let before = docx_to_markdown(
        &without.save().unwrap(),
        &package.profile,
        Path::new("back.md"),
    );
    assert_eq!(output.value.markdown, before.unwrap().value.markdown);
}

#[test]
fn wrd_11_text_values_edited_in_word_go_to_the_front_matter() {
    let package = profile_package();
    let docx = retyped(
        &generated(&package),
        "word/document.xml",
        &[
            ("Spécifications", "Spécifications détaillées"),
            ("Version : 1.2", "Version : 1.10"),
            ("Marie Martin", "Luc Bernard"),
            ("Paul Durand", "Anne Roy"),
        ],
    );
    let docx = retyped(
        &docx,
        "word/header1.xml",
        &[("Date : 20 octobre 2026", "Date : 12 juin 2026")],
    );
    let docx = retyped(
        &docx,
        FOOTER,
        &[("Classification : Interne", "Classification : Confidentiel")],
    );
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(fm.title.as_deref(), Some("Spécifications détaillées"));
    assert_eq!(fm.version.as_deref(), Some("1.10"), "kept as written");
    assert_eq!(fm.date.as_deref(), Some("2026-06-12"), "French month name");
    assert_eq!(text(&fm, "approbateur").as_deref(), Some("Luc Bernard"));
    assert_eq!(text(&fm, "redacteur").as_deref(), Some("Jean Dupont"));
    assert_eq!(text(&fm, "verificateur").as_deref(), Some("Anne Roy"));
    assert_eq!(text(&fm, "classification").as_deref(), Some("Confidentiel"));
    // `history` stays as embedded: its table was not edited.
    assert_eq!(fm.history.len(), 2);
    // A cover version above the history is kept, with a warning (FMT-10).
    let mut expected = vec!["WRD-11.changed"; 6];
    expected.push("WRD-11.version-ahead");
    assert_eq!(keys(&warnings), expected);
    assert!(warnings.iter().any(|w| w.message
        == r#"field date was changed in Word: date goes from "2026-10-20" to "2026-06-12""#));
}

/// A cover date typed in Word in a form usual in the document's language, not the field
/// format, is read as a `history` date is (FMT-07).
#[test]
fn fmt_07_wrd_11_a_cover_date_typed_the_usual_way_is_read_back() {
    let package = profile_package();
    let docx = retyped(
        &generated(&package),
        "word/header1.xml",
        &[("Date : 20 octobre 2026", "Date : 12/06/2026")],
    );
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(fm.date.as_deref(), Some("2026-06-12"));
    assert_eq!(keys(&warnings), ["WRD-11.changed"]);
}

#[test]
fn wrd_11_a_checked_option_and_a_property_are_read_back() {
    let package = profile_package();
    let docx = checked(&generated(&package), "Accessibilité", &[2]);
    let docx = replaced(&docx, "docProps/custom.xml", "ACME &amp; Co", "Globex");
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(text(&fm, "accessibilite").as_deref(), Some("Limitée"));
    assert_eq!(text(&fm, "client").as_deref(), Some("Globex"));
    assert_eq!(keys(&warnings), ["WRD-11.changed"; 2]);
}

#[test]
fn wrd_11_fields_that_cannot_be_read_back_keep_their_value_and_warn() {
    let package = profile_package();
    let original = generated(&package);
    let docx = retyped(
        &original,
        "word/document.xml",
        &[("Version : 1.2", "Révision : 1.3")],
    );
    let docx = retyped(
        &docx,
        "word/header1.xml",
        &[("Date : 20 octobre 2026", "Date : bientôt")],
    );
    let docx = retyped(
        &docx,
        "word/document.xml",
        &[(
            "[ ] Libre [X] Groupe [ ] Limitée",
            "[X] Libre [X] Groupe [ ] Limitée",
        )],
    );
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(fm.version.as_deref(), Some("1.2"));
    assert_eq!(fm.date.as_deref(), Some("2026-10-20"));
    assert_eq!(text(&fm, "accessibilite").as_deref(), Some("Groupe"));
    assert_eq!(
        keys(&warnings),
        [
            "WRD-11.text-not-found",
            "WRD-11.bad-date",
            "WRD-11.several-options"
        ]
    );
    // No option checked.
    let docx = retyped(
        &original,
        "word/document.xml",
        &[(
            "[ ] Libre [X] Groupe [ ] Limitée",
            "[ ] Libre [ ] Groupe [ ] Limitée",
        )],
    );
    assert_eq!(keys(&back(&docx, &package.profile).1), ["WRD-11.no-option"]);
}

#[test]
fn wrd_11_ambiguous_surroundings_are_not_read_back() {
    let package = profile_package();
    let docx = retyped(
        &generated(&package),
        "word/header1.xml",
        &[("Date : 20 octobre 2026", "Date : 12 juin 2026")],
    );
    // A third `Date : ` paragraph: the recorded position no longer holds.
    let docx = replaced(
        &docx,
        "word/header1.xml",
        "</w:hdr>",
        &format!("{}</w:hdr>", p("Date : 01/01/2027")),
    );
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(fm.date.as_deref(), Some("2026-10-20"));
    // `date-2` still shows its recorded text: unchanged, silently.
    assert_eq!(keys(&warnings), ["WRD-11.ambiguous"]);
}

#[test]
fn wrd_11_the_first_field_that_differs_wins_for_a_key() {
    let package = profile_package();
    let docx = retyped(
        &generated(&package),
        "word/header1.xml",
        &[
            ("Date : 20 octobre 2026", "Date : 12 juin 2026"),
            ("Date : 20/10/2026", "Date : 13/06/2026"),
        ],
    );
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(fm.date.as_deref(), Some("2026-06-12"));
    // The other field was edited differently: a warning names both values.
    assert_eq!(keys(&warnings), ["WRD-11.changed", "WRD-11.conflict"]);
}

#[test]
fn wrd_11_disabled_fields_and_files_without_record_are_not_read_back() {
    let mut package = profile_package();
    package.profile.fields["client"].disabled = true;
    let docx = replaced(
        &generated(&package),
        "docProps/custom.xml",
        "Client name",
        "Globex",
    );
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(text(&fm, "client").as_deref(), Some("ACME & Co"));
    assert_eq!(warnings, []);
    // A file written before the record existed (1.0.0).
    let package = profile_package();
    let docx = retyped(
        &generated(&package),
        "word/document.xml",
        &[("Version : 1.2", "Version : 2.0")],
    );
    let mut old = Package::open(&docx).unwrap();
    let mut metadata = old.metadata().unwrap().unwrap();
    metadata.fields.clear();
    old.set_metadata(&metadata).unwrap();
    let (fm, warnings) = back(&old.save().unwrap(), &package.profile);
    assert_eq!(fm.version.as_deref(), Some("1.2"));
    assert_eq!(warnings, []);
}

#[test]
fn wrd_11_an_emptied_value_removes_its_key() {
    let package = profile_package();
    let docx = retyped(
        &generated(&package),
        FOOTER,
        &[("Classification : Interne", "Classification : ")],
    );
    let (fm, warnings) = back(&docx, &package.profile);
    assert_eq!(text(&fm, "classification"), None);
    assert_eq!(keys(&warnings), ["WRD-11.emptied"]);
}

#[test]
fn wrd_11_a_value_placed_where_it_cannot_be_found_again_warns() {
    let mut package = profile_package();
    // A placeholder in the table of contents, which read-back never searches.
    let target = Target::Text {
        placeholder: "Sample entry 1".into(),
        occurrence: None,
    };
    let field = Field {
        target: Some(target),
        ..Field::default()
    };
    package.profile.fields.insert("entry".into(), field);
    let markdown = markdown().replace(
        "classification: Interne\n",
        "classification: Interne\nentry: Intro\n",
    );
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
    assert_eq!(keys(&output.warnings), ["WRD-11.untraceable"]);
    let fields = read_metadata(&output.value).unwrap().unwrap().fields;
    assert!(fields.iter().all(|f| f.key != "entry"));
}

/// A package where `approbateur` fills both `Prénom NOM` cells: one field, two places.
fn two_places_package() -> ProfilePackage {
    let mut package = profile_package();
    package.profile.fields["redacteur"].disabled = true;
    package.profile.fields["approbateur"].target = Some("text:Prénom NOM".parse().unwrap());
    package
}

#[test]
fn wrd_11_one_field_edited_differently_in_two_places_warns_and_the_first_wins() {
    let package = two_places_package();
    let docx = generated(&package);
    let record = read_metadata(&docx).unwrap().unwrap().fields;
    let approbateur = record.iter().find(|f| f.key == "approbateur").unwrap();
    assert_eq!(approbateur.occurrences.len(), 2);

    let docx_a = retyped(
        &docx,
        "word/document.xml",
        &[("Marie Martin", "Anne A"), ("Marie Martin", "Bruno B")],
    );
    let (fm, warnings) = back(&docx_a, &package.profile);
    assert_eq!(
        fm.text("approbateur", &package.profile).as_deref(),
        Some("Anne A")
    );
    assert_eq!(keys(&warnings), ["WRD-11.changed", "WRD-11.conflict"]);
    assert_eq!(
        warnings[1].message,
        r#"field approbateur was edited differently in Word at several places: approbateur takes the first, "Anne A", and not "Bruno B""#
    );

    // The same edit in both places is one change.
    let same = retyped(
        &docx,
        "word/document.xml",
        &[("Marie Martin", "Anne A"), ("Marie Martin", "Anne A")],
    );
    let (_, warnings) = back(&same, &package.profile);
    assert_eq!(keys(&warnings), ["WRD-11.changed"]);
}
