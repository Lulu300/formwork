//! A profile gets a language whose template is the same document translated, or a
//! variant gets such a template: the fields follow their places by position (TPL-22),
//! and one Markdown file converts in both languages. On the synthetic Acme pair.

use crate::common;

use std::fs;

use common::{ACME_EN, ACME_FR, Acme, Home, acme, acme_body, convert_acme, minimal_docx};
use formwork_core::profile::{FieldDefault, Target};
use formwork_ops::{
    FamilyInfo, ProfileStore, add_variant, form, new_profile, profile_suggestions, replace_template,
};

const ACME: &str = "acme";

fn target(text: &str) -> Target {
    text.parse().unwrap()
}

/// Installs the French Acme profile as `inspect` proposes it, the access level
/// `Limitée` by default.
fn install_french(home: &Home) -> ProfileStore {
    install(home, &ACME_FR)
}

/// Installs the Acme profile in French with `texts`, its third option by default.
fn install(home: &Home, texts: &Acme) -> ProfileStore {
    let store = home.store();
    let file = home.write("acme-fr.docx", acme(texts));
    let info = FamilyInfo {
        lang: Some("fr".into()),
        ..FamilyInfo::default()
    };
    new_profile(&store, &file, ACME, "Acme", &info, false).unwrap();
    let mut package = store.load(ACME).unwrap();
    package.family.variants["fr"].fields["accessibilite"].default =
        Some(FieldDefault::Fixed(texts.options[2].into()));
    store.save(&package).unwrap();
    store
}

