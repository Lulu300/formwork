//! The fixed texts of an installed variant, edited with the profile (SPEC §10, TPL-31 to
//! TPL-35), and a language's Word template copied onto another one (TPL-36). On the
//! synthetic Acme pair.

use crate::common;

use std::fs;

use common::{ACME_EN, ACME_FR, CORP, Home, acme};
use formwork_core::profile::{FieldDefault, Target};
use formwork_ops::{
    Error, FamilyInfo, ProfileStore, TextEdit, add_variant, copy_template, edit_template_texts,
    new_profile, restore_template, template_texts,
};

const ACME: &str = "acme";

/// Installs the French Acme profile as `inspect` proposes it, `Limitée` by default.
fn install(home: &Home) -> ProfileStore {
    let store = home.store();
    let file = home.write("acme-fr.docx", acme(&ACME_FR));
    let info = FamilyInfo {
        lang: Some("fr".into()),
        ..FamilyInfo::default()
    };
    new_profile(&store, &file, ACME, "Acme", &info, false).unwrap();
    let mut package = store.load(ACME).unwrap();
    package.family.variants["fr"].fields["accessibilite"].default =
        Some(FieldDefault::Fixed("Limitée".into()));
    store.save(&package).unwrap();
    store
}

fn edits(pairs: &[(&str, &str)]) -> Vec<TextEdit> {
    pairs
        .iter()
        .map(|(id, text)| TextEdit {
            id: (*id).into(),
            text: (*text).into(),
        })
        .collect()
}

/// The id of the fixed text of `lang` that starts with `start`.
fn id_of(store: &ProfileStore, lang: &str, start: &str) -> String {
    let texts = template_texts(store, ACME, Some(lang)).unwrap();
    let text = texts.iter().find(|t| t.text.starts_with(start));
    text.unwrap_or_else(|| panic!("no text {start}: {texts:?}"))
        .id
        .clone()
}

fn ids(warnings: &[formwork_core::Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.id).collect()
}

fn package_bytes(home: &Home, id: &str) -> Vec<u8> {
    fs::read(home.root().join(format!("profiles/{id}.formwork-profile"))).unwrap()
}

#[test]
fn texts_show_the_original_next_to_the_marked_template() {
    let home = Home::new();
    let store = install(&home);
    let texts = template_texts(&store, ACME, None).unwrap();
    let version = texts
        .iter()
        .find(|t| t.text.starts_with("Version"))
        .unwrap();
    assert_eq!(version.text, "Version : {version}");
    assert_eq!(version.original.as_deref(), Some("Version : x.yz"));
    assert!(texts.iter().any(|t| t.text == "Nom et rôle"));
}

#[test]
fn tpl_35_an_edit_saves_the_template_and_the_places_it_renames() {
    let home = Home::new();
    let store = install(&home);
    let header = id_of(&store, "fr", "Description des modifications");
    let group = id_of(&store, "fr", "Accessibilité");
    let before = package_bytes(&home, ACME);
    let new_group = "Access level: {checkbox} Libre {checkbox} Groupe {checkbox} Restricted {checkbox} Confidentielle";
    let changes = edits(&[(&header, "Description of changes"), (&group, new_group)]);

    let dry = edit_template_texts(&store, ACME, None, &changes, true).unwrap();
    assert_eq!(
        package_bytes(&home, ACME),
        before,
        "a dry run saves nothing"
    );
    let edited = edit_template_texts(&store, ACME, None, &changes, false).unwrap();
    assert!(edited.warnings.is_empty(), "{:?}", edited.warnings);
    assert_eq!(edited.value.changed, [header.clone(), group.clone()]);
    assert_eq!(edited.value.texts, dry.value.texts);
    let text = |id: &str| edited.value.texts.iter().find(|t| t.id == id).unwrap();
    assert_eq!(text(&group).text, new_group);
    assert!(
        text(&group)
            .original
            .as_deref()
            .unwrap()
            .starts_with("Accessibilité")
    );

    let fr = &store.load(ACME).unwrap().family.variants["fr"];
    let table = fr.version_table.as_ref().unwrap();
    assert_eq!(table.header, ["Version", "Date", "Description of changes"]);
    let access = &fr.fields["accessibilite"];
    assert_eq!(access.target, Some(Target::Choice("Access level".into())));
    assert_eq!(access.options[2], "Restricted");
    assert_eq!(
        access.default,
        Some(FieldDefault::Fixed("Restricted".into()))
    );
    assert_eq!(fr.option_aliases["accessibilite"]["Limitée"], "Restricted");
    assert_eq!(edited.value.profile, store.load(ACME).unwrap().family);

    // A lost token saves nothing.
    let saved = package_bytes(&home, ACME);
    let broken = edits(&[(&group, "Access level")]);
    let error = edit_template_texts(&store, ACME, None, &broken, false).unwrap_err();
    assert!(matches!(error, Error::Usage(_)), "{error:?}");
    assert_eq!(package_bytes(&home, ACME), saved);
}

