use super::*;
use crate::layout::{PageNumberFormat, PageNumbers, TableWidth};
use crate::profile::tests::{SPEC_YAML, fake_docx, spec_profile, zip_of};
use crate::profile::{BodyStart, Join};
use crate::theme::PageSize;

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

/// [`FamilyPackage::hash`] of [`family_package`] in Formwork 4.0.0.
#[cfg(not(windows))]
const FAMILY_HASH_4_0: &str = "1cc5f83aa94486b2ff8102ef653cbe812bc55581a8459524f019b8807d4a1aec";
/// [`FamilyPackage::hash`] of [`THEME_YAML`] with its templates, in Formwork 4.0.0.
#[cfg(not(windows))]
const THEME_HASH_4_0: &str = "fdaa4f9cf4faf170e2e72492b59c80662b55e49c680e9e6fbf783d4c0c219f9c";

/// [`THEME_YAML`] as Formwork 4.0 wrote it back, keeping the theme keys it did not know:
/// 4.1 writes the same bytes.
const THEME_SAVED_YAML: &str = include_str!("fixtures/theme-profile.yaml");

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

/// `megabytes` MB of zeros: a small entry once deflated, a large one unpacked.
fn zeros(megabytes: u64) -> Vec<u8> {
    vec![0; (megabytes * MEGABYTE) as usize]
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

/// [`THEME_YAML`] with unknown keys on the family, on a variant, in the family theme, in
/// a nested theme record and in a variant theme, and a theme engine option (PRF-09).
fn later_theme_yaml() -> String {
    THEME_YAML
        .replace(
            "default_lang: fr\n",
            "default_lang: fr\nslides: { on: false }\n",
        )
        .replace("depth: 2 }", "depth: 2, title: false }")
        .replace(
            "  numbering: true\n",
            "  numbering: true\n  later: [1, x]\n",
        )
        .replace(
            "    layout: {",
            "    slides: { notes: true }\n    options: { pdf_engine: typst }\n    layout: {",
        )
        .replace("pdf: default }", "pdf: default, future: 1 }")
}

#[test]
fn family_from_bytes_gives_the_family_and_warnings_of_from_bytes() {
    let with_files: Entries = vec![
        ("previews/fr/previews.yaml".into(), b"pages: many".to_vec()),
        ("../logo.svg".into(), b"x".to_vec()),
        ("originals/fr.docx".into(), docx_in("fr-FR")),
        ("notes.txt".into(), b"kept".to_vec()),
    ];
    let packages = [
        theme_zip(&later_theme_yaml()),
        theme_zip(&theme_only_yaml()),
        // The logo and the custom files the theme names are missing: SMP-16.
        zip_of(&[
            ("profile.yaml", THEME_YAML.as_bytes()),
            ("templates/fr.docx", &docx_in("fr-FR")),
            ("templates/en.docx", &docx_in("en-GB")),
        ]),
        zip_of(&[
            ("profile.yaml", FAMILY_YAML.as_bytes()),
            ("templates/fr.docx", &docx_in("fr-FR")),
            ("templates/en.docx", &docx_in("en-GB")),
            ("previews/fr/previews.yaml", b"pages: 1"),
            ("previews/fr/1.png", b"GIF89a"),
        ]),
        format_1_zip(&docx_in("fr-FR")),
        {
            let mut entries: Entries = vec![
                ("profile.yaml".into(), FAMILY_YAML.as_bytes().to_vec()),
                ("templates/fr.docx".into(), docx_in("fr-FR")),
                ("templates/en.docx".into(), docx_in("en-GB")),
            ];
            entries.extend(with_files);
            let borrowed: Vec<(&str, &[u8])> = entries
                .iter()
                .map(|(name, data)| (name.as_str(), data.as_slice()))
                .collect();
            zip_of(&borrowed)
        },
    ];
    for zip in &packages {
        let full = FamilyPackage::from_bytes(zip).unwrap();
        let light = FamilyPackage::family_from_bytes(zip).unwrap();
        assert_eq!(light.value, full.family);
        let ids = |warnings: &[Warning]| warnings.iter().map(|w| w.id).collect::<Vec<_>>();
        assert_eq!(ids(&light.warnings), ids(&full.warnings));
        let texts =
            |warnings: &[Warning]| warnings.iter().map(|w| w.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&light.warnings), texts(&full.warnings));
    }
    // PRF-01 and PRF-06 fail alike.
    let later = theme_zip(&THEME_YAML.replace("format_version: 2", "format_version: 4"));
    assert!(needs_later_formwork(
        &FamilyPackage::family_from_bytes(&later).unwrap_err()
    ));
    let no_template = zip_of(&[("profile.yaml", FAMILY_YAML.as_bytes())]);
    assert!(FamilyPackage::family_from_bytes(&no_template).is_err());
    // PRF-01: a template that is not a zip fails both reads, so `list` skips the package.
    let corrupt = zip_of(&[
        ("profile.yaml", FAMILY_YAML.as_bytes()),
        ("templates/fr.docx", b"not a zip"),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    let full = FamilyPackage::from_bytes(&corrupt).unwrap_err().to_string();
    let light = FamilyPackage::family_from_bytes(&corrupt)
        .unwrap_err()
        .to_string();
    assert_eq!(light, full);
}

#[test]
fn one_pass_keeps_the_unknown_keys_of_every_level_and_the_hashes() {
    let zip = theme_zip(&later_theme_yaml());
    let package = FamilyPackage::from_bytes(&zip).unwrap();
    let family = &package.family;
    assert_eq!(
        family.unknown["slides"],
        YamlValue::Map(IndexMap::from([("on".into(), YamlValue::Bool(false))]))
    );
    assert!(family.variants["fr"].unknown.contains_key("slides"));
    let theme = family.theme.as_ref().unwrap();
    assert_eq!(theme.unknown_keys(), ["later", "toc.title"]);
    assert!(
        family.variants["en"]
            .theme
            .as_ref()
            .unwrap()
            .unknown
            .contains_key("future")
    );
    // The mapping `profile show` prints reads back as the same family.
    let Mapping::Family(mapped) = Mapping::from_yaml(&package.yaml().unwrap()).unwrap() else {
        panic!("a family");
    };
    assert_eq!(mapped, package.family);
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again.family, package.family);
    assert_eq!(again.hash().unwrap(), package.hash().unwrap());
    assert_eq!(again.word_hash().unwrap(), package.word_hash().unwrap());
}

#[test]
fn documents_and_images_are_stored_and_text_is_deflated() {
    let mut package = package_with(Vec::new());
    package
        .theme_files
        .insert("theme/logo.svg".into(), LOGO.repeat(50));
    let bytes = package.to_bytes().unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
    let method =
        |archive: &mut ZipArchive<_>, name: &str| archive.by_name(name).unwrap().compression();
    assert_eq!(
        method(&mut archive, "templates/fr.docx"),
        CompressionMethod::Stored
    );
    assert_eq!(
        method(&mut archive, "previews/en/1.png"),
        CompressionMethod::Stored
    );
    assert_eq!(
        method(&mut archive, "profile.yaml"),
        CompressionMethod::Deflated
    );
    assert_eq!(
        method(&mut archive, "theme/logo.svg"),
        CompressionMethod::Deflated
    );
    let again = FamilyPackage::from_bytes(&bytes).unwrap();
    assert_eq!(again.templates, package.templates);
    assert_eq!(again.previews, package.previews);
}

#[test]
fn family_from_reader_matches_family_from_bytes() {
    let mut package = package_with(Vec::new());
    package
        .theme_files
        .insert("theme/logo.svg".into(), LOGO.to_vec());
    let bytes = package.to_bytes().unwrap();
    let from_bytes = FamilyPackage::family_from_bytes(&bytes).unwrap();
    let from_reader = FamilyPackage::family_from_reader(Cursor::new(bytes.as_slice())).unwrap();
    assert_eq!(from_reader.value, from_bytes.value);
    assert_eq!(from_reader.warnings, from_bytes.warnings);
    assert_eq!(
        FamilyPackage::read_entry_from_reader(Cursor::new(bytes.as_slice()), "theme/logo.svg")
            .unwrap(),
        Some(LOGO.to_vec())
    );
    assert_eq!(
        FamilyPackage::read_entry_from_reader(Cursor::new(bytes.as_slice()), "missing").unwrap(),
        None
    );
    let theme_files =
        FamilyPackage::theme_files_from_reader(Cursor::new(bytes.as_slice())).unwrap();
    assert_eq!(theme_files.len(), 1);
    assert_eq!(theme_files["theme/logo.svg"], LOGO);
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

/// A reader of package bytes that records the ranges it gives, to tell which entries a
/// read reaches.
struct Recording<'a> {
    inner: Cursor<&'a [u8]>,
    read: Vec<std::ops::Range<u64>>,
}

impl<'a> Recording<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            inner: Cursor::new(bytes),
            read: Vec::new(),
        }
    }

    /// How many bytes of `range` were read, counting each read.
    fn bytes_in(&self, range: &std::ops::Range<u64>) -> u64 {
        (self.read.iter())
            .map(|read| {
                read.end
                    .min(range.end)
                    .saturating_sub(read.start.max(range.start))
            })
            .sum()
    }
}

