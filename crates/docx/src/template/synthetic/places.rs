//! Template places (D10) and targets found again in a replaced template (TPL-20), on the
//! synthetic template with a footer.

use formwork_core::profile::Target;

use super::{document, p, part, run, template_with};
use crate::package::{Package, REL_BASE};
use crate::{Place, PlaceKind, PlacePart, match_targets, template_places};

/// The synthetic template built from `document`, with a footer holding a fixed text and
/// a page number field.
fn with_footer(document: &str) -> Vec<u8> {
    let mut package = Package::open(&template_with(document)).unwrap();
    let main = package.main_document().unwrap();
    let page = format!(
        r#"<w:p>{}<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
        run("Page "),
        run("1")
    );
    let footer = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{}{page}</w:ftr>"#,
        p("Diffusion restreinte")
    );
    let id = package
        .add_part(
            "word/footer1.xml",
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

fn places() -> Vec<Place> {
    template_places(&with_footer(&document())).unwrap()
}

/// The place with this target.
fn place(places: &[Place], target: &str) -> Place {
    places
        .iter()
        .find(|p| p.target.to_string() == target)
        .unwrap_or_else(|| panic!("no place {target} in {places:#?}"))
        .clone()
}

fn target(text: &str) -> Target {
    text.parse().unwrap()
}

/// The targets [`match_targets`] finds, by text or by position.
fn found_targets(
    old: &[u8],
    new: &[u8],
    targets: &[Target],
    filled: &[Target],
) -> Vec<Option<Target>> {
    match_targets(old, new, targets, filled)
        .unwrap()
        .into_iter()
        .map(|found| found.map(|found| found.target))
        .collect()
}

#[test]
fn controls_properties_and_checkbox_groups_are_places() {
    let places = places();
    let subtitle = place(&places, "cc:subtitle");
    assert_eq!(
        (subtitle.kind, subtitle.part, subtitle.label.as_str()),
        (PlaceKind::Control, PlacePart::Cover, "Sous-titre")
    );
    assert_eq!(subtitle.text, "Click here");
    assert!(subtitle.proposed);

    let client = place(&places, "prop:Client");
    assert_eq!(
        (client.kind, client.text.as_str(), client.label.as_str()),
        (PlaceKind::Property, "Client name", "Client")
    );
    assert!(client.proposed);

    let access = place(&places, "choice:Accessibilité");
    assert_eq!(access.kind, PlaceKind::Choice);
    assert_eq!(access.text, "Libre · Groupe · Limitée");
    assert!(access.proposed);
}

#[test]
fn placeholders_are_places_numbered_when_repeated() {
    let places = places();
    let title = place(&places, "text:TITRE");
    assert_eq!((title.kind, title.occurrence), (PlaceKind::Placeholder, 1));
    assert!(title.proposed);
    assert_eq!(place(&places, "text:x.yz").label, "Version");

    let first = place(&places, "text:Prénom NOM#1");
    let second = place(&places, "text:Prénom NOM#2");
    assert_eq!((first.label.as_str(), first.occurrence), ("Rédacteur", 1));
    assert_eq!(
        (second.label.as_str(), second.occurrence),
        ("Approbateur", 2)
    );
    assert!(first.proposed && second.proposed);

    let date = place(&places, "text:XX juin 2026");
    assert_eq!(
        (date.kind, date.part, date.label.as_str()),
        (PlaceKind::Placeholder, PlacePart::Header, "Date")
    );
}

#[test]
fn short_fixed_texts_are_places_but_body_toc_fields_and_samples_are_not() {
    let places = places();
    let restricted = place(&places, "text:Diffusion restreinte");
    assert_eq!(
        (restricted.kind, restricted.part, restricted.proposed),
        (PlaceKind::Text, PlacePart::Footer, false)
    );
    // The same label in the cover and in the signature table.
    let cover = place(&places, "text:Rédacteur#1");
    let signatures = place(&places, "text:Rédacteur#2");
    assert_eq!((cover.occurrence, signatures.occurrence), (1, 2));
    assert_eq!(cover.kind, PlaceKind::Text);

    let texts: Vec<&str> = places.iter().map(|p| p.text.as_str()).collect();
    for absent in [
        "Texte normal",
        "Titre 1",
        "Sample entry 1",
        "1.00",
        "Page 1",
        "Click here",
    ] {
        assert!(
            !places
                .iter()
                .any(|p| p.kind == PlaceKind::Text && p.text == absent),
            "{absent} in {texts:?}"
        );
    }
}

#[test]
fn version_table_header_cells_are_labelled_by_their_own_text() {
    // O3: not by the cell on their left.
    let places = places();
    for header in ["Version", "Date", "Suivi des versions"] {
        let cell = places
            .iter()
            .find(|p| p.kind == PlaceKind::Text && p.part == PlacePart::Cover && p.text == header)
            .unwrap_or_else(|| panic!("no place {header} in {places:#?}"));
        assert_eq!(cell.label, header);
    }
}

#[test]
fn a_paragraph_with_an_inline_control_is_the_control_place_only() {
    let line = format!(
        r#"<w:p>{}<w:sdt><w:sdtPr><w:tag w:val="author"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt></w:p>"#,
        run("Author: "),
        run("Name")
    );
    let toc = "<w:sdt><w:sdtPr><w:docPartObj>";
    let document = document().replacen(toc, &format!("{line}{toc}"), 1);
    let places = template_places(&with_footer(&document)).unwrap();
    let author = place(&places, "cc:author");
    assert_eq!(
        (author.text.as_str(), author.label.as_str()),
        ("Name", "Author")
    );
    assert!(!places.iter().any(|p| p.text.starts_with("Author:")));
}

#[test]
fn a_target_covers_its_place_or_every_occurrence() {
    let places = places();
    let second = place(&places, "text:Prénom NOM#2");
    assert!(second.is_target_of(&target("text:Prénom NOM#2")));
    assert!(second.is_target_of(&target("text:Prénom NOM")));
    assert!(!second.is_target_of(&target("text:Prénom NOM#1")));
    let access = place(&places, "choice:Accessibilité");
    assert!(access.is_target_of(&target("choice:accessibilité ")));
}

#[test]
fn tpl_20_targets_are_found_moved_or_lost_in_a_new_template() {
    let old = with_footer(&document());
    // The new template swaps the two name rows and has no subtitle control.
    let swapped = document()
        .replacen("Rédacteur", "@", 1)
        .replacen("Approbateur", "Rédacteur", 1)
        .replacen('@', "Approbateur", 1);
    let start = swapped
        .find(r#"<w:sdt><w:sdtPr><w:alias w:val="Subtitle"/>"#)
        .unwrap();
    let end = start + swapped[start..].find("</w:sdt>").unwrap() + "</w:sdt>".len();
    let new = with_footer(&format!(
        "{}{}{}",
        &swapped[..start],
        p(""),
        &swapped[end..]
    ));

    let targets: Vec<Target> = [
        "text:Prénom NOM#1",
        "text:Prénom NOM#2",
        "text:TITRE",
        "cc:subtitle",
        "prop:Client",
        "prop:Unknown",
        "choice:Accessibilité",
        "text:Diffusion restreinte",
        "text:Gone",
    ]
    .map(target)
    .to_vec();
    let found: Vec<Option<String>> = found_targets(&old, &new, &targets, &targets)
        .into_iter()
        .map(|t| t.map(|t| t.to_string()))
        .collect();
    let some = |s: &str| Some(s.to_owned());
    assert_eq!(
        found,
        [
            some("text:Prénom NOM#2"),
            some("text:Prénom NOM#1"),
            some("text:TITRE"),
            None,
            some("prop:Client"),
            None,
            some("choice:Accessibilité"),
            some("text:Diffusion restreinte"),
            None,
        ]
    );
    // The same template finds every target where it was.
    let same = found_targets(&old, &old, &targets[..3], &targets[..3]);
    assert_eq!(
        same,
        targets[..3].iter().cloned().map(Some).collect::<Vec<_>>()
    );
}

#[test]
fn tpl_20_a_text_found_only_inside_a_longer_target_is_lost() {
    // D4: the new template has `JJ/MM/AAAA` only; filling gives it to the longer target.
    let dated = |text: &str| template_with(&document().replacen(">TITRE<", text, 1));
    let old = dated(">Le JJ/MM/AAAA, revu le JJ/MM/AA<");
    let new = dated(">Le JJ/MM/AAAA<");
    let targets = ["text:JJ/MM/AAAA", "text:JJ/MM/AA"].map(target).to_vec();
    let found = found_targets(&old, &new, &targets, &targets);
    assert_eq!(found, [Some(targets[0].clone()), None]);
    // Alone, the shorter text is found inside the longer one, as filling would find it.
    let alone = found_targets(&old, &new, &targets[1..], &targets[1..]);
    assert_eq!(alone, [Some(targets[1].clone())]);
    // An occurrence number counts only what the longer target leaves.
    let numbered = ["text:JJ/MM/AAAA", "text:JJ/MM/AA#1"].map(target).to_vec();
    let found = found_targets(&old, &new, &numbered, &numbered);
    assert_eq!(found[1], None);
    // A disabled field fills nothing: its longer text does not take the shorter one.
    let found = found_targets(&old, &new, &targets, &targets[1..]);
    assert_eq!(found, [Some(targets[0].clone()), Some(targets[1].clone())]);
}
