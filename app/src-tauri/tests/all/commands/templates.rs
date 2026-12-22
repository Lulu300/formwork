//! The templates of a profile: languages, texts, links, layout, previews and baking.

use super::{TestApp, listed, message, warning_ids};
use crate::common;
use crate::common::{
    CORP, docx_of, installed, libreoffice_available, pixel_png, plain_docx, rewrite_parts,
};
use formwork_core::FamilyPackage;
use formwork_core::family::{PreviewRecord, Previews};
use serde_json::{Value, json};
use std::fs;

/// TPL-40: the editor asks which properties can be linked with the fields being edited, and
/// a saved link stays in the profile.
#[test]
fn tpl_40_link_states_come_with_their_reason_and_a_saved_link_is_kept() {
    let app = TestApp::new();
    let fields = json!({
        "title": { "target": "text:TITRE" },
        "title-2": { "source": "title", "target": "prop:Title" },
    });
    let query = json!({ "fields": fields, "linked": ["Title"], "names": ["Title", "Author"] });
    let states = app
        .invoke(
            "profile_links",
            json!({ "id": CORP, "lang": "en", "query": query }),
        )
        .expect("links");
    assert_eq!(
        states,
        json!([
            { "property": "Title", "linked": true, "blocked": { "reason": "no_control", "key": "title" } },
            { "property": "Author", "linked": false, "blocked": { "reason": "no_field" } },
        ])
    );

    let mut family = listed(&app, CORP);
    family["variants"]["en"]["linked_properties"] = json!(["Title"]);
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(
        installed(&app.home.store(), CORP).profile.linked_properties,
        ["Title"]
    );
    assert_eq!(
        listed(&app, CORP)["variants"]["en"]["linked_properties"],
        json!(["Title"])
    );
}

#[test]
fn languages_are_added_given_a_template_and_removed() {
    let app = TestApp::new();
    let added = app
        .invoke(
            "add_variant",
            json!({ "id": CORP, "lang": "fr", "copyFrom": "en" }),
        )
        .expect("add");
    let languages: Vec<_> = added["value"]["family"]["variants"]
        .as_object()
        .expect("variants")
        .keys()
        .collect();
    assert_eq!(languages, ["en", "fr"]);
    let error = app
        .invoke("add_variant", json!({ "id": CORP, "lang": "fr" }))
        .expect_err("exists");
    assert_eq!(error["kind"], "other");

    // The places of the fr template name the fields being edited.
    let fields = json!({ "titre": { "target": "text:TITRE" } });
    let places = app
        .invoke(
            "profile_places",
            json!({ "id": CORP, "lang": "fr", "fields": fields }),
        )
        .expect("places");
    let users: Vec<_> = places
        .as_array()
        .expect("places")
        .iter()
        .filter(|p| p["used_by"] != json!([]))
        .map(|p| &p["used_by"])
        .collect();
    assert_eq!(users, [&json!(["titre"])]);

    // A dry run reports without saving; the replacement disables the lost fields.
    let file = app.home.write("new.docx", plain_docx());
    let request = json!({ "id": CORP, "lang": "fr", "file": file, "dryRun": true });
    let report = app.invoke("replace_template", request).expect("dry run");
    let lost: Vec<_> = report["value"]["lost"]
        .as_array()
        .expect("lost")
        .iter()
        .map(|f| f["key"].as_str())
        .collect();
    assert_eq!(lost, [Some("title"), Some("version"), Some("access")]);
    assert_eq!(report["value"]["found"], json!([]));
    let fr = |app: &TestApp| listed(app, CORP)["variants"]["fr"].clone();
    assert_eq!(fr(&app)["fields"]["title"]["disabled"], Value::Null);

    let request = json!({ "id": CORP, "lang": "fr", "file": file });
    let replaced = app.invoke("replace_template", request).expect("replace");
    let ids = warning_ids(&replaced["warnings"]);
    let lost = ids.iter().filter(|id| **id == "TPL-20").count();
    assert_eq!(lost, 3, "{ids:?}");
    assert_eq!(fr(&app)["fields"]["title"]["disabled"], true);
    assert_eq!(fr(&app)["fields"]["title"]["target"], "text:TITRE");
    let en = listed(&app, CORP)["variants"]["en"].clone();
    assert_eq!(en["fields"]["title"]["disabled"], Value::Null);

    let suggestions = app
        .invoke("profile_suggestions", json!({ "id": CORP }))
        .expect("suggestions");
    assert!(suggestions["en"].is_object() && suggestions["fr"].is_object());

    let removed = app
        .invoke("remove_variant", json!({ "id": CORP, "lang": "en" }))
        .expect("remove");
    assert_eq!(removed["value"]["default_lang"], "fr");
    assert_eq!(warning_ids(&removed["warnings"]), ["PRF-04"]);
    let error = app
        .invoke("remove_variant", json!({ "id": CORP, "lang": "fr" }))
        .expect_err("last language");
    assert_eq!(error["kind"], "other");
}

