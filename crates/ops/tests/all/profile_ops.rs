//! Profile operations of the editor (V3 D5, D10, D13): variants, template places,
//! suggestions, the layout report, template replacement, bundles and deleting every profile.

use crate::common;

use std::collections::BTreeMap;
use std::fs;

use common::{CORP, Home, docx_of, installed, template, template_without_styles};
use formwork_core::FamilyPackage;
use formwork_core::family::built_in_default;
use formwork_core::layout::{PaddingReport, RuleReport, ValueReport};
use formwork_core::profile::{BodyStart, Field, Target};
use formwork_ops::{
    BundleStatus, ConvertRequest, DEFAULT_PROFILE_ID, Error, ImportChoice, ImportOutcome, Language,
    LayoutReport, Mapping, Output, PlaceKind, ProfileStore, Replaced, RuleSource, TemplateState,
    add_variant, convert, export_profiles, import_profiles, list_profiles, profile_places,
    read_bundle, remove_all_profiles, remove_variant, replace_template, save_mapping,
    set_default_lang, suggested_fields, template_file_layout, template_layout,
};

fn target(text: &str) -> Target {
    text.parse().unwrap()
}

fn field(text: &str) -> Field {
    Field {
        target: Some(target(text)),
        ..Field::default()
    }
}

fn keys(family: &formwork_ops::ProfileFamily) -> Vec<&str> {
    family.variants.keys().map(String::as_str).collect()
}

#[test]
fn add_variant_copies_a_variant_or_takes_a_template() {
    let home = Home::new();
    let store = home.store();
    let copied = add_variant(&store, CORP, "fr-FR", None, None).unwrap();
    assert!(copied.warnings.is_empty());
    let family = copied.value.family;
    assert!(copied.value.report.is_none());
    assert_eq!(keys(&family), ["en", "fr"]);
    assert_eq!(
        family.variants["fr"].template.as_deref(),
        Some("templates/fr.docx")
    );
    assert_eq!(family.variants["fr"].fields, family.variants["en"].fields);
    let package = store.load(CORP).unwrap();
    assert_eq!(package.templates["templates/fr.docx"], template());
    assert_eq!(family.default_lang, "en");

    let bare = home.write("de.dotx", template_without_styles());
    let german = add_variant(&store, CORP, "de", Some("fr"), Some(&bare)).unwrap();
    assert_eq!(german.warnings[0].id, "TPL-15");
    assert_eq!(
        german.value.family.variants["de"].template.as_deref(),
        Some("templates/de.dotx")
    );
    assert_eq!(keys(&german.value.family), ["en", "fr", "de"]);

    let usage = |result: Result<_, Error>| assert!(matches!(result, Err(Error::Usage(_))));
    usage(add_variant(&store, CORP, "fr", None, None));
    usage(add_variant(&store, CORP, "12", None, None));
    assert!(matches!(
        add_variant(&store, CORP, "it", Some("es"), None),
        Err(Error::Profile(_))
    ));
}

#[test]
fn prf_04_removing_the_default_variant_moves_the_default() {
    let home = Home::new();
    let store = home.store();
    add_variant(&store, CORP, "fr", None, None).unwrap();
    add_variant(&store, CORP, "de", None, None).unwrap();

    let removed = remove_variant(&store, CORP, "de").unwrap();
    assert!(removed.warnings.is_empty());
    assert_eq!(keys(&removed.value), ["en", "fr"]);

    let removed = remove_variant(&store, CORP, "en-GB").unwrap();
    assert_eq!(removed.warnings.len(), 1);
    assert_eq!(removed.warnings[0].id, "PRF-04");
    assert_eq!(removed.value.default_lang, "fr");
    assert_eq!(store.load(CORP).unwrap().family, removed.value);
    // The removed variant's template leaves the package.
    let package = store.load(CORP).unwrap();
    assert_eq!(
        package.templates.keys().collect::<Vec<_>>(),
        ["templates/fr.docx"]
    );

    assert!(matches!(
        remove_variant(&store, CORP, "fr"),
        Err(Error::Usage(_))
    ));
    assert!(matches!(
        remove_variant(&store, CORP, "it"),
        Err(Error::Profile(_))
    ));
}

