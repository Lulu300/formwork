//! A template replace checks the new template, and keeps the previous one until the user
//! accepts the new one or goes back to it (TPL-23). On synthetic Acme templates.

use crate::common;

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use common::{ACME_EN, ACME_FR, CORP, Home, acme, docx_of, docx_with_body};
use formwork_core::profile::BodyStart;
use std::collections::BTreeMap;

use formwork_ops::{
    CheckFix, Error, FamilyInfo, ImportChoice, TemplateCheck, accept_template, add_variant,
    check_template, export_profile, export_profiles, import_profiles, new_profile,
    pending_templates, remove_variant, replace_template, restore_template,
};

const ACME: &str = "acme";

/// The installed package file of profile `id`.
fn package_file(home: &Home, id: &str) -> PathBuf {
    home.root()
        .join("profiles")
        .join(format!("{id}.formwork-profile"))
}

/// The IDs of the problems of `check`, with their fix.
fn problems(check: &TemplateCheck) -> Vec<(&str, Option<CheckFix>)> {
    check
        .problems
        .iter()
        .map(|problem| (problem.warning.id, problem.fix.clone()))
        .collect()
}

/// The names of the entries of a zip file.
fn entries(bytes: &[u8]) -> Vec<String> {
    let archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect()
}

/// A template with the title, a table of contents and a sample heading; without the
/// table of contents with `toc` false.
fn toc_template(toc: bool) -> Vec<u8> {
    let p = |text: &str| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>");
    let contents = r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent><w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Sample entry</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:sdtContent></w:sdt>"#;
    let heading = r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Sample heading</w:t></w:r></w:p>"#;
    let toc = if toc { contents } else { "" };
    docx_with_body(&format!("{}{toc}{heading}{}", p("TITLE"), p("Sample text")))
}

/// The key of the usage error of `result`.
fn usage<T: std::fmt::Debug>(result: Result<T, Error>) -> &'static str {
    match result {
        Err(error @ Error::Usage(_)) => error.text().key(),
        other => panic!("expected Usage, got {other:?}"),
    }
}

/// Installs the French Acme profile as `inspect` proposes it.
fn install_acme(home: &Home, template: Vec<u8>) {
    let file = home.write("acme-fr.docx", template);
    let info = FamilyInfo {
        lang: Some("fr".into()),
        ..FamilyInfo::default()
    };
    new_profile(&home.store(), &file, ACME, "Acme", &info, false).unwrap();
}

#[test]
fn tpl_23_a_good_replace_checks_clean_and_accepting_deletes_the_previous_template() {
    let home = Home::new();
    let store = home.store();
    // The same places, with one more paragraph.
    let file = home.write(
        "new.docx",
        docx_of(&[
            "TITRE",
            "Version x.yz",
            "Access: ACCESS",
            "Acme",
            "{{body}}",
        ]),
    );
    let dry = replace_template(&store, CORP, None, &file, true).unwrap();
    assert_eq!(problems(&dry.value.check), []);
    assert!(dry.value.check.preview);
    assert!(!dry.value.check.pending, "a dry run keeps nothing");
    assert!(pending_templates(&store, CORP).unwrap().is_empty());

    let replaced = replace_template(&store, CORP, None, &file, false).unwrap();
    let check = &replaced.value.check;
    assert_eq!(problems(check), []);
    assert!(check.preview && check.pending);
    assert_eq!(pending_templates(&store, CORP).unwrap(), ["en"]);
    assert!(check_template(&store, CORP, None).unwrap().pending);

    accept_template(&store, CORP, Some("en")).unwrap();
    assert!(pending_templates(&store, CORP).unwrap().is_empty());
    assert!(!home.root().join("profiles/.pending").exists());
    assert!(!check_template(&store, CORP, None).unwrap().pending);
    // Nothing is left to accept or to go back to.
    assert_eq!(
        usage(accept_template(&store, CORP, None)),
        "usage.no-pending"
    );
    assert_eq!(
        usage(restore_template(&store, CORP, None)),
        "usage.no-pending"
    );
}

