//! Marking in profiles (4.1, TPL-28, TPL-29): a profile keeps the user's template as given
//! and works with a marked copy, which new profiles, languages and replaced templates get
//! by themselves, existing profiles on request, and field edits keep in step. On the
//! synthetic Acme pair.

use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use common::{
    ACME_EN, ACME_FR, Acme, Home, acme, acme_body, convert_acme, minimal_docx, pixel_png,
};
use formwork_core::archive::MEGABYTE;
use formwork_core::family::{Mapping, PreviewRecord, Previews};
use formwork_core::profile::{Field, FieldDefault, Target};
use formwork_ops::{
    BakeRequest, FamilyInfo, ImportChoice, PreviewsAfterMark, ProfileStore, TemplateVersion,
    add_variant, bake_template, edit_profile, export_profile, export_template_as, import_profiles,
    mark_template, new_profile, profile_suggestions, replace_template, restore_template,
    save_profile,
};
use indexmap::IndexMap;

const ACME: &str = "acme";

fn target(text: &str) -> Target {
    text.parse().unwrap()
}

/// Installs the French Acme profile from `texts`; returns the file given.
fn install(home: &Home, id: &str, texts: &Acme, lang: &str) -> (ProfileStore, Vec<u8>) {
    let store = home.store();
    let bytes = acme(texts);
    let file = home.write(&format!("{id}-{lang}.docx"), &bytes);
    let info = FamilyInfo {
        lang: Some(lang.into()),
        ..FamilyInfo::default()
    };
    new_profile(&store, &file, id, "Acme", &info, false).unwrap();
    (store, bytes)
}

/// The tags `formwork:<key>` of the marks of `template`, sorted.
fn tags(template: &[u8]) -> Vec<String> {
    let mut tags: Vec<String> = formwork_docx::template_places(template)
        .unwrap()
        .into_iter()
        .filter_map(|place| match place.target {
            Target::ContentControl(tag) if tag.starts_with("formwork:") => Some(tag),
            _ => None,
        })
        .collect();
    tags.sort();
    tags
}

fn template_of(store: &ProfileStore, lang: &str) -> Vec<u8> {
    let package = store.load(ACME).unwrap();
    let path = package.family.variants[lang].template.clone().unwrap();
    package.templates[&path].clone()
}

fn original_of(store: &ProfileStore, lang: &str) -> Option<Vec<u8>> {
    let package = store.load(ACME).unwrap();
    let path = package.family.variants[lang].original.clone()?;
    package.unknown_files.get(&path).cloned()
}

const TEXT_KEYS: [&str; 4] = ["title", "version", "nom-et-role", "date"];

/// The tags of the marks the fields of [`TEXT_KEYS`] give, sorted.
fn text_tags() -> Vec<String> {
    let mut tags: Vec<String> = TEXT_KEYS.map(|key| format!("formwork:{key}")).into();
    tags.sort();
    tags
}

#[test]
fn tpl_28_a_new_profile_keeps_the_original_and_marks_its_copy() {
    let home = Home::new();
    let (store, given) = install(&home, ACME, &ACME_FR, "fr");
    let package = store.load(ACME).unwrap();
    let fr = &package.family.variants["fr"];
    assert_eq!(fr.original.as_deref(), Some("originals/fr.docx"));
    assert_eq!(original_of(&store, "fr"), Some(given.clone()));
    let marked = template_of(&store, "fr");
    assert_ne!(marked, given);
    assert_eq!(tags(&marked), text_tags());
    for key in TEXT_KEYS {
        assert_eq!(
            fr.fields[key].target,
            Some(target(&format!("cc:formwork:{key}")))
        );
    }
    // A checkbox group keeps its `choice:` target (D1).
    assert_eq!(
        fr.fields["accessibilite"].target,
        Some(target("choice:Accessibilité"))
    );
    // The marked copy fills as the plain one did.
    let (text, warnings) = convert_acme(&home, &store, "Limitée", "fr");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(
        text.contains("Annual plan") && !text.contains("TITRE"),
        "{text}"
    );
    assert!(text.contains("[X] Limitée"), "{text}");
}