#[test]
fn set_default_lang_picks_an_existing_variant() {
    let home = Home::new();
    let store = home.store();
    add_variant(&store, CORP, "fr", None, None).unwrap();
    let family = set_default_lang(&store, CORP, "fr-CA").unwrap().value;
    assert_eq!(family.default_lang, "fr");
    assert_eq!(store.load(CORP).unwrap().family.default_lang, "fr");
    assert!(matches!(
        set_default_lang(&store, CORP, "it"),
        Err(Error::Profile(_))
    ));
}

#[test]
fn places_name_the_fields_using_them_and_suggestions_the_unused_ones() {
    let home = Home::new();
    let store = home.store();
    let places = profile_places(&store, CORP, None).unwrap();
    let title = places
        .iter()
        .find(|p| p.place.target == target("text:TITRE"))
        .unwrap();
    assert_eq!(title.place.kind, PlaceKind::Placeholder);
    assert_eq!(title.used_by, ["title"]);
    let access = places
        .iter()
        .find(|p| p.place.text == "Access: ACCESS")
        .unwrap();
    assert_eq!(access.place.kind, PlaceKind::Text);
    assert!(access.used_by.is_empty());
    assert!(suggested_fields(&store, CORP, None).unwrap().is_empty());

    // Without its field, the version placeholder is suggested again.
    let mut variant = store.load(CORP).unwrap().family.variants["en"].clone();
    variant.fields.shift_remove("version");
    save_mapping(&store, CORP, Mapping::Variant(variant.into()), None).unwrap();
    let suggested = suggested_fields(&store, CORP, Some("en")).unwrap();
    assert_eq!(suggested.keys().collect::<Vec<_>>(), ["version"]);
    assert_eq!(suggested["version"].target, Some(target("text:x.yz")));
    assert!(matches!(
        suggested_fields(&store, CORP, Some("de")),
        Err(Error::Profile(_))
    ));
}

/// Installs `sig`: a title, an owner and an approver as the 1st and 2nd `Prénom NOM`,
/// and an access level.
fn install_signatures(home: &Home) {
    let mut profile = common::default_profile();
    profile.id = "sig".into();
    profile.name = "Signatures".into();
    profile.body.start = BodyStart::Marker;
    for (key, text) in [
        ("title", "text:TITRE"),
        ("owner", "text:Prénom NOM#1"),
        ("approver", "text:Prénom NOM#2"),
        ("access", "text:ACCESS"),
    ] {
        profile.fields.insert(key.into(), field(text));
    }
    let old = docx_of(&[
        "TITRE",
        "Owner: Prénom NOM",
        "Approver: Prénom NOM",
        "Access: ACCESS",
        "{{body}}",
    ]);
    let package = FamilyPackage::single(profile, "en".into(), old);
    home.store().save(&package).unwrap();
}

/// The new template of `sig`: the names swapped, no access level, a new reference.
fn new_signatures() -> Vec<u8> {
    docx_of(&[
        "TITRE",
        "Approver: Prénom NOM",
        "Owner: Prénom NOM",
        "Reference: [Ref]",
        "{{body}}",
    ])
}

#[test]
fn a_suggestion_whose_key_is_taken_gets_the_next_free_one() {
    // O3: `reference` is taken by a field the new template lacks.
    let home = Home::new();
    install_signatures(&home);
    let store = home.store();
    let mut package = store.load("sig").unwrap();
    package.family.variants["en"]
        .fields
        .insert("reference".into(), field("text:OLDREF"));
    store.save(&package).unwrap();
    let file = home.write("new.docx", new_signatures());
    let report = replace_template(&store, "sig", None, &file, true)
        .unwrap()
        .value;
    let new: Vec<(&str, Option<&str>)> = report
        .report
        .new
        .iter()
        .map(|(key, field)| (key.as_str(), field.source.as_deref()))
        .collect();
    assert_eq!(new, [("reference-2", Some("reference"))]);
}

