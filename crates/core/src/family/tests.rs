use super::*;
use crate::layout::TableWidth;
use crate::profile::BodyStart;
use crate::profile::tests::{SPEC_YAML, fake_docx, spec_profile, zip_of};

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
    assert_eq!(family.variants["en"].body.start, BodyStart::Marker);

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
    let newer = FAMILY_YAML.replace("format_version: 2", "format_version: 4");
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
        zip_of(&[
            ("profile.yaml", newer.as_bytes()),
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
    assert_eq!(english.value.profile.template, "templates/en.docx");
    assert_eq!(
        english.value.profile.output_name.as_deref(),
        Some("{title}-V{version}")
    );
    assert_eq!(english.value.template, docx_in("en-GB"));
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

#[test]
fn previews_round_trip_and_do_not_change_the_hash() {
    let mut package = family_package();
    let hash = package.hash().unwrap();
    package.previews.insert("fr".into(), previews(6, "word"));
    package
        .previews
        .insert("en".into(), previews(2, "libreoffice"));
    assert_eq!(package.hash().unwrap(), hash);

    let bytes = package.to_bytes().unwrap();
    let mut zip = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
    let names: BTreeSet<String> = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    for name in [
        "previews/fr/previews.yaml",
        "previews/fr/1.png",
        "previews/fr/4.png",
        "previews/en/2.png",
    ] {
        assert!(names.contains(name), "{name} missing from {names:?}");
    }
    assert!(!names.contains("previews/fr/5.png"));
    let mut record = String::new();
    zip.by_name("previews/fr/previews.yaml")
        .unwrap()
        .read_to_string(&mut record)
        .unwrap();
    assert!(
        record.contains("pages: 6") && record.contains("engine: word"),
        "{record}"
    );

    let read = FamilyPackage::from_bytes(&bytes).unwrap();
    assert_eq!(read, package);
    assert_eq!(read.hash().unwrap(), hash);
}

#[test]
fn previews_of_a_variant_the_family_lacks_are_not_written() {
    let mut package = family_package();
    package.previews.insert("de".into(), previews(1, "word"));
    let read = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert!(read.previews.is_empty());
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

#[test]
fn prf_05_unreadable_previews_are_left_out_with_a_warning() {
    let fr = |name: &str, data: Vec<u8>| (format!("previews/fr/{name}"), data);
    let cases = [
        (
            "previews.yaml",
            vec![fr("previews.yaml", b"pages: many".to_vec())],
        ),
        (
            "image 2 of 2 is missing",
            vec![fr("previews.yaml", record(2)), fr("1.png", png(1))],
        ),
        (
            "image 1 is not a PNG file",
            vec![
                fr("previews.yaml", record(1)),
                fr("1.png", b"GIF89a".to_vec()),
            ],
        ),
    ];
    for (reason, extra) in cases {
        let package = package_with(extra);
        assert!(
            package.previews.contains_key("en"),
            "the other variant keeps its previews"
        );
        assert!(!package.previews.contains_key("fr"));
        let [warning] = package.warnings.as_slice() else {
            panic!("one warning expected: {:?}", package.warnings);
        };
        assert_eq!(warning.id, "PRF-05");
        assert!(warning.message.contains(reason), "{}", warning.message);
    }
    assert!(package_with(Vec::new()).warnings.is_empty());
}

#[test]
fn at_most_four_preview_images_are_read() {
    let mut extra: Entries = vec![("previews/fr/previews.yaml".into(), record(9))];
    extra.extend((1..=9).map(|n| (format!("previews/fr/{n}.png"), png(n))));
    let package = package_with(extra);
    assert_eq!(package.previews["fr"].images.len(), PREVIEW_PAGES);
    assert_eq!(package.previews["fr"].record.pages, 9);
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
    let newer = FAMILY_YAML.replace("format_version: 2", "format_version: 4");
    assert!(matches!(Mapping::from_yaml(&newer), Err(Error::Profile(_))));
    let themed = FAMILY_YAML.replace("format_version: 2", "format_version: 3");
    assert!(matches!(
        Mapping::from_yaml(&themed),
        Err(Error::Unsupported(text)) if text == message::unsupported_theme_format()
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
        assert!(matches!(
            Mapping::from_yaml(nothing),
            Err(Error::Profile(_))
        ));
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

/// A family whose French variant sets every layout rule (SPEC §6.1), as Formwork writes it.
const LAYOUT_YAML: &str = include_str!("fixtures/layout-profile.yaml");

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
        (&fr.template, &fr.body, &fr.fields, &fr.typography),
        (&new.template, &new.body, &new.fields, &new.typography)
    );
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

/// A profile as Formwork 4.1 may write it (WP-56 §1, model B): a `theme` record for the
/// family, a `theme` override in the `en` variant, every language with a Word template, so
/// format 2. Acme is made up.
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
    theme: { footer: "{organization} · Internal" }
"##;

/// [`THEME_YAML`] as Formwork 4.0 writes it back.
const THEME_SAVED_YAML: &str = include_str!("fixtures/theme-profile.yaml");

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
    ])
}

/// The theme part of a family: its `theme` record, the `theme` of each variant and the
/// `theme/` files.
fn theme_part(package: &FamilyPackage) -> (UnknownKeys, Vec<UnknownKeys>, Vec<String>) {
    (
        package.family.unknown.clone(),
        package
            .family
            .variants
            .values()
            .map(|variant| variant.unknown.clone())
            .collect(),
        package.unknown_files.keys().cloned().collect(),
    )
}

#[test]
fn prf_06_a_later_profile_keeps_its_theme_through_load_and_save() {
    let package = FamilyPackage::from_bytes(&theme_zip(THEME_YAML)).unwrap();
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    let theme = &package.family.unknown["theme"];
    let YamlValue::Map(theme) = theme else {
        panic!("{theme:?}");
    };
    assert_eq!(theme["accent"], YamlValue::Text("#5E3A8C".into()));
    assert_eq!(theme["cover"], YamlValue::Bool(true));
    let keys: Vec<_> = theme.keys().map(String::as_str).collect();
    assert_eq!(keys[..3], ["base", "accent", "fonts"]);
    assert!(package.family.variants["fr"].unknown.is_empty());
    assert_eq!(
        package.family.variants["en"].unknown["theme"],
        YamlValue::Map(IndexMap::from([(
            "footer".into(),
            YamlValue::Text("{organization} · Internal".into())
        )]))
    );
    assert_eq!(package.unknown_files["theme/logo.svg"], LOGO);
    assert_eq!(
        package.unknown_files.keys().collect::<Vec<_>>(),
        ["theme/custom.typ", "theme/logo.svg"]
    );
    // The known keys read as before.
    assert_eq!(
        package.family.variants["fr"].fields["title"]
            .label
            .as_deref(),
        Some("Titre")
    );

    // Saved, the theme part comes back the same, and the theme record sits before the
    // variants, as in the file.
    let saved = package.to_bytes().unwrap();
    let again = FamilyPackage::from_bytes(&saved).unwrap();
    assert_eq!(again, package);
    assert_eq!(package.yaml().unwrap(), THEME_SAVED_YAML);
    // What Formwork 4.0 writes, it writes again byte for byte.
    let rewritten = FamilyPackage::from_bytes(&theme_zip(THEME_SAVED_YAML)).unwrap();
    assert_eq!(rewritten.yaml().unwrap(), THEME_SAVED_YAML);
    assert_eq!(theme_part(&rewritten), theme_part(&package));
}

#[test]
fn prf_06_an_edit_keeps_the_theme_and_the_theme_counts_in_the_hash() {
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
    let mut profile = edited.family.profile("fr").unwrap();
    profile.fields["title"].label = Some("Intitulé".into());
    edited.family.set_profile("fr", profile);
    let edited = FamilyPackage::from_bytes(&edited.to_bytes().unwrap()).unwrap();
    assert_eq!(theme_part(&edited), theme_part(&package));
    assert_ne!(edited.hash().unwrap(), package.hash().unwrap());

    // A whole family read from YAML holds its unknown keys; a variant edit with its own
    // `theme` replaces that key only.
    let Mapping::Family(family) = Mapping::from_yaml(THEME_YAML).unwrap() else {
        panic!("a family");
    };
    assert_eq!(family, package.family);
    let changed = THEME_YAML.replace("· Internal", "· Confidential");
    let Mapping::Family(changed) = Mapping::from_yaml(&changed).unwrap() else {
        panic!("a family");
    };
    let en =
        VariantSettings::from(changed.variants["en"].clone()).apply(&package.family.variants["en"]);
    assert_eq!(en.unknown, changed.variants["en"].unknown);

    // The theme counts in the hash: previews of another theme are stale.
    let mut retinted = package.clone();
    retinted.family.unknown["theme"] = YamlValue::Text("paper".into());
    assert_ne!(retinted.hash().unwrap(), package.hash().unwrap());
    // The theme files do not, like the previews.
    let mut relogoed = package.clone();
    relogoed
        .unknown_files
        .insert("theme/logo.svg".into(), b"<svg/>".to_vec());
    assert_eq!(relogoed.hash().unwrap(), package.hash().unwrap());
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
fn prf_06_format_3_needs_formwork_4_1() {
    let yaml = THEME_YAML.replace("format_version: 2", "format_version: 3");
    assert!(matches!(
        FamilyPackage::from_bytes(&theme_zip(&yaml)),
        Err(Error::Unsupported(text)) if text == message::unsupported_theme_format()
    ));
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
        package.unknown_files.keys().collect::<Vec<_>>(),
        ["theme/logo.svg"]
    );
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

/// `megabytes` MB of zeros: a small entry once deflated, a large one unpacked.
fn zeros(megabytes: u64) -> Vec<u8> {
    vec![0; (megabytes * MEGABYTE) as usize]
}

#[test]
fn prf_07_unknown_files_are_capped_in_all_before_they_are_read() {
    let compressed = zip_of(&[("theme/huge.bin", &zeros(MAX_UNKNOWN_BYTES / MEGABYTE + 1))]);
    assert!(compressed.len() < 1024 * 1024, "{}", compressed.len());
    let package = package_with(vec![
        ("theme/logo.svg".into(), LOGO.to_vec()),
        (
            "theme/huge.bin".into(),
            zeros(MAX_UNKNOWN_BYTES / MEGABYTE + 1),
        ),
        ("theme/a.bin".into(), zeros(40)),
        ("theme/b.bin".into(), zeros(40)),
    ]);
    let kept: Vec<_> = package.unknown_files.keys().map(String::as_str).collect();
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
    assert_eq!((&en.template, &en.fields), (&new.template, &new.fields));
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
