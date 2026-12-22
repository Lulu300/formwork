//! The tools on installed profiles, their variants, previews, bundles and folder.

use serde_json::{Value, json};

use crate::common::{Home, libreoffice_available, template, template_without_styles};
use crate::mcp::{connect, error, ok, path};

#[tokio::test]
async fn lists_and_shows_profiles() {
    let home = Home::new();
    let client = connect(&home).await;

    let list = ok(&client, "list_profiles", json!({})).await;
    let ids = |list: &Value| -> Vec<String> {
        list["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(ids(&list), ["corp", "default"]);
    assert_eq!(list["dir"], path(&home.root().join("profiles")));
    assert_eq!(list["profiles"][0]["default_lang"], "en");

    // A profile of an organization, in French: the filters find it.
    let model = home.write("model.docx", template());
    let saved = json!({ "template": path(&model), "id": "acme", "name": "ACME report",
        "organization": "ACME", "kind": "Report", "lang": "fr-FR" });
    let acme = ok(&client, "save_profile", saved).await;
    assert_eq!(acme["profile"]["organization"], "ACME");
    assert_eq!(acme["profile"]["default_lang"], "fr");
    let french = ok(&client, "list_profiles", json!({ "lang": "fr" })).await;
    assert_eq!(ids(&french), ["acme"]);
    let reports = ok(
        &client,
        "list_profiles",
        json!({ "organization": "acme", "kind": "report" }),
    )
    .await;
    assert_eq!(ids(&reports), ["acme"]);

    let corp = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert_eq!(corp["profile"]["id"], "corp");
    let fields = &corp["profile"]["variants"]["en"]["fields"];
    assert_eq!(fields["title"]["required"], true);
    assert_eq!(fields["title"]["target"], "text:TITRE");
    assert_eq!(fields["version"]["format"], "x.yz");
    assert_eq!(fields["status"]["disabled"], true);

    let missing = error(&client, "get_profile", json!({ "id": "nope" })).await;
    assert!(missing.contains("nope"), "{missing}");
}

#[tokio::test]
async fn inspects_a_template_and_saves_profiles() {
    let home = Home::new();
    let client = connect(&home).await;
    let template_path = home.write("model.docx", template());

    let inspected = ok(
        &client,
        "inspect_template",
        json!({ "path": path(&template_path) }),
    )
    .await;
    let proposal = inspected["profile"].clone();
    assert_eq!(proposal["body"]["start"], "marker");
    assert!(
        proposal["fields"]
            .as_object()
            .is_some_and(|f| !f.is_empty())
    );

    // Without a mapping, the inspect proposal is saved.
    let saved = ok(
        &client,
        "save_profile",
        json!({ "template": path(&template_path), "id": "proposed", "name": "Proposed" }),
    )
    .await;
    assert_eq!(saved["profile"]["id"], "proposed");
    // The template states no language: the variant is undetermined.
    assert_eq!(
        saved["profile"]["variants"]["und"]["template"],
        "templates/und.docx"
    );

    // With a mapping, id and name come from their arguments.
    let mut mapping = proposal;
    mapping["output_name"] = json!("{title}");
    let saved = ok(
        &client,
        "save_profile",
        json!({ "template": path(&template_path), "id": "mapped", "name": "Mapped", "mapping": mapping }),
    )
    .await;
    assert_eq!(saved["profile"]["name"], "Mapped");
    let shown = ok(&client, "get_profile", json!({ "id": "mapped" })).await;
    assert_eq!(shown["profile"]["output_name"], "{title}");

    // A template without styles gets them, and the TPL-15 warning is in `warnings`.
    let bare = home.write("bare.docx", template_without_styles());
    let saved = ok(
        &client,
        "save_profile",
        json!({ "template": path(&bare), "id": "bare", "name": "Bare", "mapping": { "body": { "start": "replace-all" } } }),
    )
    .await;
    assert_eq!(saved["warnings"][0]["id"], "TPL-15");

    let invalid = error(
        &client,
        "save_profile",
        json!({ "template": path(&template_path), "id": "bad", "name": "Bad", "mapping": { "body": 3 } }),
    )
    .await;
    assert!(invalid.contains("invalid mapping"), "{invalid}");

    // An installed profile is replaced only with `force`.
    let arguments = json!({ "template": path(&template_path), "id": "proposed", "name": "Again" });
    let refused = error(&client, "save_profile", arguments.clone()).await;
    assert!(
        refused.contains("profile proposed is already installed") && refused.contains("set force"),
        "{refused}"
    );
    let mut forced = arguments;
    forced["force"] = json!(true);
    let saved = ok(&client, "save_profile", forced).await;
    assert_eq!(saved["profile"]["name"], "Again");
}

#[tokio::test]
async fn removes_a_profile() {
    let home = Home::new();
    let client = connect(&home).await;
    let removed = ok(&client, "remove_profile", json!({ "id": "corp" })).await;
    assert_eq!(removed["removed"], "corp");
    assert_eq!(removed["warnings"], json!([]));
    let missing = error(&client, "get_profile", json!({ "id": "corp" })).await;
    assert!(missing.contains("corp"), "{missing}");

    // The installed default goes, the built-in one comes back and stays.
    ok(&client, "remove_profile", json!({ "id": "default" })).await;
    let shown = ok(&client, "get_profile", json!({ "id": "default" })).await;
    assert_eq!(shown["profile"]["name"], "Default");
    let built_in = error(&client, "remove_profile", json!({ "id": "default" })).await;
    assert!(built_in.contains("built-in"), "{built_in}");
    let unknown = error(&client, "remove_profile", json!({ "id": "nope" })).await;
    assert!(unknown.contains("nope"), "{unknown}");
}

#[tokio::test]
async fn adds_and_removes_variants() {
    let home = Home::new();
    let client = connect(&home).await;
    let added = ok(
        &client,
        "add_variant",
        json!({ "id": "corp", "lang": "fr" }),
    )
    .await;
    assert_eq!(
        added["profile"]["variants"]["fr"]["template"],
        "templates/fr.docx"
    );
    let bare = home.write("de.docx", template_without_styles());
    let german = json!({ "id": "corp", "lang": "de", "copy_from": "fr", "template": path(&bare) });
    let added = ok(&client, "add_variant", german).await;
    assert_eq!(added["warnings"][0]["id"], "TPL-15");
    let again = error(
        &client,
        "add_variant",
        json!({ "id": "corp", "lang": "fr" }),
    )
    .await;
    assert!(again.contains("already has a fr variant"), "{again}");

    let removed = ok(
        &client,
        "remove_variant",
        json!({ "id": "corp", "lang": "en" }),
    )
    .await;
    assert_eq!(removed["profile"]["default_lang"], "fr");
    assert_eq!(removed["warnings"][0]["id"], "PRF-04");
}

#[tokio::test]
async fn exports_and_imports_profiles() {
    let home = Home::new();
    let client = connect(&home).await;
    let bundle = home.work().join("team.formwork-profiles");
    let exported = ok(
        &client,
        "export_profiles",
        json!({ "output": path(&bundle) }),
    )
    .await;
    assert_eq!(exported["ids"], json!(["corp", "default"]));
    let single = home.work().join("corp.formwork-profile");
    let arguments = json!({ "ids": ["corp"], "output": path(&single) });
    ok(&client, "export_profiles", arguments.clone()).await;
    assert!(single.is_file());
    // An existing file: the hint names only `force`, the tool has no `on_existing`.
    let refused = error(&client, "export_profiles", arguments).await;
    assert!(refused.ends_with("(set force to overwrite)"), "{refused}");

    let listed = ok(
        &client,
        "import_profiles",
        json!({ "path": path(&bundle), "dry_run": true }),
    )
    .await;
    assert_eq!(listed["profiles"][0]["status"], "installed");
    assert!(listed["profiles"][0]["installed_modified"].is_string());
    // The same outcomes as the import, nothing written.
    assert_eq!(listed["planned"][0]["outcome"], "conflict");
    let planned = ok(
        &client,
        "import_profiles",
        json!({ "path": path(&bundle), "dry_run": true, "choices": { "corp": "keep_both" } }),
    )
    .await;
    assert_eq!(planned["planned"][0]["outcome"], "kept_both");
    assert_eq!(planned["planned"][0]["installed_as"], "corp-2");
    assert_eq!(planned["profiles"][0]["status"], "installed");
    assert!(
        !home
            .root()
            .join("profiles/corp-2.formwork-profile")
            .exists()
    );

    let arguments = json!({ "path": path(&bundle), "choices": { "corp": "keep_both" } });
    let imported = ok(&client, "import_profiles", arguments).await;
    assert_eq!(imported["profiles"][0]["installed_as"], "corp-2");
    assert_eq!(imported["profiles"][0]["outcome"], "kept_both");
    assert_eq!(imported["profiles"][1]["outcome"], "conflict");
    let arguments = json!({ "path": path(&single), "choices": { "corp": "replace" } });
    let imported = ok(&client, "import_profiles", arguments).await;
    assert_eq!(imported["profiles"][0]["outcome"], "replaced");
}

#[tokio::test]
async fn saves_an_edited_mapping_over_an_installed_profile() {
    let home = Home::new();
    let client = connect(&home).await;
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    let mut variant = shown["profile"]["variants"]["en"].clone();
    variant["fields"]["title"]["label"] = json!("Titre");
    let saved = ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": variant, "lang": "en" }),
    )
    .await;
    assert_eq!(saved["profile"]["name"], "Corporate");
    assert_eq!(
        saved["profile"]["variants"]["en"]["fields"]["title"]["label"],
        "Titre"
    );
    // D2: the settings alone, or with family keys that change nothing, as in the CLI.
    let settings =
        json!({ "body": { "start": "marker" }, "fields": { "title": { "target": "cc:title" } } });
    let saved = ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": settings, "lang": "en" }),
    )
    .await;
    assert_eq!(
        saved["profile"]["variants"]["en"]["fields"]["title"]["target"],
        "cc:title"
    );
    let mut renaming = settings.clone();
    renaming["id"] = json!("zzz");
    renaming["name"] = json!("X");
    let saved = ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": renaming }),
    )
    .await;
    assert_eq!(saved["profile"]["id"], "corp");
    assert_eq!(saved["profile"]["name"], "Corporate");
    let named = json!({ "id": "corp", "name": "X", "mapping": settings });
    let refused = error(&client, "save_profile", named).await;
    assert!(refused.contains("variants"), "{refused}");
    // A small change: the typography alone keeps the rest of the variant.
    let typography = json!({ "typography": { "ellipsis": false } });
    let saved = ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": typography, "lang": "en" }),
    )
    .await;
    let english = &saved["profile"]["variants"]["en"];
    assert_eq!(english["typography"]["ellipsis"], false);
    assert_eq!(english["fields"]["title"]["target"], "cc:title");
    assert_eq!(english["body"]["start"], "marker");

    let mut family = shown["profile"].clone();
    family["name"] = json!("Renamed");
    let saved = ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": family }),
    )
    .await;
    assert_eq!(saved["profile"]["name"], "Renamed");
    let missing = error(&client, "save_profile", json!({ "id": "corp" })).await;
    assert!(missing.contains("mapping"), "{missing}");
}

