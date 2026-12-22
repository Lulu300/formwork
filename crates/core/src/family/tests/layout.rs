//! Tests of the layout rules and the variant keys added after format 2.

use super::*;

/// A family whose French variant sets every layout rule (SPEC §6.1), as Formwork writes it.
const LAYOUT_YAML: &str = include_str!("../fixtures/layout-profile.yaml");

fn layout_package() -> FamilyPackage {
    FamilyPackage::from_bytes(&zip_of(&[
        ("profile.yaml", LAYOUT_YAML.as_bytes()),
        ("templates/fr.docx", &docx_in("fr-FR")),
        ("templates/en.docx", &docx_in("en-GB")),
    ]))
    .unwrap()
}

#[test]
fn the_layout_reads_writes_and_reaches_the_profile() {
    let package = layout_package();
    let layout = &package.family.variants["fr"].layout;
    assert_eq!(layout.tables.width, Some(TableWidth::Page));
    assert_eq!(layout.toc_levels.map(u8::from), Some(4));
    assert!(package.family.variants["en"].layout.is_unset());
    assert_eq!(package.yaml().unwrap(), LAYOUT_YAML);

    // The engine converts with the variant's layout.
    let resolved = package.resolve(Some("fr")).unwrap().value;
    assert_eq!(&resolved.profile.layout, layout);
    let mut family = package.family.clone();
    let mut edited = family.profile("en").unwrap();
    edited.layout = layout.clone();
    family.set_profile("en", edited);
    assert_eq!(&family.variants["en"].layout, layout);
}

/// `align_proofing` (TPL-14) is a variant key, written only when set: a profile without it
/// is written byte for byte as before (PRF-06).
#[test]
fn tpl_14_align_proofing_is_a_variant_key_written_only_when_set() {
    let package = layout_package();
    assert!(!package.family.variants["fr"].align_proofing);
    assert_eq!(package.yaml().unwrap(), LAYOUT_YAML);

    let mut aligned = package.clone();
    aligned.family.variants["fr"].align_proofing = true;
    let yaml = aligned.yaml().unwrap();
    assert_eq!(yaml.matches("align_proofing: true").count(), 1, "{yaml}");
    let again = FamilyPackage::from_bytes(&aligned.to_bytes().unwrap()).unwrap();
    assert_eq!(again, aligned);
    assert!(
        again
            .resolve(Some("fr"))
            .unwrap()
            .value
            .profile
            .align_proofing
    );

    // A variant mapping sets it; one that leaves it out keeps it.
    let settings = |yaml: &str| match Mapping::from_yaml(yaml).unwrap() {
        Mapping::Variant(settings) => settings,
        Mapping::Family(_) => panic!("{yaml} is one variant"),
    };
    let fr = &package.family.variants["fr"];
    let on = settings("align_proofing: true\n").apply(fr);
    assert!(on.align_proofing);
    assert!(
        settings("body: {start: marker}\n")
            .apply(&on)
            .align_proofing
    );
    assert!(
        !settings("align_proofing: false\n")
            .apply(&on)
            .align_proofing
    );
}

/// `linked_properties` (TPL-40) is a variant key, written only when set, so that Formwork
/// 4.9 keeps it as a key it does not know and converts without the links (PRF-06).
#[test]
fn tpl_40_linked_properties_is_a_variant_key_written_only_when_set() {
    let package = layout_package();
    assert_eq!(package.yaml().unwrap(), LAYOUT_YAML);
    let mut linked = package.clone();
    linked.family.variants["fr"].linked_properties = vec!["Title".into(), "Company".into()];
    let yaml = linked.yaml().unwrap();
    assert!(
        yaml.contains("linked_properties:\n    - Title\n    - Company\n"),
        "{yaml}"
    );
    let again = FamilyPackage::from_bytes(&linked.to_bytes().unwrap()).unwrap();
    assert_eq!(again, linked);
    let profile = again.resolve(Some("fr")).unwrap().value.profile;
    assert_eq!(profile.linked_properties, ["Title", "Company"]);
    // A variant mapping sets them; one that leaves them out keeps them.
    let Mapping::Variant(settings) = Mapping::from_yaml("body: {start: marker}\n").unwrap() else {
        panic!("one variant");
    };
    let kept = settings.apply(&linked.family.variants["fr"]);
    assert_eq!(kept.linked_properties, ["Title", "Company"]);
}