#[test]
fn tpl_28_add_en_plain_and_add_en_marked() {
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    let english = acme(&ACME_EN);
    let file = home.write("acme-en.docx", &english);
    let added = add_variant(&store, ACME, "en", Some("fr"), Some(&file)).unwrap();
    let report = added.value.report.unwrap();
    assert_eq!(report.marked, TEXT_KEYS, "{report:?}");
    assert_eq!(original_of(&store, "en"), Some(english.clone()));
    let en = template_of(&store, "en");
    assert_eq!(tags(&en), tags(&template_of(&store, "fr")));
    assert!(profile_suggestions(&store, ACME).unwrap()["en"].is_empty());

    // The marked copy of the English variant, given to a second profile as it is.
    let out = home.work().join("marked-en.docx");
    export_template_as(
        &store,
        ACME,
        Some("en"),
        TemplateVersion::Marked,
        &out,
        false,
    )
    .unwrap();
    let (second, _) = install(&home, "acme2", &ACME_FR, "fr");
    let marked = out.clone();
    let added = add_variant(&second, "acme2", "en", Some("fr"), Some(&marked)).unwrap();
    let report = added.value.report.unwrap();
    // The marks of the file are used as they are: found by tag, nothing re-marked, and no
    // noise suggestion for the places the fields already use.
    assert!(report.marked.is_empty(), "{report:?}");
    assert_eq!(common::place_keys(&report.found), TEXT_KEYS);
    assert!(
        report.lost.is_empty() && report.new.is_empty(),
        "{report:?}"
    );
    assert_eq!(report.matched.len(), 1, "the checkbox group, by position");
    let package = second.load("acme2").unwrap();
    assert_eq!(
        package.unknown_files["originals/en.docx"],
        fs::read(&out).unwrap()
    );
    assert!(profile_suggestions(&second, "acme2").unwrap()["en"].is_empty());
}

#[test]
fn tpl_28_replace_with_a_plain_or_a_marked_version() {
    let home = Home::new();
    let (store, first) = install(&home, ACME, &ACME_FR, "fr");
    let before = fs::read(home.root().join("profiles/acme.formwork-profile")).unwrap();

    // A new company version: a paragraph more, the same fields.
    let version = minimal_docx(&acme_body(
        &ACME_FR,
        "<w:p><w:r><w:t>Acme</w:t></w:r></w:p>",
    ));
    let file = home.write("new-fr.docx", &version);
    let dry = replace_template(&store, ACME, Some("fr"), &file, true).unwrap();
    assert_eq!(dry.value.report.marked, TEXT_KEYS);
    assert_eq!(
        fs::read(home.root().join("profiles/acme.formwork-profile")).unwrap(),
        before,
        "a dry run writes nothing"
    );
    let replaced = replace_template(&store, ACME, Some("fr"), &file, false).unwrap();
    let report = &replaced.value.report;
    assert_eq!(report.marked, TEXT_KEYS);
    assert!(
        report.lost.is_empty() && report.new.is_empty(),
        "{report:?}"
    );
    // Every field is found, the checkbox group by its label.
    assert_eq!(
        common::place_keys(&report.found),
        [TEXT_KEYS.as_slice(), &["accessibilite"]].concat()
    );
    assert_eq!(original_of(&store, "fr"), Some(version.clone()));
    assert_eq!(tags(&template_of(&store, "fr")).len(), 4);
    // The way back puts the old template and its original back, byte for byte.
    restore_template(&store, ACME, Some("fr")).unwrap();
    assert_eq!(
        fs::read(home.root().join("profiles/acme.formwork-profile")).unwrap(),
        before
    );
    assert_eq!(original_of(&store, "fr"), Some(first));

    // The same version, marked by another profile: used as it is, found by tag.
    let (other, _) = install(&home, "acme3", &ACME_FR, "fr");
    let marked = home.work().join("marked-fr.docx");
    export_template_as(
        &other,
        "acme3",
        None,
        TemplateVersion::Marked,
        &marked,
        false,
    )
    .unwrap();
    let replaced = replace_template(&store, ACME, Some("fr"), &marked, false).unwrap();
    let report = &replaced.value.report;
    assert!(report.marked.is_empty(), "{report:?}");
    assert!(
        report.lost.is_empty() && report.new.is_empty(),
        "{report:?}"
    );
    assert_eq!(common::place_keys(&report.found).len(), 5, "{report:?}");
    assert_eq!(original_of(&store, "fr"), Some(fs::read(&marked).unwrap()));
}

#[test]
fn tpl_28_replace_with_a_translated_plain_template_pairs_the_old_marks() {
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    let file = home.write("acme-en.docx", acme(&ACME_EN));
    let replaced = replace_template(&store, ACME, Some("fr"), &file, false).unwrap();
    let report = &replaced.value.report;
    // The sample texts of the old marks are paired with the new template by position.
    assert_eq!(report.matched.len(), 4, "{report:?}");
    assert!(
        report.lost.is_empty() && report.new.is_empty(),
        "{report:?}"
    );
    assert_eq!(report.marked, TEXT_KEYS);
    let (text, _) = convert_acme(&home, &store, "Restricted", "fr");
    assert!(
        text.contains("Annual plan") && text.contains("[X] Restricted"),
        "{text}"
    );
}