#[test]
fn template_texts_are_edited_and_templates_copied_between_languages() {
    let app = TestApp::new();
    let args = |lang: &str| json!({ "id": CORP, "lang": lang });
    app.invoke(
        "add_variant",
        json!({ "id": CORP, "lang": "fr", "copyFrom": "en" }),
    )
    .expect("add");
    let texts = app.invoke("template_texts", args("fr")).expect("texts");
    let id = texts[0]["id"].clone();
    assert_eq!(texts[0]["text"], "Version {version}");

    // An edit that loses a token saves nothing (TPL-32); a valid one is saved at once.
    let edit = |text: &str| {
        let edits = json!([{ "id": id, "text": text }]);
        app.invoke(
            "edit_template_texts",
            json!({ "id": CORP, "lang": "fr", "edits": edits }),
        )
    };
    let error = edit("Version").expect_err("lost token");
    assert!(message(&error).contains("{version}"), "{error}");
    let edited = edit("Révision {version}").expect("edit");
    assert_eq!(edited["value"]["changed"], json!([id]));
    let texts = app.invoke("template_texts", args("fr")).expect("texts");
    assert_eq!(texts[0]["text"], "Révision {version}");
    assert_eq!(texts[0]["original"], "Version {version}");

    // Copying the en template onto fr: a dry run changes nothing, the copy is pending
    // and warns about the texts left as in en (TPL-36).
    let copy = |dry_run: bool| {
        let request = json!({ "id": CORP, "lang": "fr", "from": "en", "dryRun": dry_run });
        app.invoke("copy_template", request).expect("copy")
    };
    copy(true);
    let pending = app.invoke("pending_templates", json!({ "id": CORP }));
    assert_eq!(pending.expect("pending"), json!([]));
    let copied = copy(false);
    assert!(
        copied["value"]["check"]["pending"]
            .as_bool()
            .expect("pending")
    );
    assert_eq!(warning_ids(&copied["warnings"]).last(), Some(&"TPL-36"));
    let texts = app.invoke("template_texts", args("fr")).expect("texts");
    assert_eq!(texts[0]["text"], "Version {version}");
}

#[test]
fn profiles_are_exported_and_templates_copied_to_open_them() {
    let app = TestApp::new();
    let out = app.home.work().join("corp.formwork-profile");
    let exported = app
        .invoke("export_profile", json!({ "id": CORP, "out": out }))
        .expect("export");
    assert_eq!(exported, json!({ "value": null, "warnings": [] }));
    let error = app
        .invoke("export_profile", json!({ "id": CORP, "out": out }))
        .expect_err("exists");
    assert_eq!(
        (&error["kind"], &error["subject"]),
        (&json!("output_exists"), &json!(out.display().to_string()))
    );
    app.invoke(
        "export_profile",
        json!({ "id": CORP, "out": out, "force": true }),
    )
    .expect("replaced");
    let package = FamilyPackage::from_bytes(&fs::read(&out).expect("package")).expect("package");
    assert_eq!(package.family.id, CORP);

    // The copy goes to the cache of the Formwork folder and is replaced at each call.
    for _ in 0..2 {
        let copy = app
            .invoke("template_copy", json!({ "id": CORP, "lang": "en" }))
            .expect("copy");
        let copy = std::path::PathBuf::from(copy.as_str().expect("path"));
        assert_eq!(copy, app.home.root().join("cache/templates/corp-en.docx"));
        assert_eq!(
            fs::read(&copy).expect("copy"),
            installed(&app.home.store(), CORP)
                .template
                .expect("a Word template")
        );
    }
    let error = app
        .invoke("template_copy", json!({ "id": CORP, "lang": "de" }))
        .expect_err("no such language");
    assert_eq!(error["kind"], "other");
}

