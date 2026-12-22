//! Tests of the keys and files this Formwork does not know, and of the package bounds.

use super::*;

/// A key a later Formwork may add to the family and to a variant, as `theme` was added in
/// 4.1, stays through load, edit and save (PRF-06).
#[test]
fn prf_06_a_later_key_stays_through_load_edit_and_save() {
    let yaml = THEME_YAML
        .replace(
            "default_lang: fr\n",
            "default_lang: fr\nslides: { ratio: \"16:9\" }\n",
        )
        .replace(
            "    layout: { tables",
            "    slides: { notes: true }\n    layout: { tables",
        );
    let package = FamilyPackage::from_bytes(&theme_zip(&yaml)).unwrap();
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    assert!(package.family.unknown.contains_key("slides"));
    assert!(package.family.variants["fr"].unknown.contains_key("slides"));
    let saved = package.yaml().unwrap();
    // The family key goes before the variants, after the theme; the variant key last.
    assert!(
        saved.contains("    css: theme/custom.css\nslides:\n  ratio: \"16:9\"\nvariants:\n"),
        "{saved}"
    );
    assert!(
        saved.contains("        width: content\n    slides:\n      notes: true\n"),
        "{saved}"
    );
    let mut edited = package.clone();
    let mut profile = edited.family.profile("fr").unwrap();
    profile.name = "Rapport".into();
    edited.family.set_profile("fr", profile);
    let edited = FamilyPackage::from_bytes(&edited.to_bytes().unwrap()).unwrap();
    assert_eq!(edited.family.unknown, package.family.unknown);
    assert_eq!(
        edited.family.variants["fr"].unknown,
        package.family.variants["fr"].unknown
    );
}

#[test]
fn unknown_values_of_every_kind_read_back_the_same() {
    let yaml = FAMILY_YAML.replace(
        "default_lang: fr\n",
        "default_lang: fr\nlater: { none: ~, list: [1, -2, 2.5, x, \"3\"], big: 18446744073709551615, deep: { on: false } }\n",
    );
    let zip = zip_of(&[
        ("profile.yaml", yaml.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    let package = FamilyPackage::from_bytes(&zip).unwrap();
    let YamlValue::Map(later) = &package.family.unknown["later"] else {
        panic!("{:?}", package.family.unknown);
    };
    assert_eq!(later["none"], YamlValue::Null);
    assert_eq!(
        later["list"],
        YamlValue::List(vec![
            YamlValue::Integer(1),
            YamlValue::Integer(-2),
            YamlValue::Float(2.5),
            YamlValue::Text("x".into()),
            YamlValue::Text("3".into()),
        ])
    );
    assert_eq!(later["big"], YamlValue::Unsigned(u64::MAX));
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again.family, package.family);
}

#[test]
fn prf_06_a_later_format_needs_a_later_formwork() {
    let yaml = THEME_YAML.replace("format_version: 2", "format_version: 4");
    let error = FamilyPackage::from_bytes(&theme_zip(&yaml)).unwrap_err();
    assert!(needs_later_formwork(&error));
    assert_eq!(error.text(), message::unsupported_newer_format(4, 3));
}

#[test]
fn prf_07_a_package_file_with_an_unsafe_path_is_left_out() {
    let unsafe_names = [
        "../logo.svg",
        "theme/../../x",
        "/etc/x",
        "C:/x",
        "theme\\x",
        "a//b",
        "./x",
    ];
    let mut entries: Entries = unsafe_names
        .iter()
        .map(|name| (name.to_string(), b"x".to_vec()))
        .collect();
    entries.push(("theme/logo.svg".into(), LOGO.to_vec()));
    let package = package_with(entries);
    assert_eq!(
        package.theme_files.keys().collect::<Vec<_>>(),
        ["theme/logo.svg"]
    );
    assert!(package.unknown_files.is_empty());
    let ids: Vec<_> = package.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["PRF-07"; 7]);
    assert!(
        package.warnings[0].message.contains("../logo.svg"),
        "{}",
        package.warnings[0].message
    );
}

#[test]
fn a_profile_without_unknown_keys_or_files_is_written_as_before() {
    let package = family_package();
    assert!(package.family.unknown.is_empty() && package.unknown_files.is_empty());
    let bytes = package.to_bytes().unwrap();
    let again = FamilyPackage::from_bytes(&bytes).unwrap();
    assert_eq!(again.to_bytes().unwrap(), bytes);
    let mut archive = ZipArchive::new(Cursor::new(&bytes[..])).unwrap();
    let names: Vec<_> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    assert_eq!(
        names,
        [PROFILE_YAML, "templates/en.docx", "templates/fr.docx"]
    );
    let yaml = read_entry(&mut archive, PROFILE_YAML).unwrap();
    assert_eq!(yaml, package.yaml().unwrap().as_bytes());
}

#[test]
fn prf_07_unknown_files_are_capped_in_all_before_they_are_read() {
    let compressed = zip_of(&[("theme/huge.bin", &zeros(MAX_UNKNOWN_BYTES / MEGABYTE + 1))]);
    assert!((compressed.len() as u64) < MEGABYTE, "{}", compressed.len());
    let package = package_with(vec![
        ("theme/logo.svg".into(), LOGO.to_vec()),
        (
            "theme/huge.bin".into(),
            zeros(MAX_UNKNOWN_BYTES / MEGABYTE + 1),
        ),
        ("theme/a.bin".into(), zeros(40)),
        ("theme/b.bin".into(), zeros(40)),
    ]);
    // Theme files and unknown entries share the bound, as Formwork 4.0 keeps them.
    let kept: Vec<_> = package.theme_files.keys().map(String::as_str).collect();
    assert_eq!(kept, ["theme/a.bin", "theme/logo.svg"]);
    let left_out: Vec<_> = package.warnings.iter().map(|w| w.text.clone()).collect();
    assert_eq!(
        left_out,
        [
            message::prf_07_too_large("corp", "theme/huge.bin", 64),
            message::prf_07_too_large("corp", "theme/b.bin", 64),
        ]
    );
}

#[test]
fn a_template_over_the_entry_limit_is_an_error() {
    let zip = zip_of(&[
        ("profile.yaml", FAMILY_YAML.as_bytes()),
        ("templates/fr.docx", &zeros(MAX_ENTRY_BYTES / MEGABYTE + 1)),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    let error = FamilyPackage::from_bytes(&zip).unwrap_err().to_string();
    assert!(
        error.contains("templates/fr.docx in the package is larger than 100 MB"),
        "{error}"
    );
}

#[test]
fn prf_07_theme_files_past_the_count_bound_are_left_out() {
    let entries: Entries = (0..MAX_THEME_FILES + 3)
        .map(|n| (format!("theme/{n:04}.svg"), LOGO.to_vec()))
        .collect();
    let package = package_with(entries);
    assert_eq!(package.theme_files.len(), MAX_THEME_FILES);
    let left_out: Vec<_> = package.warnings.iter().map(|w| w.text.clone()).collect();
    assert_eq!(
        left_out,
        [message::prf_07_too_many("corp", 3, MAX_THEME_FILES)]
    );
}