/// The package with `edit` applied to the fields of the French variant, saved by a mapping.
fn edit_fields(store: &ProfileStore, edit: impl FnOnce(&mut IndexMap<String, Field>)) {
    let mut family = store.load(ACME).unwrap().family;
    edit(&mut family.variants.get_mut("fr").unwrap().fields);
    edit_profile(store, ACME, Some(Mapping::Family(family)), None, None).unwrap();
}

#[test]
fn tpl_29_a_key_rename_retags_the_mark() {
    let home = Home::new();
    let (store, given) = install(&home, ACME, &ACME_FR, "fr");
    edit_fields(&store, |fields| {
        *fields = fields
            .iter()
            .map(|(key, field)| {
                let key = if key == "title" { "heading" } else { key };
                (key.to_owned(), field.clone())
            })
            .collect();
    });
    let tags = tags(&template_of(&store, "fr"));
    assert!(!tags.contains(&"formwork:title".to_owned()), "{tags:?}");
    assert!(tags.contains(&"formwork:heading".to_owned()), "{tags:?}");
    // The edit followed the field: the saved target is the new tag.
    let fields = store.load(ACME).unwrap().family.variants["fr"]
        .fields
        .clone();
    assert_eq!(
        fields["heading"].target,
        Some(target("cc:formwork:heading"))
    );
    assert_eq!(original_of(&store, "fr"), Some(given));
}

