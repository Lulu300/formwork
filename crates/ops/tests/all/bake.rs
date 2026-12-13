//! Baking a variant's layout rules into its template (L5): the dry run, the fixed template
//! written to a file, and the bake installed through the replace-template path.

use crate::common;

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
/// for a table style it lacks, and a page break for a heading style it lacks.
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
            // The template has no `Table Grid` and no `heading 1`: a conversion adds
            // Formwork's own (TPL-15).
            kept(LayoutKey::SplitRows, KeptReason::NoTableStyle),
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
    // No rule at all.
    let home = Home::new();
    let store = home.store();
    let file = home.root().join("profiles/corp.formwork-profile");
    let saved = fs::read(&file).unwrap();
    let baked = bake_template(&store, CORP, &BakeRequest::default()).unwrap();
    assert_eq!(baked.value.bake.changes, []);
    assert_eq!(baked.value.fields, None);
    assert_eq!(fs::read(&file).unwrap(), saved, "nothing is installed");
}

#[test]
fn wrd_10_a_baked_dotx_stays_a_template_and_converts_to_a_document() {
    let home = Home::new();
    let store = home.store();
    let dotx = home.write("company.dotx", common::dotx_template());
    let none = formwork_ops::FamilyInfo::default();
    formwork_ops::new_profile(&store, &dotx, "company", "Company", &none, false).unwrap();
    let mut package = store.load("company").unwrap();
    for variant in package.family.variants.values_mut() {
        variant.layout = rules();
    }
    store.save(&package).unwrap();
    bake_template(&store, "company", &BakeRequest::default()).unwrap();
    let variant = installed(&store, "company");
    let baked = variant.word_template().unwrap();
    assert!(styles_of(baked).contains(WIDOWS_OFF));
    assert_eq!(common::main_content_type(baked), common::TEMPLATE_MAIN);

    let input = home.write(
        "doc.md",
        "---\ntitle: Spec\nprofile: company\n---\n\nBody text\n",
    );
    let request = formwork_ops::ConvertRequest {
        input,
        output: Some(home.work().join("doc.docx")),
        ..formwork_ops::ConvertRequest::default()
    };
    formwork_ops::convert(&store, &request).unwrap();
    let output = fs::read(home.work().join("doc.docx")).unwrap();
    assert_eq!(common::main_content_type(&output), common::DOCUMENT_MAIN);
}

#[test]
fn lay_09_a_full_width_baked_into_the_table_style_needs_no_rule() {
    let home = Home::new();
    let store = home.store();
    let grid = r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/></w:tblPr></w:style></w:styles>"#;
    let template = common::rewrite_parts(common::template(), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replace("</w:styles>", grid),
            _ => data,
        })
    });
    let file = home.write("grid.docx", template);
    let none = formwork_ops::FamilyInfo::default();
    formwork_ops::new_profile(&store, &file, "grid", "Grid", &none, false).unwrap();
    let mut package = store.load("grid").unwrap();
    for variant in package.family.variants.values_mut() {
        variant.layout =
            serde_json::from_value(serde_json::json!({ "tables": { "width": "page" } })).unwrap();
    }
    store.save(&package).unwrap();

    let baked = bake_template(&store, "grid", &BakeRequest::default()).unwrap();
    assert_eq!(baked.value.bake.removed, [LayoutKey::TableWidth]);
    let variant = installed(&store, "grid");
    assert!(
        variant.profile.layout.is_unset(),
        "{:?}",
        variant.profile.layout
    );
    assert!(
        styles_of(variant.word_template().unwrap())
            .contains(r#"<w:tblW w:w="5000" w:type="pct"/>"#)
    );

    // Without the rule, the tables still span the page: the style says so.
    let input = home.write(
        "doc.md",
        "---\ntitle: Prices\nprofile: grid\n---\n\n| Item | Price |\n|---|---|\n| Pen | 1.20 |\n",
    );
    let request = formwork_ops::ConvertRequest {
        input,
        output: Some(home.work().join("doc.docx")),
        ..formwork_ops::ConvertRequest::default()
    };
    formwork_ops::convert(&store, &request).unwrap();
    let output = fs::read(home.work().join("doc.docx")).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(output)).unwrap();
    let document = std::io::read_to_string(zip.by_name("word/document.xml").unwrap()).unwrap();
    assert!(
        document.contains(r#"<w:tblStyle w:val="TableGrid"/><w:tblW w:w="5000" w:type="pct"/>"#)
    );
}

/// The ids of `warnings`, with their message keys.
fn keys(warnings: &[formwork_core::Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.text.key()).collect()
}

#[test]
fn tpl_22_a_replace_after_a_bake_still_matches_the_fields_by_position() {
    let home = Home::new();
    let store = home.store();
    let french = home.write("acme-fr.docx", common::acme(&common::ACME_FR));
    let info = formwork_ops::FamilyInfo {
        lang: Some("fr".into()),
        ..formwork_ops::FamilyInfo::default()
    };
    formwork_ops::new_profile(&store, &french, "acme", "Acme", &info, false).unwrap();
    let mut package = store.load("acme").unwrap();
    package.family.variants["fr"].layout = rules();
    store.save(&package).unwrap();
    let baked = bake_template(&store, "acme", &BakeRequest::default()).unwrap();
    assert!(baked.value.fields.unwrap().lost.is_empty());

    let english = home.write("acme-en.docx", common::acme(&common::ACME_EN));
    let replaced = formwork_ops::replace_template(&store, "acme", None, &english, false).unwrap();
    assert_eq!(keys(&replaced.warnings), ["TPL-22.matched"; 4]);
    assert_eq!(
        replaced.value.report.matched.len(),
        4,
        "{:?}",
        replaced.value
    );
}

#[test]
fn tpl_21_a_replace_after_a_bake_still_reports_the_missing_body_start() {
    let home = home_with_rules();
    let store = home.store();
    bake_template(&store, CORP, &BakeRequest::default()).unwrap();
    // The fields of CORP are all there, its `{{body}}` marker is not.
    let file = home.write(
        "new.docx",
        common::docx_of(&["TITRE", "Version x.yz", "Access: ACCESS"]),
    );
    let replaced = formwork_ops::replace_template(&store, CORP, None, &file, false).unwrap();
    assert_eq!(
        keys(&replaced.warnings),
        [
            "TPL-09.replace-all",
            "TPL-21.no-marker",
            "TPL-20.lost",
            "TPL-20.lost",
            "TPL-20.lost"
        ]
    );
    assert_eq!(replaced.value.report.lost.len(), 3);
}