#[test]
fn tpl_23_a_replace_that_loses_the_toc_is_reported_and_restore_gives_the_profile_back_byte_for_byte()
 {
    let home = Home::new();
    let store = home.store();
    install_acme(&home, toc_template(true));
    let package = store.load(ACME).unwrap();
    assert_eq!(
        package.family.variants["fr"].body.as_ref().unwrap().start,
        BodyStart::AfterToc
    );
    let before = fs::read(package_file(&home, ACME)).unwrap();

    let file = home.write("no-toc.docx", toc_template(false));
    let replaced = replace_template(&store, ACME, None, &file, false).unwrap();
    let check = &replaced.value.check;
    // Without its body start, the whole template is sample content: the title is lost too.
    assert_eq!(
        problems(check),
        [
            ("TPL-21", Some(CheckFix::BodyStart)),
            (
                "TPL-20",
                Some(CheckFix::Field {
                    key: "title".into()
                })
            )
        ]
    );
    assert!(!check.preview, "no test conversion without the body start");
    assert_ne!(fs::read(package_file(&home, ACME)).unwrap(), before);

    let restored = restore_template(&store, ACME, Some("fr")).unwrap();
    assert_eq!(restored.value.id, ACME);
    assert_eq!(fs::read(package_file(&home, ACME)).unwrap(), before);
    assert!(pending_templates(&store, ACME).unwrap().is_empty());
    assert_eq!(problems(&check_template(&store, ACME, None).unwrap()), []);
}

