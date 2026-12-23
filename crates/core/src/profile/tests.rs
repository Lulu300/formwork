//! Tests of profiles, their fields and the store of installed profiles.

use std::fs;
use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::store::plain_name;
use super::*;
use crate::home;
use crate::warning::Warning;

#[test]
fn tpl_41_multiple_on_a_single_value_source_is_kept_but_has_no_effect() {
    let yaml = SPEC_YAML.replace(
        "  version:    { target: \"text:x.yz\", format: \"x.yz\" }",
        "  version:    { target: \"text:x.yz\", format: \"x.yz\", multiple: true }",
    );
    let profile = serde_saphyr::from_str::<Profile>(&yaml).unwrap();
    let version = &profile.fields["version"];
    assert!(version.multiple && !version.holds_several("version"));
    // An alias of a key that holds several still does.
    let alias = Field {
        multiple: true,
        source: Some("date".into()),
        ..version.clone()
    };
    assert!(!alias.holds_several("issued"));
    let custom = Field {
        source: None,
        ..alias
    };
    assert!(custom.holds_several("scope"));
    // The file keeps what the user wrote.
    assert!(
        serde_saphyr::to_string(&profile)
            .unwrap()
            .contains("multiple: true")
    );
}

#[test]
fn tpl_22_the_alias_in_the_case_of_the_value_wins() {
    let mut profile = serde_saphyr::from_str::<Profile>(SPEC_YAML).unwrap();
    let aliases = [("OPEN", "Groupe"), ("Open", "Libre")];
    let aliases = aliases.map(|(alias, option)| (alias.to_owned(), option.to_owned()));
    profile
        .option_aliases
        .insert("access".to_owned(), aliases.into());
    assert_eq!(profile.option_for("access", "Open"), "Libre");
    assert_eq!(profile.option_for("access", " OPEN "), "Groupe");
    // No alias in this case: the first one that differs by its case.
    assert_eq!(profile.option_for("access", "open"), "Groupe");
}

/// The format 1 example of SPEC §6.1, verbatim apart from comments.
pub(crate) const SPEC_YAML: &str = r#"
id: corp-fr
name: Corporate document (FR)
template: template.docx
output_name: "{title}-FR-V{version}"
body:
  start: after-toc
fields:
  title:      { target: "text:TITRE", required: true }
  version:    { target: "text:x.yz", format: "x.yz" }
  scope:      { target: "text:Groupe XXX" }
  applicable: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy" }
  issued:     { source: date, target: "text:XX juin 2026", format: "dd MMMM yyyy" }
  owner:      { target: "text:Prénom NOM et rôle#1" }
  approvers:  { target: "text:Prénom NOM et rôle#2" }
  access:     { target: "choice:Accessibilité", options: [Libre, Groupe, Limitée, Confidentielle], default: Limitée }
  status:     { disabled: true }
version_table:
  header: [Version, Date, Suivi des versions]
  columns: [version, date, changes]
  date_format: "MM/yy"
  order: oldest-first
styles:
  code_block: "Code Block"
  table: "Table Grid Light"
  table_text: "Texte tableau"
options:
  first_h1: title
  strip_heading_numbers: true
  date_format: "dd/MM/yyyy"
  code_theme: "InspiredGitHub"
  pdf_engine: auto
"#;

pub(crate) fn spec_profile() -> Profile {
    serde_saphyr::from_str(SPEC_YAML).unwrap()
}

/// A tiny zip standing in for a `.docx`.
pub(crate) fn fake_docx() -> Vec<u8> {
    zip_of(&[("word/document.xml", b"<w:document/>")])
}

pub(crate) fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// The SPEC profile under `id`, as a family of one `fr` variant.
pub(crate) fn package(id: &str) -> FamilyPackage {
    let mut profile = spec_profile();
    profile.id = id.to_owned();
    FamilyPackage::single(profile, "fr".into(), fake_docx())
}

