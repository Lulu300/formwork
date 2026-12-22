//! Tests of loading, saving and resolving a profile family, and what its test files share.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Seek, Write};

use serde::de::IgnoredAny;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::package::DEFAULT_PROFILE;
use super::previews::preview_image;
use super::read::read_entry;
use super::yaml::{Unknown, known_keys, yaml_of};
use super::*;
use crate::archive::MAX_DOCX_PART_BYTES;
use crate::layout::{PageNumberFormat, PageNumbers, TableWidth};
use crate::profile::tests::{SPEC_YAML, fake_docx, spec_profile, zip_of};
use crate::profile::{BodyStart, Join};
use crate::theme::{PageSize, ThemePdf};

mod layout;
mod previews;
mod read;
mod theme;
mod unknown;

/// A format 2 family with a French and an English variant, labels included.
const FAMILY_YAML: &str = r#"
format_version: 2
id: corp
name: Corporate document
organization: ACME
kind: Report
output_name: "{title}-V{version}"
default_lang: fr
variants:
  fr:
    template: templates/fr.docx
    body: { start: after-toc }
    fields:
      title: { label: Titre, target: "text:TITRE", required: true }
      version: { target: "text:x.yz", format: "x.yz" }
  en:
    template: templates/en.docx
    body: { start: marker }
    fields:
      title: { label: Title, target: "text:TITLE", required: true }
"#;

/// A template whose default proofing language is `lang`.
fn docx_in(lang: &str) -> Vec<u8> {
    let styles = format!(
        r#"<w:styles><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:eastAsia="zh-CN" w:val="{lang}" w:bidi="ar-SA"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
    );
    zip_of(&[
        ("word/document.xml", b"<w:document/>"),
        ("word/styles.xml", styles.as_bytes()),
    ])
}

