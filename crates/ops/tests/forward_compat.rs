//! Forward compatibility of profiles (V4 F0, PRF-06): a profile written by Formwork 4.1,
//! with a theme part, keeps it through import, edit, template replace and export, and a
//! bundle with a format 3 package imports the others. Acme, Orbis and Globex are made up.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};

use common::{Home, corp_profile, docx_of, package, template};
use formwork_core::family::UnknownKeys;
use formwork_ops::{
    BundleStatus, Error, FamilyPackage, ImportChoice, ImportOutcome, Mapping, ProfileFamily,
    ProfileStore, export_profiles, import_profiles, list_profiles, read_bundle, replace_template,
    save_mapping,
};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// Acme's profile as Formwork 4.1 may write it (WP-56 §1, model B): a family `theme`
/// record and an `en` override, with a Word template for each language, so format 2.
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
/// files Formwork 4.0 does not know.
fn theme_part(
    package: &FamilyPackage,
) -> (UnknownKeys, Vec<UnknownKeys>, BTreeMap<String, Vec<u8>>) {
    (
        package.family.unknown.clone(),
        package
            .family
            .variants
            .values()
            .map(|variant| variant.unknown.clone())
            .collect(),
        package.unknown_files.clone(),
    )
}

/// A bundle of Acme (theme, format 2), Orbis (no theme) and Globex (format 3).
fn team_bundle() -> Vec<u8> {
    let mut orbis = corp_profile();
    orbis.id = "orbis".into();
    let orbis = package(orbis).to_bytes().unwrap();
    let globex = ACME_YAML
        .replace("format_version: 2", "format_version: 3")
        .replace("id: acme", "id: globex");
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
fn prf_06_a_theme_survives_import_edit_template_replace_and_export() {
    let home = Home::new();
    let store = home.store();
    let original = FamilyPackage::from_bytes(&acme_package(ACME_YAML)).unwrap();
    assert!(!original.family.unknown.is_empty() && !original.unknown_files.is_empty());

    // Import: Globex needs Formwork 4.1, so it is skipped with a warning; the rest goes in.
    let bundle = home.write("team.formwork-profiles", team_bundle());
    let listed: Vec<_> = read_bundle(&store, &bundle)
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect();
    assert_eq!(listed, ["acme", "orbis"]);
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
        warning.message.contains("Formwork 4.1"),
        "{}",
        warning.message
    );
    assert_eq!(
        theme_part(&store.load("acme").unwrap()),
        theme_part(&original)
    );

    // A field label edited in the app: the window sends the family as JSON and does not
    // send back the keys it does not know.
    let mut family = store.load("acme").unwrap().family;
    family.variants["en"].fields["title"].label = Some("Document title".into());
    let sent: ProfileFamily =
        serde_json::from_value(serde_json::to_value(&family).unwrap()).unwrap();
    assert!(sent.unknown.is_empty());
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
    assert_eq!(exported.unknown_files["theme/logo.svg"], LOGO);
    let other = Home::new();
    import_profiles(&other.store(), &out, &BTreeMap::new()).unwrap();
    assert_eq!(
        theme_part(&other.store().load("acme").unwrap()),
        theme_part(&original)
    );
}

#[test]
fn prf_06_a_format_3_profile_is_skipped_in_the_list_and_refused_alone() {
    let home = Home::new();
    let store: ProfileStore = home.store();
    let globex = ACME_YAML
        .replace("format_version: 2", "format_version: 3")
        .replace("id: acme", "id: globex");
    let file = home.write("globex.formwork-profile", acme_package(&globex));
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
fn prf_06_an_installed_format_3_profile_does_not_block_an_import() {
    let home = Home::new();
    let store = home.store();
    // A colleague on Formwork 4.1 installed Globex in format 3 in the shared folder.
    let globex_3 = ACME_YAML
        .replace("format_version: 2", "format_version: 3")
        .replace("id: acme", "id: globex");
    let shared = store.dir().unwrap().join("globex.formwork-profile");
    fs::write(&shared, acme_package(&globex_3)).unwrap();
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

    let listed = read_bundle(&store, &bundle).unwrap();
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
    assert!(!store.load("globex").unwrap().family.unknown.is_empty());
}