#[test]
fn spec_example_parses() {
    let profile = spec_profile();
    assert_eq!(profile.id, "corp-fr");
    assert_eq!(profile.body.start, BodyStart::AfterToc);
    assert_eq!(profile.fields.len(), 9);
    assert_eq!(profile.fields["issued"].source.as_deref(), Some("date"));
    assert!(profile.fields["status"].disabled);
    assert_eq!(profile.fields["access"].default, Some("Limitée".into()));
    assert_eq!(
        profile.fields["owner"].target,
        Some(Target::Text {
            placeholder: "Prénom NOM et rôle".into(),
            occurrence: Some(1)
        })
    );
    assert_eq!(
        profile.version_table.as_ref().unwrap().order,
        HistoryOrder::OldestFirst
    );
    assert_eq!(profile.options.pdf_engine, Some(PdfEngine::Auto));
}

#[test]
fn defaults_read_as_text_or_as_a_date() {
    let yaml = "fields:\n  a: { default: Limitée }\n  b: { default: { date: conversion } }\n  c: { default: { date: file } }\n  d: { default: \"1.10\" }\n  e: { default: 2 }\n  f: { default: true }\n";
    #[derive(Deserialize, Serialize)]
    struct Fields {
        fields: IndexMap<String, Field>,
    }
    let parsed: Fields = serde_saphyr::from_str(yaml).unwrap();
    let defaults: Vec<_> = parsed.fields.values().map(|f| f.default.clone()).collect();
    assert_eq!(
        defaults,
        [
            Some(FieldDefault::Fixed("Limitée".into())),
            Some(FieldDefault::Date {
                date: DateDefault::Conversion
            }),
            Some(FieldDefault::Date {
                date: DateDefault::File
            }),
            Some(FieldDefault::Fixed("1.10".into())),
            Some(FieldDefault::Fixed("2".into())),
            Some(FieldDefault::Fixed("true".into())),
        ]
    );
    let again: Fields = serde_saphyr::from_str(&serde_saphyr::to_string(&parsed).unwrap()).unwrap();
    assert_eq!(again.fields, parsed.fields);
    let json = serde_json::to_value(&parsed.fields["b"]).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "default": { "date": "conversion" } })
    );
}

#[test]
fn spec_example_round_trips_with_field_order() {
    let profile = spec_profile();
    let yaml = serde_saphyr::to_string(&profile).unwrap();
    let again: Profile = serde_saphyr::from_str(&yaml).unwrap();
    assert_eq!(profile, again);
    let keys: Vec<_> = again.fields.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "title",
            "version",
            "scope",
            "applicable",
            "issued",
            "owner",
            "approvers",
            "access",
            "status"
        ]
    );
}

#[test]
fn target_forms_parse_and_display() {
    let cases = [
        ("cc:doc-title", Target::ContentControl("doc-title".into())),
        ("prop:Title", Target::Property("Title".into())),
        (
            "text:x.yz",
            Target::Text {
                placeholder: "x.yz".into(),
                occurrence: None,
            },
        ),
        (
            "text:Name#2",
            Target::Text {
                placeholder: "Name".into(),
                occurrence: Some(2),
            },
        ),
        (
            "choice:Accessibilité",
            Target::Choice("Accessibilité".into()),
        ),
    ];
    for (text, target) in cases {
        assert_eq!(text.parse::<Target>().unwrap(), target, "{text}");
        assert_eq!(target.to_string(), text);
    }
}

#[test]
fn bad_targets_fail() {
    let cases = [
        "",
        "title",
        "foo:bar",
        "cc:",
        "text:",
        "text:#1",
        "text:a#",
        "text:a#0",
        "text:a#x",
        "text:a#-1",
    ];
    for text in cases {
        assert!(
            matches!(text.parse::<Target>(), Err(Error::Profile(_))),
            "{text}"
        );
    }
}

