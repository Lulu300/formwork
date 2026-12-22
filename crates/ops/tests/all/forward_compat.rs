//! Profiles with a theme part (V4-D12) and forward compatibility (PRF-06): a theme keeps
//! through import, edit, template replace and export, a language without a Word template
//! makes format 3, and a bundle with a package of a later format imports the others. Acme,
//! Orbis and Globex are made up.

use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};

use common::{Home, corp_profile, docx_of, package, template};
use formwork_core::family::MAX_ENTRY_BYTES;
use formwork_core::theme::VariantTheme;
use formwork_ops::{
    BundleStatus, Error, FamilyPackage, ImportChoice, ImportOutcome, Mapping, Parts, ProfileFamily,
    ProfileStore, Theme, export_profiles, import_profiles, list_profiles, read_bundle,
    replace_template, save_mapping,
};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// Acme's profile of model B (WP-56 §1): a family `theme` record and an `en` override,
/// with a Word template for each language, so format 2.
const ACME_YAML: &str = r##"format_version: 2
id: acme
name: Rapport Acme
organization: Acme
kind: Rapport
default_lang: fr
theme:
  base: report
  accent: "#5E3A8C"
  logo: theme/logo.svg
  toc: { show: auto, depth: 2 }
  footer: "{organization} · Diffusion interne"
variants:
  fr:
    template: templates/fr.docx
    body: { start: marker }
    fields: { title: { label: Titre, target: "text:TITRE", required: true } }
  en:
    template: templates/en.docx
    body: { start: marker }
    fields: { title: { label: Title, target: "text:TITRE", required: true } }
    theme: { footer: "{organization} · Internal" }
"##;

/// The theme logo of Acme's package.
const LOGO: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"4\"/></svg>";

/// A zip of named entries.
fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A package of `yaml` with Acme's templates and theme files.
fn acme_package(yaml: &str) -> Vec<u8> {
    zip_of(&[
        ("profile.yaml", yaml.as_bytes()),
        ("templates/fr.docx", &template()),
        ("templates/en.docx", &template()),
        ("theme/logo.svg", LOGO),
    ])
}

/// The theme part of a profile: its `theme` record, the `theme` of each variant and the
/// package files this version keeps as they are, among them `theme/`.
type ThemePart = (
    Option<Theme>,
    Vec<Option<VariantTheme>>,
    BTreeMap<String, Vec<u8>>,
);

/// The [`ThemePart`] of `package`.
fn theme_part(package: &FamilyPackage) -> ThemePart {
    (
        package.family.theme.clone(),
        package
            .family
            .variants
            .values()
            .map(|variant| variant.theme.clone())
            .collect(),
        package.theme_files.clone(),
    )
}

/// Acme's profile under the id Globex, in format 4: a later Formwork's.
fn globex_later() -> String {
    ACME_YAML
        .replace("format_version: 2", "format_version: 4")
        .replace("id: acme", "id: globex")
}