#[tokio::test]
async fn renders_a_profile_preview_and_returns_the_image_paths() {
    let home = Home::new();
    let client = connect(&home).await;
    let refused = error(
        &client,
        "render_profile_preview",
        json!({ "id": "corp", "lang": "de", "pdf_engine": "libreoffice" }),
    )
    .await;
    assert!(
        refused.contains("profile corp has no de variant"),
        "{refused}"
    );
    if !libreoffice_available() {
        return;
    }

    let rendered = ok(
        &client,
        "render_profile_preview",
        json!({ "id": "corp", "pdf_engine": "libreoffice" }),
    )
    .await;
    assert_eq!(rendered["lang"], "en");
    assert_eq!(rendered["engine"], "libreoffice");
    assert!(rendered["pages"].as_u64().unwrap() >= 1);
    let files = rendered["files"].as_array().unwrap();
    assert!(!files.is_empty(), "{rendered}");
    for file in files {
        let file = std::path::Path::new(file.as_str().unwrap());
        assert!(
            file.is_absolute() && file.starts_with(home.root()),
            "{}",
            file.display()
        );
        assert!(std::fs::read(file).unwrap().starts_with(b"\x89PNG"));
    }
}

#[tokio::test]
async fn reports_the_layout_and_saves_its_rules() {
    let home = Home::new();
    let client = connect(&home).await;
    // `get_profile` reports each variant, next to its suggestions.
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert!(shown["suggestions"]["en"].is_object());
    let report = &shown["layout_report"]["en"];
    assert_eq!(
        report["table_width"],
        json!({ "state": "on", "sources": [] })
    );
    assert_eq!(report["page_break_before"].as_array().unwrap().len(), 6);
    assert_eq!(report["toc_levels"], Value::Null);
    assert_eq!(report["outside_body"], json!([]));
    // What the store-level calls give, from the profile loaded once.
    let store = home.store();
    let suggestions = formwork_ops::profile_suggestions(&store, "corp").unwrap();
    assert_eq!(
        shown["suggestions"],
        serde_json::to_value(suggestions).unwrap()
    );
    let layout = formwork_ops::template_layout(&store, "corp", Some("en")).unwrap();
    assert_eq!(*report, serde_json::to_value(layout).unwrap());

    // `inspect_template` reports the template with the proposed profile.
    let template_path = home.write("model.docx", template());
    let inspected = ok(
        &client,
        "inspect_template",
        json!({ "path": path(&template_path) }),
    )
    .await;
    assert_eq!(inspected["profile"]["body"]["start"], "marker");
    assert_eq!(inspected["layout_report"], shown["layout_report"]["en"]);
    assert!(inspected["warnings"].is_array());

    // The layout alone keeps the rest of the variant; an invalid rule names its key.
    let fields = shown["profile"]["variants"]["en"]["fields"].clone();
    let layout = json!({ "layout": { "headings": { "page_break_before": [1] }, "toc_levels": 2 } });
    let saved = ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": layout, "lang": "en" }),
    )
    .await;
    let english = &saved["profile"]["variants"]["en"];
    assert_eq!(english["layout"], layout["layout"]);
    assert_eq!(english["fields"], fields);
    for (rule, levels) in [
        ("page_break_before", json!([7])),
        ("page_break_after", json!([2, 2])),
    ] {
        let invalid = json!({ "layout": { "headings": { rule: levels } } });
        let refused = error(
            &client,
            "save_profile",
            json!({ "id": "corp", "mapping": invalid }),
        )
        .await;
        assert!(
            refused.contains(&format!("{rule}: heading level")),
            "{refused}"
        );
    }
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert_eq!(
        shown["profile"]["variants"]["en"]["layout"],
        layout["layout"]
    );
}