#[test]
fn tpl_20_only_enabled_fields_take_the_texts_they_overlap() {
    // D4: `b` is lost inside the enabled `a`, found when `a` is disabled.
    let home = Home::new();
    let store = home.store();
    let mut profile = common::default_profile();
    profile.id = "dates".into();
    profile.body.start = BodyStart::Marker;
    profile.fields.clear();
    profile.fields.insert("a".into(), field("text:JJ/MM/AAAA"));
    profile.fields.insert("b".into(), field("text:JJ/MM/AA"));
    let old = docx_of(&["Le JJ/MM/AAAA", "Revu JJ/MM/AA", "{{body}}"]);
    store
        .save(&FamilyPackage::single(profile, "fr".into(), old))
        .unwrap();
    let file = home.write("new.docx", docx_of(&["Le JJ/MM/AAAA", "{{body}}"]));
    let lost = |store: &formwork_ops::ProfileStore| -> Vec<String> {
        let report = replace_template(store, "dates", None, &file, true).unwrap();
        report
            .value
            .report
            .lost
            .into_iter()
            .map(|f| f.key)
            .collect()
    };
    assert_eq!(lost(&store), ["b"]);
    let mut package = store.load("dates").unwrap();
    package.family.variants["fr"].fields["a"].disabled = true;
    store.save(&package).unwrap();
    assert!(lost(&store).is_empty());
}