#[test]
fn the_first_edit_keeps_the_template_as_the_original() {
    let home = Home::new();
    let store = home.store();
    assert!(
        store.load(CORP).unwrap().family.variants["en"]
            .original
            .is_none()
    );
    let texts = template_texts(&store, CORP, None).unwrap();
    assert_eq!(texts[0].text, "Version {version}");
    let changes = edits(&[(&texts[0].id, "Release {version}")]);
    edit_template_texts(&store, CORP, None, &changes, false).unwrap();
    assert!(
        store.load(CORP).unwrap().family.variants["en"]
            .original
            .is_some()
    );
    let texts = template_texts(&store, CORP, None).unwrap();
    assert_eq!(texts[0].text, "Release {version}");
    assert_eq!(texts[0].original.as_deref(), Some("Version {version}"));
}

#[test]
fn tpl_36_a_copied_template_brings_the_source_texts_and_keeps_the_variant_settings() {
    let home = Home::new();
    let store = install(&home);
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    add_variant(&store, ACME, "en", Some("fr"), Some(&english)).unwrap();
    let before = store.load(ACME).unwrap().family.variants["en"].clone();

    let copied = copy_template(&store, ACME, "fr", Some("en"), false).unwrap();
    let warnings = ids(&copied.warnings);
    assert_eq!(warnings.last(), Some(&"TPL-36"), "{:?}", copied.warnings);
    let message = copied.warnings.last().unwrap().message.to_string();
    assert!(message.contains("the same as in FR"), "{message}");
    let report = &copied.value.report;
    let found: Vec<&str> = report.found.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(
        found,
        ["title", "version", "nom-et-role", "date"],
        "{report:?}"
    );
    assert!(report.lost.is_empty(), "{report:?}");
    assert!(
        report.new.is_empty(),
        "the marks the fields use are no new places"
    );
    assert!(copied.value.check.pending);

    let package = store.load(ACME).unwrap();
    let en = &package.family.variants["en"];
    // The variant's own settings stay, such as its date format; the boxes and the
    // version table header follow the copy, as a replace makes them.
    assert_eq!(en.fields["date"].format, before.fields["date"].format);
    assert_eq!(en.fields["accessibilite"].options, ACME_FR.options);
    assert_eq!(
        en.version_table.as_ref().unwrap().header,
        ["Version", "Date", "Description des modifications"]
    );
    // Its texts are the source's, with the source's original alongside.
    let texts = template_texts(&store, ACME, Some("en")).unwrap();
    let title = texts
        .iter()
        .find(|t| t.text.starts_with("Version"))
        .unwrap();
    assert_eq!(title.original.as_deref(), Some("Version : x.yz"));

    restore_template(&store, ACME, Some("en")).unwrap();
    assert_eq!(store.load(ACME).unwrap().family.variants["en"], before);
}

#[test]
fn tpl_36_a_copy_needs_two_languages_with_a_word_template() {
    let home = Home::new();
    let store = install(&home);
    let usage = |result: Result<_, Error>| match result {
        Err(Error::Usage(text)) => text.key(),
        other => panic!("{:?}", other.map(|o: formwork_core::Output<_>| o.warnings)),
    };
    assert_eq!(
        usage(copy_template(&store, ACME, "fr", None, true)),
        "usage.copy-same"
    );
    let missing = copy_template(&store, ACME, "de", None, true).unwrap_err();
    assert!(matches!(missing, Error::Profile(_)), "{missing:?}");
}
