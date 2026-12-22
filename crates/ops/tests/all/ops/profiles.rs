//! Installed profiles: created, saved, listed, exported, imported and removed.

use std::collections::BTreeMap;
use std::fs;

use formwork_core::profile::ProfileStore;
use formwork_ops::{
    Error, FamilyInfo, ImportChoice, ImportOutcome, Mapping, ProfileFilter, add_variant,
    export_profile, export_template, import_profiles, list_profiles, new_profile, profile_name,
    remove_profile, save_blank_profile, save_mapping, save_profile, template_language,
};

use crate::common::{self, CORP, Home, installed, plain_docx, template};
use crate::ops::{already_exists, install_bilingual, usage};

#[test]
fn profiles_are_created_exported_and_imported() {
    let home = Home::new();
    let template_path = home.write("Company Template.docx", template());
    let info = FamilyInfo {
        organization: Some(" ACME ".into()),
        kind: Some("Report".into()),
        lang: Some("fr-FR".into()),
    };
    let created = new_profile(
        &home.store(),
        &template_path,
        "company",
        "Company",
        &info,
        false,
    )
    .unwrap();
    let family = &created.value;
    assert_eq!(family.id, "company");
    assert_eq!(family.organization.as_deref(), Some("ACME"));
    assert_eq!(family.kind.as_deref(), Some("Report"));
    assert_eq!(family.default_lang, "fr");
    assert_eq!(
        family.variants["fr"].template.as_deref(),
        Some("templates/fr.docx")
    );
    assert_eq!(&home.store().load("company").unwrap().family, family);

    let mut edited = family.default_profile().unwrap();
    edited.name = "Edited".into();
    let dotx = home.write("company.dotx", template());
    let saved = save_profile(&home.store(), &dotx, edited, &FamilyInfo::default(), true)
        .unwrap()
        .value;
    // Without a language, the template's: the synthetic template states none.
    assert_eq!(saved.default_lang, "und");
    assert_eq!(
        saved.variants["und"].template.as_deref(),
        Some("templates/und.dotx")
    );
    assert_eq!(installed(&home.store(), "company").profile.name, "Edited");

    let out = home.work().join("shared/company.formwork-profile");
    export_profile(&home.store(), "company", &out, false).unwrap();
    already_exists(export_profile(&home.store(), "company", &out, false), &out);
    export_profile(&home.store(), "company", &out, true).unwrap();
    assert!(matches!(
        export_profile(&home.store(), "nope", &home.work().join("x"), false),
        Err(Error::ProfileNotFound(_))
    ));

    let other = Home::new();
    import_profiles(&other.store(), &out, &BTreeMap::new()).unwrap();
    assert_eq!(other.store().load("company").unwrap().family, saved);

    let junk = home.write("junk.formwork-profile", "not a zip");
    assert!(import_profiles(&home.store(), &junk, &BTreeMap::new()).is_err());
}

#[test]
fn list_profiles_filters_by_organization_kind_and_language() {
    let home = Home::new();
    install_bilingual(&home);
    let ids_of = |filter: ProfileFilter| -> Vec<String> {
        list_profiles(&home.store(), &filter)
            .unwrap()
            .value
            .into_iter()
            .map(|family| family.id)
            .collect()
    };
    assert_eq!(ids_of(ProfileFilter::default()), [CORP, "default", "duo"]);
    let acme = ProfileFilter {
        organization: Some("acme".into()),
        ..ProfileFilter::default()
    };
    assert_eq!(ids_of(acme), ["duo"]);
    let memo = ProfileFilter {
        kind: Some("Memo".into()),
        ..ProfileFilter::default()
    };
    assert!(ids_of(memo).is_empty());
    let english = ProfileFilter {
        lang: Some("en-US".into()),
        ..ProfileFilter::default()
    };
    assert_eq!(ids_of(english), [CORP, "default", "duo"]);
    let french = ProfileFilter {
        lang: Some("fr".into()),
        ..ProfileFilter::default()
    };
    assert_eq!(ids_of(french), ["duo"]);
}

#[test]
fn installed_profiles_are_replaced_only_with_force() {
    let home = Home::new();
    let template_path = home.write("template.docx", template());
    let store = home.store();
    let none = FamilyInfo::default();
    let exists = |result: Result<_, Error>| {
        assert!(
            matches!(&result, Err(Error::ProfileExists(id)) if id == CORP),
            "{result:?}"
        );
    };
    exists(new_profile(&store, &template_path, CORP, "New", &none, false).map(|_| ()));
    let corp = installed(&store, CORP).profile;
    exists(save_profile(&store, &template_path, corp.clone(), &none, false).map(|_| ()));
    let out = home.work().join("corp.formwork-profile");
    export_profile(&store, CORP, &out, false).unwrap();
    // Importing an installed id writes nothing without a choice.
    let none_chosen = import_profiles(&store, &out, &BTreeMap::new()).unwrap();
    assert_eq!(none_chosen.value[0].outcome, ImportOutcome::Conflict);
    assert_eq!(store.load(CORP).unwrap().family.name, "Corporate");

    new_profile(&store, &template_path, CORP, "New", &none, true).unwrap();
    assert_eq!(store.load(CORP).unwrap().family.name, "New");
    let replace = BTreeMap::from([(CORP.to_string(), ImportChoice::Replace)]);
    import_profiles(&store, &out, &replace).unwrap();
    assert_eq!(store.load(CORP).unwrap().family.name, "Corporate");

    // The built-in default is not installed: a first `default` needs no force.
    let fresh = ProfileStore::new(home.root().join("fresh"));
    new_profile(&fresh, &template_path, "default", "Mine", &none, false).unwrap();
    assert_eq!(fresh.load("default").unwrap().family.name, "Mine");
}