impl Read for Recording<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let start = self.inner.position();
        let n = self.inner.read(buf)?;
        self.read.push(start..start + n as u64);
        Ok(n)
    }
}

impl Seek for Recording<'_> {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// Where the bytes of the entry `name` lie in the package `bytes`.
fn data_of(bytes: &[u8], name: &str) -> std::ops::Range<u64> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let entry = archive.by_name(name).unwrap();
    let start = entry.data_start().unwrap();
    start..start + entry.compressed_size()
}

/// A template in `lang` grown by bytes that do not compress, as pictures grow one.
fn large_docx(lang: &str, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    let noise: Vec<u8> = (0..512 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect();
    let styles = format!(
        r#"<w:styles><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="{lang}"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
    );
    zip_of(&[
        ("word/document.xml", b"<w:document/>"),
        ("word/media/image1.bin", &noise),
        ("word/styles.xml", styles.as_bytes()),
    ])
}

/// The theme package of [`later_theme_yaml`], with keys of a later Formwork (PRF-06), as
/// Formwork writes it: large stored templates, previews of both languages, an original
/// each, a file this version does not know, and one with an unsafe path (PRF-07).
fn rich_package() -> Vec<u8> {
    let mut package = FamilyPackage::from_bytes(&theme_zip(&later_theme_yaml())).unwrap();
    for (n, lang) in [(1, "fr"), (2, "en")] {
        let template = format!("templates/{lang}.docx");
        package
            .templates
            .insert(template.clone(), large_docx(lang, n));
        let original = original_path(lang, &template);
        package.family.variants[lang].original = Some(original.clone());
        package
            .unknown_files
            .insert(original, large_docx(lang, n + 2));
        package
            .previews
            .insert(lang.into(), previews(n as usize + 1, "word"));
    }
    package
        .unknown_files
        .insert("notes.bin".into(), large_docx("de", 5));
    let mut writer = ZipWriter::new_append(Cursor::new(package.to_bytes().unwrap())).unwrap();
    writer
        .start_file("../x", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"x").unwrap();
    writer.finish().unwrap().into_inner()
}

/// The entries of [`rich_package`] that only a whole load reads: the originals and the
/// file this version does not know.
const NEVER_READ: [&str; 3] = ["originals/fr.docx", "originals/en.docx", "notes.bin"];

#[test]
fn a_listing_reads_the_templates_from_their_zip_directories_alone() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    let mut reader = Recording::new(&bytes);
    let listed = FamilyPackage::family_from_reader(&mut reader).unwrap();
    assert_eq!(listed.value, full.family);
    assert_eq!(listed.warnings, full.warnings);
    let ids: BTreeSet<_> = full.warnings.iter().map(|w| w.id).collect();
    assert!(ids.is_superset(&["PRF-07", "SMP-04"].into()), "{ids:?}");
    for template in ["templates/fr.docx", "templates/en.docx"] {
        let data = data_of(&bytes, template);
        let read = reader.bytes_in(&data);
        assert!(
            read > 0 && read < (data.end - data.start) / 20,
            "{template}: {read}"
        );
    }
    for name in NEVER_READ {
        assert_eq!(reader.bytes_in(&data_of(&bytes, name)), 0, "{name}");
    }
    for image in ["previews/fr/1.png", "previews/en/2.png"] {
        let read = reader.bytes_in(&data_of(&bytes, image));
        assert!(read <= PNG_SIGNATURE.len() as u64, "{image}: {read}");
    }
}