#[test]
fn tpl_20_replace_template_reports_found_lost_and_new_fields() {
    let home = Home::new();
    install_signatures(&home);
    let store = home.store();
    let file = home.write("new.docx", new_signatures());
    let saved = fs::read(home.root().join("profiles/sig.formwork-profile")).unwrap();

    let dry = replace_template(&store, "sig", None, &file, true).unwrap();
    assert!(dry.warnings.is_empty(), "{:?}", dry.warnings);
    let after = fs::read(home.root().join("profiles/sig.formwork-profile")).unwrap();
    assert_eq!(after, saved, "a dry run writes nothing");

    let report = replace_template(&store, "sig", Some("en"), &file, false).unwrap();
    assert_eq!(report.value.report, dry.value.report);
    let found: Vec<(&str, String, Option<String>)> = report
        .value
        .report
        .found
        .iter()
        .map(|f| {
            (
                f.key.as_str(),
                f.target.to_string(),
                f.moved_from.as_ref().map(Target::to_string),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("title", "text:TITRE".into(), None),
            (
                "owner",
                "text:Prénom NOM#2".into(),
                Some("text:Prénom NOM#1".into())
            ),
            (
                "approver",
                "text:Prénom NOM#1".into(),
                Some("text:Prénom NOM#2".into())
            ),
        ]
    );
    let lost: Vec<&str> = report
        .value
        .report
        .lost
        .iter()
        .map(|f| f.key.as_str())
        .collect();
    assert_eq!(lost, ["access"]);
    assert_eq!(
        report.value.report.new.keys().collect::<Vec<_>>(),
        ["reference"],
        "{:?}",
        report.value.report.new
    );
    let ids: Vec<&str> = report.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TPL-20"]);

    let variant = installed(&store, "sig");
    // The new file is the original; the profile works with its marked copy.
    let package = store.load("sig").unwrap();
    assert_eq!(package.unknown_files["originals/en.docx"], new_signatures());
    assert_ne!(variant.template, Some(new_signatures()));
    assert_eq!(
        variant.profile.template.as_deref(),
        Some("templates/en.docx")
    );
    let fields = &variant.profile.fields;
    // The marked copy gives the fields found their marks.
    assert_eq!(fields["owner"].target, Some(target("cc:formwork:owner")));
    assert!(report.value.report.marked.contains(&"owner".to_owned()));
    assert!(fields["access"].disabled);
    assert_eq!(fields["access"].target, Some(target("text:ACCESS")));
    assert!(
        !fields.contains_key("reference"),
        "new fields are only suggested"
    );
}

#[test]
fn tpl_21_a_new_template_without_the_body_start_warns_and_converting_says_how_to_fix_it() {
    let home = Home::new();
    let store = home.store();
    // The fields of CORP are all there, its `{{body}}` marker is not.
    let file = home.write(
        "new.docx",
        docx_of(&["TITRE", "Version x.yz", "Access: ACCESS"]),
    );
    let ids = |output: &Output<Replaced>| -> Vec<&str> {
        output.warnings.iter().map(|w| w.text.key()).collect()
    };
    let dry = replace_template(&store, CORP, None, &file, true).unwrap();
    // TPL-09: `inspect` would propose replace-all for such a template.
    assert_eq!(ids(&dry), ["TPL-09.replace-all", "TPL-21.no-marker"]);
    assert!(
        dry.warnings[1].message.contains("EN variant"),
        "{}",
        dry.warnings[1].message
    );
    let replaced = replace_template(&store, CORP, None, &file, false).unwrap();
    // Without the marker the whole body is sample content, so the fields there are lost.
    assert_eq!(
        ids(&replaced),
        [
            "TPL-09.replace-all",
            "TPL-21.no-marker",
            "TPL-20.lost",
            "TPL-20.lost",
            "TPL-20.lost"
        ]
    );
    // The profile keeps its body start.
    assert_eq!(
        installed(&store, CORP).profile.body.start,
        BodyStart::Marker
    );

    let input = home.write("doc.md", "---\ntitle: Spec\nprofile: corp\n---\n\nBody\n");
    let request = ConvertRequest {
        input: input.clone(),
        allow_missing: true,
        ..ConvertRequest::default()
    };
    let key = |result: Result<_, Error>| match result {
        Err(error @ Error::Usage(_)) => error.text(),
        other => panic!("expected Usage, got {other:?}"),
    };
    assert_eq!(
        key(convert(&store, &request)).render(Language::En),
        "the Word template of language EN has no body marker (a content control tagged \
         formwork:body or a {{body}} paragraph), but the profile starts the body there: \
         replace the template, or change where the body starts in the profile"
    );

    let mut package = store.load(CORP).unwrap();
    package.family.variants["en"].body.as_mut().unwrap().start = BodyStart::AfterToc;
    store.save(&package).unwrap();
    assert_eq!(
        key(convert(&store, &request)).render(Language::Fr),
        "Le modèle Word de la langue EN n’a pas de table des matières, mais le profil fait \
         commencer le corps après elle : remplacez le modèle, ou changez l’endroit où commence \
         le corps dans le profil"
    );
    assert!(!home.root().join("doc.docx").exists(), "nothing is written");
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn save_mapping_saves_a_variant_or_a_family_and_keeps_the_templates() {
    let home = Home::new();
    let store = home.store();
    add_variant(&store, CORP, "fr", None, None).unwrap();
    let before = store.load(CORP).unwrap();

    let yaml = "id: other\nname: Renamed\ntemplate: elsewhere.docx\nbody:\n  start: marker\n\
        fields:\n  title:\n    target: text:TITRE\n    label: Titre\n";
    let saved = save_mapping(&store, CORP, Mapping::from_yaml(yaml).unwrap(), Some("fr"))
        .unwrap()
        .value;
    // D2: family keys in a variant mapping change nothing but that variant.
    assert_eq!(saved.id, CORP);
    assert_eq!(saved.name, before.family.name);
    assert_eq!(saved.output_name, before.family.output_name);
    assert_eq!(
        saved.variants["fr"].template.as_deref(),
        Some("templates/fr.docx")
    );
    assert_eq!(saved.variants["fr"].fields.len(), 1);
    assert_eq!(saved.variants["en"], before.family.variants["en"]);
    // The settings alone, without `id`, `name` or `template`.
    let settings = "body:\n  start: after-toc\n";
    let saved = save_mapping(
        &store,
        CORP,
        Mapping::from_yaml(settings).unwrap(),
        Some("fr"),
    )
    .unwrap()
    .value;
    assert_eq!(
        saved.variants["fr"].body.as_ref().unwrap().start,
        BodyStart::AfterToc
    );
    // The parts the settings leave out stay as installed.
    assert_eq!(saved.variants["fr"].fields.len(), 1);
    assert_eq!(saved.name, before.family.name);
    // A small change: the typography alone, without `body`.
    let typography = Mapping::from_yaml("typography:\n  ellipsis: false\n").unwrap();
    let saved = save_mapping(&store, CORP, typography, Some("fr"))
        .unwrap()
        .value;
    assert_eq!(saved.variants["fr"].typography.ellipsis, Some(false));
    assert_eq!(
        saved.variants["fr"].body.as_ref().unwrap().start,
        BodyStart::AfterToc
    );
    assert_eq!(saved.variants["fr"].fields.len(), 1);
    assert_eq!(saved.variants["en"], before.family.variants["en"]);

    // A whole family: a variant left out stays as installed, with its template.
    let english = saved.variants["en"].clone();
    let mut family = saved.clone();
    family.variants.shift_remove("en");
    family.default_lang = "fr".into();
    family.variants["fr"].template = Some("ignored.docx".into());
    family.variants["fr"].fields.clear();
    let saved = save_mapping(&store, CORP, Mapping::Family(family.clone()), None)
        .unwrap()
        .value;
    assert_eq!(keys(&saved), ["en", "fr"]);
    assert_eq!(saved.default_lang, "fr");
    assert_eq!(saved.variants["en"], english);
    assert!(saved.variants["fr"].fields.is_empty());
    assert_eq!(
        saved.variants["fr"].template.as_deref(),
        Some("templates/fr.docx")
    );
    let package = store.load(CORP).unwrap();
    assert_eq!(package.templates["templates/fr.docx"], template());
    assert!(
        package
            .templates
            .contains_key(english.template.as_ref().unwrap())
    );

    let mut unknown = family;
    unknown
        .variants
        .insert("it".into(), unknown.variants["fr"].clone());
    assert!(matches!(
        save_mapping(&store, CORP, Mapping::Family(unknown), None),
        Err(Error::Profile(_))
    ));
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn bundles_export_and_import_with_each_choice() {
    let home = Home::new();
    let store = home.store();
    let bundle = home.work().join("team.formwork-profiles");
    let exported = export_profiles(&store, None, &bundle, false).unwrap();
    assert_eq!(exported.value, ["corp", "default"]);
    assert!(matches!(
        export_profiles(&store, None, &bundle, false),
        Err(Error::OutputExists(_))
    ));
    let corp_modified = store.load(CORP).unwrap().family.modified;
    assert!(corp_modified.is_some());

    // In a fresh store, every profile is new and keeps its date.
    let fresh = Home::new();
    fresh.store().remove(CORP).unwrap();
    let entries = read_bundle(&fresh.store(), &bundle).unwrap().value;
    let corp = entries.iter().find(|e| e.id == CORP).unwrap();
    assert_eq!(corp.status, BundleStatus::New);
    assert_eq!(
        (&corp.modified, &corp.installed_modified),
        (&corp_modified, &None)
    );
    assert_eq!(corp.languages, ["en"]);
    let imported = import_profiles(&fresh.store(), &bundle, &BTreeMap::new())
        .unwrap()
        .value;
    assert_eq!(imported[0].outcome, ImportOutcome::Added);
    assert_eq!(
        fresh.store().load(CORP).unwrap().family.modified,
        corp_modified
    );

    // Both installed: no choice writes nothing.
    let other = Home::new();
    let installed_bytes = fs::read(other.root().join("profiles/corp.formwork-profile")).unwrap();
    let entries = read_bundle(&other.store(), &bundle).unwrap().value;
    assert!(entries.iter().all(|e| e.status == BundleStatus::Installed));
    assert!(entries.iter().all(|e| e.installed_modified.is_some()));
    let imported = import_profiles(&other.store(), &bundle, &BTreeMap::new())
        .unwrap()
        .value;
    assert!(
        imported
            .iter()
            .all(|i| i.outcome == ImportOutcome::Conflict)
    );
    assert!(imported.iter().all(|i| i.installed_as.is_none()));
    assert_eq!(
        fs::read(other.root().join("profiles/corp.formwork-profile")).unwrap(),
        installed_bytes
    );

    // Keep both twice, then replace and skip.
    let choices = |corp: ImportChoice, default: ImportChoice| {
        BTreeMap::from([(CORP.to_owned(), corp), ("default".to_owned(), default)])
    };
    let keep = choices(ImportChoice::KeepBoth, ImportChoice::Skip);
    let first = import_profiles(&other.store(), &bundle, &keep)
        .unwrap()
        .value;
    assert_eq!(first[0].installed_as.as_deref(), Some("corp-2"));
    assert_eq!(first[0].outcome, ImportOutcome::KeptBoth);
    assert_eq!(first[1].outcome, ImportOutcome::Skipped);
    let second = import_profiles(&other.store(), &bundle, &keep)
        .unwrap()
        .value;
    assert_eq!(second[0].installed_as.as_deref(), Some("corp-3"));
    let copy = other.store().load("corp-2").unwrap().family;
    assert_eq!(copy.name, "Corporate (2)");
    assert_eq!(copy.modified, corp_modified);

    let replace = choices(ImportChoice::Replace, ImportChoice::Replace);
    let replaced = import_profiles(&other.store(), &bundle, &replace)
        .unwrap()
        .value;
    assert!(
        replaced
            .iter()
            .all(|i| i.outcome == ImportOutcome::Replaced)
    );
    assert_eq!(
        other.store().load(CORP).unwrap().family.modified,
        corp_modified
    );
}

#[test]
fn a_single_package_goes_through_the_bundle_path_with_or_without_modified() {
    let home = Home::new();
    let store = home.store();
    let single = home.work().join("corp.formwork-profile");
    let ids = vec![CORP.to_owned()];
    export_profiles(&store, Some(&ids), &single, false).unwrap();
    let package = FamilyPackage::from_bytes(&fs::read(&single).unwrap()).unwrap();
    assert_eq!(package.family.id, CORP);

    // A one-profile bundle when the file name asks for one.
    let bundle = home.work().join("one.formwork-profiles");
    export_profiles(&store, Some(&ids), &bundle, false).unwrap();
    assert!(FamilyPackage::from_bytes(&fs::read(&bundle).unwrap()).is_err());
    assert_eq!(read_bundle(&store, &bundle).unwrap().value[0].id, CORP);

    // A package saved before 3.0.0 has no `modified`.
    let old = home.write(
        "old.formwork-profile",
        common::package(common::corp_profile()).to_bytes().unwrap(),
    );
    let fresh = Home::new();
    fresh.store().remove(CORP).unwrap();
    let entries = read_bundle(&fresh.store(), &old).unwrap().value;
    assert_eq!(
        (entries[0].modified.as_deref(), entries[0].status),
        (None, BundleStatus::New)
    );
    let imported = import_profiles(&fresh.store(), &old, &BTreeMap::new())
        .unwrap()
        .value;
    assert_eq!(imported[0].installed_as.as_deref(), Some(CORP));
    assert_eq!(fresh.store().load(CORP).unwrap().family.modified, None);

    let junk = home.write("junk.formwork-profiles", "not a zip");
    assert!(matches!(read_bundle(&store, &junk), Err(Error::Profile(_))));
}

#[test]
fn remove_all_profiles_keeps_the_built_in_default() {
    let home = Home::new();
    let store = home.store();
    let removed = remove_all_profiles(&store).unwrap();
    assert_eq!(removed, ["corp", "default"]);
    let listed = list_profiles(&store, &Default::default()).unwrap().value;
    let ids: Vec<&str> = listed.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["default"]);
    assert!(!store.is_installed("default").unwrap());
    assert!(remove_all_profiles(&store).unwrap().is_empty());
    // With none installed, exporting all fails and writes nothing.
    let out = home.work().join("all.formwork-profiles");
    assert!(matches!(
        export_profiles(&store, None, &out, false),
        Err(Error::Usage(_))
    ));
    assert!(!out.exists());
}

#[test]
fn the_layout_report_reads_the_template_of_the_variant() {
    // The built-in template keeps its headings with the next paragraph and has a TOC.
    let empty = tempfile::tempdir().unwrap();
    let built_in = ProfileStore::in_home(empty.path().to_path_buf());
    let report = template_layout(&built_in, DEFAULT_PROFILE_ID, None).unwrap();
    assert_eq!(report.keep_with_next.state, TemplateState::On);
    assert_eq!(
        report.keep_with_next.sources[0],
        RuleSource::Style {
            name: "Heading 1".into()
        }
    );
    assert_eq!(report.toc_levels, Some(3));
    assert_eq!(report.page_break_before[0].state, TemplateState::Unset);

    // A plain template says nothing, so the table padding is Word's (LAY-15) and the tables
    // fit their content with rows that may split (LAY-09).
    let home = Home::new();
    let store = home.store();
    let word_padding = ValueReport {
        value: Some(PaddingReport {
            horizontal: "0.19cm".into(),
            vertical: "0cm".into(),
        }),
        sources: Vec::new(),
    };
    assert_eq!(
        template_layout(&store, CORP, Some("en")).unwrap(),
        LayoutReport {
            cell_padding: word_padding,
            table_width: RuleReport {
                state: TemplateState::On,
                sources: Vec::new(),
            },
            split_rows: RuleReport {
                state: TemplateState::On,
                sources: Vec::new(),
            },
            ..LayoutReport::default()
        }
    );
    assert!(matches!(
        template_layout(&store, CORP, Some("de")),
        Err(Error::Profile(_))
    ));
}

#[test]
fn the_layout_report_of_a_template_file_matches_the_installed_one() {
    let built_in = built_in_default().unwrap();
    let profile = built_in.family.default_profile().unwrap();
    let home = Home::new();
    let file = home.write(
        "built-in.docx",
        &built_in.templates[profile.template.as_ref().unwrap()],
    );
    let empty = tempfile::tempdir().unwrap();
    let store = ProfileStore::in_home(empty.path().to_path_buf());
    assert_eq!(
        template_file_layout(&file, &profile).unwrap(),
        template_layout(&store, DEFAULT_PROFILE_ID, None).unwrap()
    );
    // A missing file is an error that names it.
    let missing = home.work().join("missing.docx");
    let error = template_file_layout(&missing, &profile).unwrap_err();
    assert!(error.to_string().contains("missing.docx"), "{error}");
}

/// [`docx_of`] with `Company` set to `company` in its extended properties, shown on the
/// cover by a `DOCPROPERTY` field.
fn company_template(company: &str) -> Vec<u8> {
    let field = format!(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> DOCPROPERTY Company </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>{company}</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
    );
    let bytes = common::rewrite_parts(docx_of(&["TITRE", "{{body}}"]), |name, data| {
        Some(match name {
            "_rels/.rels" => data.replace(
                "</Relationships>",
                r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>"#,
            ),
            "word/document.xml" => data.replace("<w:body>", &format!("<w:body>{field}")),
            _ => data,
        })
    });
    let app = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Company>{company}</Company></Properties>"#
    );
    common::with_part(bytes, "docProps/app.xml", &app)
}

/// Every path that makes a profile from a template gives it one optional field per
/// standard document property, never two for one property, the template's values as
/// defaults; the starter writes those and leaves the others commented out (SPEC §6.1).
#[test]
fn a_new_profile_gets_a_field_per_document_property_with_the_template_values() {
    let home = Home::new();
    let store = home.store();
    let file = home.write("company.docx", company_template("ACME Corp"));
    let proposal = formwork_ops::inspect_template(&file).unwrap().value;
    let info = formwork_ops::FamilyInfo::default();
    formwork_ops::new_profile(&store, &file, "company", "Company", &info, false).unwrap();
    let saved = installed(&store, "company").profile;
    assert_eq!(
        saved.fields.keys().collect::<Vec<_>>(),
        proposal.fields.keys().collect::<Vec<_>>()
    );
    let properties: Vec<String> = (saved.fields.values())
        .filter_map(|field| match &field.target {
            Some(Target::Property(name)) => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        properties,
        [
            "Company",
            "Title",
            "Subject",
            "Author",
            "Keywords",
            "Description",
            "Category",
            "Status",
            "Manager",
            "Abstract",
            "PublishDate",
            "CompanyAddress",
            "CompanyPhone",
            "CompanyFax",
            "CompanyEmail"
        ]
    );
    // The field found on the cover keeps its key; the title's property field reads the
    // key of the title's place.
    let company = &saved.fields["company"];
    assert_eq!(company.default, Some("ACME Corp".into()));
    assert!(!company.required);
    assert_eq!(saved.fields["title-2"].source.as_deref(), Some("title"));
    assert_eq!(saved.fields["subject"].source.as_deref(), Some("subtitle"));
    let starter = formwork_ops::document_starter(&store, "company", None)
        .unwrap()
        .value;
    assert!(starter.contains("\ncompany: ACME Corp\n"), "{starter}");
    assert!(starter.contains("\n# manager: "), "{starter}");
    assert!(!starter.contains("\nmanager:"), "{starter}");

    // A profile saved from a mapping without them gets them too, and the blank one.
    let mut mapping = proposal.clone();
    mapping.id = "mapped".into();
    mapping.fields.retain(|key, _| key == "title");
    formwork_ops::save_profile(&store, &file, mapping, &info, false).unwrap();
    assert_eq!(installed(&store, "mapped").profile.fields.len(), 16);
    let mut blank = built_in_default().unwrap().family;
    blank.id = "blank".into();
    formwork_ops::save_blank_profile(&store, blank, false).unwrap();
    let fields = &installed(&store, "blank").profile.fields;
    assert_eq!(fields["status-2"].target, Some(target("prop:Status")));
    assert_eq!(fields["status-2"].source.as_deref(), Some("status"));
}