#[test]
fn style_uses_override_then_default() {
    let profile = spec_profile();
    assert_eq!(profile.style(StyleRole::CodeBlock), "Code Block");
    assert_eq!(profile.style(StyleRole::Table), "Table Grid Light");
    assert_eq!(profile.style(StyleRole::TableText), "Texte tableau");
    assert_eq!(profile.style(StyleRole::Heading1), "Heading 1");
    assert_eq!(profile.style(StyleRole::Body), "Normal");
    assert_eq!(profile.style(StyleRole::HorizontalRule), "Horizontal Rule");
}

#[test]
fn overrides_win_and_unset_fall_back() {
    let base = Options {
        first_h1: Some(FirstH1::Title),
        date_format: Some("dd/MM/yyyy".into()),
        strip_heading_numbers: Some(true),
        ..Options::default()
    };
    let overrides = Options {
        first_h1: Some(FirstH1::Keep),
        code_theme: Some("Solarized".into()),
        ..Options::default()
    };
    let merged = base.with_overrides(&overrides);
    assert_eq!(merged.first_h1, Some(FirstH1::Keep));
    assert_eq!(merged.code_theme.as_deref(), Some("Solarized"));
    assert_eq!(merged.date_format.as_deref(), Some("dd/MM/yyyy"));
    assert_eq!(merged.strip_heading_numbers, Some(true));
    assert_eq!(merged.pdf_engine, None);
}

#[test]
fn store_saves_lists_loads_and_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path().join("profiles"));
    let ids = |store: &ProfileStore| -> Vec<String> {
        store
            .list()
            .unwrap()
            .value
            .into_iter()
            .map(|p| p.id)
            .collect()
    };
    assert_eq!(ids(&store), ["default"]);

    store.save(&package("b-profile")).unwrap();
    store.save(&package("a-profile")).unwrap();
    assert_eq!(ids(&store), ["a-profile", "b-profile", "default"]);
    assert!(
        dir.path()
            .join("profiles/a-profile.formwork-profile")
            .is_file()
    );

    let mut changed = package("a-profile");
    changed.family.name = "Renamed".into();
    let saved = store.save(&changed).unwrap();
    let loaded = store.load("a-profile").unwrap();
    assert_eq!(loaded.family, saved);
    assert_eq!(loaded.templates, changed.templates);
    assert_eq!(ids(&store).len(), 3);
}

#[test]
fn save_stamps_modified_and_install_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    let mut corp = package("corp");
    assert_eq!(corp.family.modified, None);
    let saved = store.save(&corp).unwrap();
    let stamp = saved.modified.clone().unwrap();
    assert!(
        stamp.len() == 20 && stamp.ends_with('Z') && stamp.as_bytes()[10] == b'T',
        "{stamp}"
    );
    assert_eq!(store.load("corp").unwrap().family.modified, Some(stamp));
    // The stamp is not content: the hash stays.
    assert_eq!(
        store.load("corp").unwrap().hash().unwrap(),
        corp.hash().unwrap()
    );
    corp.family.modified = Some("2020-01-02T03:04:05Z".into());
    store.install(&corp).unwrap();
    assert_eq!(store.load("corp").unwrap(), corp);
}

#[test]
fn save_replaces_the_file_atomically_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    store.save(&package("corp")).unwrap();
    let mut changed = package("corp");
    changed.family.name = "Renamed".into();
    store.save(&changed).unwrap();
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["corp.formwork-profile"]);
    assert_eq!(store.load("corp").unwrap().family.name, "Renamed");
}

