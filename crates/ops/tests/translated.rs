//! A profile gets a language whose template is the same document translated, or a
//! variant gets such a template: the fields follow their places by position (TPL-22),
//! and one Markdown file converts in both languages. On the synthetic Acme pair.

mod common;

use std::fs;
use std::io::Read;
use std::path::Path;

use common::{ACME_EN, ACME_FR, Home, acme, acme_body, minimal_docx};
use formwork_core::profile::{FieldDefault, Target};
use formwork_ops::{
    ConvertRequest, FamilyInfo, ProfileStore, add_variant, convert, new_profile,
    profile_suggestions, replace_template,
};

const ACME: &str = "acme";

fn target(text: &str) -> Target {
    text.parse().unwrap()
}

/// Installs the French Acme profile as `inspect` proposes it, the access level
/// `Limitée` by default.
fn install_french(home: &Home) -> ProfileStore {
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

fn strings(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

/// The keys and messages of `warnings`, by id.
fn ids(warnings: &[formwork_core::Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.id).collect()
}

#[test]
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
    let family = added.value;
    let en = &family.variants["en"].fields;
    let fr = &family.variants["fr"].fields;
    // The same keys, names, kinds and defaults; the places of the English template.
    assert_eq!(en.keys().collect::<Vec<_>>(), fr.keys().collect::<Vec<_>>());
    assert!(en.values().all(|field| !field.disabled));
    assert_eq!(en["title"].target, Some(target("text:TITLE")));
    assert_eq!(en["version"].target, Some(target("text:x.yz")));
    assert_eq!(
        en["nom-et-role"].target,
        Some(target("text:First Name LAST NAME and Title"))
    );
    assert_eq!(en["date"].target, Some(target("text:YYYY-MM-DD")));
    assert_eq!(en["date"].format.as_deref(), Some("yyyy-MM-dd"));
    assert_eq!(fr["date"].format.as_deref(), Some("dd/MM/yyyy"));
    let access = &en["accessibilite"];
    assert_eq!(access.target, Some(target("choice:Access level")));
    assert_eq!(access.options, strings(&ACME_EN.options));
    assert_eq!(
        access.default,
        Some(FieldDefault::Fixed("Restricted".into()))
    );
    // Each language names the options of the other.
    let pairs = |from: &[&str], to: &[&str]| -> Vec<(String, String)> {
        strings(from).into_iter().zip(strings(to)).collect()
    };
    let aliases = |lang: &str| -> Vec<(String, String)> {
        family.variants[lang].option_aliases["accessibilite"]
            .clone()
            .into_iter()
            .collect()
    };
    assert_eq!(aliases("en"), pairs(&ACME_FR.options, &ACME_EN.options));
    assert_eq!(aliases("fr"), pairs(&ACME_EN.options, &ACME_FR.options));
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
    let report = &dry.value;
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
    let found: Vec<&str> = report.found.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(found, ["version"]);
    assert!(
        report.lost.is_empty() && report.new.is_empty(),
        "{report:?}"
    );

    let replaced = replace_template(&store, ACME, Some("en"), &english, false).unwrap();
    assert_eq!(replaced.value, dry.value);
    assert_eq!(ids(&replaced.warnings), ["TPL-22"; 4]);
    let package = store.load(ACME).unwrap();
    let en = &package.family.variants["en"];
    assert_eq!(en.fields["title"].target, Some(target("text:TITLE")));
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
    let en = &added.value.variants["en"];
    let disabled: Vec<&str> = en
        .fields
        .iter()
        .filter(|(_, field)| field.disabled)
        .map(|(key, _)| key.as_str())
        .collect();
    assert_eq!(disabled, ["title", "nom-et-role", "date", "accessibilite"]);
    assert_eq!(en.fields["title"].target, Some(target("text:TITRE")));
    assert!(en.option_aliases.is_empty());
    assert!(added.value.variants["fr"].option_aliases.is_empty());

    let replaced = replace_template(&store, ACME, Some("fr"), &other, true).unwrap();
    assert!(replaced.value.matched.is_empty());
    assert_eq!(replaced.value.lost.len(), 4);
}

/// The text of the main document of the DOCX at `path`, one line per paragraph.
fn docx_text(path: &Path) -> String {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    regex::Regex::new("<[^>]+>")
        .unwrap()
        .replace_all(&xml.replace("</w:p>", "\n"), "")
        .into_owned()
}

#[test]
fn tpl_22_one_markdown_file_converts_in_both_languages() {
    let home = Home::new();
    let store = install_french(&home);
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    add_variant(&store, ACME, "en", Some("fr"), Some(&english)).unwrap();
    let converted = |access: &str, lang: &str| -> (String, Vec<&'static str>) {
        let markdown = format!(
            "---\nprofile: acme\ntitle: Annual plan\nversion: \"1.00\"\nnom-et-role: Ada Martin, editor\ndate: 2026-12-03\naccessibilite: {access}\n---\n\nBody.\n"
        );
        let input = home.write(&format!("{lang}-{access}.md"), markdown);
        let request = ConvertRequest {
            input,
            lang: Some(lang.into()),
            ..ConvertRequest::default()
        };
        let done = convert(&store, &request).unwrap();
        let ids = done.warnings.iter().map(|w| w.id).collect();
        (docx_text(&done.value.output), ids)
    };

    // A French value in the English document, and the other way round.
    let (en, warnings) = converted("Limitée", "en");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(en.contains("Annual plan") && !en.contains("TITLE"), "{en}");
    assert!(en.contains("Ada Martin, editor"), "{en}");
    assert!(en.contains("2026-12-03"), "{en}");
    assert!(
        en.contains("[ ] Public [ ] Internal [X] Restricted [ ] Confidential"),
        "{en}"
    );
    let (fr, warnings) = converted("Restricted", "fr");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(fr.contains("03/12/2026"), "{fr}");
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
