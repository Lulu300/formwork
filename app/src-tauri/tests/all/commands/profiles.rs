//! Profile families: listing, creating, editing, moving, exporting and removing them.

use super::{TestApp, listed, message};
use crate::common;
use crate::common::{CORP, default_profile, installed, template};
use formwork_core::Profile;
use formwork_ops::ProfileStore;
use serde_json::{Value, json};

#[test]
fn an_imported_profile_is_listed_as_a_family() {
    let app = TestApp::new();
    let package = common::package(Profile {
        id: "acme".into(),
        name: "ACME report".into(),
        ..default_profile()
    });
    let file = app.home.write(
        "acme.formwork-profile",
        package.to_bytes().expect("package"),
    );

    let entries = app
        .invoke("read_bundle", json!({ "file": file }))
        .expect("read");
    assert_eq!(
        (&entries["value"][0]["id"], &entries["value"][0]["status"]),
        (&json!("acme"), &json!("new"))
    );
    let imported = app
        .invoke("import_profiles", json!({ "file": file, "choices": {} }))
        .expect("import");
    assert_eq!(
        (
            &imported["value"][0]["outcome"],
            &imported["value"][0]["installed_as"]
        ),
        (&json!("added"), &json!("acme"))
    );
    assert_eq!(imported["warnings"], json!([]));

    let all = app.invoke("list_profiles", json!({})).expect("list");
    let ids: Vec<_> = all["value"]
        .as_array()
        .expect("profiles")
        .iter()
        .map(|p| p["id"].as_str())
        .collect();
    assert_eq!(ids, [Some("acme"), Some(CORP), Some("default")]);
    assert_eq!(listed(&app, "acme")["name"], "ACME report");

    let choices = json!({ "acme": "replace" });
    let replaced = app
        .invoke(
            "import_profiles",
            json!({ "file": file, "choices": choices }),
        )
        .expect("replaced");
    assert_eq!(replaced["value"][0]["outcome"], "replaced");
}

#[test]
fn the_profile_folder_changes_with_a_copy_of_the_profiles() {
    let app = TestApp::new();
    let folder = app.invoke("profiles_folder", json!({})).expect("folder");
    assert_eq!(folder["dir"], json!(app.home.root().join("profiles")));
    assert_eq!(folder["problem"], Value::Null);
    assert_eq!(
        folder["fixed"],
        std::env::var_os("FORMWORK_HOME").is_some_and(|h| !h.is_empty())
    );
    let ids = app.invoke("installed_profiles", json!({})).expect("ids");
    assert_eq!(ids, json!(["corp", "default"]));

    let shared = app.home.root().join("shared");
    let changed = app
        .invoke(
            "change_profiles_dir",
            json!({ "dir": shared, "mode": "copy", "choices": {} }),
        )
        .expect("change");
    assert_eq!(
        changed["value"],
        json!({ "status": "changed", "dir": shared, "copied": ["corp", "default"] })
    );
    assert_eq!(
        app.invoke("profiles_folder", json!({})).expect("folder")["dir"],
        json!(shared)
    );
    assert_eq!(
        app.invoke(
            "installed_profiles",
            json!({ "dir": app.home.root().join("profiles") })
        )
        .expect("old folder"),
        json!(["corp", "default"])
    );
    assert_eq!(listed(&app, CORP)["id"], CORP);

    // Back to the default folder, as it is.
    app.invoke(
        "change_profiles_dir",
        json!({ "mode": "use_as_is", "choices": {} }),
    )
    .expect("back");
    assert_eq!(
        app.invoke("profiles_folder", json!({})).expect("folder")["dir"],
        json!(app.home.root().join("profiles"))
    );
}