fn strings(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

/// The keys and messages of `warnings`, by id.
fn ids(warnings: &[formwork_core::Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.id).collect()
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn tpl_22_a_translated_language_keeps_every_field() {
    let home = Home::new();
    let store = install_french(&home);
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    let added = add_variant(&store, ACME, "en", Some("fr"), Some(&english)).unwrap();
    assert_eq!(
        ids(&added.warnings),
        ["TPL-22", "TPL-22", "TPL-22", "TPL-22"],
        "{:?}",
        added.warnings
    );
    assert!(
        added.warnings[0]
            .message
            .contains("field title: the new template has no text:TITRE"),
        "{}",
        added.warnings[0].message
    );
    let report = added.value.report.unwrap();
    let keys = |fields: &[formwork_ops::ReplacedField]| -> Vec<String> {
        fields.iter().map(|f| f.key.clone()).collect()
    };
    assert_eq!(
        keys(&report.matched),
        ["title", "nom-et-role", "date", "accessibilite"]
    );
    assert_eq!(common::place_keys(&report.found), ["version"]);
    let family = added.value.family;
    let en = &family.variants["en"].fields;
    let fr = &family.variants["fr"].fields;
    // The same keys, names, kinds and defaults; the places of the English template.
    assert_eq!(en.keys().collect::<Vec<_>>(), fr.keys().collect::<Vec<_>>());
    assert!(en.values().all(|field| !field.disabled));
    // The places of the English template are marked (D3), checkboxes stay `choice:`.
    for key in ["title", "version", "nom-et-role", "date"] {
        assert_eq!(en[key].target, Some(target(&format!("cc:formwork:{key}"))));
    }
    assert_eq!(
        report.marked,
        ["title", "version", "nom-et-role", "date"],
        "{report:?}"
    );
    assert_eq!(en["date"].format.as_deref(), Some("yyyy-MM-dd"));
    assert_eq!(fr["date"].format.as_deref(), Some("dd/MM/yyyy"));
    let access = &en["accessibilite"];
    assert_eq!(access.target, Some(target("choice:Access level")));
    assert_eq!(access.options, strings(&ACME_EN.options));
    assert_eq!(
        access.default,
        Some(FieldDefault::Fixed("Restricted".into()))
    );
    // The new variant keeps the labels it had as aliases; converting, each language
    // names the options of the other.
    let pairs = |from: &[&str], to: &[&str]| -> Vec<(String, String)> {
        strings(from).into_iter().zip(strings(to)).collect()
    };
    let stored = |lang: &str| family.variants[lang].option_aliases.clone();
    assert_eq!(
        stored("en")["accessibilite"]
            .clone()
            .into_iter()
            .collect::<Vec<_>>(),
        pairs(&ACME_FR.options, &ACME_EN.options)
    );
    assert!(stored("fr").is_empty());
    let package = store.load(ACME).unwrap();
    let resolved = |lang: &str| -> Vec<(String, String)> {
        let profile = package.resolve(Some(lang)).unwrap().value.profile;
        profile.option_aliases["accessibilite"]
            .clone()
            .into_iter()
            .collect()
    };
    assert_eq!(resolved("en"), pairs(&ACME_FR.options, &ACME_EN.options));
    assert_eq!(resolved("fr"), pairs(&ACME_EN.options, &ACME_FR.options));
    // The version table follows the English template.
    let table = |lang: &str| family.variants[lang].version_table.clone().unwrap();
    assert_eq!(table("en").header, strings(&ACME_EN.history));
    assert_eq!(table("en").date_format.as_deref(), Some("yyyy-MM"));
    assert_eq!(table("fr").header, strings(&ACME_FR.history));
    assert_eq!(table("fr").date_format.as_deref(), Some("MM/yyyy"));
    // No place comes back as a new suggested field.
    let suggested = profile_suggestions(&store, ACME).unwrap();
    assert!(suggested["en"].is_empty(), "{:?}", suggested["en"]);
}

#[test]
fn tpl_22_replace_and_its_dry_run_report_the_matched_fields() {
    let home = Home::new();
    let store = install_french(&home);
    add_variant(&store, ACME, "en", Some("fr"), None).unwrap();
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    let saved = fs::read(home.root().join("profiles/acme.formwork-profile")).unwrap();

    let dry = replace_template(&store, ACME, Some("en"), &english, true).unwrap();
    assert!(ids(&dry.warnings).is_empty(), "{:?}", dry.warnings);
    let after = fs::read(home.root().join("profiles/acme.formwork-profile")).unwrap();
    assert_eq!(after, saved, "a dry run writes nothing");
    let report = &dry.value.report;
    let matched: Vec<(&str, String, String)> = report
        .matched
        .iter()
        .map(|f| {
            let old = f.moved_from.as_ref().unwrap().to_string();
            (f.key.as_str(), old, f.target.to_string())
        })
        .collect();
    assert_eq!(
        matched,
        [
            ("title", "text:TITRE".into(), "text:TITLE".into()),
            (
                "nom-et-role",
                "text:Prénom NOM et rôle".into(),
                "text:First Name LAST NAME and Title".into()
            ),
            ("date", "text:JJ/MM/AAAA".into(), "text:YYYY-MM-DD".into()),
            (
                "accessibilite",
                "choice:Accessibilité".into(),
                "choice:Access level".into()
            ),
        ]
    );
    assert_eq!(common::place_keys(&report.found), ["version"]);
    assert!(
        report.lost.is_empty() && report.new.is_empty(),
        "{report:?}"
    );

    let replaced = replace_template(&store, ACME, Some("en"), &english, false).unwrap();
    assert_eq!(replaced.value.report, dry.value.report);
    assert_eq!(ids(&replaced.warnings), ["TPL-22"; 4]);
    let package = store.load(ACME).unwrap();
    let en = &package.family.variants["en"];
    assert_eq!(en.fields["title"].target, Some(target("cc:formwork:title")));
    assert_eq!(
        en.option_aliases["accessibilite"]["Limitée"], "Restricted",
        "{:?}",
        en.option_aliases
    );
}

#[test]
fn tpl_20_a_template_of_another_structure_loses_the_fields_as_before() {
    let home = Home::new();
    let store = install_french(&home);
    let before = r#"<w:p><w:r><w:t>Acme</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>Ref</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let other = home.write("other.docx", minimal_docx(&acme_body(&ACME_EN, before)));
    let added = add_variant(&store, ACME, "en", Some("fr"), Some(&other)).unwrap();
    assert_eq!(ids(&added.warnings), ["TPL-20"; 4], "{:?}", added.warnings);
    let en = &added.value.family.variants["en"];
    let disabled: Vec<&str> = en
        .fields
        .iter()
        .filter(|(_, field)| field.disabled)
        .map(|(key, _)| key.as_str())
        .collect();
    assert_eq!(disabled, ["title", "nom-et-role", "date", "accessibilite"]);
    // A lost field keeps its target, the mark it had.
    assert_eq!(en.fields["title"].target, Some(target("cc:formwork:title")));
    assert!(en.option_aliases.is_empty());
    assert!(added.value.family.variants["fr"].option_aliases.is_empty());

    let replaced = replace_template(&store, ACME, Some("fr"), &other, true).unwrap();
    assert!(replaced.value.report.matched.is_empty());
    assert_eq!(replaced.value.report.lost.len(), 4);
}

#[test]
fn tpl_22_one_markdown_file_converts_in_both_languages() {
    let home = Home::new();
    let store = install_french(&home);
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    add_variant(&store, ACME, "en", Some("fr"), Some(&english)).unwrap();
    let converted = |access: &str, lang: &str| convert_acme(&home, &store, access, lang);

    // A French value in the English document, and the other way round.
    let (en, warnings) = converted("Limitée", "en");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(en.contains("Annual plan") && !en.contains("TITLE"), "{en}");
    assert!(en.contains("Ada Martin, editor"), "{en}");
    assert!(en.contains("2026-12-03"), "{en}");
    assert!(en.contains("2026-11") && en.contains("First issue"), "{en}");
    assert!(
        en.contains("[ ] Public [ ] Internal [X] Restricted [ ] Confidential"),
        "{en}"
    );
    let (fr, warnings) = converted("Restricted", "fr");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(fr.contains("03/12/2026"), "{fr}");
    assert!(fr.contains("11/2026") && fr.contains("First issue"), "{fr}");
    assert!(
        fr.contains("[ ] Libre [ ] Groupe [X] Limitée [ ] Confidentielle"),
        "{fr}"
    );
    // Each language takes its own values too.
    let (en, _) = converted("Internal", "en");
    assert!(en.contains("[X] Internal"), "{en}");
    let (fr, _) = converted("Groupe", "fr");
    assert!(fr.contains("[X] Groupe"), "{fr}");
}

/// The form shows a choice written in another language as the option it checks, so the
/// app's drop-down is not left empty.
#[test]
fn tpl_22_the_form_shows_a_choice_in_the_options_of_its_variant() {
    let home = Home::new();
    let store = install_french(&home);
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    add_variant(&store, ACME, "en", Some("fr"), Some(&english)).unwrap();
    let input = home.write(
        "doc.md",
        "---\nprofile: acme\ntitle: Plan\naccessibilite: Limitée\n---\n\nBody.\n",
    );
    let shown = |lang: &str| {
        let form = form(&store, &input, None, Some(lang)).unwrap();
        let field = form.fields.into_iter().find(|f| f.key == "accessibilite");
        field.unwrap().value
    };
    assert_eq!(shown("en").as_deref(), Some("Restricted"));
    assert_eq!(shown("fr").as_deref(), Some("Limitée"));
}

#[test]
fn tpl_22_an_own_option_wins_over_an_alias() {
    // `Public` is an option in both languages, at another position.
    let home = Home::new();
    let french = Acme {
        options: ["Libre", "Public", "Interne", "Secret"],
        ..ACME_FR
    };
    let english = Acme {
        options: ["Public", "Internal", "Private", "Secret"],
        ..ACME_EN
    };
    let store = install(&home, &french);
    let file = home.write("acme-en.docx", acme(&english));
    add_variant(&store, ACME, "en", Some("fr"), Some(&file)).unwrap();
    let (en, warnings) = convert_acme(&home, &store, "Public", "en");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(en.contains("[X] Public [ ] Internal"), "{en}");
    let (fr, warnings) = convert_acme(&home, &store, "Public", "fr");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(fr.contains("[ ] Libre [X] Public"), "{fr}");
    // A label of the other language only still names the option at its position.
    let (fr, _) = convert_acme(&home, &store, "Internal", "fr");
    assert!(fr.contains("[ ] Libre [X] Public"), "{fr}");
}

#[test]
fn tpl_22_a_value_in_any_language_checks_the_same_box_in_every_language() {
    let home = Home::new();
    let store = install_french(&home);
    let german = Acme {
        access: "Zugang:",
        options: ["Offen", "Gruppe", "Eingeschränkt", "Vertraulich"],
        ..ACME_EN
    };
    for (lang, texts) in [("en", &ACME_EN), ("de", &german)] {
        let file = home.write(&format!("acme-{lang}.docx"), acme(texts));
        add_variant(&store, ACME, lang, Some("fr"), Some(&file)).unwrap();
    }
    for (value, lang, checked) in [
        ("Eingeschränkt", "en", "[X] Restricted"),
        ("Restricted", "de", "[X] Eingeschränkt"),
        ("Limitée", "de", "[X] Eingeschränkt"),
    ] {
        let (text, warnings) = convert_acme(&home, &store, value, lang);
        assert!(warnings.is_empty(), "{value} in {lang}: {warnings:?}");
        assert!(text.contains(checked), "{value} in {lang}: {text}");
    }
    // The English template replaced with other labels: they work in French too.
    let renamed = Acme {
        access: "Access:",
        options: ["Open", "Team", "Limited", "Secret"],
        ..ACME_EN
    };
    let file = home.write("acme-en2.docx", acme(&renamed));
    replace_template(&store, ACME, Some("en"), &file, false).unwrap();
    for (value, lang, checked) in [
        ("Limited", "fr", "[X] Limitée"),
        ("Restricted", "en", "[X] Limited"),
        ("Limited", "de", "[X] Eingeschränkt"),
    ] {
        let (text, warnings) = convert_acme(&home, &store, value, lang);
        assert!(warnings.is_empty(), "{value} in {lang}: {warnings:?}");
        assert!(text.contains(checked), "{value} in {lang}: {text}");
    }
}

/// The Acme template with its checkbox group turned into a Word drop-down list.
fn acme_drop_down(texts: &Acme) -> Vec<u8> {
    let boxes: String = texts
        .options
        .iter()
        .enumerate()
        .map(|(i, option)| {
            let mark = if i == 0 { "[X]" } else { "[ ]" };
            format!(r#"<w:r><w:t xml:space="preserve"> {mark} {option}</w:t></w:r>"#)
        })
        .collect();
    let items: String = texts
        .options
        .iter()
        .map(|option| format!(r#"<w:listItem w:displayText="{option}" w:value="{option}"/>"#))
        .collect();
    let list = format!(
        r#"<w:sdt><w:sdtPr><w:alias w:val="Access"/><w:tag w:val="access"/><w:dropDownList>{items}</w:dropDownList></w:sdtPr><w:sdtContent><w:r><w:t>{}</w:t></w:r></w:sdtContent></w:sdt>"#,
        texts.options[0]
    );
    minimal_docx(&acme_body(texts, "").replace(&boxes, &list))
}

#[test]
fn tpl_22_a_drop_down_list_takes_the_aliases_of_the_checkbox_group_it_replaces() {
    let home = Home::new();
    let store = install_french(&home);
    let english = home.write("acme-en.docx", acme_drop_down(&ACME_EN));
    let added = add_variant(&store, ACME, "en", Some("fr"), Some(&english)).unwrap();
    assert!(
        ids(&added.warnings).contains(&"TPL-22"),
        "{:?}",
        added.warnings
    );
    let package = store.load(ACME).unwrap();
    let en = &package.family.variants["en"];
    assert_eq!(en.fields["accessibilite"].target, Some(target("cc:access")));
    assert_eq!(en.fields["accessibilite"].options, ACME_EN.options);
    assert_eq!(en.option_aliases["accessibilite"]["Limitée"], "Restricted");

    // The French value picks the English option, with no TPL-25; the French checkboxes
    // take the English value too.
    let (en, warnings) = convert_acme(&home, &store, "Limitée", "en");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(en.contains("Restricted") && !en.contains("Limitée"), "{en}");
    let (fr, warnings) = convert_acme(&home, &store, "Restricted", "fr");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(fr.contains("[X] Limitée"), "{fr}");
    // A value that is no option and no alias still warns.
    let (en, warnings) = convert_acme(&home, &store, "Banana", "en");
    assert_eq!(warnings, ["TPL-25"], "{en}");
}

#[test]
fn tpl_22_a_free_text_date_stays_free_text() {
    let home = Home::new();
    let store = install_french(&home);
    let mut package = store.load(ACME).unwrap();
    package.family.variants["fr"].fields["date"].format = Some(String::new());
    store.save(&package).unwrap();
    let file = home.write("acme-en.docx", acme(&ACME_EN));
    let added = add_variant(&store, ACME, "en", Some("fr"), Some(&file)).unwrap();
    let date = &added.value.family.variants["en"].fields["date"];
    assert_eq!(date.target, Some(target("cc:formwork:date")));
    assert_eq!(date.format.as_deref(), Some(""));
}

#[test]
fn tpl_22_a_language_the_theme_alone_serves_is_never_matched_and_shares_no_aliases() {
    let home = Home::new();
    let store = install_french(&home);
    formwork_ops::set_theme(&store, ACME, Some("report".parse().unwrap()), None).unwrap();
    let added = formwork_ops::add_theme_variant(&store, ACME, "en", None).unwrap();
    assert!(added.warnings.is_empty(), "{:?}", added.warnings);
    let package = store.load(ACME).unwrap();
    let en = &package.family.variants["en"];
    assert!(en.fields.values().all(|field| !field.disabled), "{en:?}");
    assert!(en.option_aliases.is_empty());
    for lang in ["fr", "en"] {
        let resolved = package.resolve(Some(lang)).unwrap().value;
        assert!(
            resolved.profile.option_aliases.is_empty(),
            "{lang}: {:?}",
            resolved.profile.option_aliases
        );
    }

    // A replace of the Word language leaves the theme language as it was.
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    let replaced = replace_template(&store, ACME, Some("fr"), &english, false).unwrap();
    assert_eq!(ids(&replaced.warnings), ["TPL-22"; 4]);
    let after = store.load(ACME).unwrap();
    assert_eq!(after.family.variants["en"], package.family.variants["en"]);
    let en = after.resolve(Some("en")).unwrap().value.profile;
    assert!(en.option_aliases.is_empty(), "{:?}", en.option_aliases);

    // Its first Word template takes the places the template has for its keys: none moves
    // by position from the other language.
    let first = replace_template(&store, ACME, Some("en"), &english, false).unwrap();
    assert!(first.value.report.matched.is_empty(), "{:?}", first.value);
    assert!(
        !ids(&first.warnings).contains(&"TPL-22"),
        "{:?}",
        first.warnings
    );
}
