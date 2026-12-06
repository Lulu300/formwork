//! The theme text slots (4.2): the notice, cover note and closing text of the theme part,
//! filled and written as Typst markup, checked against golden files for three themes.

use std::path::{Path, PathBuf};

use formwork_core::ProfilePackage;
use formwork_core::diagram::NoRenderer;
use formwork_core::family::FamilyPackage;
use formwork_core::theme::VariantTheme;
use formwork_typst_writer::{TypstJob, write};

/// The folder of the theme fixtures.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/themes")
}

/// The slot fixture: a short document with a title block, a heading and a footnote.
fn markdown() -> String {
    std::fs::read_to_string(fixtures().join("slots.md")).unwrap()
}

/// The built-in theme `id` in English with the three slots set: tokens, inline Markdown,
/// paragraphs and a link to a heading.
fn with_slots(id: &str) -> ProfilePackage {
    let mut package = FamilyPackage::of_built_in_theme(id.parse().unwrap(), "en")
        .resolve(None)
        .unwrap()
        .value;
    let theme = package.theme.as_mut().unwrap();
    theme.notice = Some("Internal use\nonly".into());
    theme.cover_note =
        Some("Prepared by **{organization}** for *{title}*.\n\nSee [the scope](#scope).".into());
    theme.closing = Some("Questions? [Ask us](mailto:support@acme.example) or `ops`.".into());
    package
}

/// The job of `markdown` with `package`, and the ids of its warnings.
fn job(markdown: &str, package: &ProfilePackage) -> (TypstJob, Vec<&'static str>) {
    let output = write(markdown, &fixtures(), package, &[], false, &NoRenderer).unwrap();
    let ids = output.warnings.iter().map(|w| w.id).collect();
    (output.value, ids)
}

#[test]
fn the_slots_of_report_memo_and_docs_match_their_golden_markup() {
    for id in ["report", "memo", "docs"] {
        let (job, warnings) = job(&markdown(), &with_slots(id));
        assert!(warnings.is_empty(), "{id}: {warnings:?}");
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/golden/{id}.typ"));
        if std::env::var_os("FORMWORK_REGENERATE").is_some() {
            std::fs::write(&path, &job.main).unwrap();
            continue;
        }
        let golden = std::fs::read_to_string(&path).unwrap();
        assert!(
            job.main == golden,
            "{id} differs from {}; FORMWORK_REGENERATE=1 rewrites it",
            path.display()
        );
    }
}

#[test]
fn a_slot_fills_its_tokens_and_keeps_its_inline_markdown() {
    let (job, _) = job(&markdown(), &with_slots("paper"));
    // In the notice, a line break is a space.
    assert!(
        job.main.contains("  notice: [Internal use only],\n"),
        "{}",
        job.main
    );
    assert!(
        job.main.contains(
            "  cover-note: [Prepared by #strong[Acme] for #emph[Orbis Telemetry]\\.\n\nSee #link(<fw-h1>)[the scope]\\.],\n"
        ),
        "{}",
        job.main
    );
    assert!(
        job.main.ends_with(
            "#fw-closing[Questions\\? #link(\"mailto:support@acme.example\")[Ask us] or #raw(\"ops\")\\.]\n"
        ),
        "{}",
        job.main
    );
}

#[test]
fn smp_20_a_slot_shows_a_heading_or_a_picture_as_text() {
    let mut package = with_slots("paper");
    let theme = package.theme.as_mut().unwrap();
    theme.notice = Some("![Acme logo](logo.png) <b>{nosuch}</b>".into());
    theme.cover_note = Some("# Heading\n\n- item [run](javascript:alert(1))".into());
    let (job, warnings) = job(&markdown(), &package);
    assert!(
        job.main.contains("  notice: [Acme logo ],\n"),
        "{}",
        job.main
    );
    assert!(
        job.main.contains("  cover-note: [Heading\n\nitem run],\n"),
        "{}",
        job.main
    );
    assert_eq!(warnings, ["SMP-15", "SMP-20", "LNK-10", "SMP-20"]);
    let messages: Vec<String> = write(&markdown(), &fixtures(), &package, &[], false, &NoRenderer)
        .unwrap()
        .warnings
        .iter()
        .filter(|w| w.id == "SMP-20")
        .map(|w| w.message.clone())
        .collect();
    assert!(messages[0].contains("`notice`") && messages[1].contains("`cover_note`"));
}

#[test]
fn an_empty_override_shows_no_slot_in_that_language() {
    let family = with_slots("paper").theme.unwrap();
    let override_ = VariantTheme {
        notice: Some(String::new()),
        closing: Some(String::new()),
        ..VariantTheme::default()
    };
    let mut package = with_slots("paper");
    package.theme = Some(family.for_variant(Some(&override_)));
    let (job, _) = job(&markdown(), &package);
    assert!(job.main.contains("  notice: none,\n"), "{}", job.main);
    assert!(!job.main.contains("#fw-closing"), "{}", job.main);
    // The cover note, unset in the override, is the family's.
    assert!(
        job.main.contains("  cover-note: [Prepared by"),
        "{}",
        job.main
    );
}
