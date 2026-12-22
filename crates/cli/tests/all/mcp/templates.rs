//! The tools on the Word template of a variant.

use serde_json::{Value, json};

use crate::common::{self, Home, template};
use crate::mcp::{connect, error, ok, path};

#[tokio::test]
async fn lists_template_places_and_suggestions() {
    let home = Home::new();
    let client = connect(&home).await;
    let places = ok(
        &client,
        "template_places",
        json!({ "id": "corp", "lang": "en" }),
    )
    .await;
    let title = &places["places"][0];
    assert_eq!(title["target"], "text:TITRE");
    assert_eq!(title["kind"], "placeholder");
    assert_eq!(title["part"], "cover");
    assert_eq!(title["proposed"], true);
    assert_eq!(title["used_by"], json!(["title"]));

    let file = home.write("model.docx", template());
    let places = ok(&client, "template_places", json!({ "path": path(&file) })).await;
    assert_eq!(places["places"][0]["target"], "text:TITRE");
    assert!(places["places"][0].get("used_by").is_none());
    let both = json!({ "id": "corp", "path": path(&file) });
    assert!(
        error(&client, "template_places", both)
            .await
            .contains("exactly one")
    );

    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert_eq!(shown["suggestions"]["en"], json!({}));
}

#[tokio::test]
async fn replaces_a_template_with_a_report() {
    let home = Home::new();
    let client = connect(&home).await;
    let file = home.write("new.docx", common::docx_of(&["TITRE", "{{body}}"]));
    let arguments = json!({ "id": "corp", "template": path(&file), "dry_run": true });
    let dry = ok(&client, "replace_template", arguments).await;
    assert_eq!(dry["found"][0]["key"], "title");
    let lost: Vec<&str> = dry["lost"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["key"].as_str().unwrap())
        .collect();
    assert_eq!(lost, ["version", "access"]);
    assert_eq!(dry["warnings"], json!([]));
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert!(shown["profile"]["variants"]["en"]["fields"]["version"]["disabled"].is_null());

    let saved = ok(
        &client,
        "replace_template",
        json!({ "id": "corp", "template": path(&file) }),
    )
    .await;
    assert_eq!(saved["warnings"][0]["id"], "TPL-20");
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    assert_eq!(
        shown["profile"]["variants"]["en"]["fields"]["version"]["disabled"],
        true
    );
}

#[tokio::test]
async fn edits_the_fixed_texts_and_copies_a_template() {
    let home = Home::new();
    let client = connect(&home).await;
    let listed = ok(&client, "template_texts", json!({ "id": "corp" })).await;
    let first = &listed["texts"][0];
    assert_eq!(first["text"], "Version {version}");
    let id = first["id"].as_str().unwrap();

    let edit = |text: &str| json!({ "id": "corp", "texts": { id: text } });
    let lost = error(&client, "edit_template_texts", edit("Release")).await;
    assert!(lost.contains(id), "{lost}");
    let edited = ok(&client, "edit_template_texts", edit("Release {version}")).await;
    assert_eq!(edited["changed"], json!([id]));
    assert_eq!(edited["texts"][0]["original"], "Version {version}");
    assert_eq!(edited["profile"]["id"], "corp");
    assert_eq!(edited["warnings"], json!([]));

    let added = json!({ "id": "corp", "lang": "fr", "copy_from": "en" });
    ok(&client, "add_variant", added).await;
    let copy = json!({ "id": "corp", "from": "en", "lang": "fr", "dry_run": true });
    let copied = ok(&client, "copy_template", copy).await;
    assert_eq!(copied["check"]["pending"], false);
    assert_eq!(
        copied["warnings"].as_array().unwrap().last().unwrap()["id"],
        "TPL-36"
    );
}

#[tokio::test]
async fn tpl_23_a_replace_is_checked_and_can_be_accepted_or_undone() {
    let home = Home::new();
    let client = connect(&home).await;
    let file = home.write("new.docx", common::docx_of(&["TITRE", "{{body}}"]));
    let package = home.root().join("profiles/corp.formwork-profile");
    let before = std::fs::read(&package).unwrap();
    let corp = json!({ "id": "corp" });
    let saved = ok(
        &client,
        "replace_template",
        json!({ "id": "corp", "template": path(&file) }),
    )
    .await;
    assert_eq!(saved["check"]["pending"], true);
    assert_eq!(saved["check"]["problems"][0]["id"], "TPL-20");
    assert_eq!(
        saved["check"]["problems"][0]["fix"],
        json!({ "kind": "field", "key": "version" })
    );
    let check = ok(&client, "check_template", corp.clone()).await;
    assert_eq!(check["pending"], true);
    assert_eq!(check["preview"], true);

    let restored = ok(&client, "restore_template", corp.clone()).await;
    assert_eq!(restored["profile"]["id"], "corp");
    assert_eq!(std::fs::read(&package).unwrap(), before);
    assert!(
        error(&client, "accept_template", corp.clone())
            .await
            .contains("no replace waiting")
    );
    ok(
        &client,
        "replace_template",
        json!({ "id": "corp", "template": path(&file) }),
    )
    .await;
    ok(&client, "accept_template", corp.clone()).await;
    assert_eq!(ok(&client, "check_template", corp).await["pending"], false);
}