/// Formwork 3.0.x has no `layout` and reads a variant without `deny_unknown_fields`, so it
/// reads a profile with `layout:` and converts without the rules (V4-D5).
#[test]
fn a_profile_with_a_layout_reads_in_formwork_3_0() {
    /// `Variant` as Formwork 3.0.x declares it.
    #[derive(Debug, PartialEq, Deserialize)]
    struct Variant30 {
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
    }
    /// The variants of a family, as Formwork 3.0.x reads them.
    #[derive(Deserialize)]
    struct Family30 {
        variants: IndexMap<String, Variant30>,
    }
    let old: Family30 = serde_saphyr::from_str(LAYOUT_YAML).unwrap();
    let new = &layout_package().family.variants["fr"];
    let fr = &old.variants["fr"];
    assert_eq!(
        (
            Some(&fr.template),
            Some(&fr.body),
            &fr.fields,
            &fr.typography
        ),
        (
            new.template.as_ref(),
            new.body.as_ref(),
            &new.fields,
            &new.typography
        )
    );
}

/// `page_numbers` is a variant key of its own, not a key of `layout:`, so Formwork 4.0,
/// which keeps the variant keys it does not know (PRF-06), keeps it through a save.
#[test]
fn page_numbers_stay_through_a_formwork_4_0_save() {
    /// The keys of a variant Formwork 4.0 reads; it keeps the others as they are.
    #[derive(Deserialize)]
    struct Variant40 {
        #[serde(rename = "template")]
        _template: Option<IgnoredAny>,
        #[serde(rename = "body")]
        _body: Option<IgnoredAny>,
        #[serde(rename = "fields")]
        _fields: Option<IgnoredAny>,
        #[serde(rename = "version_table")]
        _version_table: Option<IgnoredAny>,
        #[serde(rename = "styles")]
        _styles: Option<IgnoredAny>,
        #[serde(rename = "options")]
        _options: Option<IgnoredAny>,
        #[serde(rename = "typography")]
        _typography: Option<IgnoredAny>,
        #[serde(rename = "layout")]
        _layout: Option<IgnoredAny>,
    }
    /// The variants of a family, as Formwork 4.0 reads their unknown keys.
    #[derive(Deserialize)]
    struct Family40 {
        variants: IndexMap<String, Unknown<Variant40>>,
    }
    let yaml = LAYOUT_YAML.replace(
        "      toc_levels: 4\n",
        "      toc_levels: 4\n    page_numbers:\n      enabled: true\n      format: of_total\n",
    );
    let bytes = |yaml: &str| {
        zip_of(&[
            ("profile.yaml", yaml.as_bytes()),
            ("templates/fr.docx", &docx_in("fr-FR")),
            ("templates/en.docx", &docx_in("en-GB")),
        ])
    };
    let package = FamilyPackage::from_bytes(&bytes(&yaml)).unwrap();
    let numbers = package.family.variants["fr"].page_numbers.clone();
    assert_eq!(numbers.format, Some(PageNumberFormat::OfTotal));
    assert_eq!(package.yaml().unwrap(), yaml);
    // The layout rules of the variant are not where 4.0 drops unknown keys.
    assert_eq!(
        package.family.variants["fr"]
            .layout
            .toc_levels
            .map(u8::from),
        Some(4)
    );

    // Formwork 4.0 holds it as an unknown key of the variant, and writes it back last.
    let mut kept = serde_saphyr::from_str::<Family40>(&yaml).unwrap().variants;
    let unknown = kept.swap_remove("fr").unwrap().keys;
    assert_eq!(unknown.keys().collect::<Vec<_>>(), ["page_numbers"]);
    let mut as_40 = package.clone();
    let fr = as_40.family.variants.get_mut("fr").unwrap();
    fr.page_numbers = PageNumbers::default();
    fr.unknown = unknown;
    let saved_by_40 = as_40.yaml().unwrap();
    let again = FamilyPackage::from_bytes(&bytes(&saved_by_40)).unwrap();
    assert_eq!(again.family.variants["fr"].page_numbers, numbers);
    assert!(again.family.variants["fr"].unknown.is_empty());

    // A variant mapping takes the key too, and leaves the rest as installed.
    let Mapping::Variant(settings) =
        Mapping::from_yaml("page_numbers: { enabled: false }\n").unwrap()
    else {
        panic!("a variant mapping");
    };
    let edited = settings.apply(&package.family.variants["fr"]);
    assert_eq!(edited.page_numbers.enabled, Some(false));
    assert_eq!(edited.layout, package.family.variants["fr"].layout);
}