fn family_package() -> FamilyPackage {
    let zip = zip_of(&[
        ("profile.yaml", FAMILY_YAML.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    FamilyPackage::from_bytes(&zip).unwrap()
}

/// A package as Formwork 2.0.0 wrote it: the format 1 `profile.yaml` and `template.docx`.
fn format_1_zip(template: &[u8]) -> Vec<u8> {
    zip_of(&[
        ("profile.yaml", SPEC_YAML.as_bytes()),
        ("template.docx", template),
    ])
}

#[test]
fn format_1_loads_as_one_variant_in_the_template_language() {
    let package = FamilyPackage::from_bytes(&format_1_zip(&docx_in("fr-FR"))).unwrap();
    let family = &package.family;
    assert_eq!(
        (family.id.as_str(), family.name.as_str()),
        ("corp-fr", "Corporate document (FR)")
    );
    assert_eq!(family.default_lang, "fr");
    assert_eq!(family.variants.keys().collect::<Vec<_>>(), ["fr"]);
    assert_eq!(family.output_name.as_deref(), Some("{title}-FR-V{version}"));
    assert_eq!(
        (family.organization.as_ref(), family.kind.as_ref()),
        (None, None)
    );
    // The variant is the whole format 1 profile.
    assert_eq!(family.default_profile().unwrap(), spec_profile());
    assert_eq!(package.templates["template.docx"], docx_in("fr-FR"));
}

#[test]
fn format_1_without_a_template_language_is_undetermined() {
    let package = FamilyPackage::from_bytes(&format_1_zip(&fake_docx())).unwrap();
    assert_eq!(package.family.default_lang, UNDETERMINED);
    assert_eq!(
        package.family.variants.keys().collect::<Vec<_>>(),
        [UNDETERMINED]
    );
}

#[test]
fn format_2_parses_and_round_trips() {
    let package = family_package();
    let family = &package.family;
    assert_eq!(family.organization.as_deref(), Some("ACME"));
    assert_eq!(family.kind.as_deref(), Some("Report"));
    assert_eq!(family.variants.keys().collect::<Vec<_>>(), ["fr", "en"]);
    assert_eq!(
        family.variants["fr"].fields["title"].label.as_deref(),
        Some("Titre")
    );
    assert_eq!(
        family.variants["en"].body.as_ref().unwrap().start,
        BodyStart::Marker
    );

    let bytes = package.to_bytes().unwrap();
    let again = FamilyPackage::from_bytes(&bytes).unwrap();
    assert_eq!(again, package);
    let mut archive = ZipArchive::new(Cursor::new(&bytes[..])).unwrap();
    let yaml = String::from_utf8(read_entry(&mut archive, PROFILE_YAML).unwrap()).unwrap();
    assert!(yaml.starts_with("format_version: 2\n"), "{yaml}");
}

#[test]
fn saving_format_1_writes_format_2() {
    let package = FamilyPackage::from_bytes(&format_1_zip(&docx_in("de-DE"))).unwrap();
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again, package);
    assert_eq!(again.family.default_lang, "de");
}

#[test]
fn package_errors() {
    let no_variant = FAMILY_YAML.replace("default_lang: fr", "default_lang: de");
    let fr = docx_in("fr");
    let cases: Vec<Vec<u8>> = vec![
        zip_of(&[("template.docx", &fake_docx())]),
        zip_of(&[("profile.yaml", SPEC_YAML.as_bytes())]),
        zip_of(&[
            ("profile.yaml", SPEC_YAML.as_bytes()),
            ("template.docx", b"not a zip"),
        ]),
        zip_of(&[("profile.yaml", b"id: [")]),
        zip_of(&[
            ("profile.yaml", FAMILY_YAML.as_bytes()),
            ("templates/fr.docx", &fr),
        ]),
        zip_of(&[
            ("profile.yaml", no_variant.as_bytes()),
            ("templates/fr.docx", &fr),
            ("templates/en.docx", &fr),
        ]),
        b"not a zip".to_vec(),
    ];
    for bytes in cases {
        assert!(matches!(
            FamilyPackage::from_bytes(&bytes),
            Err(Error::Profile(_))
        ));
    }
}

#[test]
fn resolve_picks_the_variant_by_primary_subtag_else_the_default() {
    let package = family_package();
    let english = package.resolve(Some("en-US")).unwrap();
    assert!(english.warnings.is_empty());
    assert_eq!(english.value.lang, "en");
    assert_eq!(english.value.profile.id, "corp");
    assert_eq!(
        english.value.profile.template.as_deref(),
        Some("templates/en.docx")
    );
    assert_eq!(
        english.value.profile.output_name.as_deref(),
        Some("{title}-V{version}")
    );
    assert_eq!(english.value.template, Some(docx_in("en-GB")));
    assert_eq!(english.value.hash, package.hash().unwrap());

    let default = package.resolve(None).unwrap();
    assert!(default.warnings.is_empty());
    assert_eq!(default.value.lang, "fr");
    assert_eq!(default.value.profile.body.start, BodyStart::AfterToc);
}

#[test]
fn prf_03_a_missing_language_falls_back_to_the_default_with_a_warning() {
    let resolved = family_package().resolve(Some("de-CH")).unwrap();
    assert_eq!(resolved.value.lang, "fr");
    assert_eq!(resolved.warnings.len(), 1);
    assert_eq!(resolved.warnings[0].id, "PRF-03");
    assert_eq!(
        resolved.warnings[0].message,
        "profile corp has no de-CH variant; its fr variant is used"
    );
}

#[test]
fn set_profile_stores_an_edited_variant_and_the_family_name() {
    let mut family = family_package().family;
    let mut edited = family.profile("en").unwrap();
    edited.name = "Renamed".into();
    edited.fields.shift_remove("title");
    family.set_profile("en", edited.clone());
    assert_eq!(family.name, "Renamed");
    assert_eq!(family.profile("en").unwrap(), edited);
    assert!(family.variants["fr"].fields.contains_key("title"));
}

#[test]
fn hash_covers_profile_yaml_and_templates_only() {
    let package = family_package();
    let hash = package.hash().unwrap();
    assert_eq!(hash.len(), 64);

    // An unrelated entry (a later preview image) does not change it.
    let with_preview = zip_of(&[
        ("profile.yaml", FAMILY_YAML.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
        ("previews/fr/1.png", b"\x89PNG"),
    ]);
    assert_eq!(
        FamilyPackage::from_bytes(&with_preview)
            .unwrap()
            .hash()
            .unwrap(),
        hash
    );

    let mut renamed = package.clone();
    renamed.family.name = "Other".into();
    assert_ne!(renamed.hash().unwrap(), hash);
    let mut retemplated = package.clone();
    retemplated
        .templates
        .insert("templates/en.docx".into(), docx_in("en-US"));
    assert_ne!(retemplated.hash().unwrap(), hash);
}

#[test]
fn an_unchanged_format_1_package_keeps_its_hash_once_saved_in_format_2() {
    let package = FamilyPackage::from_bytes(&format_1_zip(&docx_in("fr-FR"))).unwrap();
    let saved = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(saved.hash().unwrap(), package.hash().unwrap());
}

#[test]
fn template_language_is_the_default_run_language() {
    assert_eq!(template_lang(&docx_in("fr-FR")), "fr");
    assert_eq!(template_lang(&docx_in("EN")), "en");
    assert_eq!(template_lang(&fake_docx()), UNDETERMINED);
    assert_eq!(template_lang(b"not a zip"), UNDETERMINED);
    // A language set on a style other than Normal does not count.
    let styled = zip_of(&[(
        "word/styles.xml",
        br#"<w:styles><w:docDefaults/><w:style w:type="paragraph" w:styleId="Heading1"><w:rPr><w:lang w:val="de-DE"/></w:rPr></w:style></w:styles>"#,
    )]);
    assert_eq!(template_lang(&styled), UNDETERMINED);
}

/// `zip` with its entry `name` declaring `size` bytes unpacked, as a crafted file may.
fn declaring(mut zip: Vec<u8>, name: &str, size: u32) -> Vec<u8> {
    // The size field and the name of a local file header, then of a central directory one.
    for (signature, size_at, name_at) in [(b"PK\x03\x04", 22, 30), (b"PK\x01\x02", 24, 46)] {
        let header = (0..zip.len())
            .find(|&i| {
                zip[i..].starts_with(signature) && zip[i + name_at..].starts_with(name.as_bytes())
            })
            .expect("the entry has both headers");
        zip[header + size_at..][..4].copy_from_slice(&size.to_le_bytes());
    }
    zip
}

#[test]
fn a_styles_part_past_the_cap_has_no_language() {
    let size = u32::try_from(MAX_DOCX_PART_BYTES + 1).unwrap();
    let docx = declaring(docx_in("fr-FR"), "word/styles.xml", size);
    assert_eq!(template_lang(&docx), UNDETERMINED);
}

#[test]
fn template_language_of_the_normal_style_comes_before_the_defaults() {
    // D1: English proofing in the defaults, French on Normal, as many company templates.
    let normal = |lang: &str| {
        format!(
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr>{lang}</w:rPr></w:style>"#
        )
    };
    let styles = |normal: &str| {
        format!(
            r#"<w:styles><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="en-US"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:rPr><w:lang w:val="de-DE"/></w:rPr></w:style>{normal}</w:styles>"#
        )
    };
    let docx = |xml: String| zip_of(&[("word/styles.xml", xml.as_bytes())]);
    let french = docx(styles(&normal(
        r#"<w:lang w:val="fr-FR" w:eastAsia="zh-CN"/>"#,
    )));
    assert_eq!(template_lang(&french), "fr");
    // Normal without a language: the defaults decide.
    assert_eq!(template_lang(&docx(styles(&normal("")))), "en");
}

#[test]
fn primary_subtags_are_lower_case_letters() {
    assert_eq!(primary_subtag("fr-FR"), "fr");
    assert_eq!(primary_subtag("pt_BR"), "pt");
    assert_eq!(primary_subtag("DE"), "de");
    assert_eq!(primary_subtag("x-none"), UNDETERMINED);
    assert_eq!(primary_subtag(""), UNDETERMINED);
}

#[test]
fn the_built_in_default_is_format_2_in_english() {
    let built_in = built_in_default().unwrap();
    assert_eq!(built_in.family.id, "default");
    assert_eq!(built_in.family.default_lang, "en");
    assert_eq!(built_in.family.variants.len(), 1);
    assert_eq!(template_lang(&built_in.templates["template.docx"]), "en");
}

#[test]
fn the_built_in_default_carries_its_shipped_previews() {
    let built_in = built_in_default().unwrap();
    assert!(built_in.warnings.is_empty(), "{:?}", built_in.warnings);
    let previews = &built_in.previews["en"];
    assert!(!previews.images.is_empty());
    assert_eq!(
        previews.images.len(),
        previews.record.pages.min(PREVIEW_PAGES)
    );
    assert!(previews.record.hash.is_some());
    assert!(["word", "libreoffice"].contains(&previews.record.engine.as_str()));
}

#[test]
fn an_edited_mapping_is_a_family_or_the_settings_of_one_variant() {
    let Mapping::Family(family) = Mapping::from_yaml(FAMILY_YAML).unwrap() else {
        panic!("format 2 is a family");
    };
    assert_eq!(family.default_lang, "fr");
    // `profile show` prints a family without `format_version`.
    let shown = serde_saphyr::to_string(&family).unwrap();
    assert_eq!(
        Mapping::from_yaml(&shown).unwrap(),
        Mapping::Family(family.clone())
    );
    // The settings of one variant: format 1 keys, whose family keys are ignored (D2). The
    // installed variant keeps its template and the typography the file leaves out.
    let Mapping::Variant(settings) = Mapping::from_yaml(SPEC_YAML).unwrap() else {
        panic!("format 1 keys are one variant");
    };
    let installed = &family.variants["en"];
    let expected = ProfileFamily::single(spec_profile(), "fr".into()).variants["fr"].clone();
    assert_eq!(
        settings.apply(installed),
        Variant {
            template: installed.template.clone(),
            typography: installed.typography.clone(),
            ..expected
        }
    );
    // Without `id`, `name` or `template`.
    let Mapping::Variant(settings) = Mapping::from_yaml("body: {start: marker}\n").unwrap() else {
        panic!("settings alone are one variant");
    };
    assert_eq!(settings.body.unwrap().start, BodyStart::Marker);
    let themed = FAMILY_YAML.replace("format_version: 2", "format_version: 3");
    assert!(matches!(
        Mapping::from_yaml(&themed),
        Ok(Mapping::Family(_))
    ));
    let newer = FAMILY_YAML.replace("format_version: 2", "format_version: 4");
    assert!(matches!(
        Mapping::from_yaml(&newer),
        Err(Error::Unsupported(text)) if text == message::unsupported_newer_format(4, 3)
    ));
}

/// A small change, such as the typography alone, keeps the other parts of the installed
/// variant; `version_table: null` removes the table; a file that sets nothing is an error.
#[test]
fn variant_settings_keep_the_parts_they_leave_out() {
    let Mapping::Family(family) = Mapping::from_yaml(FAMILY_YAML).unwrap() else {
        panic!("format 2 is a family");
    };
    let mut installed = family.variants["fr"].clone();
    installed.version_table = spec_profile().version_table;
    let settings = |yaml: &str| match Mapping::from_yaml(yaml).unwrap() {
        Mapping::Variant(settings) => settings,
        Mapping::Family(_) => panic!("{yaml} is one variant"),
    };

    let saved = settings("typography:\n  ellipsis: false\n").apply(&installed);
    assert_eq!(saved.typography.ellipsis, Some(false));
    assert_eq!(
        saved,
        Variant {
            typography: saved.typography.clone(),
            ..installed.clone()
        }
    );
    let saved = settings("version_table: null\n").apply(&installed);
    assert_eq!(saved.version_table, None);
    assert_eq!(saved.fields, installed.fields);
    // Only `version_table` takes null as "remove": another part left empty stays.
    let saved = settings("fields:\ntypography: ~\nbody: {start: marker}\n").apply(&installed);
    assert_eq!(saved.fields, installed.fields);
    assert_eq!(saved.typography, installed.typography);
    // An empty map is a value: no fields.
    let saved = settings("fields: {}\n").apply(&installed);
    assert!(saved.fields.is_empty());
    for nothing in ["{}", "id: corp\nname: Corp\n"] {
        let Err(Error::Profile(message)) = Mapping::from_yaml(nothing) else {
            panic!("{nothing} sets nothing");
        };
        // The message names every setting, the last ones added included.
        assert!(
            message.contains(
                "page_numbers, align_proofing, theme, option_aliases, linked_properties)"
            ),
            "{message}"
        );
    }
}

#[test]
fn a_family_saved_before_3_0_0_has_no_modified_and_keeps_it_unset() {
    let package = FamilyPackage::from_bytes(&zip_of(&[
        ("profile.yaml", FAMILY_YAML.as_bytes()),
        ("templates/fr.docx", &fake_docx()),
        ("templates/en.docx", &fake_docx()),
    ]))
    .unwrap();
    assert_eq!(package.family.modified, None);
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again, package);
}

/// [`FAMILY_YAML`] whose English variant names the French options of its access level.
const ALIASES_YAML: &str = r#"format_version: 2
id: corp
name: Corporate document
default_lang: fr
variants:
  fr:
    template: templates/fr.docx
    body:
      start: marker
    fields:
      access:
        target: choice:Accessibilité
        options:
        - Libre
        - Limitée
    styles: {}
    options: {}
  en:
    template: templates/en.docx
    body:
      start: marker
    fields:
      access:
        target: choice:Access level
        options:
        - Public
        - Restricted
    styles: {}
    options: {}
    option_aliases:
      access:
        Libre: Public
        Limitée: Restricted
"#;

fn aliases_package() -> FamilyPackage {
    FamilyPackage::from_bytes(&zip_of(&[
        ("profile.yaml", ALIASES_YAML.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
    ]))
    .unwrap()
}

/// The option aliases read, write back as they were and reach the profile (TPL-22).
#[test]
fn tpl_22_option_aliases_round_trip() {
    let package = aliases_package();
    let en = &package.family.variants["en"];
    assert_eq!(en.option_aliases["access"]["Limitée"], "Restricted");
    assert!(en.unknown.is_empty());
    assert!(package.family.variants["fr"].option_aliases.is_empty());
    assert_eq!(package.yaml().unwrap(), ALIASES_YAML);
    let resolved = package.resolve(Some("en")).unwrap().value;
    assert_eq!(resolved.profile.option_aliases, en.option_aliases);
    // A variant mapping without them keeps them; one with them replaces them.
    let settings = |yaml: &str| match Mapping::from_yaml(yaml).unwrap() {
        Mapping::Variant(settings) => settings,
        Mapping::Family(_) => panic!("{yaml} is one variant"),
    };
    let kept = settings("body: {start: marker}\n").apply(en);
    assert_eq!(kept.option_aliases, en.option_aliases);
    let replaced = settings("option_aliases: {access: {Libre: Public}}\n").apply(en);
    assert_eq!(replaced.option_aliases["access"].len(), 1);
    // Without aliases a variant is written as before.
    assert!(!family_package().yaml().unwrap().contains("option_aliases"));
}

/// Formwork 4.0.2 does not know `option_aliases`: it reads the profile, converts without
/// the aliases and keeps them as a variant key it does not know (PRF-06).
#[test]
fn tpl_22_a_profile_with_option_aliases_reads_in_formwork_4_0_2() {
    /// `Variant` as Formwork 4.0.2 declares it.
    #[derive(Debug, PartialEq, Deserialize)]
    struct Variant402 {
        template: String,
        body: Body,
        #[serde(default)]
        fields: IndexMap<String, Field>,
        #[serde(default)]
        version_table: Option<VersionTable>,
        #[serde(default)]
        styles: BTreeMap<StyleRole, String>,
        #[serde(default)]
        options: Options,
        #[serde(default)]
        typography: Typography,
        #[serde(default)]
        layout: Layout,
    }
    /// The variants of a family and their unknown keys, as Formwork 4.0.2 reads them.
    #[derive(Deserialize)]
    struct Family402 {
        variants: IndexMap<String, Variant402>,
    }
    #[derive(Deserialize)]
    struct Unknowns402 {
        variants: IndexMap<String, Unknown<Variant402>>,
    }
    let old: Family402 = serde_saphyr::from_str(ALIASES_YAML).unwrap();
    let new = &aliases_package().family.variants["en"];
    let en = &old.variants["en"];
    assert_eq!(
        (Some(&en.template), &en.fields),
        (new.template.as_ref(), &new.fields)
    );
    let unknown = serde_saphyr::from_str::<Unknowns402>(ALIASES_YAML).unwrap();
    let kept = &unknown.variants["en"].keys;
    assert_eq!(kept.keys().collect::<Vec<_>>(), ["option_aliases"]);
    let YamlValue::Map(fields) = &kept["option_aliases"] else {
        panic!("{kept:?}");
    };
    assert_eq!(
        fields["access"],
        YamlValue::Map(IndexMap::from([
            ("Libre".into(), YamlValue::Text("Public".into())),
            ("Limitée".into(), YamlValue::Text("Restricted".into())),
        ]))
    );
}

/// The French Acme variant of [`family_package`] keeping `original` at `path`.
fn with_original(path: &str, data: &[u8]) -> Vec<u8> {
    let mut package = family_package();
    package.family.variants["fr"].original = Some(path.to_owned());
    package.unknown_files.insert(path.to_owned(), data.to_vec());
    package.to_bytes().unwrap()
}

#[test]
fn an_original_goes_through_a_save_with_its_variant() {
    let bytes = with_original("originals/fr.docx", b"as given");
    let package = FamilyPackage::from_bytes(&bytes).unwrap();
    assert_eq!(
        package.family.variants["fr"].original.as_deref(),
        Some("originals/fr.docx")
    );
    assert_eq!(package.unknown_files["originals/fr.docx"], b"as given");
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    assert_eq!(package.to_bytes().unwrap(), bytes);
    assert_eq!(original_path("fr", "templates/x.DOTX"), "originals/fr.dotx");
}

#[test]
fn an_original_no_variant_names_is_not_written() {
    let mut package = family_package();
    package
        .unknown_files
        .insert("originals/de.docx".into(), b"x".to_vec());
    package
        .unknown_files
        .insert("other/kept.bin".into(), b"y".to_vec());
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(
        again.unknown_files.keys().collect::<Vec<_>>(),
        ["other/kept.bin"]
    );
}

#[test]
fn prf_11_a_lost_or_foreign_original_is_taken_off_its_variant() {
    // Formwork 4.0 copies a variant with its unknown keys: `en` names the French original.
    let mut package = family_package();
    package.family.variants["fr"].original = Some("originals/fr.docx".into());
    package.family.variants["en"].original = Some("originals/fr.docx".into());
    package
        .unknown_files
        .insert("originals/fr.docx".into(), b"as given".to_vec());
    let loaded = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert!(loaded.family.variants["fr"].original.is_some());
    assert_eq!(loaded.family.variants["en"].original, None);
    assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
    assert_eq!(loaded.warnings[0].id, "PRF-11");

    // The file went missing (left out past 64 MB by Formwork 4.0).
    let mut missing = family_package();
    missing.family.variants["fr"].original = Some("originals/fr.docx".into());
    let loaded = FamilyPackage::from_bytes(&missing.to_bytes().unwrap()).unwrap();
    assert_eq!(loaded.family.variants["fr"].original, None);
    assert_eq!(loaded.warnings[0].id, "PRF-11");
}

#[test]
fn prf_10_the_files_kept_warn_past_80_percent_of_the_bound() {
    let mut package = family_package();
    assert!(package.size_warning().is_none());
    package
        .unknown_files
        .insert("originals/fr.docx".into(), zeros(40));
    assert!(package.size_warning().is_none());
    package.theme_files.insert("theme/a.bin".into(), zeros(12));
    let warning = package.size_warning().expect("52 MB of 64");
    assert_eq!(warning.text, message::prf_10_near_limit("corp", 52, 64));
}

/// [`FAMILY_YAML`] with fields that hold several values, one with a list for a text place.
const MULTIPLE_YAML: &str = r#"format_version: 2
id: corp
name: Corporate document
default_lang: fr
variants:
  fr:
    template: templates/fr.docx
    body:
      start: marker
    fields:
      related:
        target: text:Documents associés
        multiple: true
      scope:
        target: cc:scope
        options:
        - Paris
        - Lyon
        multiple: true
        join: comma
    styles: {}
    options: {}
"#;

/// `multiple`, `join` and `options` on any target read and write back as they were, and a
/// field without them is written as before (TPL-41).
#[test]
fn tpl_41_several_values_round_trip_and_are_written_only_when_set() {
    let package = FamilyPackage::from_bytes(&zip_of(&[
        ("profile.yaml", MULTIPLE_YAML.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
    ]))
    .unwrap();
    assert_eq!(package.yaml().unwrap(), MULTIPLE_YAML);
    let profile = package.resolve(None).unwrap().value.profile;
    let (related, scope) = (&profile.fields["related"], &profile.fields["scope"]);
    assert!(related.multiple && related.join.is_none());
    assert_eq!(related.separator(), "\n");
    assert_eq!((scope.join, scope.separator()), (Some(Join::Comma), ", "));
    assert_eq!(scope.options, ["Paris", "Lyon"]);
    let yaml = family_package().yaml().unwrap();
    assert!(
        !yaml.contains("multiple") && !yaml.contains("join"),
        "{yaml}"
    );
}

/// Previews of `pages` pages with fake PNG images, as `engine` made them.
fn previews(pages: usize, engine: &str) -> Previews {
    Previews {
        record: PreviewRecord {
            pages,
            engine: engine.into(),
            date: "2026-11-16T10:00:00".into(),
            hash: None,
        },
        images: (1..=pages.min(PREVIEW_PAGES)).map(png).collect(),
    }
}

/// A fake PNG file: the signature, then `n`.
fn png(n: usize) -> Vec<u8> {
    [PNG_SIGNATURE, n.to_string().as_bytes()].concat()
}

/// Package entries: name and bytes.
type Entries = Vec<(String, Vec<u8>)>;

/// The record of previews of `pages` pages.
fn record(pages: usize) -> Vec<u8> {
    format!("pages: {pages}\nengine: word\ndate: today\n").into_bytes()
}

/// [`FAMILY_YAML`] with its templates, `en` previews of one page, and `extra` entries.
fn package_with(extra: Entries) -> FamilyPackage {
    let mut entries: Entries = vec![
        ("profile.yaml".into(), FAMILY_YAML.as_bytes().to_vec()),
        ("templates/fr.docx".into(), docx_in("fr-FR")),
        ("templates/en.docx".into(), docx_in("en-GB")),
        ("previews/en/previews.yaml".into(), record(1)),
        ("previews/en/1.png".into(), png(1)),
    ];
    entries.extend(extra);
    let borrowed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.as_slice()))
        .collect();
    FamilyPackage::from_bytes(&zip_of(&borrowed)).unwrap()
}

/// A profile of model B (WP-56 §1): a `theme` record for the family, a `theme` override
/// in the `en` variant, every language with a Word template, so format 2. Acme is made up.
const THEME_YAML: &str = r##"
format_version: 2
id: acme-rapport
name: Rapport Acme
organization: Acme
kind: Rapport
output_name: "{title}-V{version}"
default_lang: fr
theme:
  base: report
  accent: "#5E3A8C"
  fonts: { text: Source Serif 4, headings: Inter, code: IBM Plex Mono }
  logo: theme/logo.svg
  cover: true
  toc: { show: auto, depth: 2 }
  numbering: true
  header: "{title}"
  footer: "{organization} · Diffusion interne"
  page: a4
  html: { color_scheme: auto, fonts: embed }
  custom: { typst: theme/custom.typ, css: theme/custom.css }
variants:
  fr:
    template: templates/fr.docx
    body: { start: after-toc }
    fields: { title: { label: Titre, target: "text:TITRE", required: true } }
    typography: { em_dash: parentheses }
    layout: { tables: { width: content } }
  en:
    template: templates/en.docx
    body: { start: marker }
    fields: { title: { label: Title, target: "text:TITLE", required: true } }
    theme: { header: "{title} · {status}", footer: "{organization} · Internal", pdf: default }
"##;

/// [`THEME_YAML`] with a Spanish language that has the theme only, so format 3.
fn theme_only_yaml() -> String {
    THEME_YAML.replace("format_version: 2", "format_version: 3")
        + "  es:\n    fields: { title: { label: Título, required: true } }\n"
}

/// The theme logo of [`theme_zip`].
const LOGO: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";

/// A package of `yaml` with its templates, `en` previews and the theme files.
fn theme_zip(yaml: &str) -> Vec<u8> {
    zip_of(&[
        ("profile.yaml", yaml.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
        ("previews/en/previews.yaml", &record(1)),
        ("previews/en/1.png", &png(1)),
        ("theme/", b""),
        ("theme/logo.svg", LOGO),
        ("theme/custom.typ", b"#let accent = rgb(\"#5E3A8C\")"),
        ("theme/custom.css", b"h1 { letter-spacing: 0.02em; }"),
    ])
}

/// `megabytes` MB of zeros: a small entry once deflated, a large one unpacked.
fn zeros(megabytes: u64) -> Vec<u8> {
    vec![0; (megabytes * MEGABYTE) as usize]
}