#[tokio::test]
async fn get_profile_reads_a_profile_whose_variant_has_no_layout_report() {
    let home = Home::new();
    let client = connect(&home).await;
    // The `en` template has no TOC for `after-toc`, so it cannot be prepared.
    let toc = json!({ "body": { "start": "after-toc" } });
    ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": toc, "lang": "en" }),
    )
    .await;
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert_eq!(
        shown["profile"]["variants"]["en"]["body"]["start"],
        "after-toc"
    );
    assert_eq!(shown["layout_report"]["en"], Value::Null);
    let error = shown["layout_errors"]["en"].as_str().unwrap();
    assert!(error.contains("table of contents"), "{error}");
    // The variant can then be repaired.
    let marker = json!({ "body": { "start": "marker" } });
    ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": marker, "lang": "en" }),
    )
    .await;
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert!(shown["layout_report"]["en"].is_object());
    assert!(shown.get("layout_errors").is_none());
}

/// `remove_profile` removes the preview cache of the profile and keeps the others'.
#[tokio::test]
async fn remove_profile_removes_its_preview_cache() {
    let home = Home::new();
    let client = connect(&home).await;
    let cache = home.root().join("cache/previews");
    for id in ["corp", "default"] {
        std::fs::create_dir_all(cache.join(id).join("en")).unwrap();
    }
    ok(&client, "remove_profile", json!({ "id": "corp" })).await;
    assert!(!cache.join("corp").exists());
    assert!(cache.join("default/en").is_dir());
}

