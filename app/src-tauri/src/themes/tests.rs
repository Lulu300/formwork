//! Tests of the theme commands.

use super::*;
use crate::themes::draft_family;
use crate::themes::gallery::{prune_caches, theme_files};
use crate::themes::render::closed_page;
use crate::themes::requests::ThemeRequests;

#[test]
fn the_page_policy_opens_its_head() {
    let page = closed_page("<!doctype html><html><head><title>x</title></head></html>");
    assert!(page.contains("<head><meta http-equiv=\"Content-Security-Policy\""));
    assert!(page.contains("default-src 'none'"));
}

#[test]
fn a_newer_edit_of_the_same_profile_and_language_cancels_the_older_request() {
    let requests = ThemeRequests::default();
    let edit = |accent: &str| serde_json::json!({ "id": "acme", "accent": accent });
    let first = requests.start("preview", &edit("#111111"), "fr");
    let other_language = requests.start("preview", &edit("#111111"), "en");
    let other_kind = requests.start("page", &edit("#111111"), "fr");
    let same_edit = requests.start("preview", &edit("#111111"), "fr");
    assert!(
        !first.cancel().is_cancelled(),
        "the same edit is left to run"
    );
    let newer = requests.start("preview", &edit("#222222"), "fr");
    assert!(
        first.cancel().is_cancelled() && same_edit.cancel().is_cancelled(),
        "all of the older edit"
    );
    assert!(
        !newer.cancel().is_cancelled()
            && !other_language.cancel().is_cancelled()
            && !other_kind.cancel().is_cancelled()
    );
    // Dropping every guard clears the map so no profile JSON stays retained.
    drop((first, same_edit, newer, other_language, other_kind));
    assert!(requests.active.lock().unwrap().is_empty());
}

#[test]
fn the_caches_of_removed_profiles_and_drafts_go_and_the_gallery_stays() {
    let home = tempfile::tempdir().unwrap();
    let profiles = home.path().join("profiles");
    std::fs::create_dir_all(&profiles).unwrap();
    std::fs::write(profiles.join("corp.formwork-profile"), b"").unwrap();
    let store = ProfileStore::new(&profiles);
    let root = theme_files(home.path());
    let folders = [
        "corp/page",
        "gone/logo",
        "formwork-draft/page",
        "cache/previews/formwork-gallery-paper/en",
        "cache/previews/formwork-draft/en",
        "cache/previews/gone/en",
    ];
    for folder in folders {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let previews = home.path().join("cache/previews");
    std::fs::create_dir_all(previews.join("corp/en")).unwrap();
    std::fs::create_dir_all(previews.join("gone/en")).unwrap();

    prune_caches(&store, home.path());

    let left = |folder: &str| root.join(folder).is_dir();
    assert!(left("corp/page") && left("cache/previews/formwork-gallery-paper/en"));
    assert!(!left("gone") && !left("formwork-draft") && !left("cache/previews/gone"));
    assert!(!left("cache/previews/formwork-draft"));
    assert!(previews.join("corp").is_dir() && !previews.join("gone").exists());
}

#[test]
fn a_draft_profile_lists_the_theme_fields() {
    let family = draft_family("report".parse().unwrap(), &["fr".into(), "en".into()]).unwrap();
    assert_eq!(family.variants.keys().collect::<Vec<_>>(), ["fr", "en"]);
    assert!(family.variants["fr"].fields.contains_key("title"));
    assert!(family.variants["fr"].template.is_none());
    assert_eq!(family.theme.unwrap().base.unwrap().as_str(), "report");
}