#[test]
fn a_stored_template_that_is_not_a_zip_fails_a_listing_as_a_load() {
    let docx = docx_in("fr-FR");
    for broken in [b"not a zip".to_vec(), docx[..docx.len() / 2].to_vec()] {
        let mut package = family_package();
        package.templates.insert("templates/fr.docx".into(), broken);
        let bytes = package.to_bytes().unwrap();
        let full = FamilyPackage::from_bytes(&bytes).unwrap_err().to_string();
        let listed = FamilyPackage::family_from_bytes(&bytes)
            .unwrap_err()
            .to_string();
        assert_eq!(listed, full);
        assert!(full.contains("is not a .docx or .dotx file"), "{full}");
    }
    // Damaged bytes inside a stored template: its CRC-32 tells only a whole read.
    let mut bytes = family_package().to_bytes().unwrap();
    let data = data_of(&bytes, "templates/fr.docx");
    bytes[(data.start + 40) as usize] ^= 0xff;
    assert!(FamilyPackage::family_from_bytes(&bytes).is_ok());
    assert!(FamilyPackage::from_bytes(&bytes).is_err());
}

#[test]
fn a_variant_is_what_a_load_gives_reading_only_its_own_entries_whole() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    for lang in [Some("fr"), Some("en-GB"), Some("de"), None] {
        let mut reader = Recording::new(&bytes);
        let read = FamilyPackage::variant_from_reader(&mut reader, lang).unwrap();
        // The variant and its hashes, previews, warnings and PRF-03 for `de`.
        assert_eq!(read, full.variant(lang).unwrap(), "{lang:?}");
        let key = read.value.variant.lang.as_str();
        let other = if key == "fr" { "en" } else { "fr" };
        assert_eq!(read.value.variant.theme_files, full.theme_files);
        assert!(read.value.family.unknown.contains_key("slides"));
        for name in NEVER_READ {
            assert_eq!(reader.bytes_in(&data_of(&bytes, name)), 0, "{name}");
        }
        let images = |lang: &str| -> Vec<String> {
            (1..=full.previews[lang].images.len())
                .map(|n| preview_image(lang, n))
                .collect()
        };
        for image in images(other) {
            let read = reader.bytes_in(&data_of(&bytes, &image));
            assert!(read <= PNG_SIGNATURE.len() as u64, "{image}: {read}");
        }
        let own = images(key)
            .into_iter()
            .chain([format!("templates/{key}.docx")]);
        for name in own.chain(full.theme_files.keys().cloned()) {
            let data = data_of(&bytes, &name);
            assert!(reader.bytes_in(&data) >= data.end - data.start, "{name}");
        }
    }
    let read = FamilyPackage::variant_from_reader(Cursor::new(&bytes), Some("de")).unwrap();
    assert_eq!(read.warnings[0].id, "PRF-03");
}