#[test]
fn a_store_in_a_home_follows_its_config() {
    let home = tempfile::tempdir().unwrap();
    let store = ProfileStore::in_home(home.path());
    assert_eq!(store.dir().unwrap(), home.path().join("profiles"));
    let shared = home.path().join("shared");
    fs::create_dir(&shared).unwrap();
    home::Config {
        profiles_dir: Some(shared.clone()),
        ..home::Config::default()
    }
    .save(home.path())
    .unwrap();
    store.save(&package("corp")).unwrap();
    assert!(shared.join("corp.formwork-profile").is_file());

    fs::remove_dir_all(&shared).unwrap();
    let error = store.list().unwrap_err().to_string();
    assert!(error.contains(&shared.display().to_string()), "{error}");
    assert!(store.load("default").is_err());
}

#[test]
fn store_skips_package_named_differently_from_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    store.save(&package("good")).unwrap();
    fs::copy(
        dir.path().join("good.formwork-profile"),
        dir.path().join("copy.formwork-profile"),
    )
    .unwrap();
    let listed = store.list().unwrap();
    let ids: Vec<_> = listed.value.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["default", "good"]);
    assert_eq!(listed.warnings.len(), 1);
    assert_eq!(listed.warnings[0].id, "PRF-01");
    assert!(listed.warnings[0].message.contains("copy.formwork-profile"));
}

#[test]
fn store_skips_corrupt_package_with_warning() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    store.save(&package("good")).unwrap();
    fs::write(dir.path().join("broken.formwork-profile"), b"not a zip").unwrap();
    let listed = store.list().unwrap();
    let ids: Vec<_> = listed.value.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["default", "good"]);
    assert_eq!(listed.warnings.len(), 1);
    assert_eq!(listed.warnings[0].id, "PRF-01");
    assert!(
        listed.warnings[0]
            .message
            .contains("broken.formwork-profile")
    );
}

#[test]
fn list_gives_the_families_and_warnings_of_a_full_read() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    let acme = package("acme");
    let (path, template) = acme.templates.iter().next().unwrap();
    let bytes = acme.to_bytes().unwrap();
    let mut yaml = Vec::new();
    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
    archive
        .by_name("profile.yaml")
        .unwrap()
        .read_to_end(&mut yaml)
        .unwrap();
    // A bad preview record (PRF-05) and an unsafe entry (PRF-07) next to the template.
    let broken = zip_of(&[
        ("profile.yaml", &yaml),
        (path, template),
        ("notes.txt", &[1; 99]),
        ("previews/en/previews.yaml", b"pages: many"),
        ("../x", b"x"),
    ]);
    fs::write(dir.path().join("acme.formwork-profile"), &broken).unwrap();
    let full = FamilyPackage::from_bytes(&broken).unwrap();
    let listed = store.list().unwrap();
    assert_eq!(listed.value[0], full.family);
    let texts = |warnings: &[Warning]| {
        warnings
            .iter()
            .map(|w| w.message.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(texts(&listed.warnings), texts(&full.warnings));
    assert!(listed.warnings.iter().any(|w| w.id == "PRF-07"));
    assert_eq!(store.list_ids().unwrap(), ["acme"]);
    assert_eq!(store.load_family("acme").unwrap(), full.family);
    // A corrupt Word template is skipped with PRF-01, as a full read fails.
    let corrupt = zip_of(&[("profile.yaml", &yaml), (path, b"not a zip")]);
    fs::write(dir.path().join("acme.formwork-profile"), &corrupt).unwrap();
    let listed = store.list().unwrap();
    assert_eq!(listed.value.len(), 1, "only the built-in default");
    assert_eq!(listed.warnings[0].id, "PRF-01");
}

#[test]
fn prf_06_store_skips_a_package_of_a_later_format_with_its_warning() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    store.save(&package("acme")).unwrap();
    let globex = package("globex");
    let yaml = format!(
        "format_version: 4\n{}",
        serde_saphyr::to_string(&globex.family).unwrap()
    );
    let path = dir.path().join("globex.formwork-profile");
    fs::write(
        &path,
        zip_of(&[
            ("profile.yaml", yaml.as_bytes()),
            ("template.docx", &fake_docx()),
        ]),
    )
    .unwrap();
    let listed = store.list().unwrap();
    let ids: Vec<_> = listed.value.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["acme", "default"]);
    assert_eq!(listed.warnings.len(), 1);
    assert_eq!(
        listed.warnings[0].text,
        message::prf_06_newer_format(path.display())
    );
    assert!(matches!(store.load("globex"), Err(Error::Unsupported(_))));
}