#[test]
fn each_profile_in_both_folders_is_replaced_or_kept_as_chosen() {
    let app = TestApp::new();
    let shared = app.home.root().join("shared");
    let theirs = ProfileStore::new(&shared);
    for id in [CORP, "default"] {
        theirs
            .save(&common::package(Profile {
                id: id.into(),
                name: format!("Team {id}"),
                ..default_profile()
            }))
            .expect("their profile");
    }
    let request = |choices: Value| json!({ "dir": shared, "mode": "move", "choices": choices });

    // Without a choice for each id in both folders, nothing changes.
    let asked = app
        .invoke("change_profiles_dir", request(json!({ "corp": "replace" })))
        .expect("asked");
    assert_eq!(
        asked["value"],
        json!({ "status": "conflicts", "ids": ["corp", "default"] })
    );
    assert_eq!(
        app.invoke("profiles_folder", json!({})).expect("folder")["dir"],
        json!(app.home.root().join("profiles"))
    );

    // Mine replaces theirs for corp; the shared folder keeps its default.
    let changed = app
        .invoke(
            "change_profiles_dir",
            request(json!({ "corp": "replace", "default": "keep" })),
        )
        .expect("change");
    assert_eq!(changed["value"]["status"], "changed");
    assert_eq!(changed["value"]["copied"], json!(["corp"]));
    assert_eq!(listed(&app, CORP)["name"], "Corporate");
    assert_eq!(listed(&app, "default")["name"], "Team default");
    // Moved: corp left the old folder; the default kept there was not moved.
    let old = ProfileStore::new(app.home.root().join("profiles"));
    assert!(!old.is_installed(CORP).expect("old corp"));
    assert!(old.is_installed("default").expect("old default"));
}

#[test]
fn every_profile_is_exported_then_deleted_and_the_built_in_default_stays() {
    let app = TestApp::new();
    let out = app
        .home
        .work()
        .join("profiles-2026-11-16.formwork-profiles");
    let exported = app
        .invoke("export_all_profiles", json!({ "out": out }))
        .expect("export");
    assert_eq!(exported["value"], json!(["corp", "default"]));
    let error = app
        .invoke("export_all_profiles", json!({ "out": out }))
        .expect_err("exists");
    assert_eq!(error["kind"], "output_exists");

    let removed = app
        .invoke("remove_all_profiles", json!({}))
        .expect("remove");
    assert_eq!(removed, json!(["corp", "default"]));
    assert_eq!(
        app.invoke("installed_profiles", json!({})).expect("ids"),
        json!([])
    );
    assert_eq!(listed(&app, "default")["name"], "Default");
}

#[test]
fn the_list_gives_families_and_tells_whether_default_is_installed() {
    let app = TestApp::new();
    let corp = listed(&app, CORP);
    assert_eq!(corp["default_lang"], "en");
    assert_eq!(corp["output_name"], "{title}-V{version}");
    let fields = &corp["variants"]["en"]["fields"];
    let keys: Vec<_> = fields.as_object().expect("fields").keys().collect();
    assert_eq!(keys, ["title", "version", "access", "status"]);
    assert_eq!(fields["title"]["target"], "text:TITRE");
    assert_eq!(fields["status"]["disabled"], true);
    assert_eq!(fields["access"]["default"], "Internal");

    let installed = |id: &str| {
        app.invoke("is_installed", json!({ "id": id }))
            .expect("check")
    };
    assert_eq!(
        (installed(CORP), installed("nope")),
        (json!(true), json!(false))
    );
    app.invoke("remove_profile", json!({ "id": "default" }))
        .expect("remove");
    assert_eq!(installed("default"), json!(false));
    assert_eq!(listed(&app, "default")["name"], "Default");
}