#[test]
fn previews_of_a_language_are_what_a_load_gives_reading_only_them_whole() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    for lang in [Some("fr"), Some("en-GB"), Some("de"), None] {
        let mut reader = Recording::new(&bytes);
        let read = FamilyPackage::previews_from_reader(&mut reader, lang).unwrap();
        assert_eq!(read, full.variant_previews(lang).unwrap(), "{lang:?}");
        assert_eq!(read.value.word_hash, full.word_hash().unwrap());
        let key = read.value.lang.as_str();
        let names = NEVER_READ.iter().map(|name| name.to_string());
        for name in names.chain(full.theme_files.keys().cloned()) {
            assert_eq!(reader.bytes_in(&data_of(&bytes, &name)), 0, "{name}");
        }
        for (lang, previews) in &full.previews {
            for n in 1..=previews.images.len() {
                let image = data_of(&bytes, &preview_image(lang, n));
                let read = reader.bytes_in(&image);
                match lang == key {
                    true => assert!(read >= image.end - image.start, "{lang} {n}"),
                    false => assert!(read <= PNG_SIGNATURE.len() as u64, "{lang} {n}: {read}"),
                }
            }
        }
    }
}

#[test]
fn a_summary_digest_follows_what_its_hash_covers_and_reads_no_payload() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    let mut reader = Recording::new(&bytes);
    let summary = FamilyPackage::summary_from_reader(&mut reader).unwrap();
    assert_eq!(summary.family, full.family);
    assert_eq!(summary.warnings, full.warnings);
    for (lang, previews) in &full.previews {
        assert_eq!(summary.previews[lang].record, previews.record);
    }
    let names = NEVER_READ.iter().map(|name| name.to_string());
    for name in names.chain(full.theme_files.keys().cloned()) {
        assert_eq!(reader.bytes_in(&data_of(&bytes, &name)), 0, "{name}");
    }

    let summary_of = |package: &FamilyPackage| {
        FamilyPackage::summary_from_reader(Cursor::new(package.to_bytes().unwrap())).unwrap()
    };
    let digests = |summary: &PackageSummary| {
        let previews = |lang: &str| summary.previews[lang].digest.clone();
        (summary.digest.clone(), previews("fr"), previews("en"))
    };
    let before = digests(&summary);
    // Saved again: the same digests, `modified` aside.
    let mut saved = full.clone();
    saved.family.modified = Some("2030-01-01T00:00:00Z".into());
    assert_eq!(digests(&summary_of(&saved)), before);
    // New French images: only the French previews change.
    let mut rendered = full.clone();
    rendered
        .previews
        .insert("fr".into(), previews(4, "libreoffice"));
    let after = digests(&summary_of(&rendered));
    assert_eq!((&after.0, &after.2), (&before.0, &before.2));
    assert_ne!(after.1, before.1);
    // A new logo changes the hash, not what the Word pages draw.
    let mut logo = full.clone();
    logo.theme_files
        .insert("theme/logo.svg".into(), b"<svg/>".to_vec());
    let after = digests(&summary_of(&logo));
    assert_ne!(after.0, before.0);
    assert_eq!((&after.1, &after.2), (&before.1, &before.2));
    // A new template changes both.
    let mut template = full.clone();
    template
        .templates
        .insert("templates/en.docx".into(), large_docx("en", 9));
    let after = digests(&summary_of(&template));
    assert!(after.0 != before.0 && after.1 != before.1 && after.2 != before.2);
}
