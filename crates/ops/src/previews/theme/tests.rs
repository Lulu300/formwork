//! Tests of the theme preview cache.

use formwork_core::FamilyPackage;

use super::*;

#[test]
fn a_theme_preview_cache_hit_runs_neither_the_writer_nor_a_helper() {
    let home = tempfile::Builder::new()
        .prefix("formwork-")
        .tempdir()
        .unwrap();
    let store = ProfileStore::new(home.path().join("profiles"));
    // Custom Typst that is not UTF-8: writing the job fails, so only a hit succeeds.
    let mut package = FamilyPackage::of_built_in_theme("report".parse().unwrap(), "en");
    package.family.id = "acme".into();
    let custom = serde_json::json!({ "typst": "theme/custom.typ" });
    package.family.theme.as_mut().unwrap().custom = serde_json::from_value(custom).unwrap();
    (package.theme_files).insert("theme/custom.typ".into(), b"\xff".to_vec());
    store.install(&package).unwrap();
    let render = |pages| {
        render_theme_pages(
            &store,
            home.path(),
            "acme",
            None,
            None,
            pages,
            &Cancel::default(),
        )
    };
    assert!(matches!(render(1), Err(Error::Usage(_))));

    // The cache as a render of the first page of three leaves it.
    let folder = ThemeSample::of(&store, "acme", None)
        .unwrap()
        .value
        .folder(home.path());
    write(&folder.join(image_name(1)), b"\x89PNG").unwrap();
    let cached = CachedRender {
        record: PreviewRecord {
            pages: 3,
            engine: THEME_ENGINE.into(),
            date: "2026-12-07T10:00:00".into(),
            hash: None,
        },
        drawn: 1,
        writer_warned: false,
        notes: RenderNotes::from(&Rendered::default()),
    };
    write(&folder.join(RENDER), &serde_json::to_vec(&cached).unwrap()).unwrap();
    let hit = render(1).unwrap();
    assert_eq!(hit.value.files, [folder.join("1.png")]);
    assert_eq!(hit.value.record, cached.record);
    assert!(hit.warnings.is_empty(), "{:?}", hit.warnings);
    // Two pages were not drawn: a miss, which writes the job.
    assert!(matches!(render(2), Err(Error::Usage(_))));
}