#[tokio::test]
async fn bakes_the_layout_rules_into_the_template() {
    let home = Home::new();
    let client = connect(&home).await;
    let mapping = json!({ "layout": { "widow_control": false, "tables": { "width": "page" } } });
    ok(
        &client,
        "save_profile",
        json!({ "id": "corp", "mapping": mapping }),
    )
    .await;
    let dry = ok(
        &client,
        "bake_template",
        json!({ "id": "corp", "dry_run": true }),
    )
    .await;
    assert_eq!(
        dry["changes"],
        json!([{ "kind": "doc_defaults", "on": false }])
    );
    assert_eq!(dry["removed"], json!(["widow_control"]));
    assert_eq!(
        dry["kept"][0],
        json!({ "rule": "table_width", "reason": "no_table_style" })
    );
    assert_eq!(dry["fields"], Value::Null);

    let out = home.work().join("fixed.docx");
    let written = ok(
        &client,
        "bake_template",
        json!({ "id": "corp", "output": path(&out) }),
    )
    .await;
    assert_eq!(written["output"], path(&out));
    assert!(out.is_file());
    let again = json!({ "id": "corp", "output": path(&out) });
    assert!(
        error(&client, "bake_template", again)
            .await
            .contains("force")
    );
    let relative = json!({ "id": "corp", "output": "fixed.docx" });
    assert!(
        error(&client, "bake_template", relative)
            .await
            .contains("relative")
    );

    let installed = ok(&client, "bake_template", json!({ "id": "corp" })).await;
    assert_eq!(installed["fields"]["lost"], json!([]));
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    // The table width stays: the template has no table style to carry it.
    assert_eq!(
        shown["profile"]["variants"]["en"]["layout"],
        json!({ "tables": { "width": "page" } })
    );
}

#[tokio::test]
async fn marks_a_template_and_exports_its_original() {
    let home = Home::new();
    let client = connect(&home).await;
    let dry = ok(
        &client,
        "mark_template",
        json!({ "id": "corp", "dry_run": true }),
    )
    .await;
    assert_eq!(dry["marked"], json!(["title", "version", "access"]));
    assert_eq!(dry["original_stored"], true);
    let done = ok(&client, "mark_template", json!({ "id": "corp" })).await;
    assert_eq!(done["changed"], true);
    let shown = ok(&client, "get_profile", json!({ "id": "corp" })).await;
    let fields = &shown["profile"]["variants"]["en"]["fields"];
    assert_eq!(fields["title"]["target"], "cc:formwork:title");

    let original = home.work().join("original.docx");
    let args = json!({ "id": "corp", "version": "original", "output": path(&original) });
    ok(&client, "export_template", args.clone()).await;
    assert_eq!(std::fs::read(&original).unwrap(), common::template());
    assert!(
        error(&client, "export_template", args)
            .await
            .contains("force")
    );
    let wrong =
        json!({ "id": "corp", "version": "both", "output": path(&home.work().join("x.docx")) });
    assert!(
        error(&client, "export_template", wrong)
            .await
            .contains("marked")
    );
}

#[tokio::test]
async fn lists_template_styles_and_sets_the_default_language() {
    let home = Home::new();
    let client = connect(&home).await;
    let listed = ok(&client, "template_styles", json!({ "id": "corp" })).await;
    let styles = listed["styles"].as_array().unwrap();
    let first = &styles[0];
    for key in ["id", "name", "kind", "built_in"] {
        assert!(first.get(key).is_some(), "{key}: {first}");
    }
    let missing = error(
        &client,
        "template_styles",
        json!({ "id": "corp", "lang": "fr" }),
    )
    .await;
    assert!(missing.contains("fr"), "{missing}");

    ok(
        &client,
        "add_variant",
        json!({ "id": "corp", "lang": "fr" }),
    )
    .await;
    let set = ok(
        &client,
        "set_default_language",
        json!({ "id": "corp", "lang": "fr" }),
    )
    .await;
    assert_eq!(set["profile"]["default_lang"], "fr");
    // PRF-04: the default variant goes, the first remaining one takes over with a warning.
    let removed = ok(
        &client,
        "remove_variant",
        json!({ "id": "corp", "lang": "fr" }),
    )
    .await;
    assert_eq!(removed["profile"]["default_lang"], "en");
    assert_eq!(removed["warnings"][0]["id"], "PRF-04");
    let unknown = error(
        &client,
        "set_default_language",
        json!({ "id": "corp", "lang": "de" }),
    )
    .await;
    assert!(unknown.contains("de"), "{unknown}");
}