/// A bundle of Acme (theme, format 2), Orbis (no theme) and Globex (format 4).
fn team_bundle() -> Vec<u8> {
    let mut orbis = corp_profile();
    orbis.id = "orbis".into();
    let orbis = package(orbis).to_bytes().unwrap();
    let globex = globex_later();
    let entries = [
        ("acme.formwork-profile", acme_package(ACME_YAML)),
        ("orbis.formwork-profile", orbis),
        ("globex.formwork-profile", acme_package(&globex)),
    ];
    let borrowed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(name, data)| (*name, data.as_slice()))
        .collect();
    zip_of(&borrowed)
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn prf_06_a_theme_survives_import_edit_template_replace_and_export() {
    let home = Home::new();
    let store = home.store();
    let original = FamilyPackage::from_bytes(&acme_package(ACME_YAML)).unwrap();
    assert!(original.family.theme.is_some() && !original.theme_files.is_empty());
    assert_eq!(original.family.parts(), Parts::Both);

    // Import: Globex needs a later Formwork, so it is skipped with a warning; the rest goes
    // in.
    let bundle = home.write("team.formwork-profiles", team_bundle());
    let dry_run = read_bundle(&store, &bundle).unwrap();
    let listed: Vec<_> = dry_run.value.into_iter().map(|entry| entry.id).collect();
    assert_eq!(listed, ["acme", "orbis"]);
    // The dry run warns for the package it leaves out, as the import does.
    assert_eq!(dry_run.warnings.len(), 1);
    assert_eq!(dry_run.warnings[0].id, "PRF-06");
    let imported = import_profiles(&store, &bundle, &BTreeMap::new()).unwrap();
    let outcomes: Vec<_> = imported
        .value
        .iter()
        .map(|profile| (profile.id.as_str(), profile.outcome))
        .collect();
    assert_eq!(
        outcomes,
        [
            ("acme", ImportOutcome::Added),
            ("orbis", ImportOutcome::Added)
        ]
    );
    assert_eq!(imported.warnings.len(), 1);
    let warning = &imported.warnings[0];
    assert_eq!(warning.id, "PRF-06");
    assert!(
        warning.message.contains("globex.formwork-profile"),
        "{}",
        warning.message
    );
    assert!(
        warning.message.contains("later Formwork"),
        "{}",
        warning.message
    );
    assert_eq!(
        theme_part(&store.load("acme").unwrap()),
        theme_part(&original)
    );

    // A field label edited in a window that does not know themes: it sends the family as
    // JSON without them, and the installed theme stays.
    let mut family = store.load("acme").unwrap().family;
    family.variants["en"].fields["title"].label = Some("Document title".into());
    let mut json = serde_json::to_value(&family).unwrap();
    json.as_object_mut().unwrap().remove("theme");
    json["variants"]["en"]
        .as_object_mut()
        .unwrap()
        .remove("theme");
    let sent: ProfileFamily = serde_json::from_value(json).unwrap();
    assert!(sent.theme.is_none() && sent.variants["en"].theme.is_none());
    save_mapping(&store, "acme", Mapping::Family(sent), None).unwrap();
    // The same edit through `profile save --mapping` with the settings of one variant.
    let mapping = Mapping::from_yaml(
        "fields: { title: { label: Titre du document, target: \"text:TITRE\" } }\n",
    )
    .unwrap();
    save_mapping(&store, "acme", mapping, Some("fr")).unwrap();
    let edited = store.load("acme").unwrap();
    assert_eq!(
        edited.family.variants["en"].fields["title"]
            .label
            .as_deref(),
        Some("Document title")
    );
    assert_eq!(
        edited.family.variants["fr"].fields["title"]
            .label
            .as_deref(),
        Some("Titre du document")
    );
    assert_eq!(theme_part(&edited), theme_part(&original));

    // A template replace.
    let new_template = home.write("acme-en.docx", docx_of(&["TITRE", "Version", "{{body}}"]));
    replace_template(&store, "acme", Some("en"), &new_template, false).unwrap();
    let replaced = store.load("acme").unwrap();
    assert_ne!(replaced.templates["templates/en.docx"], template());
    assert_eq!(theme_part(&replaced), theme_part(&original));

    // Export, then import in another Formwork folder.
    let out = home.work().join("acme.formwork-profile");
    export_profiles(&store, Some(&["acme".to_owned()]), &out, false).unwrap();
    let exported = FamilyPackage::from_bytes(&fs::read(&out).unwrap()).unwrap();
    assert_eq!(theme_part(&exported), theme_part(&original));
    assert_eq!(exported.theme_files["theme/logo.svg"], LOGO);
    let other = Home::new();
    import_profiles(&other.store(), &out, &BTreeMap::new()).unwrap();
    assert_eq!(
        theme_part(&other.store().load("acme").unwrap()),
        theme_part(&original)
    );
}

#[test]
fn model_b_a_language_without_a_word_template_imports_and_lists_in_format_3() {
    let home = Home::new();
    let store: ProfileStore = home.store();
    let globex = ACME_YAML.replace("id: acme", "id: globex")
        + "  es:\n    fields: { title: { label: Título, required: true } }\n";
    let file = home.write("globex.formwork-profile", acme_package(&globex));
    import_profiles(&store, &file, &BTreeMap::new()).unwrap();
    let installed = fs::read(store.dir().unwrap().join("globex.formwork-profile")).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(installed)).unwrap();
    let mut yaml = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("profile.yaml").unwrap(), &mut yaml)
        .unwrap();
    assert!(yaml.starts_with("format_version: 3\n"), "{yaml}");
    let listed = list_profiles(&store, &Default::default()).unwrap();
    let globex = listed.value.iter().find(|f| f.id == "globex").unwrap();
    assert_eq!(globex.variant_parts("es"), Some(Parts::Theme));
    assert!(listed.warnings.is_empty(), "{:?}", listed.warnings);
}