#[test]
fn built_in_default_is_listed_and_loaded_until_one_is_installed() {
    let dir = tempfile::tempdir().unwrap();
    // The folder does not exist yet.
    let store = ProfileStore::new(dir.path().join("profiles"));
    let listed = store.list().unwrap().value;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "default");
    let built_in = store.load("default").unwrap();
    assert_eq!(built_in.family, listed[0]);
    assert_eq!(built_in.family.default_lang, "en");
    let profile = built_in.family.default_profile().unwrap();
    assert_eq!(profile.body.start, BodyStart::Marker);
    assert!(!store.is_installed("default").unwrap());

    let mut installed = package("default");
    installed.family.name = "Company".into();
    store.install(&installed).unwrap();
    let listed = store.list().unwrap().value;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Company");
    assert_eq!(store.load("default").unwrap(), installed);
    assert!(store.is_installed("default").unwrap());
}

#[test]
fn a_variant_and_a_summary_read_what_a_load_reads() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    let corp = package("corp");
    store.install(&corp).unwrap();
    // The built-in `default` until one is installed, then the installed profiles.
    for id in ["default", "corp"] {
        let loaded = store.load(id).unwrap();
        for lang in [None, Some("fr-FR"), Some("de")] {
            let variant = store.load_variant(id, lang).unwrap();
            assert_eq!(variant, loaded.variant(lang).unwrap(), "{id} {lang:?}");
            let previews = store.load_previews(id, lang).unwrap();
            assert_eq!(previews, loaded.variant_previews(lang).unwrap());
        }
        let summary = store.load_summary(id).unwrap();
        assert_eq!(summary.family, loaded.family);
        assert_eq!(summary.warnings, loaded.warnings);
        let records: Vec<_> = summary.previews.values().map(|p| &p.record).collect();
        let shown: Vec<_> = loaded.previews.values().map(|p| &p.record).collect();
        assert_eq!(records, shown);
    }
    for missing in [
        store.load_variant("nope", None).map(drop),
        store.load_previews("nope", None).map(drop),
        store.load_summary("nope").map(drop),
    ] {
        assert!(matches!(missing, Err(Error::ProfileNotFound(id)) if id == "nope"));
    }
    assert!(matches!(
        store.load_variant("../x", None),
        Err(Error::Profile(_))
    ));
}

#[test]
fn store_rejects_unknown_and_unsafe_ids() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(dir.path());
    assert!(matches!(store.load("nope"), Err(Error::ProfileNotFound(id)) if id == "nope"));
    assert!(matches!(store.load("../x"), Err(Error::Profile(_))));
}

#[test]
fn package_file_names_and_ids_match() {
    assert_eq!(package_file("corp").unwrap(), "corp.formwork-profile");
    assert_eq!(package_id("corp.formwork-profile"), Some("corp"));
    assert_eq!(package_id(".formwork-profile"), None);
    assert_eq!(package_id("corp.docx"), None);
}

#[test]
fn only_a_plain_file_name_is_an_id_or_a_language() {
    assert_eq!(plain_name("acme-2", "profile id").unwrap(), "acme-2");
    for name in [
        "", ".", "..", "a/b", "a\\b", "C:", "C:x", "a*", "a?", "a|b", "<a>", "a\"b", "a\tb",
    ] {
        assert!(plain_name(name, "language").is_err(), "{name:?}");
    }
    let error = plain_name("C:", "language").unwrap_err().to_string();
    assert!(error.contains(r#"invalid language "C:""#), "{error}");
}