#[test]
fn remove_profile_deletes_installed_profiles_and_brings_back_the_built_in_default() {
    let home = Home::new();
    let store = home.store();
    remove_profile(&store, CORP).unwrap();
    assert!(matches!(store.load(CORP), Err(Error::ProfileNotFound(_))));
    assert!(matches!(
        remove_profile(&store, CORP),
        Err(Error::ProfileNotFound(id)) if id == CORP
    ));

    // The installed `default` goes; the built-in one is back, and cannot be removed.
    let installed_default = installed(&store, "default").template;
    remove_profile(&store, "default").unwrap();
    let built_in = installed(&store, "default");
    assert_ne!(built_in.template, installed_default);
    assert_eq!(built_in.profile.name, "Default");
    usage(remove_profile(&store, "default"), "built-in");
    assert!(
        store
            .list()
            .unwrap()
            .value
            .iter()
            .any(|p| p.id == "default")
    );
}

#[test]
fn profile_names_come_from_the_option_then_the_built_in_id_then_the_file() {
    assert_eq!(profile_name("corp", Some("Mine".into()), "Report"), "Mine");
    assert_eq!(profile_name("corp", None, "Report"), "Report");
    // Replacing the built-in default keeps its name.
    assert_eq!(profile_name("default", None, "Report"), "Default");
    assert_eq!(
        profile_name("default", Some("Mine".into()), "Report"),
        "Mine"
    );
}

#[test]
fn save_mapping_keeps_the_template_and_what_the_edit_leaves_out() {
    let home = Home::new();
    let store = home.store();
    let template_path = home.write("company.dotx", template());
    let none = FamilyInfo::default();
    let created = new_profile(&store, &template_path, "company", "Company", &none, false)
        .unwrap()
        .value;
    let mut created = created.default_profile().unwrap();
    created.options.date_format = Some("dd/MM/yyyy".into());
    save_profile(&store, &template_path, created.clone(), &none, true).unwrap();
    let before = installed(&store, "company");

    let mut edited = store.load("company").unwrap().family;
    edited.name = "Edited".into();
    let variant = edited.variants.get_mut("und").unwrap();
    variant.template = Some("ignored.docx".into());
    variant.fields.shift_remove("title");
    let saved = save_mapping(&store, "company", Mapping::Family(edited.clone()), None)
        .unwrap()
        .value;

    assert_eq!(
        saved.variants["und"].template.as_deref(),
        Some("templates/und.dotx")
    );
    let after = installed(&store, "company");
    assert_eq!(after.template, before.template);
    assert_eq!(after.profile.name, "Edited");
    assert_eq!(after.profile.options, created.options);
    assert_eq!(after.profile.body, created.body);
    assert_eq!(after.profile.version_table, created.version_table);
    assert_eq!(after.profile.styles, created.styles);
    assert!(!after.profile.fields.contains_key("title"));

    let mapping = || Mapping::Family(edited.clone());
    assert!(matches!(
        save_mapping(&store, "nope", mapping(), None),
        Err(Error::ProfileNotFound(_))
    ));
    let variant = Mapping::Variant(edited.variants["und"].clone().into());
    assert!(matches!(
        save_mapping(&store, "company", variant, Some("de")),
        Err(Error::Profile(_))
    ));
}

#[test]
fn save_mapping_installs_the_built_in_default_on_its_first_edit() {
    let store = ProfileStore::new(Home::new().root().join("fresh"));
    let mut default = store.load("default").unwrap().family;
    default.output_name = Some("{title}".into());
    save_mapping(&store, "default", Mapping::Family(default), None).unwrap();
    assert!(store.is_installed("default").unwrap());
    assert_eq!(
        installed(&store, "default").profile.output_name.as_deref(),
        Some("{title}")
    );
}