#[test]
fn prf_06_a_later_format_is_skipped_in_the_list_and_refused_alone() {
    let home = Home::new();
    let store: ProfileStore = home.store();
    let file = home.write("globex.formwork-profile", acme_package(&globex_later()));
    assert!(matches!(
        import_profiles(&store, &file, &BTreeMap::new()),
        Err(Error::Unsupported(_))
    ));
    let installed = store.dir().unwrap().join("globex.formwork-profile");
    fs::copy(&file, &installed).unwrap();
    let listed = list_profiles(&store, &Default::default()).unwrap();
    assert!(listed.value.iter().all(|family| family.id != "globex"));
    let warnings: Vec<_> = listed.warnings.iter().map(|w| w.id).collect();
    assert_eq!(warnings, ["PRF-06"]);
}

#[test]
fn prf_06_an_installed_later_format_does_not_block_an_import() {
    let home = Home::new();
    let store = home.store();
    // A colleague on a later Formwork installed Globex in format 4 in the shared folder.
    let shared = store.dir().unwrap().join("globex.formwork-profile");
    fs::write(&shared, acme_package(&globex_later())).unwrap();
    // A bundle with Globex in format 2 and Orbis.
    let mut orbis = corp_profile();
    orbis.id = "orbis".into();
    let entries = [
        (
            "globex.formwork-profile",
            acme_package(&ACME_YAML.replace("id: acme", "id: globex")),
        ),
        ("orbis.formwork-profile", package(orbis).to_bytes().unwrap()),
    ];
    let borrowed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(name, data)| (*name, data.as_slice()))
        .collect();
    let bundle = home.write("team.formwork-profiles", zip_of(&borrowed));

    let listed = read_bundle(&store, &bundle).unwrap().value;
    let statuses: Vec<_> = listed
        .iter()
        .map(|entry| {
            (
                entry.id.as_str(),
                entry.status,
                entry.installed_modified.clone(),
            )
        })
        .collect();
    assert_eq!(
        statuses,
        [
            ("globex", BundleStatus::Installed, None),
            ("orbis", BundleStatus::New, None)
        ]
    );
    let imported = import_profiles(&store, &bundle, &BTreeMap::new()).unwrap();
    let outcomes: Vec<_> = imported.value.iter().map(|p| p.outcome).collect();
    assert_eq!(outcomes, [ImportOutcome::Conflict, ImportOutcome::Added]);
    let replace = BTreeMap::from([("globex".to_owned(), ImportChoice::Replace)]);
    let imported = import_profiles(&store, &bundle, &replace).unwrap();
    assert_eq!(imported.value[0].outcome, ImportOutcome::Replaced);
    assert!(store.load("globex").unwrap().family.theme.is_some());
}

/// Formwork 3.x and 4.0 saved `options.pdf_engine: typst` from an edited mapping. Such a
/// profile loads, lists and converts with a PRF-09 warning, and its next save drops the
/// option, so that 4.0 still reads the file.
#[test]
fn prf_06_prf_07_one_language_reads_as_a_load_gives_it() {
    let home = Home::new();
    let store = home.store();
    // Keys and files of a later Formwork, an original and an entry with an unsafe path.
    let yaml = ACME_YAML
        .replace("kind: Rapport\n", "kind: Rapport\nslides: { on: true }\n")
        .replace(
            "    template: templates/fr.docx\n",
            "    template: templates/fr.docx\n    original: originals/fr.docx\n    later: 1\n",
        );
    let bytes = zip_of(&[
        ("profile.yaml", yaml.as_bytes()),
        ("templates/fr.docx", &template()),
        ("templates/en.docx", &docx_of(&["English"])),
        ("theme/logo.svg", LOGO),
        ("originals/fr.docx", &template()),
        ("later/notes.txt", b"kept"),
        ("../escape.txt", b"left out"),
    ]);
    fs::write(store.dir().unwrap().join("acme.formwork-profile"), bytes).unwrap();
    let loaded = store.load("acme").unwrap();
    assert!(loaded.warnings.iter().any(|w| w.id == "PRF-07"));
    for lang in [None, Some("en"), Some("de")] {
        let read = store.load_variant("acme", lang).unwrap();
        assert_eq!(read, loaded.variant(lang).unwrap(), "{lang:?}");
        let family = &read.value.family;
        assert!(family.unknown.contains_key("slides"));
        assert!(family.variants["fr"].unknown.contains_key("later"));
        assert_eq!(read.value.variant.theme_files["theme/logo.svg"], LOGO);
    }
}

