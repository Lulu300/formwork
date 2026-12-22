//! Tests of theme records, theme ids and what a family or a variant produces.

use std::io::{Cursor, Read};

use super::*;
use crate::family::{FamilyPackage, theme_from_yaml, theme_to_yaml};
use crate::message::Language;
use crate::profile::tests::{fake_docx, zip_of};
use crate::typography::{Quotes, SpaceBefore};

/// A family with both parts as Formwork 4.0 and 4.1 write it, none of the 4.2 keys
/// used.
const SAVED_4_1: &str = include_str!("../family/fixtures/theme-profile.yaml");

/// The package of `yaml`, with its templates and theme files.
fn package(yaml: &str) -> FamilyPackage {
    let svg: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
    let zip = zip_of(&[
        ("profile.yaml", yaml.as_bytes()),
        ("templates/fr.docx", &fake_docx()),
        ("templates/en.docx", &fake_docx()),
        ("theme/logo.svg", svg),
        ("theme/custom.typ", b"// custom"),
        ("theme/custom.css", b"/* custom */"),
    ]);
    FamilyPackage::from_bytes(&zip).unwrap()
}

/// The `profile.yaml` that saving `package` writes.
fn saved(package: &FamilyPackage) -> String {
    let bytes = package.to_bytes().unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut yaml = String::new();
    archive
        .by_name("profile.yaml")
        .unwrap()
        .read_to_string(&mut yaml)
        .unwrap();
    yaml
}

#[test]
fn a_profile_without_the_4_2_keys_is_written_as_in_4_1() {
    let package = package(SAVED_4_1);
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    assert_eq!(saved(&package), SAVED_4_1);
    // The words and typography a resolved theme carries are never written or hashed.
    let resolved = package.resolve(Some("fr")).unwrap().value;
    assert_eq!(resolved.hash, package.hash().unwrap());
    let mut used = resolved.theme.unwrap();
    used.words.insert("contents".into(), "Contents".into());
    used.typography = Some(Typography::default());
    let family = package.family.theme.as_ref().unwrap();
    assert_eq!(
        theme_to_yaml(&used).unwrap(),
        theme_to_yaml(family).unwrap()
    );
}

#[test]
fn the_theme_texts_words_and_typography_round_trip() {
    let yaml = SAVED_4_1
        .replace(
            "  page: a4\n",
            "  notice: DIFFUSION INTERNE\n  cover_note: Préparé par **{organization}**.\n  \
                 closing: \"[Support](mailto:support@acme.example)\"\n  page: a4\n",
        )
        .replace(
            "        width: content\n",
            "        width: content\n    theme:\n      typography: {}\n",
        )
        .replace(
            "      pdf: default",
            "      notice: INTERNAL USE\n      cover_note: \"\"\n      closing: Questions? Ask us.\n      \
                 words:\n        contents: Table of contents\n        later_word: Kept\n      \
                 typography:\n        space_before: nbsp\n        quotes: keep\n      pdf: default",
        );
    let package = package(&yaml);
    // A word key this Formwork does not know is kept, with SMP-04.
    assert_eq!(
        package.warnings,
        [crate::Warning::new(crate::message::smp_04_unknown_key(
            "acme-rapport",
            "words.later_word"
        ))]
    );
    let family = &package.family;
    let theme = family.theme.as_ref().unwrap();
    assert_eq!(theme.notice.as_deref(), Some("DIFFUSION INTERNE"));
    assert_eq!(
        theme.cover_note.as_deref(),
        Some("Préparé par **{organization}**.")
    );
    assert!(theme.closing.as_deref().unwrap().starts_with("[Support]"));
    let en = family.variants["en"].theme.as_ref().unwrap();
    assert_eq!(en.cover_note.as_deref(), Some(""));
    assert_eq!(en.words["contents"], "Table of contents");
    // A word key this Formwork does not know is kept, in its place.
    assert_eq!(
        en.words.keys().collect::<Vec<_>>(),
        ["contents", "later_word"]
    );
    let typography = en.typography.as_ref().unwrap();
    assert_eq!(typography.space_before, Some(SpaceBefore::Nbsp));
    assert_eq!(typography.quotes, Some(Quotes::Keep));
    // `typography: {}` is present, so unlinked: the theme uses it alone.
    let fr = family.variants["fr"].theme.as_ref().unwrap();
    assert_eq!(fr.typography, Some(Typography::default()));

    assert_eq!(saved(&package), yaml);
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again.family, package.family);
}

#[test]
fn words_and_typography_are_never_on_the_family_record() {
    let theme = theme_from_yaml("base: memo\nwords: { contents: Sommaire }\n").unwrap();
    assert!(theme.words.is_empty());
    assert_eq!(theme.unknown_keys(), ["words"]);
}