#[test]
fn a_bundle_is_read_then_imported_with_a_choice_per_installed_profile() {
    let app = TestApp::new();
    let out = app.home.work().join("corp.formwork-profile");
    app.invoke("export_profile", json!({ "id": CORP, "out": out }))
        .expect("export");
    let entries = app
        .invoke("read_bundle", json!({ "file": out }))
        .expect("read");
    let entry = &entries["value"][0];
    assert_eq!(
        (&entry["id"], &entry["status"], &entry["languages"]),
        (&json!(CORP), &json!("installed"), &json!(["en"]))
    );
    assert!(entry["installed_modified"].is_string());

    let none = app
        .invoke("import_profiles", json!({ "file": out, "choices": {} }))
        .expect("no choice");
    assert_eq!(none["value"][0]["outcome"], "conflict");

    let choices = json!({ CORP: "keep_both" });
    let imported = app
        .invoke(
            "import_profiles",
            json!({ "file": out, "choices": choices }),
        )
        .expect("keep both");
    let outcome = &imported["value"][0];
    assert_eq!(
        (&outcome["outcome"], &outcome["installed_as"]),
        (&json!("kept_both"), &json!("corp-2"))
    );
    assert_eq!(listed(&app, "corp-2")["name"], "Corporate (2)");
}

#[test]
fn the_editor_examples_come_from_the_engine() {
    let app = TestApp::new();
    let mut family = listed(&app, CORP);
    let values = json!({ "title": "Révision du système", "version": "1.2" });
    let name = |family: &Value| {
        app.invoke(
            "output_name_preview",
            json!({ "family": family, "lang": "en", "values": values }),
        )
        .expect("name")
    };
    assert_eq!(name(&family), "Revision_du_systeme-V1.2");
    family["variants"]["en"]["options"]["clean_file_names"] = json!(false);
    assert_eq!(name(&family), "Révision du système-V1.2");
    family["output_name"] = json!("{title}-{missing}");
    assert_eq!(name(&family), Value::Null);

    let date = |format: &str, lang: &str| {
        app.invoke(
            "date_example",
            json!({ "date": "2026-11-12", "format": format, "lang": lang }),
        )
        .expect("date")
    };
    assert_eq!(
        date("EEEE d MMMM yyyy", "fr")["value"],
        "jeudi 12 novembre 2026"
    );
    assert_eq!(date("dd/MM/yy", "en")["value"], "12/11/26");

    let defaults = app
        .invoke("typography_defaults", json!({ "lang": "fr" }))
        .expect("defaults");
    assert_eq!(
        (
            &defaults["space_before"],
            &defaults["quotes"],
            &defaults["hyphenation"]
        ),
        (&json!("thin"), &json!("french"), &json!(false))
    );
    let sample = |typography: Value| {
        app.invoke(
            "typeset_sample",
            json!({ "typography": typography, "lang": "fr", "text": "\"Oui\"..." }),
        )
        .expect("sample")["value"]
            .clone()
    };
    assert_eq!(sample(json!({})), "«\u{202F}Oui\u{202F}»…");
    assert_eq!(
        sample(json!({ "quotes": "keep", "ellipsis": false })),
        "\"Oui\"..."
    );
}