#[test]
fn a_blank_profile_is_installed_as_edited_in_the_language_chosen() {
    let app = TestApp::new();
    // The window's draft: the blank template's variant, moved to French and edited.
    let blank = listed(&app, "default");
    let mut variant = blank["variants"]["en"].clone();
    variant["fields"]["memo-ref"] = json!({ "label": "Référence", "target": "text:REF" });
    let family = |id: &str, name: &str, lang: &str| {
        json!({ "id": id, "name": name, "organization": "ACME",
                "default_lang": lang, "variants": { "fr": variant.clone() } })
    };

    let saved = app
        .invoke(
            "save_blank_profile",
            json!({ "family": family("memo", "Memo", "fr") }),
        )
        .expect("blank");
    assert_eq!(
        (&saved["id"], &saved["name"], &saved["default_lang"]),
        (&json!("memo"), &json!("Memo"), &json!("fr"))
    );
    let memo = listed(&app, "memo");
    let languages: Vec<_> = memo["variants"]
        .as_object()
        .expect("variants")
        .keys()
        .collect();
    assert_eq!(languages, ["fr"]);
    assert_eq!(memo["organization"], "ACME");
    assert_eq!(
        memo["variants"]["fr"]["fields"]["memo-ref"]["label"],
        "Référence"
    );
    // It converts with the built-in template.
    let built_in = formwork_core::family::built_in_default().expect("built-in");
    let template = &memo["variants"]["fr"]["template"];
    assert_eq!(
        app.home.store().load("memo").expect("memo").templates[template.as_str().expect("path")],
        built_in.templates[template.as_str().expect("path")]
    );

    // A wrong save installs nothing: a default language without its variant, a bad target.
    let mut bad = family("half", "Half", "en");
    let error = app
        .invoke("save_blank_profile", json!({ "family": bad.clone() }))
        .expect_err("no en variant");
    assert_eq!(error["kind"], "other");
    bad["default_lang"] = json!("fr");
    bad["variants"]["fr"]["fields"]["memo-ref"]["target"] = json!("nowhere:x");
    app.invoke("save_blank_profile", json!({ "family": bad }))
        .expect_err("bad target");
    assert_eq!(
        app.invoke("is_installed", json!({ "id": "half" }))
            .expect("check"),
        json!(false)
    );

    let error = app
        .invoke(
            "save_blank_profile",
            json!({ "family": family("memo", "Other", "fr") }),
        )
        .expect_err("taken");
    assert_eq!(
        (&error["kind"], &error["subject"]),
        (&json!("profile_exists"), &json!("memo"))
    );
    app.invoke(
        "save_blank_profile",
        json!({ "family": family("memo", "Other", "fr"), "force": true }),
    )
    .expect("replaced");
    assert_eq!(listed(&app, "memo")["name"], "Other");

    // An empty name takes the id.
    let by_id = app
        .invoke(
            "save_blank_profile",
            json!({ "family": family("plain", " ", "fr") }),
        )
        .expect("blank");
    assert_eq!(by_id["name"], "plain");
}

#[test]
fn a_profile_from_a_template_is_inspected_mapped_and_installed() {
    let app = TestApp::new();
    let file = app.home.write("Company.dotx", template());
    let inspected = app
        .invoke("inspect_template", json!({ "file": file }))
        .expect("inspect");
    let mut profile = inspected["value"].clone();
    assert_eq!(profile["id"], "");
    assert_eq!(
        app.invoke("template_language", json!({ "file": file }))
            .expect("language"),
        "und"
    );

    // The places name the fields being edited that write there.
    let fields = json!({ "heading": { "target": "text:TITRE" } });
    let places = app
        .invoke("template_places", json!({ "file": file, "fields": fields }))
        .expect("places");
    let titre = places
        .as_array()
        .expect("places")
        .iter()
        .find(|p| p["target"] == "text:TITRE")
        .expect("TITRE");
    assert_eq!(titre["used_by"], json!(["heading"]));
    assert_eq!(titre["part"], "cover");

    profile["id"] = json!("company");
    profile["name"] = json!("");
    profile["fields"]["owner"] =
        json!({ "label": "Owner", "target": "prop:Owner", "required": true });
    let bad = |target: &str| {
        let mut bad = profile.clone();
        bad["fields"]["owner"]["target"] = json!(target);
        app.invoke("save_new_profile", json!({ "profile": bad, "file": file }))
            .expect_err("bad target")
    };
    assert!(message(&bad("owner")).contains("no `<kind>:` prefix"));
    assert!(message(&bad("")).contains("target"));
    assert!(app.home.store().load("company").is_err());

    let info = json!({ "organization": "ACME", "kind": "Report", "lang": "fr-FR" });
    let saved = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": file, "info": info }),
        )
        .expect("save");
    assert_eq!(saved["warnings"], json!([]));
    let family = &saved["value"];
    assert_eq!(family["name"], "company");
    assert_eq!(
        (
            &family["organization"],
            &family["kind"],
            &family["default_lang"]
        ),
        (&json!("ACME"), &json!("Report"), &json!("fr"))
    );
    assert_eq!(family["variants"]["fr"]["template"], "templates/fr.dotx");
    assert_eq!(
        family["variants"]["fr"]["fields"]["owner"]["label"],
        "Owner"
    );

    let error = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": file }),
        )
        .expect_err("taken");
    assert_eq!(error["kind"], "profile_exists");
}

