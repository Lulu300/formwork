//! Tests of the theme part: theme-only languages, theme engine options and theme settings
//! this Formwork does not know.

use super::*;

/// [`FamilyPackage::hash`] of [`family_package`] in Formwork 4.0.0.
#[cfg(not(windows))]
const FAMILY_HASH_4_0: &str = "1cc5f83aa94486b2ff8102ef653cbe812bc55581a8459524f019b8807d4a1aec";

/// [`FamilyPackage::hash`] of [`THEME_YAML`] with its templates, in Formwork 4.0.0.
#[cfg(not(windows))]
const THEME_HASH_4_0: &str = "fdaa4f9cf4faf170e2e72492b59c80662b55e49c680e9e6fbf783d4c0c219f9c";

/// [`THEME_YAML`] as Formwork 4.0 wrote it back, keeping the theme keys it did not know:
/// 4.1 writes the same bytes.
const THEME_SAVED_YAML: &str = include_str!("../fixtures/theme-profile.yaml");

#[test]
fn model_b_a_family_with_both_parts_round_trips_in_format_2() {
    let package = FamilyPackage::from_bytes(&theme_zip(THEME_YAML)).unwrap();
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    let family = &package.family;
    let theme = family.theme.as_ref().unwrap();
    assert_eq!(theme.base_theme().id, "report");
    assert_eq!(theme.accent.as_ref().unwrap().as_str(), "#5E3A8C");
    assert_eq!(theme.toc.as_ref().unwrap().depth.unwrap().get(), 2);
    assert_eq!(theme.page, Some(PageSize::A4));
    assert_eq!(theme.logo.as_ref().unwrap().as_str(), "theme/logo.svg");
    let custom = theme.custom.as_ref().unwrap();
    assert_eq!(custom.css.as_ref().unwrap().as_str(), "theme/custom.css");
    assert!(family.unknown.is_empty() && theme.unknown.is_empty());
    let en = family.variants["en"].theme.as_ref().unwrap();
    assert_eq!(en.pdf, Some(ThemePdf::Default));
    assert_eq!(family.variants["fr"].theme, None);
    assert_eq!(family.format_version(), FORMAT_VERSION);
    // The theme files are the package's own, kept as they are.
    assert_eq!(package.theme_files["theme/logo.svg"], LOGO);
    assert_eq!(package.theme_files.len(), 3);
    assert!(package.unknown_files.is_empty());
    let resolved = package.resolve(Some("en")).unwrap().value;
    assert_eq!(resolved.theme_files, package.theme_files);

    // Formwork 4.0 kept the theme as unknown keys; 4.1 writes the same bytes, so a profile
    // goes back and forth between the two unchanged.
    assert_eq!(package.yaml().unwrap(), THEME_SAVED_YAML);
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again, package);
    let Mapping::Family(mapped) = Mapping::from_yaml(THEME_YAML).unwrap() else {
        panic!("a family");
    };
    assert_eq!(mapped, package.family);
}

#[test]
fn model_b_a_language_without_a_word_template_makes_format_3() {
    let package = FamilyPackage::from_bytes(&theme_zip(&theme_only_yaml())).unwrap();
    let family = &package.family;
    let es = &family.variants["es"];
    assert_eq!((&es.template, &es.body), (&None, &None));
    assert_eq!(family.format_version(), THEME_FORMAT_VERSION);
    let yaml = package.yaml().unwrap();
    assert!(yaml.starts_with("format_version: 3\n"), "{yaml}");
    assert!(
        yaml.ends_with("  es:\n    fields:\n      title:\n        required: true\n        label: Título\n    styles: {}\n    options: {}\n"),
        "{yaml}"
    );
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again, package);

    // Spanish has no Word template: its PDF and web page come from the theme.
    let spanish = package.resolve(Some("es-ES")).unwrap().value;
    assert_eq!(spanish.template, None);
    assert_eq!(spanish.parts(), Parts::Theme);
    assert!(!spanish.pdf_from_theme);
    let error = spanish.word_template().unwrap_err();
    assert_eq!(
        error.text(),
        message::usage_no_word_template("acme-rapport", "es")
    );
    let theme = spanish.theme.as_ref().unwrap();
    assert_eq!(
        theme.footer.as_deref(),
        Some("{organization} · Diffusion interne")
    );

    // English has both, and makes its PDF from the theme by default, in its own footer.
    let english = package.resolve(Some("en")).unwrap().value;
    assert_eq!(english.parts(), Parts::Both);
    assert!(english.pdf_from_theme);
    assert_eq!(english.word_template().unwrap(), docx_in("en-GB"));
    let theme = english.theme.as_ref().unwrap();
    assert_eq!(theme.header.as_deref(), Some("{title} · {status}"));
    assert_eq!(theme.footer.as_deref(), Some("{organization} · Internal"));

    // Once every language has a Word template again, the file is format 2.
    let mut word_again = package.clone();
    word_again.family.variants.shift_remove("es");
    assert!(
        word_again
            .yaml()
            .unwrap()
            .starts_with("format_version: 2\n")
    );
    // A file that says 2 with a theme-only language is read, and saved as 3.
    let mislabelled = theme_only_yaml().replace("format_version: 3", "format_version: 2");
    let read = FamilyPackage::from_bytes(&theme_zip(&mislabelled)).unwrap();
    assert!(read.yaml().unwrap().starts_with("format_version: 3\n"));
}