#[test]
fn tpl_29_a_format_and_options_change_rewrites_the_marks() {
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    let before = template_of(&store, "fr");
    edit_fields(&store, |fields| {
        fields["date"].format = Some("yyyy-MM-dd".into());
    });
    let after = template_of(&store, "fr");
    assert_ne!(before, after, "the date picker takes the new format");
    let xml = part(&after, "word/document.xml");
    assert!(xml.contains(r#"w:dateFormat w:val="yyyy-MM-dd""#), "{xml}");
    // The same fields again change nothing.
    edit_fields(&store, |_| {});
    assert_eq!(template_of(&store, "fr"), after);
}

#[test]
fn tpl_41_a_field_of_several_values_with_options_keeps_a_multi_line_text_mark() {
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    // The properties of the title mark in the saved template.
    let title_pr = |store: &ProfileStore| {
        let xml = part(&template_of(store, "fr"), "word/document.xml");
        let tag = xml.find(r#"<w:tag w:val="formwork:title"/>"#).unwrap();
        xml[tag..tag + xml[tag..].find("</w:sdtPr>").unwrap()].to_owned()
    };
    edit_fields(&store, |fields| {
        fields["title"].options = vec!["Plan".into(), "Budget".into()];
        fields["title"].multiple = true;
    });
    let pr = title_pr(&store);
    assert!(pr.contains(r#"<w:text w:multiLine="1"/>"#), "{pr}");
    assert!(!pr.contains("w:dropDownList"), "{pr}");
    // One value again: the mark becomes a drop-down list of the options.
    edit_fields(&store, |fields| fields["title"].multiple = false);
    let pr = title_pr(&store);
    assert!(
        pr.contains(r#"<w:dropDownList><w:listItem w:displayText="Plan""#),
        "{pr}"
    );
}

fn part(docx: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
    std::io::read_to_string(zip.by_name(name).unwrap()).unwrap()
}

/// An Acme template whose signature placeholder is in two cells.
fn two_signatures() -> Vec<u8> {
    let body = acme_body(&ACME_FR, "").replacen(">Date</w:t>", ">Prénom NOM et rôle</w:t>", 1);
    minimal_docx(&body)
}

#[test]
fn tpl_29_a_place_split_into_its_own_field_moves_the_marks() {
    let home = Home::new();
    let store = home.store();
    let file = home.write("acme-fr.docx", two_signatures());
    // One field fills both cells.
    let mut profile = formwork_ops::inspect_template(&file).unwrap().value;
    profile.id = ACME.into();
    profile.name = "Acme".into();
    profile.fields = IndexMap::from([(
        "signature".to_owned(),
        Field {
            target: Some(target("text:Prénom NOM et rôle")),
            ..Field::default()
        },
    )]);
    let info = FamilyInfo {
        lang: Some("fr".into()),
        ..FamilyInfo::default()
    };
    save_profile(&store, &file, profile, &info, false).unwrap();
    // Both cells carry the mark, which the places list one by one.
    assert_eq!(
        tags(&template_of(&store, "fr")),
        ["formwork:signature#1", "formwork:signature#2"]
    );

    // The editor splits it: one field for each cell.
    edit_fields(&store, |fields| {
        let field = fields.shift_remove("signature").unwrap();
        for (key, n) in [("owner", 1), ("approver", 2)] {
            let target = format!("text:Prénom NOM et rôle#{n}");
            let target = Some(target.parse().unwrap());
            fields.insert(
                key.into(),
                Field {
                    target,
                    ..field.clone()
                },
            );
        }
    });
    assert_eq!(
        tags(&template_of(&store, "fr")),
        ["formwork:approver", "formwork:owner"]
    );
    let fields = store.load(ACME).unwrap().family.variants["fr"]
        .fields
        .clone();
    assert_eq!(fields["owner"].target, Some(target("cc:formwork:owner")));
    assert_eq!(
        fields["approver"].target,
        Some(target("cc:formwork:approver"))
    );
    // Each cell takes its own value.
    let input = home.write(
        "signed.md",
        "---\nprofile: acme\ntitle: Plan\nowner: Ada Martin\napprover: Bo Lin\n---\n\nBody.\n",
    );
    let request = formwork_ops::ConvertRequest {
        input,
        ..formwork_ops::ConvertRequest::default()
    };
    let done = formwork_ops::convert(&store, &request).unwrap();
    let text = common::docx_text(&done.value.output);
    let owner = text.find("Ada Martin").expect(&text);
    let approver = text.find("Bo Lin").expect(&text);
    assert!(owner < approver, "{text}");
}

#[test]
fn tpl_29_a_marked_field_in_two_places_is_split_by_control() {
    let home = Home::new();
    let store = home.store();
    let given = two_signatures();
    let file = home.write("acme-fr.docx", given.clone());
    let mut profile = formwork_ops::inspect_template(&file).unwrap().value;
    profile.id = ACME.into();
    profile.name = "Acme".into();
    profile.fields = IndexMap::from([(
        "signature".to_owned(),
        Field {
            label: Some("Signature".into()),
            target: Some(target("text:Prénom NOM et rôle")),
            ..Field::default()
        },
    )]);
    let info = FamilyInfo {
        lang: Some("fr".into()),
        ..FamilyInfo::default()
    };
    save_profile(&store, &file, profile, &info, false).unwrap();
    // Marked once, both cells carry the mark: the editor sees one place for each.
    let places = formwork_ops::profile_places(&store, ACME, Some("fr")).unwrap();
    let cells: Vec<_> = places
        .iter()
        .filter(|p| {
            p.place
                .target
                .to_string()
                .starts_with("cc:formwork:signature")
        })
        .map(|p| (p.place.target.to_string(), p.used_by.clone()))
        .collect();
    assert_eq!(
        cells,
        [
            (
                "cc:formwork:signature#1".to_owned(),
                vec!["signature".to_owned()]
            ),
            (
                "cc:formwork:signature#2".to_owned(),
                vec!["signature".to_owned()]
            ),
        ]
    );

    // The editor splits it: one field for each control.
    edit_fields(&store, |fields| {
        let field = fields.shift_remove("signature").unwrap();
        for (key, n) in [("signature", 1), ("signature-2", 2)] {
            let target = Some(format!("cc:formwork:signature#{n}").parse().unwrap());
            fields.insert(
                key.into(),
                Field {
                    target,
                    ..field.clone()
                },
            );
        }
    });
    assert_eq!(
        tags(&template_of(&store, "fr")),
        ["formwork:signature", "formwork:signature-2"]
    );
    let saved = |store: &ProfileStore| {
        store.load(ACME).unwrap().family.variants["fr"]
            .fields
            .clone()
    };
    let fields = saved(&store);
    assert_eq!(
        fields["signature"].target,
        Some(target("cc:formwork:signature"))
    );
    assert_eq!(
        fields["signature-2"].target,
        Some(target("cc:formwork:signature-2"))
    );
    let marked = template_of(&store, "fr");

    // A second save changes nothing, and the original stays as it was given.
    edit_fields(&store, |_| {});
    assert_eq!(template_of(&store, "fr"), marked);
    assert_eq!(saved(&store), fields);
    assert_eq!(original_of(&store, "fr"), Some(given));

    // Each cell takes its own value.
    let input = home.write(
        "signed.md",
        "---\nprofile: acme\ntitle: Plan\nsignature: Ada Martin\nsignature-2: Bo Lin\n---\n\nBody.\n",
    );
    let request = formwork_ops::ConvertRequest {
        input,
        ..formwork_ops::ConvertRequest::default()
    };
    let done = formwork_ops::convert(&store, &request).unwrap();
    let text = common::docx_text(&done.value.output);
    let first = text.find("Ada Martin").expect(&text);
    let second = text.find("Bo Lin").expect(&text);
    assert!(first < second, "{text}");
}

/// The package of the French Acme profile as an older Formwork wrote it: no original, the
/// template as the user gave it, fields on their texts.
fn legacy_profile(home: &Home) -> (ProfileStore, Vec<u8>) {
    let (store, given) = install(home, ACME, &ACME_FR, "fr");
    let mut package = store.load(ACME).unwrap();
    package.unknown_files.clear();
    package.family.variants["fr"].original = None;
    package
        .templates
        .insert("templates/fr.docx".into(), given.clone());
    let fields = &mut package.family.variants["fr"].fields;
    for (key, text) in [
        ("title", "TITRE"),
        ("version", "x.yz"),
        ("nom-et-role", "Prénom NOM et rôle"),
        ("date", "JJ/MM/AAAA"),
    ] {
        fields[key].target = Some(target(&format!("text:{text}")));
    }
    store.save(&package).unwrap();
    (store, given)
}

#[test]
fn tpl_28_an_existing_profile_is_marked_on_request_only() {
    let home = Home::new();
    let (store, given) = legacy_profile(&home);
    // An edit of its fields never marks it.
    edit_fields(&store, |fields| {
        fields["title"].label = Some("Heading".into())
    });
    assert_eq!(template_of(&store, "fr"), given);
    assert_eq!(original_of(&store, "fr"), None);

    let file = home.root().join("profiles/acme.formwork-profile");
    let saved = fs::read(&file).unwrap();
    let dry = mark_template(&store, ACME, None, true).unwrap().value;
    assert_eq!(dry.marked, TEXT_KEYS);
    assert!(dry.changed && dry.original_stored);
    assert_eq!(fs::read(&file).unwrap(), saved, "a dry run writes nothing");

    let marked = mark_template(&store, ACME, Some("fr"), false)
        .unwrap()
        .value;
    assert_eq!(marked.marked, TEXT_KEYS);
    assert_eq!(original_of(&store, "fr"), Some(given.clone()));
    assert_eq!(tags(&template_of(&store, "fr")).len(), 4);
    let (text, warnings) = convert_acme(&home, &store, "Libre", "fr");
    assert!(
        warnings.is_empty() && text.contains("Annual plan"),
        "{warnings:?}"
    );

    // Marking again changes nothing, and the original is still the user's file.
    let again = mark_template(&store, ACME, None, false).unwrap().value;
    assert!(!again.changed && !again.original_stored, "{again:?}");
    assert_eq!(original_of(&store, "fr"), Some(given));
}

#[test]
fn tpl_28_marking_keeps_current_previews_current() {
    let home = Home::new();
    let (store, _) = legacy_profile(&home);
    let mut package = store.load(ACME).unwrap();
    let record = PreviewRecord {
        pages: 1,
        engine: "word".into(),
        date: "2026-12-04T10:00:00".into(),
        hash: Some(package.word_hash().unwrap()),
    };
    let previews = Previews {
        record,
        images: vec![pixel_png()],
    };
    package.previews.insert("fr".into(), previews);
    store.save(&package).unwrap();

    let marked = mark_template(&store, ACME, None, false).unwrap().value;
    assert_eq!(marked.previews, PreviewsAfterMark::Kept);
    let package = store.load(ACME).unwrap();
    assert_eq!(
        package.previews["fr"].record.hash.as_deref(),
        Some(package.word_hash().unwrap().as_str())
    );
}

#[test]
fn tpl_28_the_original_stays_byte_for_byte_through_every_change() {
    let home = Home::new();
    let (store, given) = legacy_profile(&home);
    let mut seen = BTreeMap::new();
    let mut check = |step: &str, store: &ProfileStore| {
        seen.insert(
            step.to_owned(),
            original_of(store, "fr") == Some(given.clone()),
        );
    };
    mark_template(&store, ACME, None, false).unwrap();
    check("mark", &store);
    edit_fields(&store, |fields| {
        fields["date"].format = Some("MM/yyyy".into())
    });
    check("remark", &store);
    export_profile(&store, ACME, &home.work().join("a.formwork-profile"), false).unwrap();

    // A bake rewrites the marked copy, not the original.
    let mut package = store.load(ACME).unwrap();
    package.family.variants["fr"].layout =
        serde_json::from_value(serde_json::json!({ "widow_control": false })).unwrap();
    store.save(&package).unwrap();
    let outcome = bake_template(&store, ACME, &BakeRequest::default())
        .unwrap()
        .value;
    assert!(!outcome.bake.changes.is_empty(), "{:?}", outcome.bake);
    check("bake", &store);
    assert_eq!(
        tags(&template_of(&store, "fr")).len(),
        4,
        "the bake keeps the marks"
    );

    // A replace takes the new file as the original, and the way back gives this one.
    let other = home.write("other.docx", acme(&ACME_EN));
    replace_template(&store, ACME, None, &other, false).unwrap();
    assert_eq!(original_of(&store, "fr"), Some(acme(&ACME_EN)));
    restore_template(&store, ACME, None).unwrap();
    check("restore", &store);
    assert!(seen.values().all(|kept| *kept), "{seen:?}");
}

#[test]
fn tpl_28_an_export_and_an_import_keep_the_original() {
    let home = Home::new();
    let (store, given) = install(&home, ACME, &ACME_FR, "fr");
    let out = home.work().join("acme.formwork-profile");
    export_profile(&store, ACME, &out, false).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let target_store = ProfileStore::new(elsewhere.path().join("profiles"));
    import_profiles(
        &target_store,
        &out,
        &BTreeMap::<String, ImportChoice>::new(),
    )
    .unwrap();
    let package = target_store.load(ACME).unwrap();
    assert_eq!(
        package.family.variants["fr"].original.as_deref(),
        Some("originals/fr.docx")
    );
    assert_eq!(package.unknown_files["originals/fr.docx"], given);
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
}

#[test]
fn tpl_28_export_template_gives_the_marked_copy_or_the_original() {
    let home = Home::new();
    let (store, given) = install(&home, ACME, &ACME_FR, "fr");
    let out = |name: &str| -> PathBuf { home.work().join(name) };
    export_template_as(
        &store,
        ACME,
        None,
        TemplateVersion::Original,
        &out("o.docx"),
        false,
    )
    .unwrap();
    assert_eq!(fs::read(out("o.docx")).unwrap(), given);
    export_template_as(
        &store,
        ACME,
        None,
        TemplateVersion::Marked,
        &out("m.docx"),
        false,
    )
    .unwrap();
    assert_eq!(fs::read(out("m.docx")).unwrap(), template_of(&store, "fr"));
    let exists = export_template_as(
        &store,
        ACME,
        None,
        TemplateVersion::Marked,
        &out("m.docx"),
        false,
    );
    assert!(exists.is_err());

    // A variant that lost its original (PRF-11) gives its template without marks.
    let mut package = store.load(ACME).unwrap();
    package.unknown_files.clear();
    package.family.variants["fr"].original = None;
    store.save(&package).unwrap();
    let done = export_template_as(
        &store,
        ACME,
        None,
        TemplateVersion::Original,
        &out("lost.docx"),
        false,
    )
    .unwrap();
    assert_eq!(
        done.warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["PRF-11"]
    );
    assert!(tags(&fs::read(out("lost.docx")).unwrap()).is_empty());
}

#[test]
fn prf_10_a_save_past_80_percent_of_the_unknown_files_bound_warns() {
    let home = Home::new();
    let (store, _) = legacy_profile(&home);
    let mut package = store.load(ACME).unwrap();
    // Theme files and originals share the 64 MB that Formwork 4.0 keeps.
    package
        .unknown_files
        .insert("misc/blob.bin".into(), vec![0; 52 * MEGABYTE as usize]);
    store.save(&package).unwrap();
    let marked = mark_template(&store, ACME, None, true).unwrap();
    let ids: Vec<&str> = marked.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["PRF-10"], "{:?}", marked.warnings);
    let small = Home::new();
    let (store, _) = legacy_profile(&small);
    let marked = mark_template(&store, ACME, None, true).unwrap();
    assert!(marked.warnings.is_empty(), "{:?}", marked.warnings);
}

#[test]
fn tpl_28_a_profile_with_the_default_value_keeps_it_when_marked() {
    // The marked copy writes the same document: an option default still checks its box.
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    let mut package = store.load(ACME).unwrap();
    package.family.variants["fr"].fields["accessibilite"].default =
        Some(FieldDefault::Fixed("Groupe".into()));
    store.save(&package).unwrap();
    let input = home.write("d.md", "---\nprofile: acme\ntitle: Plan\n---\n\nBody.\n");
    let request = formwork_ops::ConvertRequest {
        input,
        ..formwork_ops::ConvertRequest::default()
    };
    let done = formwork_ops::convert(&store, &request).unwrap();
    assert!(common::docx_text(&done.value.output).contains("[X] Groupe"));
}

#[test]
fn tpl_20_a_field_lost_in_a_replace_keeps_its_mark_as_target() {
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    // The new template has another structure: no place is at the position of a field.
    let before = r#"<w:p><w:r><w:t>Acme</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>Ref</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let file = home.write("other.docx", minimal_docx(&acme_body(&ACME_EN, before)));
    let replaced = replace_template(&store, ACME, None, &file, false).unwrap();
    let report = &replaced.value.report;
    assert_eq!(report.lost.len(), 4, "{report:?}");
    // Only `version`, whose text is there, is found and marked.
    assert_eq!(report.marked, ["version"], "{report:?}");
    let fields = store.load(ACME).unwrap().family.variants["fr"]
        .fields
        .clone();
    assert!(fields["title"].disabled);
    assert_eq!(fields["title"].target, Some(target("cc:formwork:title")));
    assert_eq!(report.lost[0].target, target("cc:formwork:title"));
}

/// `bytes`, a package, without what Formwork 4.0 does not read: the `original:` keys of
/// its `profile.yaml` and the `originals/` entries (a 4.0 that kept them converts as if
/// it had not).
fn without_originals(bytes: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut data).unwrap();
        if name.starts_with("originals/") {
            continue;
        }
        if name == "profile.yaml" {
            let yaml = String::from_utf8(data).unwrap();
            let kept: Vec<&str> = yaml.lines().filter(|l| !l.contains("original:")).collect();
            data = kept.join("\n").into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn prf_06_a_marked_profile_converts_without_what_formwork_4_0_ignores() {
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    let file = home.root().join("profiles/acme.formwork-profile");
    let package = fs::read(&file).unwrap();
    let (with, warnings) = convert_acme(&home, &store, "Limitée", "fr");
    assert!(warnings.is_empty(), "{warnings:?}");

    // The targets are `cc:` ones that every version fills; the new keys are `original:`
    // alone, and its file sits in a folder 4.0 keeps as unknown.
    let plain = without_originals(&package);
    assert_ne!(plain, package);
    fs::write(&file, plain).unwrap();
    fs::remove_file(home.work().join("fr-Limitée.docx")).unwrap();
    let (without, warnings) = convert_acme(&home, &store, "Limitée", "fr");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(without, with);
    let yaml = part(&package, "profile.yaml");
    assert!(yaml.contains("original: originals/fr.docx"), "{yaml}");
    assert!(
        !yaml.contains("original_") && !yaml.contains("marks"),
        "{yaml}"
    );
}

/// Replaces the template of the French Acme profile by one where no place is at the
/// position of a field but `Acme` (the paragraph `title` can be placed on again).
fn replace_losing_fields(home: &Home, store: &ProfileStore) {
    let before = r#"<w:p><w:r><w:t>Acme</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>Ref</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let file = home.write("other.docx", minimal_docx(&acme_body(&ACME_EN, before)));
    replace_template(store, ACME, None, &file, false).unwrap();
}

/// Places the lost field `title` again on the text `Acme`, as a save does.
fn fix_title(store: &ProfileStore) {
    edit_fields(store, |fields| {
        let title = fields.get_mut("title").unwrap();
        title.disabled = false;
        title.target = Some(target("text:Acme"));
    });
}

#[test]
fn tpl_23_fixing_a_field_after_a_replace_keeps_the_way_back() {
    let home = Home::new();
    let (store, first) = install(&home, ACME, &ACME_FR, "fr");
    let path = home.root().join("profiles/acme.formwork-profile");
    let before = fs::read(&path).unwrap();
    replace_losing_fields(&home, &store);
    let replaced = template_of(&store, "fr");
    fix_title(&store);
    assert_ne!(template_of(&store, "fr"), replaced, "the fix re-marks");
    assert!(
        formwork_ops::check_template(&store, ACME, None)
            .unwrap()
            .pending
    );
    restore_template(&store, ACME, Some("fr")).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(original_of(&store, "fr"), Some(first));
}

#[test]
fn tpl_23_a_replace_stays_pending_after_a_field_fix_and_is_accepted() {
    let home = Home::new();
    let (store, _) = install(&home, ACME, &ACME_FR, "fr");
    replace_losing_fields(&home, &store);
    fix_title(&store);
    formwork_ops::accept_template(&store, ACME, Some("fr")).unwrap();
    assert!(
        !formwork_ops::check_template(&store, ACME, None)
            .unwrap()
            .pending
    );
    assert!(restore_template(&store, ACME, Some("fr")).is_err());
}

#[test]
fn tpl_22_a_field_marked_in_two_places_is_found_after_a_replace() {
    let home = Home::new();
    let store = home.store();
    let file = home.write("acme-fr.docx", two_signatures());
    let mut profile = formwork_ops::inspect_template(&file).unwrap().value;
    profile.id = ACME.into();
    profile.name = "Acme".into();
    profile.fields = IndexMap::from([(
        "signature".to_owned(),
        Field {
            target: Some(target("text:Prénom NOM et rôle")),
            ..Field::default()
        },
    )]);
    let info = FamilyInfo {
        lang: Some("fr".into()),
        ..FamilyInfo::default()
    };
    save_profile(&store, &file, profile, &info, false).unwrap();
    let body = acme_body(&ACME_FR, "<w:p><w:r><w:t>Acme</w:t></w:r></w:p>").replacen(
        ">Date</w:t>",
        ">Prénom NOM et rôle</w:t>",
        1,
    );
    let new = home.write("new-fr.docx", minimal_docx(&body));
    let replaced = replace_template(&store, ACME, Some("fr"), &new, false).unwrap();
    let report = &replaced.value.report;
    assert!(report.lost.is_empty(), "{report:?}");
    assert!(
        report.found.iter().any(|f| f.key == "signature"),
        "{report:?}"
    );
    assert_eq!(
        tags(&template_of(&store, "fr")),
        ["formwork:signature#1", "formwork:signature#2"]
    );
}

#[test]
fn prf_11_marking_after_a_formwork_4_0_replace_takes_the_template_as_original() {
    let home = Home::new();
    let (store, first) = install(&home, ACME, &ACME_FR, "fr");
    // Formwork 4.0 swaps the template and keeps the original.
    let version = minimal_docx(&acme_body(
        &ACME_FR,
        "<w:p><w:r><w:t>Acme</w:t></w:r></w:p>",
    ));
    let mut package = store.load(ACME).unwrap();
    let path = package.family.variants["fr"].template.clone().unwrap();
    package.templates.insert(path, version.clone());
    store.save(&package).unwrap();
    assert!(tags(&template_of(&store, "fr")).is_empty());

    let marked = mark_template(&store, ACME, Some("fr"), false).unwrap();
    assert!(marked.value.changed && marked.value.original_stored);
    assert!(
        marked.warnings.iter().any(|w| w.id == "PRF-11"),
        "{:?}",
        marked.warnings
    );
    assert_eq!(original_of(&store, "fr"), Some(version));
    assert_ne!(original_of(&store, "fr"), Some(first));
    // The fields whose marks are gone are disabled and listed, to be placed again.
    let lost = marked.warnings.iter().filter(|w| w.id == "TPL-20").count();
    assert_eq!(lost, TEXT_KEYS.len(), "{:?}", marked.warnings);
    let fields = store.load(ACME).unwrap().family.variants["fr"]
        .fields
        .clone();
    assert!(fields["title"].disabled);
    assert!(marked.value.marked.is_empty());

    // A second run finds the template as the original: nothing changes, no warning.
    let again = mark_template(&store, ACME, Some("fr"), false).unwrap();
    assert!(
        !again.value.changed && !again.value.original_stored,
        "{again:?}"
    );
    assert!(again.warnings.iter().all(|w| w.id != "PRF-11"));
}

#[test]
fn tpl_29_a_numbered_mark_is_refused_on_an_unmarked_variant() {
    let home = Home::new();
    let (store, _) = legacy_profile(&home);
    let mut family = store.load(ACME).unwrap().family;
    let fields = &mut family.variants.get_mut("fr").unwrap().fields;
    fields.get_mut("title").unwrap().target = Some(target("cc:formwork:title#2"));
    let err = edit_profile(&store, ACME, Some(Mapping::Family(family)), None, None).unwrap_err();
    assert!(err.to_string().contains("not marked"), "{err}");
}