#[test]
fn the_layout_tab_reads_the_template_report_and_saves_the_layout() {
    let app = TestApp::new();
    // `heading 1` starts a page and keeps with the next paragraph; the cover title uses it.
    let heading = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:pageBreakBefore/></w:pPr></w:style></w:styles>"#;
    let template = rewrite_parts(
        docx_of(&["Acme annual report", "{{body}}"]),
        |name, data| {
            Some(match name {
                "word/document.xml" => data.replacen(
                    "<w:p><w:r>",
                    r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r>"#,
                    1,
                ),
                "word/styles.xml" => data.replace("</w:styles>", heading),
                _ => data,
            })
        },
    );
    let file = app.home.write("Acme.dotx", template);
    let mut profile = app
        .invoke("inspect_template", json!({ "file": file }))
        .expect("inspect")["value"]
        .clone();
    profile["id"] = json!("acme");
    profile["name"] = json!("Acme");
    app.invoke(
        "save_new_profile",
        json!({ "profile": profile, "file": file, "info": { "lang": "en" } }),
    )
    .expect("install");

    let report = app
        .invoke("template_layout", json!({ "id": "acme", "lang": "en" }))
        .expect("report");
    assert_eq!(
        report["page_break_before"][0],
        json!({ "state": "on", "sources": [{ "kind": "style", "name": "heading 1" }] })
    );
    assert_eq!(report["page_break_before"][1]["state"], "unset");
    // Keep with next without keep lines is only part of the rule.
    assert_eq!(report["keep_with_next"]["state"], "mixed");
    assert_eq!(report["table_width"]["state"], "on");
    assert_eq!(report["toc_levels"], Value::Null);
    assert_eq!(
        report["outside_body"],
        json!([{ "level": 1, "style": "heading 1", "text": "Acme annual report" }])
    );
    app.invoke("template_layout", json!({ "id": "acme", "lang": "de" }))
        .expect_err("no German variant");

    // The layout the tab edits is saved with the family, `[]` included.
    let layout = json!({ "tables": { "width": "page" }, "headings": { "page_break_before": [] } });
    let mut family = listed(&app, "acme");
    family["variants"]["en"]["layout"] = layout.clone();
    family["variants"]["en"]["options"]["page_break_after_toc"] = json!(false);
    family["variants"]["en"]["options"]["toc_update_on_open"] = json!(true);
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    let variant = &listed(&app, "acme")["variants"]["en"];
    assert_eq!(variant["layout"], layout);
    assert_eq!(variant["options"]["page_break_after_toc"], false);
    assert_eq!(variant["options"]["toc_update_on_open"], true);
}

#[test]
fn previews_rendered_before_a_change_in_the_profile_are_stale() {
    let app = TestApp::new();
    let store = app.home.store();
    let stored = |hash: Option<String>| {
        let mut package = store.load(CORP).expect("installed");
        let record = PreviewRecord {
            pages: 1,
            engine: "libreoffice".into(),
            date: "2026-11-26T10:00:00".into(),
            hash,
        };
        let images = vec![pixel_png()];
        package
            .previews
            .insert("en".into(), Previews { record, images });
        store.save(&package).expect("save previews");
    };
    let stale = || {
        app.invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
            .expect("previews")["value"]["stale"]
            .clone()
    };
    stored(Some(
        store.load(CORP).expect("installed").hash().expect("hash"),
    ));
    assert_eq!(stale(), false);

    // A layout change counts in the hash: the images no longer show the profile.
    let mut family = listed(&app, CORP);
    family["variants"]["en"]["layout"] = json!({ "widow_control": true });
    app.invoke("save_profile", json!({ "family": family }))
        .expect("save");
    assert_eq!(stale(), true);

    // A record that names no hash cannot tell: stale, as for the shipped previews.
    stored(None);
    assert_eq!(stale(), true);
}

#[test]
fn previews_are_listed_and_rendered_into_the_formwork_folder() {
    let app = TestApp::new();
    let none = app
        .invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
        .expect("previews");
    assert_eq!(none, json!({ "value": null, "warnings": [] }));
    if !libreoffice_available() {
        return;
    }
    let rendered = app
        .invoke(
            "render_preview",
            json!({ "id": CORP, "lang": "en", "engine": "libreoffice" }),
        )
        .expect("render");
    assert_eq!(rendered["value"]["engine"], "libreoffice");
    let files = rendered["value"]["files"].as_array().expect("files");
    assert!(!files.is_empty());
    let first = std::path::PathBuf::from(files[0].as_str().expect("path"));
    assert!(first.starts_with(app.home.root().join("cache/previews")));
    assert!(first.is_file());
    let listed = app
        .invoke("profile_previews", json!({ "id": CORP, "lang": "en" }))
        .expect("previews");
    assert_eq!(listed["value"]["files"], rendered["value"]["files"]);
}