#[test]
fn parts_say_what_a_family_and_each_variant_produce() {
    let word = family_package().family;
    assert_eq!(word.parts(), Parts::Word);
    assert_eq!(word.variant_parts("fr"), Some(Parts::Word));
    let package = FamilyPackage::from_bytes(&theme_zip(&theme_only_yaml())).unwrap();
    let both = &package.family;
    assert_eq!(both.parts(), Parts::Both);
    assert_eq!(both.variant_parts("fr"), Some(Parts::Both));
    assert_eq!(both.variant_parts("es"), Some(Parts::Theme));
    assert_eq!(both.variant_parts("de"), None);
    let mut theme_only = both.clone();
    theme_only.variants.retain(|lang, _| lang == "es");
    theme_only.default_lang = "es".into();
    assert_eq!(theme_only.parts(), Parts::Theme);
}

#[test]
fn a_family_that_cannot_produce_a_language_is_refused() {
    let cases = [
        (
            theme_only_yaml().replace("theme:\n  base: report\n", "later:\n  base: report\n"),
            "variant en of profile acme-rapport has a theme override, but the profile has no theme",
        ),
        (
            theme_only_yaml()
                .replace("theme:\n  base: report\n", "later:\n  base: report\n")
                .replace("    theme: { header", "    later: { header"),
            "variant es of profile acme-rapport has no Word template, and the profile has no theme",
        ),
        (
            THEME_YAML.replace("    body: { start: marker }\n", ""),
            "variant en of profile acme-rapport has a Word template but no body location",
        ),
    ];
    for (yaml, expected) in cases {
        let error = FamilyPackage::from_bytes(&theme_zip(&yaml))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
    // The checked values name what is wrong.
    for (from, to, expected) in [
        ("accent: \"#5E3A8C\"", "accent: teal", "theme accent"),
        ("depth: 2", "depth: 9", "theme toc depth 9"),
        (
            "base: report",
            "base: glossy",
            "glossy is not a built-in theme",
        ),
        (
            "logo: theme/logo.svg",
            "logo: ../logo.svg",
            "must be a path under theme/",
        ),
        ("page: a4", "page: a5", "a5"),
    ] {
        let error = FamilyPackage::from_bytes(&theme_zip(&THEME_YAML.replace(from, to)))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{to}: {error}");
    }
}

/// Formwork 3.x and 4.0 saved `options.pdf_engine: typst` from an edited mapping: such a
/// profile loads, without the option, and the next save drops it. A new mapping that sets
/// it is refused.
#[test]
fn prf_09_a_theme_engine_option_is_dropped_on_load_and_refused_in_a_mapping() {
    let yaml = FAMILY_YAML.replace(
        "    body: { start: after-toc }\n",
        "    body: { start: after-toc }\n    options: { pdf_engine: typst, math: false }\n",
    );
    let zip = zip_of(&[
        ("profile.yaml", yaml.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    let package = FamilyPackage::from_bytes(&zip).unwrap();
    let warnings: Vec<_> = package.warnings.iter().map(|w| w.text.clone()).collect();
    assert_eq!(warnings, [message::prf_09_theme_engine("corp", "fr")]);
    let options = &package.family.variants["fr"].options;
    assert_eq!((options.pdf_engine, options.math), (None, Some(false)));
    let saved = package.yaml().unwrap();
    assert!(
        !saved.contains("pdf_engine") && saved.contains("math: false"),
        "{saved}"
    );
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert!(again.warnings.is_empty());
    // Format 1, as 2.0.0 wrote it, too.
    let format_1 = SPEC_YAML.replace("pdf_engine: auto", "pdf_engine: typst");
    let zip = zip_of(&[
        ("profile.yaml", format_1.as_bytes()),
        ("template.docx", &docx_in("fr-FR")),
    ]);
    let format_1 = FamilyPackage::from_bytes(&zip).unwrap();
    assert_eq!(format_1.warnings[0].id, "PRF-09");

    // New input: a variant mapping or a whole family that sets it is an error.
    for mapping in [
        "options: { pdf_engine: typst }\n",
        "options: { pdf_engine: theme }\n",
        &yaml,
    ] {
        let error = Mapping::from_yaml(mapping).unwrap_err().to_string();
        assert!(error.contains("cannot ask for the theme"), "{error}");
    }
}

/// Formwork 4.9 cannot read `pdf_engine: onlyoffice` in a profile: a file written by hand
/// loads with the option unset and a PRF-09 warning, its next save drops it, new input that
/// sets it is an error, and no profile file Formwork writes holds it.
#[test]
fn prf_09_an_onlyoffice_engine_option_is_refused_and_never_written() {
    let yaml = FAMILY_YAML.replace(
        "    body: { start: after-toc }\n",
        "    body: { start: after-toc }\n    options: { pdf_engine: onlyoffice, math: false }\n",
    );
    let zip = zip_of(&[
        ("profile.yaml", yaml.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    let package = FamilyPackage::from_bytes(&zip).unwrap();
    let warnings: Vec<_> = package.warnings.iter().map(|w| w.text.clone()).collect();
    assert_eq!(warnings, [message::prf_09_onlyoffice_engine("corp", "fr")]);
    let saved = package.yaml().unwrap();
    assert!(
        !saved.contains("pdf_engine") && saved.contains("math: false"),
        "{saved}"
    );

    for mapping in ["options: { pdf_engine: onlyoffice }\n", &yaml] {
        let error = Mapping::from_yaml(mapping).unwrap_err().to_string();
        assert!(
            error.contains("cannot set options.pdf_engine to onlyoffice"),
            "{error}"
        );
    }
    let mut family = package.family.clone();
    family.variants.get_mut("fr").unwrap().options.pdf_engine = Some(PdfEngine::Onlyoffice);
    let mut written = package.clone();
    written.family = family;
    let error = written.yaml().unwrap_err().to_string();
    assert!(
        error.contains("variant fr of profile corp cannot set"),
        "{error}"
    );
}

/// A variant mapping keeps the unknown keys of its theme override, which then warn.
#[test]
fn smp_04_a_variant_mapping_keeps_the_unknown_keys_of_its_theme() {
    let Mapping::Variant(settings) =
        Mapping::from_yaml("theme: { footer: Internal, glow: on }\n").unwrap()
    else {
        panic!("one variant");
    };
    let package = FamilyPackage::from_bytes(&theme_zip(THEME_YAML)).unwrap();
    let mut family = package.family.clone();
    let en = family.variants.get_mut("en").unwrap();
    *en = settings.apply(en);
    let theme = en.theme.as_ref().unwrap();
    assert_eq!(theme.unknown["glow"], YamlValue::Bool(true));
    let warnings: Vec<_> = family
        .theme_warnings()
        .iter()
        .map(|w| w.text.clone())
        .collect();
    assert_eq!(
        warnings,
        [message::smp_04_unknown_key("acme-rapport", "glow")]
    );
    assert!(
        yaml_of(&family)
            .unwrap()
            .contains("      footer: Internal\n      glow: true\n")
    );
}

#[test]
fn smp_04_an_unknown_theme_setting_is_kept_with_a_warning() {
    let yaml = THEME_YAML
        .replace("  page: a4\n", "  page: a4\n  sidebar: { side: left }\n")
        .replace("pdf: default }", "pdf: default, ribbon: true }");
    let package = FamilyPackage::from_bytes(&theme_zip(&yaml)).unwrap();
    let warnings: Vec<_> = package.warnings.iter().map(|w| w.text.clone()).collect();
    assert_eq!(
        warnings,
        [
            message::smp_04_unknown_key("acme-rapport", "sidebar"),
            message::smp_04_unknown_key("acme-rapport", "ribbon"),
        ]
    );
    let theme = package.family.theme.as_ref().unwrap();
    assert_eq!(
        theme.unknown["sidebar"],
        YamlValue::Map(IndexMap::from([(
            "side".into(),
            YamlValue::Text("left".into())
        )]))
    );
    let saved = package.yaml().unwrap();
    assert!(
        saved.contains("    css: theme/custom.css\n  sidebar:\n    side: left\nvariants:\n"),
        "{saved}"
    );
    assert!(
        saved.contains("      pdf: default\n      ribbon: true\n"),
        "{saved}"
    );
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again.family, package.family);
}

/// Each record nested in the family theme keeps its unknown keys through a read, a save,
/// `theme_from_yaml` and an edit that drops them or the whole record, with an SMP-04 each.
#[test]
fn smp_04_the_nested_theme_records_keep_their_unknown_keys() {
    let yaml = THEME_YAML
        .replace("code: IBM Plex Mono }", "code: IBM Plex Mono, math: STIX }")
        .replace("depth: 2 }", "depth: 2, title: false }")
        .replace("fonts: embed }", "fonts: embed, future_html: 3 }")
        .replace(
            "css: theme/custom.css }",
            "css: theme/custom.css, js: theme/a.js }",
        );
    let package = FamilyPackage::from_bytes(&theme_zip(&yaml)).unwrap();
    let nested = ["fonts.math", "toc.title", "html.future_html", "custom.js"];
    let warnings: Vec<_> = package.warnings.iter().map(|w| w.text.clone()).collect();
    let expected: Vec<_> = nested
        .iter()
        .map(|key| message::smp_04_unknown_key("acme-rapport", key))
        .collect();
    assert_eq!(warnings, expected);
    let theme = package.family.theme.clone().unwrap();
    assert_eq!(theme.unknown_keys(), nested);
    assert_eq!(
        theme.html.as_ref().unwrap().unknown["future_html"],
        YamlValue::Integer(3)
    );
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again.family, package.family);
    let alone = theme_from_yaml(&theme_to_yaml(&theme).unwrap()).unwrap();
    assert_eq!(alone, theme);

    // A front end that reads the record as JSON drops the keys: the edit keeps them, and
    // a record it removed comes back with them only.
    let mut edited: Theme = serde_json::from_value(serde_json::to_value(&theme).unwrap()).unwrap();
    assert!(edited.unknown_keys().is_empty());
    edited.html = None;
    let kept = edited.over(Some(&theme));
    assert_eq!(kept.unknown_keys(), nested);
    assert_eq!(kept.html.unwrap().color_scheme, None);
    assert_eq!(kept.toc.unwrap().depth, theme.toc.unwrap().depth);
}

/// SMP-04: the list of nested theme records is every key of `Theme` that holds a record (one
/// an empty mapping can be read into), so a new record cannot lose its unknown keys.
#[test]
fn smp_04_the_nested_theme_records_are_every_record_of_the_theme() {
    let records: Vec<&str> = known_keys::<Theme>()
        .iter()
        .copied()
        .filter(|key| serde_json::from_value::<Theme>(serde_json::json!({ *key: {} })).is_ok())
        .collect();
    let listed: Vec<&str> = Theme::default()
        .records_unknown()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(listed, records);
}

#[test]
fn an_edit_keeps_the_theme_and_the_theme_counts_in_the_hash() {
    let package = FamilyPackage::from_bytes(&theme_zip(THEME_YAML)).unwrap();
    // A field label edited through a variant mapping, or through the variant itself.
    let Mapping::Variant(settings) =
        Mapping::from_yaml("fields: { title: { label: Name, target: \"text:TITLE\" } }\n").unwrap()
    else {
        panic!("one variant");
    };
    let mut edited = package.clone();
    let en = edited.family.variants.get_mut("en").unwrap();
    *en = settings.apply(en);
    assert_eq!(en.fields["title"].label.as_deref(), Some("Name"));
    let mut profile = edited.family.profile("en").unwrap();
    profile.fields["title"].label = Some("Intitulé".into());
    edited.family.set_profile("en", profile);
    let edited = FamilyPackage::from_bytes(&edited.to_bytes().unwrap()).unwrap();
    assert_eq!(edited.family.theme, package.family.theme);
    assert_eq!(
        edited.family.variants["en"].theme,
        package.family.variants["en"].theme
    );
    assert_ne!(edited.hash().unwrap(), package.hash().unwrap());

    // A variant mapping changes the override, or removes it with null.
    let settings = |yaml: &str| match Mapping::from_yaml(yaml).unwrap() {
        Mapping::Variant(settings) => settings,
        Mapping::Family(_) => panic!("{yaml} is one variant"),
    };
    let installed = &package.family.variants["en"];
    let footer =
        settings("theme: { footer: \"{organization} · Confidential\" }\n").apply(installed);
    let theme = footer.theme.as_ref().unwrap();
    assert_eq!(
        theme.footer.as_deref(),
        Some("{organization} · Confidential")
    );
    assert_eq!((theme.header.as_ref(), theme.pdf), (None, None));
    assert_eq!(settings("theme: ~\n").apply(installed).theme, None);
    assert_eq!(
        settings("typography: {}\n").apply(installed).theme,
        installed.theme
    );

    // The theme counts in the hash: previews of another theme are stale.
    let mut retinted = package.clone();
    retinted.family.theme.as_mut().unwrap().accent = Some("#000000".to_owned().try_into().unwrap());
    assert_ne!(retinted.hash().unwrap(), package.hash().unwrap());
    // So do the theme files: a new logo makes previews stale too.
    let mut relogoed = package.clone();
    relogoed
        .theme_files
        .insert("theme/logo.svg".into(), b"<svg/>".to_vec());
    assert_ne!(relogoed.hash().unwrap(), package.hash().unwrap());
}

// Not on Windows: the pinned hashes cover the bytes of the test zips, whose "made by"
// field the zip crate sets per OS.
#[cfg(not(windows))]
#[test]
fn a_profile_without_theme_files_keeps_the_hash_it_had_before_4_1() {
    // Pinned from Formwork 4.0.0, which hashed `profile.yaml` and the templates only.
    let package = family_package();
    assert!(package.theme_files.is_empty());
    assert_eq!(package.hash().unwrap(), FAMILY_HASH_4_0);
    // Its theme part without files (4.0 kept the keys as they were) hashes as in 4.0 too.
    let zip = zip_of(&[
        ("profile.yaml", THEME_YAML.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    let themed = FamilyPackage::from_bytes(&zip).unwrap();
    assert_eq!(themed.hash().unwrap(), THEME_HASH_4_0);
    // The files it names are missing: each gives a warning, and the profile still loads.
    let missing: Vec<_> = themed.warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(missing, ["SMP-16.missing"; 3]);
}

#[test]
fn the_word_hash_leaves_the_theme_part_out() {
    // Without a theme part it is the profile hash, as before 4.1.
    let plain = family_package();
    assert_eq!(plain.word_hash().unwrap(), plain.hash().unwrap());

    let themed = FamilyPackage::from_bytes(&theme_zip(THEME_YAML)).unwrap();
    let word = themed.word_hash().unwrap();
    // A theme edit, a language override, a new logo or a language with the theme only
    // change the profile hash, not the hash of what the Word pages draw.
    let mut edited = themed.clone();
    edited.family.theme.as_mut().unwrap().accent = Some("#7A1F3D".to_owned().try_into().unwrap());
    edited.family.variants["en"].theme = None;
    edited
        .theme_files
        .insert("theme/logo.svg".into(), b"<svg/>".to_vec());
    assert_ne!(edited.hash().unwrap(), themed.hash().unwrap());
    assert_eq!(edited.word_hash().unwrap(), word);
    let spanish = FamilyPackage::from_bytes(&theme_zip(&theme_only_yaml())).unwrap();
    assert_eq!(spanish.word_hash().unwrap(), word);

    // The Word part still counts.
    let mut retyped = themed.clone();
    retyped.family.variants["fr"].typography = Default::default();
    assert_ne!(retyped.word_hash().unwrap(), word);
    let mut retemplated = themed;
    retemplated
        .templates
        .insert("templates/en.docx".into(), docx_in("en-US"));
    assert_ne!(retemplated.word_hash().unwrap(), word);
}

#[test]
fn an_edited_variant_override_that_sets_nothing_removes_it() {
    let installed = VariantTheme {
        header: Some("{title}".into()),
        unknown: theme_from_yaml("watermark: draft\n").unwrap().unknown,
        ..VariantTheme::default()
    };
    // Its header cleared, the override keeps the key this Formwork does not know.
    let kept = VariantTheme::default()
        .over(Some(installed.clone()))
        .unwrap();
    assert_eq!(kept.header, None);
    assert!(kept.unknown.contains_key("watermark"));
    // Without unknown keys, it goes.
    let plain = VariantTheme {
        footer: Some("Acme".into()),
        ..VariantTheme::default()
    };
    assert_eq!(VariantTheme::default().over(Some(plain)), None);
    let settings = VariantSettings {
        theme: Some(Some(VariantTheme::default())),
        ..VariantSettings::default()
    };
    let mut variant = family_package().family.variants["fr"].clone();
    variant.theme = Some(VariantTheme {
        footer: Some("Acme".into()),
        ..VariantTheme::default()
    });
    assert_eq!(settings.apply(&variant).theme, None);
}

#[test]
fn an_edited_theme_keeps_the_installed_keys_this_formwork_does_not_know() {
    let installed = theme_from_yaml("base: report\nwatermark: draft\n").unwrap();
    let edited = Theme {
        accent: Some("#5E3A8C".to_owned().try_into().unwrap()),
        ..Theme::default()
    }
    .over(Some(&installed));
    assert_eq!(edited.base, None);
    assert!(edited.unknown.contains_key("watermark"));
}
