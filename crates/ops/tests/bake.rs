//! Baking a variant's layout rules into its template (L5): the dry run, the fixed template
//! written to a file, and the bake installed through the replace-template path.

mod common;

use std::fs;

use common::{CORP, Home, installed};
use formwork_core::layout::{Layout, PageNumbers};
use formwork_ops::{
    BakeChange, BakeRequest, Error, KeptReason, KeptRule, LayoutKey, TemplateState, bake_template,
    template_layout,
};

/// Widow control off in the document defaults.
const WIDOWS_OFF: &str =
    r#"<w:pPrDefault><w:pPr><w:widowControl w:val="0"/></w:pPr></w:pPrDefault>"#;

/// The rules of the [`CORP`] variant: widow control the template can carry, a table rule
/// it cannot, and a page break for a heading style it lacks.
fn rules() -> Layout {
    serde_json::from_value(serde_json::json!({
        "tables": { "split_rows": false },
        "headings": { "page_break_before": [1] },
        "widow_control": false
    }))
    .unwrap()
}

/// A home whose [`CORP`] variant has [`rules`].
fn home_with_rules() -> Home {
    let home = Home::new();
    let store = home.store();
    let mut package = store.load(CORP).unwrap();
    package.family.variants["en"].layout = rules();
    store.save(&package).unwrap();
    home
}

/// The styles part of a template.
fn styles_of(template: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(template)).unwrap();
    std::io::read_to_string(zip.by_name("word/styles.xml").unwrap()).unwrap()
}

fn kept(rule: LayoutKey, reason: KeptReason) -> KeptRule {
    KeptRule { rule, reason }
}

#[test]
fn a_dry_run_reports_the_bake_and_changes_nothing() {
    let home = home_with_rules();
    let store = home.store();
    let file = home.root().join("profiles/corp.formwork-profile");
    let saved = fs::read(&file).unwrap();
    let request = BakeRequest {
        dry_run: true,
        output: Some(home.work().join("fixed.docx")),
        ..BakeRequest::default()
    };
    let dry = bake_template(&store, CORP, &request).unwrap();
    assert!(dry.warnings.is_empty(), "{:?}", dry.warnings);
    let bake = &dry.value.bake;
    assert_eq!(bake.changes, [BakeChange::DocDefaults { on: false }]);
    assert_eq!(bake.removed, [LayoutKey::WidowControl]);
    assert_eq!(
        bake.kept,
        [
            kept(LayoutKey::TableWidth, KeptReason::Tables),
            kept(LayoutKey::SplitRows, KeptReason::Tables),
            // The template has no `heading 1`: a conversion adds Formwork's own (TPL-15).
            kept(LayoutKey::PageBreakBefore, KeptReason::StillNeeded),
        ]
    );
    assert_eq!(bake.layout.widow_control, None);
    assert_eq!(dry.value.fields, None);
    assert_eq!(dry.value.output, None);
    assert_eq!(fs::read(&file).unwrap(), saved, "a dry run writes nothing");
    assert!(!home.work().join("fixed.docx").exists());
}

#[test]
fn an_output_file_gets_the_fixed_template_and_nothing_is_installed() {
    let home = home_with_rules();
    let store = home.store();
    let out = home.work().join("fixed.docx");
    let request = BakeRequest {
        output: Some(out.clone()),
        ..BakeRequest::default()
    };
    let written = bake_template(&store, CORP, &request).unwrap().value;
    assert_eq!(written.output.as_deref(), Some(out.as_path()));
    assert!(styles_of(&fs::read(&out).unwrap()).contains(WIDOWS_OFF));
    let variant = installed(&store, CORP);
    assert_eq!(variant.profile.layout, rules());
    assert!(!styles_of(variant.word_template().unwrap()).contains("widowControl"));
    // An existing file is kept unless forced.
    assert!(matches!(
        bake_template(&store, CORP, &request),
        Err(Error::OutputExists(_))
    ));
    let forced = BakeRequest {
        force: true,
        ..request
    };
    bake_template(&store, CORP, &forced).unwrap();
}

#[test]
fn an_installed_bake_moves_the_rules_from_the_profile_to_the_template() {
    let home = home_with_rules();
    let store = home.store();
    let baked = bake_template(&store, CORP, &BakeRequest::default()).unwrap();
    assert!(baked.warnings.is_empty(), "{:?}", baked.warnings);
    // A bake moves no place: every field is found.
    let fields = baked.value.fields.unwrap();
    assert!(
        fields.lost.is_empty() && fields.new.is_empty(),
        "{fields:?}"
    );
    assert_eq!(fields.found.len(), 3);

    let variant = installed(&store, CORP);
    let layout = &variant.profile.layout;
    assert_eq!(layout.widow_control, None);
    assert_eq!(layout.tables.split_rows, Some(false));
    assert!(layout.headings.page_break_before.is_some());
    assert!(styles_of(variant.word_template().unwrap()).contains(WIDOWS_OFF));
    // Detection now sees the rule in the template.
    let report = template_layout(&store, CORP, None).unwrap();
    assert_eq!(report.widow_control.state, TemplateState::Off);
}

#[test]
fn the_app_bakes_the_rules_as_edited() {
    let home = Home::new();
    let store = home.store();
    let request = BakeRequest {
        dry_run: true,
        layout: Some(rules()),
        page_numbers: Some(PageNumbers::default()),
        ..BakeRequest::default()
    };
    let bake = bake_template(&store, CORP, &request).unwrap().value.bake;
    assert_eq!(bake.removed, [LayoutKey::WidowControl]);
    // An unknown language fails as for any variant.
    let german = BakeRequest {
        lang: Some("de".into()),
        ..BakeRequest::default()
    };
    assert!(matches!(
        bake_template(&store, CORP, &german),
        Err(Error::Profile(_))
    ));
}

#[test]
fn a_bake_that_changes_nothing_installs_nothing() {
    // Only the table width, which stays in the profile.
    let home = Home::new();
    let store = home.store();
    let file = home.root().join("profiles/corp.formwork-profile");
    let saved = fs::read(&file).unwrap();
    let baked = bake_template(&store, CORP, &BakeRequest::default()).unwrap();
    assert_eq!(baked.value.bake.changes, []);
    assert_eq!(baked.value.fields, None);
    assert_eq!(fs::read(&file).unwrap(), saved, "nothing is installed");
}