#[test]
fn an_edited_family_keeps_its_templates_and_the_order_of_its_fields() {
    let app = TestApp::new();
    let before = installed(&app.home.store(), CORP);
    let mut family = listed(&app, CORP);
    family["name"] = json!("Renamed");
    family["organization"] = json!("ACME");
    family["output_name"] = json!("{title}");
    let variant = &mut family["variants"]["en"];
    variant["template"] = json!("ignored.docx");
    variant["fields"]["access"]["options"] = json!(["Internal", "Public", "Secret"]);
    variant["fields"]["version"]["label"] = json!("Revision");
    variant["fields"]["issued"] = json!({
        "target": "text:x.yz", "format": "d MMMM yyyy", "default": { "date": "conversion" }
    });
    variant["typography"] = json!({ "quotes": "german", "hyphenation": true });
    let saved = app
        .invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(saved["warnings"], json!([]));
    assert!(saved["value"]["modified"].is_string());

    let stored = app.home.store().load(CORP).expect("stored").family;
    assert_eq!(stored.name, "Renamed");
    assert_eq!(stored.organization.as_deref(), Some("ACME"));
    let after = installed(&app.home.store(), CORP);
    assert_eq!(after.template, before.template);
    assert_eq!(after.profile.template, before.profile.template);
    let keys: Vec<_> = after.profile.fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["title", "version", "access", "status", "issued"]);
    assert_eq!(after.profile.fields["access"].options.len(), 3);
    assert_eq!(
        after.profile.fields["version"].label.as_deref(),
        Some("Revision")
    );
    let listed_back = listed(&app, CORP);
    let variant = &listed_back["variants"]["en"];
    assert_eq!(
        variant["fields"]["issued"]["default"],
        json!({ "date": "conversion" })
    );
    assert_eq!(variant["typography"]["quotes"], "german");

    // A bad target leaves the profile as it was; a blank name becomes the id.
    let mut bad = family.clone();
    bad["variants"]["en"]["fields"]["title"]["target"] = json!("nowhere:x");
    let error = app
        .invoke("save_profile", json!({ "family": bad }))
        .expect_err("bad target");
    assert!(message(&error).contains("unknown kind"));
    assert_eq!(listed(&app, CORP)["name"], "Renamed");
    family["name"] = json!(" ");
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(listed(&app, CORP)["name"], CORP);
}

#[test]
fn removing_default_brings_the_built_in_one_back_and_it_cannot_be_removed() {
    let app = TestApp::new();
    app.invoke("remove_profile", json!({ "id": CORP }))
        .expect("remove");
    assert!(!app.home.store().is_installed(CORP).expect("check"));
    let error = app
        .invoke("remove_profile", json!({ "id": CORP }))
        .expect_err("gone");
    assert_eq!(error["kind"], "other");

    app.invoke("remove_profile", json!({ "id": "default" }))
        .expect("remove");
    assert_eq!(listed(&app, "default")["name"], "Default");
    let error = app
        .invoke("remove_profile", json!({ "id": "default" }))
        .expect_err("built-in");
    assert!(message(&error).contains("built-in"));
}

#[test]
fn a_profile_id_is_proposed_from_a_label() {
    let app = TestApp::new();
    let id = app
        .invoke("slug", json!({ "text": "Rapport d'activité" }))
        .expect("slug");
    assert_eq!(id, "rapport-activite");
}