#[test]
fn tpl_23_a_malformed_template_is_refused_and_changes_nothing() {
    let home = Home::new();
    let store = home.store();
    let before = fs::read(package_file(&home, CORP)).unwrap();
    // A zip without `word/document.xml`.
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("readme.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    let broken = home.write("broken.docx", zip.finish().unwrap().into_inner());
    assert!(replace_template(&store, CORP, None, &broken, false).is_err());
    assert_eq!(fs::read(package_file(&home, CORP)).unwrap(), before);
    assert!(pending_templates(&store, CORP).unwrap().is_empty());
}

#[test]
fn tpl_23_a_lost_field_is_a_problem_with_its_fix() {
    let home = Home::new();
    let store = home.store();
    let file = home.write("new.docx", docx_of(&["TITRE", "Version x.yz", "{{body}}"]));
    let replaced = replace_template(&store, CORP, None, &file, false).unwrap();
    assert_eq!(
        problems(&replaced.value.check),
        [(
            "TPL-20",
            Some(CheckFix::Field {
                key: "access".into()
            })
        )]
    );
    assert_eq!(
        replaced.value.check.problems[0].warning.message,
        "field access: the template has no « ACCESS », so the field writes nowhere; give it another place"
    );
}

#[test]
fn tpl_23_a_translated_template_shows_its_matches_and_goes_back_after_a_restart() {
    let home = Home::new();
    install_acme(&home, acme(&ACME_FR));
    let before = fs::read(package_file(&home, ACME)).unwrap();
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    let replaced = replace_template(&home.store(), ACME, Some("fr"), &english, false).unwrap();
    let keys = |check: &TemplateCheck| -> Vec<String> {
        check
            .matched
            .iter()
            .map(|field| field.key.clone())
            .collect()
    };
    let matched = ["title", "nom-et-role", "date", "accessibilite"];
    assert_eq!(keys(&replaced.value.check), matched);
    assert_eq!(problems(&replaced.value.check), []);

    // A new store on the same folder, as after the app restarts.
    let reopened = home.store();
    let check = check_template(&reopened, ACME, Some("fr")).unwrap();
    assert!(check.pending);
    assert_eq!(keys(&check), matched);
    restore_template(&reopened, ACME, Some("fr")).unwrap();
    assert_eq!(fs::read(package_file(&home, ACME)).unwrap(), before);
}

#[test]
fn tpl_23_an_export_while_a_template_is_pending_holds_the_new_template_only() {
    let home = Home::new();
    let store = home.store();
    install_acme(&home, acme(&ACME_FR));
    let french = store.load(ACME).unwrap().templates;
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    replace_template(&store, ACME, None, &english, false).unwrap();
    let installed = store.load(ACME).unwrap();
    assert_ne!(installed.templates, french);

    let out = home.work().join("acme.formwork-profile");
    export_profile(&store, ACME, &out, false).unwrap();
    let exported = fs::read(&out).unwrap();
    assert_eq!(
        entries(&exported),
        ["profile.yaml", "templates/fr.docx", "originals/fr.docx"]
    );
    let package = formwork_core::FamilyPackage::from_bytes(&exported).unwrap();
    assert_eq!(package.templates, installed.templates);
    // A bundle holds the package as installed too.
    let bundle = home.work().join("all.formwork-profiles");
    export_profiles(&store, Some(&[ACME.to_owned()]), &bundle, false).unwrap();
    let names = entries(&fs::read(&bundle).unwrap());
    assert!(
        names.iter().all(|name| !name.contains("pending")),
        "{names:?}"
    );
}

#[test]
fn tpl_23_a_restore_after_other_edits_puts_back_that_variant_only() {
    let home = Home::new();
    let store = home.store();
    let before = store.load(CORP).unwrap();
    let file = home.write("new.docx", docx_of(&["TITRE", "{{body}}"]));
    replace_template(&store, CORP, None, &file, false).unwrap();
    // A second replace keeps the state before the first one.
    let again = home.write(
        "again.docx",
        docx_of(&["TITRE", "Version x.yz", "{{body}}"]),
    );
    replace_template(&store, CORP, None, &again, false).unwrap();
    let mut renamed = store.load(CORP).unwrap();
    renamed.family.name = "Renamed".into();
    store.save(&renamed).unwrap();

    restore_template(&store, CORP, None).unwrap();
    let restored = store.load(CORP).unwrap();
    assert_eq!(restored.family.name, "Renamed", "the other edit stays");
    assert_eq!(restored.family.variants, before.family.variants);
    assert_eq!(restored.templates, before.templates);
}

/// Replaces the French template of the Acme profile with one without its title: the
/// replace is pending.
fn replace_french(home: &Home) {
    let file = home.write("acme-fr-new.docx", toc_template(true));
    replace_template(&home.store(), ACME, Some("fr"), &file, false).unwrap();
    assert_eq!(pending_templates(&home.store(), ACME).unwrap(), ["fr"]);
}

/// Nothing of profile `id` is pending any more, and going back fails.
fn nothing_pending(home: &Home, id: &str, lang: &str) {
    let store = home.store();
    assert!(pending_templates(&store, id).unwrap().is_empty());
    assert!(!check_template(&store, id, Some(lang)).unwrap().pending);
    assert_eq!(
        usage(restore_template(&store, id, Some(lang))),
        "usage.no-pending"
    );
}

#[test]
fn tpl_23_a_removed_language_added_again_has_nothing_to_go_back_to() {
    let home = Home::new();
    let store = home.store();
    install_acme(&home, acme(&ACME_FR));
    let english = home.write("acme-en.docx", acme(&ACME_EN));
    add_variant(&store, ACME, "en", None, Some(&english)).unwrap();
    let other = home.write("en-new.docx", toc_template(true));
    replace_template(&store, ACME, Some("en"), &other, false).unwrap();
    remove_variant(&store, ACME, "en").unwrap();
    assert!(pending_templates(&store, ACME).unwrap().is_empty());

    add_variant(&store, ACME, "en", None, Some(&english)).unwrap();
    nothing_pending(&home, ACME, "en");
}

#[test]
fn tpl_23_an_imported_profile_that_replaces_one_has_nothing_to_go_back_to() {
    let home = Home::new();
    install_acme(&home, acme(&ACME_FR));
    replace_french(&home);
    // A colleague's Acme profile.
    let colleague = Home::new();
    install_acme(&colleague, toc_template(false));
    let file = home.work().join("colleague.formwork-profile");
    export_profile(&colleague.store(), ACME, &file, false).unwrap();

    let choices = BTreeMap::from([(ACME.to_owned(), ImportChoice::Replace)]);
    import_profiles(&home.store(), &file, &choices).unwrap();
    nothing_pending(&home, ACME, "fr");
}

#[test]
fn tpl_23_a_new_profile_forced_over_one_has_nothing_to_go_back_to() {
    let home = Home::new();
    install_acme(&home, acme(&ACME_FR));
    replace_french(&home);
    let file = home.write("other.docx", toc_template(false));
    let info = FamilyInfo {
        lang: Some("fr".into()),
        ..FamilyInfo::default()
    };
    new_profile(&home.store(), &file, ACME, "Other", &info, true).unwrap();
    nothing_pending(&home, ACME, "fr");
}

#[test]
fn tpl_23_a_template_changed_since_the_replace_ends_it() {
    let home = Home::new();
    let store = home.store();
    install_acme(&home, acme(&ACME_FR));
    replace_french(&home);
    // A bake, or an older Formwork, writes another template for the variant.
    let mut package = store.load(ACME).unwrap();
    let path = package.family.variants["fr"].template.clone().unwrap();
    package.templates.insert(path, toc_template(false));
    store.save(&package).unwrap();

    nothing_pending(&home, ACME, "fr");
    assert!(!home.root().join("profiles/.pending").exists());
}