#[tokio::test]
async fn set_profile_changes_the_four_values_and_keeps_the_rest() {
    let home = Home::new();
    let client = connect(&home).await;
    let before = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    let set = ok(
        &client,
        "set_profile",
        json!({
            "id": "corp", "name": "Corporate 2", "organization": "ACME", "kind": "Report",
            "output_name": "{title}-V{version}"
        }),
    )
    .await;
    let profile = &set["profile"];
    assert_eq!(profile["name"], "Corporate 2");
    assert_eq!(profile["organization"], "ACME");
    assert_eq!(profile["kind"], "Report");
    assert_eq!(profile["output_name"], "{title}-V{version}");
    assert_eq!(profile["variants"], before["profile"]["variants"]);

    let cleared = ok(
        &client,
        "set_profile",
        json!({ "id": "corp", "name": "", "organization": "", "output_name": "" }),
    )
    .await;
    assert_eq!(cleared["profile"]["name"], "corp");
    assert!(cleared["profile"].get("organization").is_none());
    assert!(cleared["profile"].get("output_name").is_none());
    assert_eq!(cleared["profile"]["kind"], "Report");

    // PRF-02: a pattern that cannot name a file is refused.
    let bad = error(
        &client,
        "set_profile",
        json!({ "id": "corp", "output_name": "{title" }),
    )
    .await;
    assert!(bad.contains("PRF-02"), "{bad}");
    let none = error(&client, "set_profile", json!({ "id": "corp" })).await;
    assert!(none.contains("at least one"), "{none}");
    let unknown = error(&client, "set_profile", json!({ "id": "nope", "kind": "x" })).await;
    assert!(unknown.contains("nope"), "{unknown}");
}