#[test]
fn prf_09_a_profile_with_the_typst_engine_of_4_0_loads_converts_and_saves() {
    let home = Home::new();
    let store = home.store();
    let mut orbis = corp_profile();
    orbis.id = "orbis".into();
    let saved = package(orbis).to_bytes().unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut data).unwrap();
        let name = entry.name().unwrap().into_owned();
        entries.push((name, data));
    }
    let yaml = String::from_utf8(entries[0].1.clone()).unwrap();
    assert!(yaml.contains("    options: {}\n"), "{yaml}");
    let yaml = yaml.replace(
        "    options: {}\n",
        "    options:\n      pdf_engine: typst\n",
    );
    entries[0].1 = yaml.into_bytes();
    let borrowed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.as_slice()))
        .collect();
    let installed = store.dir().unwrap().join("orbis.formwork-profile");
    fs::write(&installed, zip_of(&borrowed)).unwrap();

    let listed = list_profiles(&store, &Default::default()).unwrap();
    assert!(listed.value.iter().any(|family| family.id == "orbis"));
    let ids: Vec<_> = listed.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["PRF-09"]);
    let input = home.write(
        "doc.md",
        "---\nprofile: orbis\ntitle: T\nversion: \"1.0\"\n---\nBody\n",
    );
    let request = formwork_ops::ConvertRequest {
        input,
        ..Default::default()
    };
    let converted = formwork_ops::convert(&store, &request).unwrap();
    assert!(converted.value.output.is_file());

    let mapping = Mapping::from_yaml("options: { math: false }\n").unwrap();
    let edited = save_mapping(&store, "orbis", mapping, None).unwrap();
    assert_eq!(
        edited
            .value
            .variants
            .values()
            .next()
            .unwrap()
            .options
            .pdf_engine,
        None
    );
    let reloaded = store.load("orbis").unwrap();
    assert!(reloaded.warnings.is_empty(), "{:?}", reloaded.warnings);
    // A new mapping that asks for it is refused.
    assert!(Mapping::from_yaml("options: { pdf_engine: typst }\n").is_err());
}

/// PRF-07: a package file in a bundle larger than the entry bound is left out with a
/// warning, by the dry run and by the import, and is never read whole.
#[test]
fn prf_07_a_bundled_package_past_the_bound_is_left_out() {
    let home = Home::new();
    let store = home.store();
    // Zeros deflate to a few kilobytes, so the file stays small.
    let huge = vec![0u8; MAX_ENTRY_BYTES as usize + 1];
    let bundle = home.write(
        "big.formwork-profiles",
        zip_of(&[
            ("acme.formwork-profile", &acme_package(ACME_YAML)),
            ("huge.formwork-profile", &huge),
        ]),
    );
    let dry_run = read_bundle(&store, &bundle).unwrap();
    let ids: Vec<_> = dry_run.value.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["acme"]);
    assert_eq!(dry_run.warnings.len(), 1);
    assert_eq!(dry_run.warnings[0].id, "PRF-07");
    assert!(
        dry_run.warnings[0]
            .message
            .contains("huge.formwork-profile")
    );

    let imported = import_profiles(&store, &bundle, &BTreeMap::new()).unwrap();
    assert_eq!(imported.value.len(), 1);
    assert_eq!(imported.warnings[0].id, "PRF-07");
}

/// PRF-12: an enabled field without a target in a variant with a Word template is disabled
/// at import, so that the profile can be saved.
#[test]
fn prf_12_an_import_disables_a_field_without_a_target() {
    let home = Home::new();
    let store = home.store();
    let mut profile = corp_profile();
    profile.id = "orbis".into();
    profile.fields["title"].target = None;
    let file = home.write(
        "corp.formwork-profile",
        package(profile).to_bytes().unwrap(),
    );
    let imported = import_profiles(&store, &file, &BTreeMap::new()).unwrap();
    assert_eq!(imported.warnings.len(), 1);
    assert_eq!(imported.warnings[0].id, "PRF-12");
    let family = store.load("orbis").unwrap().family;
    let variant = family.variants.values().next().unwrap();
    assert!(variant.fields["title"].disabled);
    assert!(!variant.fields["version"].disabled);
}
