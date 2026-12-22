//! The texts, words and typography a theme takes from its profile and from each language.

use std::collections::BTreeMap;

use formwork_ops::{
    Error, ImportOutcome, Mapping, ProfileStore, THEME_RECORD, add_theme_variant, export_profiles,
    export_theme, import_profiles, read_theme, save_mapping, set_theme, set_typography_link,
};

use crate::common::Home;
use crate::themes::acme;

/// Saves the settings `yaml` over the French variant of `acme`.
fn save_fr(store: &ProfileStore, yaml: &str) {
    let mapping = Mapping::from_yaml(yaml).unwrap();
    let saved = save_mapping(store, "acme", mapping, Some("fr")).unwrap();
    // The word key of a later Formwork is kept, with SMP-04 as its only warning.
    let ids: Vec<_> = saved.warnings.iter().map(|w| w.id).collect();
    assert!(ids.iter().all(|id| *id == "SMP-04"), "{:?}", saved.warnings);
}

/// Every 4.2 key in the French override of `acme`, and the PDF choice of English.
const TEXTS: &str = "theme:
  header: \"{title} (fr)\"
  footer: Page {page}
  notice: A notice
  cover_note: A cover note
  closing: \"\"
  words:
    contents: Sommaire
    other-word: kept
  typography:
    quotes: french
  pdf: default
";

#[test]
fn theme_texts_save_export_and_come_back_from_the_folder() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    let before = store.load("acme").unwrap();
    let own = before.family.variants["fr"].theme.clone().unwrap();
    assert_eq!(own.notice.as_deref(), Some("A notice"));
    assert_eq!(own.closing.as_deref(), Some(""));
    assert_eq!(own.words["contents"], "Sommaire");
    assert!(own.typography.is_some());

    let folder = home.work().join("look");
    export_theme(&store, "acme", &folder, false).unwrap();
    let fr = std::fs::read_to_string(folder.join("texts/fr.yaml")).unwrap();
    assert!(
        fr.contains("notice: A notice") && fr.contains("contents: Sommaire"),
        "{fr}"
    );
    assert!(!fr.contains("pdf"), "{fr}");
    // The 26 words: the changed one as a value, the 24 others commented with their word.
    assert!(
        fr.contains("  # note: Remarque") && fr.contains("  # of: sur"),
        "{fr}"
    );
    assert_eq!(fr.matches("\n  # ").count(), 25, "{fr}");
    // English inherits the family texts as comments, and lists its words under a comment.
    let en = std::fs::read_to_string(folder.join("texts/en.yaml")).unwrap();
    assert!(en.contains("# words:\n#   note: Note\n"), "{en}");

    // Reading the folder back leaves the profile as it was, the PDF choice included.
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    assert_eq!(look.texts.keys().collect::<Vec<_>>(), ["en", "fr"]);
    set_theme(&store, "acme", None, Some(look)).unwrap();
    assert_eq!(
        store.load("acme").unwrap().family.variants,
        before.family.variants
    );

    // An edited file replaces its language's texts and words, and keeps its PDF choice.
    std::fs::write(folder.join("texts/fr.yaml"), "words:\n  of: de\n").unwrap();
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    set_theme(&store, "acme", None, Some(look)).unwrap();
    let own = store.load("acme").unwrap().family.variants["fr"]
        .theme
        .clone()
        .unwrap();
    assert_eq!(
        own.words.iter().collect::<Vec<_>>(),
        [(&"of".to_owned(), &"de".to_owned())]
    );
    assert_eq!((own.header, own.typography), (None, None));
    assert_eq!(own.pdf, Some(formwork_core::theme::ThemePdf::Default));
}

