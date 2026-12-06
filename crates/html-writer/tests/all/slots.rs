//! The theme text slots (4.2): the notice, cover note and closing text of the theme part,
//! filled and written as HTML, checked against golden files for three themes.

use std::path::{Path, PathBuf};

use formwork_core::ProfilePackage;
use formwork_core::diagram::NoRenderer;
use formwork_core::family::FamilyPackage;
use formwork_core::theme::VariantTheme;
use formwork_html_writer::write;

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

/// The body of the page of `markdown` with `package`, and the ids of its warnings.
fn body(markdown: &str, package: &ProfilePackage) -> (String, Vec<&'static str>) {
    let output = write(markdown, &fixtures(), package, &[], false, &NoRenderer).unwrap();
    let ids = output.warnings.iter().map(|w| w.id).collect();
    (output.value.body, ids)
}

#[test]
fn the_slots_of_report_memo_and_docs_match_their_golden_html() {
    for id in ["report", "memo", "docs"] {
        let (html, warnings) = body(&markdown(), &with_slots(id));
        assert!(warnings.is_empty(), "{id}: {warnings:?}");
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/golden/{id}.html"));
        if std::env::var_os("FORMWORK_REGENERATE").is_some() {
            std::fs::write(&path, &html).unwrap();
            continue;
        }
        let golden = std::fs::read_to_string(&path).unwrap();
        assert!(
            html == golden,
            "{id} differs from {}; FORMWORK_REGENERATE=1 rewrites it",
            path.display()
        );
    }
}

#[test]
fn a_slot_fills_its_tokens_and_keeps_its_inline_markdown() {
    let (html, _) = body(&markdown(), &with_slots("paper"));
    // In the notice, a line break is a space; the paper theme has no cover.
    assert!(
        html.contains("<header class=\"fw-title\"><p class=\"fw-notice\">Internal use only</p>"),
        "{html}"
    );
    assert!(html.contains(
        "<div class=\"fw-cover-note\"><p>Prepared by <strong>Acme</strong> for <em>Orbis Telemetry</em>.</p><p>See <a href=\"#scope\">the scope</a>.</p></div>\n</header>"
    ), "{html}");
    // The closing text ends the body, before the footnotes.
    assert!(html.contains(
        "<div class=\"fw-closing\"><p>Questions? <a href=\"mailto:support@acme.example\">Ask us</a> or <code>ops</code>.</p></div>\n<section class=\"footnotes\""
    ), "{html}");
}

#[test]
fn smp_20_11_a_slot_shows_a_heading_or_a_picture_as_text_and_safe_links_only() {
    let mut package = with_slots("paper");
    let theme = package.theme.as_mut().unwrap();
    theme.notice = Some("![Acme logo](logo.png) <b>bold</b>".into());
    theme.cover_note = Some("# Heading\n\n| A | B |\n|---|---|\n| 1 | 2 |".into());
    theme.closing = Some("[run](javascript:alert(1)) [open](acme:report)".into());
    let (html, warnings) = body(&markdown(), &package);
    assert!(
        html.contains("<p class=\"fw-notice\">Acme logo bold</p>"),
        "{html}"
    );
    assert!(
        html.contains("<div class=\"fw-cover-note\"><p>Heading</p><p>A · B</p><p>1 · 2</p></div>"),
        "{html}"
    );
    assert!(
        html.contains("<div class=\"fw-closing\"><p>run open</p></div>"),
        "{html}"
    );
    assert_eq!(warnings, ["SMP-20", "SMP-20", "LNK-10", "SMP-11"]);
}

#[test]
fn an_empty_override_shows_no_slot_and_a_cover_takes_the_notice_and_note() {
    let mut package = with_slots("memo");
    let family = package.theme.clone().unwrap();
    let override_ = VariantTheme {
        closing: Some(String::new()),
        ..VariantTheme::default()
    };
    package.theme = Some(family.for_variant(Some(&override_)));
    package.theme.as_mut().unwrap().cover = Some(true);
    let (html, _) = body(&markdown(), &package);
    assert!(!html.contains("fw-closing"), "{html}");
    // memo has no cover: `cover: true` puts its title block, notice and cover note in a band.
    let band = html.split_once("<div class=\"fw-band\">").unwrap().1;
    let band = band
        .split_once("</div>\n<div class=\"fw-layout\">")
        .unwrap()
        .0;
    assert!(
        band.contains("fw-notice") && band.contains("fw-cover-note"),
        "{band}"
    );
}