#[test]
fn invalid_fields_are_refused_and_nothing_is_saved() {
    let home = Home::new();
    let store = home.store();
    let corp = installed(&store, CORP).profile;

    let mut empty_key = corp.clone();
    let title = empty_key.fields["title"].clone();
    empty_key.fields.insert(" ".into(), title);
    let mut no_target = corp.clone();
    no_target.fields.get_mut("title").unwrap().target = None;

    for bad in [empty_key, no_target] {
        let mut family = store.load(CORP).unwrap().family;
        family.set_profile("en", bad.clone());
        let mapping = Mapping::Family(family);
        let result = save_mapping(&store, CORP, mapping, None);
        assert!(matches!(result, Err(Error::Profile(_))), "{result:?}");
        let path = home.write("t.docx", template());
        let result = save_profile(&store, &path, bad, &FamilyInfo::default(), true);
        assert!(matches!(result, Err(Error::Profile(_))), "{result:?}");
    }
    assert_eq!(installed(&store, CORP).profile, corp);
}

#[test]
fn a_template_is_exported_unless_the_file_exists() {
    let home = Home::new();
    let store = home.store();
    let out = home.work().join("shared/corp.docx");
    export_template(&store, CORP, None, &out, false).unwrap();
    assert_eq!(
        Some(fs::read(&out).unwrap()),
        installed(&store, CORP).template
    );

    already_exists(export_template(&store, CORP, None, &out, false), &out);
    fs::write(&out, "old").unwrap();
    export_template(&store, CORP, None, &out, true).unwrap();
    assert_ne!(fs::read(&out).unwrap(), b"old");
    assert!(matches!(
        export_template(&store, "nope", None, &home.work().join("x.docx"), false),
        Err(Error::ProfileNotFound(_))
    ));
}

#[test]
fn a_blank_profile_is_saved_in_the_chosen_language_or_not_at_all() {
    let home = Home::new();
    let store = home.store();
    let blank = formwork_core::family::built_in_default().unwrap().family;
    let mut family = blank.clone();
    family.id = "memo".into();
    let variant = family.variants.shift_remove(&blank.default_lang).unwrap();
    family.variants.insert("fr".into(), variant);

    // A default language without its variant fails before anything is written.
    let error = save_blank_profile(&store, family.clone(), false).unwrap_err();
    assert!(matches!(error, Error::Profile(_)), "{error}");
    assert!(!store.is_installed("memo").unwrap());

    family.default_lang = "fr".into();
    let saved = save_blank_profile(&store, family.clone(), false).unwrap();
    assert_eq!(saved.variants.keys().collect::<Vec<_>>(), ["fr"]);
    let installed = store.load("memo").unwrap();
    let built_in = formwork_core::family::built_in_default().unwrap();
    assert_eq!(installed.templates, built_in.templates);
    let template = installed.family.variants["fr"].template.as_ref().unwrap();
    assert!(installed.templates.contains_key(template));

    // An installed id is replaced only with `force`.
    family.name = "Other".into();
    assert!(matches!(
        save_blank_profile(&store, family.clone(), false),
        Err(Error::ProfileExists(id)) if id == "memo"
    ));
    save_blank_profile(&store, family.clone(), true).unwrap();
    assert_eq!(store.load("memo").unwrap().family.name, "Other");

    // The built-in `default` can be replaced by an installed one, which keeps its name.
    let fresh = ProfileStore::new(home.root().join("fresh"));
    family.id = "default".into();
    family.name = profile_name("default", None, "default");
    assert!(!fresh.is_installed("default").unwrap());
    let replaced = save_blank_profile(&fresh, family, false).unwrap();
    assert_eq!(replaced.name, "Default");
    assert!(fresh.is_installed("default").unwrap());
}

#[test]
fn a_blank_profile_does_not_take_the_previews_of_the_built_in() {
    let home = Home::new();
    let store = home.store();
    let mut family = formwork_core::family::built_in_default().unwrap().family;
    family.id = "memo".into();
    save_blank_profile(&store, family, false).unwrap();
    assert!(store.load("memo").unwrap().previews.is_empty());
}

#[test]
fn a_variant_template_is_exported_and_a_template_language_read() {
    let home = Home::new();
    let store = home.store();
    // A template whose default proofing language is German.
    let german = common::rewrite_parts(template(), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replacen(
                "<w:style ",
                r#"<w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="de-DE"/></w:rPr></w:rPrDefault></w:docDefaults><w:style "#,
                1,
            ),
            _ => data,
        })
    });
    let german = home.write("german.docx", german);
    assert_eq!(template_language(&german).unwrap(), "de");
    assert_eq!(
        template_language(&home.write("plain.docx", plain_docx())).unwrap(),
        "und"
    );

    add_variant(&store, CORP, "de", None, Some(&german)).unwrap();
    let out = home.work().join("de.docx");
    export_template(&store, CORP, Some("de-AT"), &out, false).unwrap();
    let package = store.load(CORP).unwrap();
    assert_eq!(
        fs::read(&out).unwrap(),
        package.templates["templates/de.docx"]
    );
    assert!(matches!(
        export_template(&store, CORP, Some("it"), &out, true),
        Err(Error::Profile(_))
    ));
}