#[test]
fn a_look_without_texts_leaves_the_languages_and_one_for_an_unknown_language_changes_nothing() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    let before = store.load("acme").unwrap();
    let folder = home.work().join("look");
    export_theme(&store, "acme", &folder, false).unwrap();

    // A 4.1 folder has no texts/: the overrides stay.
    std::fs::remove_dir_all(folder.join("texts")).unwrap();
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    assert!(look.texts.is_empty());
    set_theme(&store, "acme", None, Some(look)).unwrap();
    assert_eq!(
        store.load("acme").unwrap().family.variants,
        before.family.variants
    );

    // A file for a language the profile lacks is refused, and the other file is not applied.
    std::fs::create_dir(folder.join("texts")).unwrap();
    std::fs::write(folder.join("texts/fr.yaml"), "header: Changed\n").unwrap();
    std::fs::write(folder.join("texts/de.yaml"), "header: Kopf\n").unwrap();
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    let refused = set_theme(&store, "acme", None, Some(look));
    let error = refused.expect_err("an error");
    assert_eq!(error.text().key(), "usage.theme-texts-lang");
    assert_eq!(error.text().arg("lang"), Some("de"));
    assert_eq!(
        store.load("acme").unwrap().family.variants,
        before.family.variants
    );
}

#[test]
fn typography_null_relinks_and_link_and_unlink_copy_and_drop_the_typography() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    save_fr(&store, "theme:\n  header: Kept\n  typography: null\n");
    let own = store.load("acme").unwrap().family.variants["fr"]
        .theme
        .clone()
        .unwrap();
    assert_eq!(
        (own.header.as_deref(), own.typography.is_none()),
        (Some("Kept"), true)
    );

    // Unlink copies the variant's typography; a second unlink keeps the copy.
    save_fr(&store, "typography:\n  quotes: german\n");
    set_typography_link(&store, "acme", Some("fr"), true).unwrap();
    let family = store.load("acme").unwrap().family;
    let copied = family.variants["fr"].theme.clone().unwrap().typography;
    assert_eq!(copied, Some(family.variants["fr"].typography.clone()));
    save_fr(&store, "typography:\n  quotes: french\n");
    set_typography_link(&store, "acme", Some("fr"), true).unwrap();
    let family = store.load("acme").unwrap().family;
    assert_eq!(
        family.variants["fr"].theme.as_ref().unwrap().typography,
        copied
    );

    // Link drops it, and an override that held nothing else goes with it.
    set_typography_link(&store, "acme", Some("fr"), false).unwrap();
    let own = store.load("acme").unwrap().family.variants["fr"]
        .theme
        .clone()
        .unwrap();
    assert!(own.typography.is_none() && own.header.as_deref() == Some("Kept"));
    set_typography_link(&store, "acme", Some("en"), true).unwrap();
    set_typography_link(&store, "acme", Some("en"), false).unwrap();
    assert!(
        store.load("acme").unwrap().family.variants["en"]
            .theme
            .is_none()
    );
    assert!(matches!(
        set_typography_link(&store, "acme", Some("de"), true),
        Err(Error::Profile(_))
    ));
    store.remove("acme").unwrap();
    assert!(matches!(
        set_typography_link(&store, "acme", None, true),
        Err(Error::ProfileNotFound(_))
    ));
}

#[test]
fn a_bundle_keeps_every_theme_text_word_and_typography() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    let bundle = home.work().join("team.formwork-profiles");
    export_profiles(&store, Some(&["acme".to_owned()]), &bundle, false).unwrap();

    let fresh = Home::new();
    let imported = import_profiles(&fresh.store(), &bundle, &BTreeMap::new()).unwrap();
    assert_eq!(imported.value[0].outcome, ImportOutcome::Added);
    let theirs = fresh.store().load("acme").unwrap();
    let ours = store.load("acme").unwrap();
    assert_eq!(theirs.family.variants, ours.family.variants);
    assert_eq!(theirs.hash().unwrap(), ours.hash().unwrap());
}

#[test]
fn a_copied_language_follows_the_family_texts_and_words() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    add_theme_variant(&store, "acme", "de", Some("fr")).unwrap();
    let own = store.load("acme").unwrap().family.variants["de"]
        .theme
        .clone()
        .unwrap();
    // No text or word of French; the typography and the PDF choice are copied.
    assert_eq!(
        (
            own.header,
            own.footer,
            own.notice,
            own.cover_note,
            own.closing
        ),
        (None, None, None, None, None)
    );
    assert!(own.words.is_empty());
    assert!(own.typography.is_some());
    assert_eq!(own.pdf, Some(formwork_core::theme::ThemePdf::Default));
}