#[test]
fn an_override_with_only_words_or_typography_stays_one() {
    let words = VariantTheme {
        words: ThemeWords::from([("draft".into(), "Projet".into())]),
        ..VariantTheme::default()
    };
    assert_eq!(words.clone().over(None), Some(words));
    let typography = VariantTheme {
        typography: Some(Typography::default()),
        ..VariantTheme::default()
    };
    assert_eq!(typography.clone().over(None), Some(typography));
    let notice = VariantTheme {
        notice: Some(String::new()),
        ..VariantTheme::default()
    };
    assert_eq!(notice.clone().over(None), Some(notice));
    assert_eq!(VariantTheme::default().over(None), None);
}

#[test]
fn an_empty_text_shows_nothing_while_an_unset_one_is_the_family_s() {
    let theme = Theme {
        notice: Some("DIFFUSION INTERNE".into()),
        cover_note: Some("Préparé par {organization}.".into()),
        closing: Some("Fin.".into()),
        ..Theme::default()
    };
    let en = VariantTheme {
        notice: Some("INTERNAL USE".into()),
        cover_note: Some(String::new()),
        words: ThemeWords::from([("contents".into(), "Index".into())]),
        typography: Some(Typography::off()),
        ..VariantTheme::default()
    };
    let used = theme.for_variant(Some(&en));
    assert_eq!(used.notice.as_deref(), Some("INTERNAL USE"));
    assert_eq!(used.cover_note.as_deref(), Some(""));
    assert_eq!(used.closing.as_deref(), Some("Fin."));
    assert_eq!(used.words, en.words);
    assert_eq!(used.typography, Some(Typography::off()));
    // Words and typography come from the variant only.
    let fr = theme.for_variant(Some(&VariantTheme::default()));
    assert!(fr.words.is_empty() && fr.typography.is_none());
    assert_eq!(fr.notice, theme.notice);
}

#[test]
fn built_in_themes_have_unique_ids_and_the_default_first() {
    assert_eq!(BUILT_IN_THEMES[0].id, DEFAULT_THEME);
    let ids: Vec<_> = BUILT_IN_THEMES.iter().map(|theme| theme.id).collect();
    assert_eq!(
        ids,
        [
            "paper", "article", "report", "memo", "spec", "docs", "handout"
        ]
    );
    assert_eq!(built_in_theme("memo").unwrap().name(Language::Fr), "Note");
}

#[test]
fn a_theme_id_names_a_built_in_theme() {
    assert_eq!("report".parse::<ThemeId>().unwrap().as_str(), "report");
    let error = "glossy".parse::<ThemeId>().unwrap_err().to_string();
    assert!(
        error.contains("glossy") && error.contains("paper, article"),
        "{error}"
    );
}

#[test]
fn checked_values_refuse_what_the_renderers_cannot_use() {
    assert!(Accent::try_from("#5e3a8c".to_owned()).is_ok());
    for colour in ["5E3A8C", "#5E3A8", "#5E3A8G", "blue"] {
        assert!(Accent::try_from(colour.to_owned()).is_err(), "{colour}");
    }
    assert!(ThemeFile::try_from("theme/logo.svg".to_owned()).is_ok());
    for path in [
        "logo.svg",
        "theme/",
        "theme/../x",
        "theme//x",
        "theme/a\\b",
        "/theme/x",
    ] {
        assert!(ThemeFile::try_from(path.to_owned()).is_err(), "{path}");
    }
    assert!(ThemeTocDepth::try_from(6).is_ok());
    assert!(ThemeTocDepth::try_from(0).is_err() && ThemeTocDepth::try_from(7).is_err());
}

#[test]
fn a_variant_override_replaces_only_the_header_and_footer() {
    let theme = Theme {
        header: Some("{title}".into()),
        footer: Some("{organization} · Diffusion interne".into()),
        cover: Some(true),
        ..Theme::from_base("report".parse().unwrap())
    };
    let en = VariantTheme {
        footer: Some("{organization} · Internal".into()),
        ..VariantTheme::default()
    };
    let used = theme.for_variant(Some(&en));
    assert_eq!(used.header, theme.header);
    assert_eq!(used.footer.as_deref(), Some("{organization} · Internal"));
    assert_eq!(used.cover, Some(true));
    assert_eq!(theme.for_variant(None), theme);
    assert_eq!(Theme::default().base_theme().id, DEFAULT_THEME);
}

#[test]
fn parts_say_what_a_profile_produces() {
    assert_eq!(Parts::of(true, false), Parts::Word);
    assert_eq!(Parts::of(false, true), Parts::Theme);
    assert_eq!(Parts::of(true, true), Parts::Both);
    assert!(Parts::Both.has(Part::Word) && Parts::Both.has(Part::Theme));
    assert!(!Parts::Word.has(Part::Theme) && !Parts::Theme.has(Part::Word));
    assert_eq!(Parts::Both.to_string(), "word+theme");
    assert_eq!(serde_json::to_value(Parts::Both).unwrap(), "word+theme");
}