#[test]
fn a_profile_without_a_layout_is_written_as_before() {
    let built_in = built_in_default().unwrap();
    assert!(built_in.family.variants["en"].layout.is_unset());
    assert_eq!(built_in.yaml().unwrap().as_bytes(), DEFAULT_PROFILE);
    let family = family_package();
    assert!(!family.yaml().unwrap().contains("layout"));
}

/// Previews rendered before a layout change count as stale.
#[test]
fn the_layout_counts_in_the_hash() {
    let package = family_package();
    let mut laid_out = package.clone();
    let fr = laid_out.family.variants.get_mut("fr").unwrap();
    fr.layout.widow_control = Some(false);
    assert_ne!(laid_out.hash().unwrap(), package.hash().unwrap());
}

/// `layout:` alone changes only the layout, and a mapping without it keeps the installed one.
#[test]
fn a_partial_save_keeps_or_replaces_the_layout() {
    let installed = layout_package().family.variants["fr"].clone();
    let settings = |yaml: &str| match Mapping::from_yaml(yaml).unwrap() {
        Mapping::Variant(settings) => settings,
        Mapping::Family(_) => panic!("{yaml} is one variant"),
    };
    let saved = settings("layout:\n  tables: {width: content}\n").apply(&installed);
    assert_eq!(saved.layout.tables.width, Some(TableWidth::Content));
    assert_eq!(saved.layout.widow_control, None);
    assert_eq!(
        saved,
        Variant {
            layout: saved.layout.clone(),
            ..installed.clone()
        }
    );
    for keep in [
        "typography: {ellipsis: true}\n",
        "layout: ~\nbody: {start: marker}\n",
    ] {
        assert_eq!(settings(keep).apply(&installed).layout, installed.layout);
    }
    assert!(matches!(
        Mapping::from_yaml("layout: {toc_levels: 12}\n"),
        Err(Error::Profile(_))
    ));
}

#[test]
fn mth_01_the_math_switch_is_saved_only_when_set() {
    let package = family_package();
    // Unset, the switch writes no key: a variant keeps the hash it had before 4.0.
    assert!(!yaml_of(&package.family).unwrap().contains("math"));
    let Mapping::Variant(settings) = Mapping::from_yaml("options: {math: false}\n").unwrap() else {
        panic!("one variant");
    };
    let mut switched = package.clone();
    let variant = switched.family.variants.get_mut("fr").unwrap();
    *variant = settings.apply(variant);
    assert_eq!(variant.options.math, Some(false));
    assert_ne!(switched.hash().unwrap(), package.hash().unwrap());
    let read = FamilyPackage::from_bytes(&switched.to_bytes().unwrap()).unwrap();
    assert_eq!(read.family.variants["fr"].options.math, Some(false));
}