#[tokio::test]
async fn removes_every_profile_only_when_confirmed_and_reads_the_profile_folder() {
    let home = Home::new();
    let client = connect(&home).await;
    let refused = error(&client, "remove_all_profiles", json!({ "confirm": false })).await;
    assert!(refused.contains("confirm"), "{refused}");
    assert!(home.root().join("profiles/corp.formwork-profile").exists());
    let removed = ok(&client, "remove_all_profiles", json!({ "confirm": true })).await;
    assert_eq!(removed["removed"], json!(["corp", "default"]));
    let listed = ok(&client, "list_profiles", json!({})).await;
    assert_eq!(listed["profiles"].as_array().unwrap().len(), 1);

    let default = home.root().join("profiles");
    let read = ok(&client, "profile_folder", json!({})).await;
    assert_eq!(read["dir"], path(&default));
    let shared = home.root().join("shared");
    let set = ok(&client, "profile_folder", json!({ "set": path(&shared) })).await;
    assert_eq!(set["dir"], path(&shared));
    assert!(shared.is_dir());
    let listed = ok(&client, "list_profiles", json!({})).await;
    assert_eq!(listed["dir"], path(&shared));
    let both = error(
        &client,
        "profile_folder",
        json!({ "set": path(&shared), "reset": true }),
    )
    .await;
    assert!(both.contains("not both"), "{both}");
    let relative = error(&client, "profile_folder", json!({ "set": "shared" })).await;
    assert!(relative.contains("absolute"), "{relative}");
    let reset = ok(&client, "profile_folder", json!({ "reset": true })).await;
    assert_eq!(reset["dir"], path(&default));
}

#[tokio::test]
async fn profile_folder_copies_or_moves_the_profiles_with_a_conflict_choice() {
    let home = Home::new();
    let client = connect(&home).await;
    let old = home.root().join("profiles");
    let shared = home.root().join("shared");
    let copied = ok(
        &client,
        "profile_folder",
        json!({ "set": path(&shared), "copy": true }),
    )
    .await;
    assert_eq!(copied["copied"], json!(["corp", "default"]));
    assert!(shared.join("corp.formwork-profile").is_file());
    assert!(old.join("corp.formwork-profile").is_file());

    // Back to the old folder, which holds the same ids: nothing changes without a choice.
    let ask = ok(
        &client,
        "profile_folder",
        json!({ "reset": true, "copy": true }),
    )
    .await;
    assert_eq!(ask["conflicts"], json!(["corp", "default"]));
    assert_eq!(ask["dir"], path(&shared));
    let moved = ok(
        &client,
        "profile_folder",
        json!({ "reset": true, "move": true, "choices": { "corp": "replace" }, "on_conflict": "keep" }),
    )
    .await;
    assert_eq!(moved["dir"], path(&old));
    assert_eq!(moved["conflicts"], json!([]));
    // One choice per id: corp moved over, default (the fallback `keep`) stayed.
    assert!(!shared.join("corp.formwork-profile").exists());
    assert!(shared.join("default.formwork-profile").is_file());

    for (arguments, needle) in [
        (
            json!({ "set": path(&shared), "copy": true, "move": true }),
            "not both",
        ),
        (json!({ "copy": true }), "need `set` or `reset`"),
        (
            json!({ "set": path(&shared), "on_conflict": "keep" }),
            "need `copy` or `move`",
        ),
        (
            json!({ "set": path(&shared), "choices": { "corp": "keep" } }),
            "need `copy` or `move`",
        ),
        (json!({ "on_conflict": "keep" }), "need `set` or `reset`"),
    ] {
        let message = error(&client, "profile_folder", arguments).await;
        assert!(message.contains(needle), "{message}");
    }
}

#[tokio::test]
async fn prf_02_save_profile_warns_for_a_malformed_output_name() {
    let home = Home::new();
    let client = connect(&home).await;
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    let mut mapping = shown["profile"].clone();
    mapping["output_name"] = json!("{title");
    let saved = ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": mapping }),
    )
    .await;
    assert_eq!(saved["profile"]["output_name"], "{title");
    assert_eq!(saved["warnings"][0]["id"], "PRF-02");
}