#[test]
fn removing_a_profile_prunes_its_previews() {
    let app = TestApp::new();
    let cache = app.home.root().join("cache/previews");
    let store = app.home.store();
    let mut other = store.load(CORP).expect("installed");
    other.family.id = "other".into();
    store.install(&other).expect("second profile");
    for id in [CORP, "other"] {
        fs::create_dir_all(cache.join(id).join("en")).expect("cache");
    }
    app.invoke("remove_profile", json!({ "id": "other" }))
        .expect("remove");
    assert!(!cache.join("other").exists());
    assert!(
        cache.join(CORP).exists(),
        "an installed profile keeps its cache"
    );
}

#[test]
fn a_template_without_styles_is_installed_and_replaced_with_its_warning() {
    let app = TestApp::new();
    let bare = app
        .home
        .write("bare.docx", common::template_without_styles());
    let mut profile = app
        .invoke("inspect_template", json!({ "file": bare }))
        .expect("inspect")["value"]
        .clone();
    profile["id"] = json!("bare");
    profile["name"] = json!("Bare");
    let saved = app
        .invoke(
            "save_new_profile",
            json!({ "profile": profile, "file": bare }),
        )
        .expect("save");
    assert_eq!(warning_ids(&saved["warnings"]), ["TPL-15"]);

    let replaced = app
        .invoke(
            "replace_template",
            json!({ "id": CORP, "lang": "en", "file": bare }),
        )
        .expect("replace");
    assert!(warning_ids(&replaced["warnings"]).contains(&"TPL-15"));
}

#[test]
fn the_bake_dialog_reports_exports_and_installs_the_rules_as_edited() {
    let app = TestApp::new();
    let layout = json!({ "widow_control": false });
    let request = |extra: Value| {
        let mut request = json!({
            "id": CORP, "lang": "en", "layout": layout, "pageNumbers": {}, "align": []
        });
        request
            .as_object_mut()
            .expect("object")
            .extend(extra.as_object().expect("object").clone());
        request
    };
    // The rules as edited are baked, not the installed ones (none).
    let dry = app
        .invoke("bake_template", request(json!({ "dryRun": true })))
        .expect("dry run");
    assert_eq!(
        dry["value"]["changes"],
        json!([{ "kind": "doc_defaults", "on": false }])
    );
    assert_eq!(dry["value"]["removed"], json!(["widow_control"]));
    assert_eq!(dry["value"]["fields"], Value::Null);

    // A copy of the current template, and the fixed one, where the save dialogs said.
    let copy = app.home.work().join("current.docx");
    app.invoke(
        "export_template",
        json!({ "id": CORP, "lang": "en", "original": false, "out": copy }),
    )
    .expect("copy");
    assert!(copy.is_file());
    // The file as given, and what marking would do, which a dry run never saves.
    let given = app.home.work().join("given.docx");
    app.invoke(
        "export_template",
        json!({ "id": CORP, "lang": "en", "original": true, "out": given }),
    )
    .expect("original");
    assert!(given.is_file());
    let dry = app
        .invoke(
            "mark_template",
            json!({ "id": CORP, "lang": "en", "dryRun": true }),
        )
        .expect("dry run");
    assert!(dry["value"]["marked"].is_array());
    let fixed = app.home.write("fixed.docx", "an older file");
    let written = app
        .invoke("bake_template", request(json!({ "out": fixed })))
        .expect("export");
    assert_eq!(written["value"]["output"], json!(fixed));
    assert_ne!(std::fs::read(&fixed).expect("fixed"), b"an older file");

    let installed = app
        .invoke("bake_template", request(json!({})))
        .expect("install");
    assert_eq!(installed["value"]["fields"]["lost"], json!([]));
    let report = app
        .invoke("template_layout", json!({ "id": CORP, "lang": "en" }))
        .expect("report");
    assert_eq!(report["widow_control"]["state"], "off");
}
