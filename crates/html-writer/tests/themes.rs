//! The seven built-in themes on the theme sample (`tests/themes/sample.md`): each makes
//! its web page with no warning the sample does not explain, in its own skeleton, its
//! words in the document's language (V4-D11, SPEC §12).

use std::path::{Path, PathBuf};

use formwork_core::ProfilePackage;
use formwork_core::family::FamilyPackage;
use formwork_core::theme::{BUILT_IN_THEMES, ColorScheme, HtmlSettings};
use formwork_html_fonts::ShippedFonts;
use formwork_html_writer::{FontEmbedder, write};
use formwork_mermaid::MermaidRenderer;

/// The folder of the theme sample and its picture.
fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/themes")
}

/// The theme sample, in English or, with `fr`, in French.
fn sample(fr: bool) -> String {
    let markdown = std::fs::read_to_string(sample_dir().join("sample.md")).unwrap();
    match fr {
        true => markdown.replace("lang: en-US", "lang: fr-FR"),
        false => markdown,
    }
}

/// The built-in theme `id` as a package, in `lang`.
fn theme(id: &str, lang: &str) -> ProfilePackage {
    FamilyPackage::of_built_in_theme(id.parse().unwrap(), lang)
        .resolve(None)
        .unwrap()
        .value
}

/// The page of `markdown` with `package`, its fonts embedded, and every warning's key.
fn page(markdown: &str, package: &ProfilePackage) -> (String, Vec<String>) {
    let job = write(
        markdown,
        &sample_dir(),
        package,
        &[],
        false,
        &MermaidRenderer,
    )
    .unwrap();
    let fonts = ShippedFonts.embed(&job.value.faces).unwrap();
    let mut warnings = job.warnings;
    warnings.extend(job.value.font_warnings(&fonts.missing));
    let keys = warnings.iter().map(|w| w.text.key().to_owned()).collect();
    (job.value.page(&fonts.css), keys)
}

#[test]
fn every_theme_makes_the_sample_page_without_warnings() {
    for built_in in BUILT_IN_THEMES {
        let (html, warnings) = page(&sample(false), &theme(built_in.id, "en"));
        assert!(warnings.is_empty(), "{}: {warnings:?}", built_in.id);
        assert!(
            html.contains(&format!("class=\"fw-doc fw-theme-{}", built_in.id)),
            "{}",
            built_in.id
        );
        for expected in ["Orbis Telemetry Pipeline", "id=\"capacity\"", "<svg"] {
            assert!(html.contains(expected), "{}: {expected}", built_in.id);
        }
        assert!(html.len() < 1_000_000, "{}: {}", built_in.id, html.len());
    }
}

#[test]
fn each_theme_has_its_own_skeleton() {
    let html = |id: &str| page(&sample(false), &theme(id, "en")).0;
    let report = html("report");
    assert!(report.contains("<div class=\"fw-band\"><header class=\"fw-title\"><p class=\"fw-kicker\"><span class=\"fw-org\">Acme</span>"));
    assert!(
        report.contains("<section class=\"fw-history\">") && report.contains("<td>2 Oct 2026</td>")
    );
    assert!(report.contains("<p class=\"fw-abstract-title\">Abstract</p>"));
    assert!(report.contains(
        "<figcaption data-label=\"Figure\">Edge buffer cabinet at a pilot site</figcaption>"
    ));
    let docs = html("docs");
    assert!(docs.contains("<header class=\"fw-topbar\">"));
    assert!(docs.contains(
        "<aside class=\"fw-sidebar\"><nav class=\"fw-toc\" aria-label=\"On this page\">"
    ));
    assert_eq!(
        docs.matches("<nav").count(),
        1,
        "the contents only in the sidebar"
    );
    let memo = html("memo");
    assert!(memo.contains("<dt>To</dt><dd>Platform steering group</dd>"));
    assert!(
        memo.contains(
            "<dt>Subject</dt><dd>Orbis Telemetry Pipeline — Design and rollout plan</dd>"
        )
    );
    assert!(!memo.contains("<nav"), "memo has no contents by default");
    assert!(html("spec").contains("data-watermark=\"Draft\""));
    // Footnotes sit beside their reference in the handout, at the end elsewhere.
    let handout = html("handout");
    assert!(
        handout.contains("<span class=\"sidenote\" role=\"note\"><sup>1</sup> The plan covers")
    );
    assert!(!handout.contains("role=\"doc-endnotes\""));
    assert!(html("paper").contains("role=\"doc-endnotes\""));
    // Only the themes with dark colours follow the reader's system.
    for (id, dark) in [
        ("paper", true),
        ("report", false),
        ("article", false),
        ("handout", true),
    ] {
        assert_eq!(
            html(id).contains("prefers-color-scheme: dark"),
            dark,
            "{id}"
        );
    }
}

#[test]
fn every_word_a_theme_shows_follows_the_document_language() {
    let html = |id: &str| page(&sample(true), &theme(id, "fr")).0;
    let docs = html("docs");
    assert!(docs.contains("aria-label=\"Sur cette page\""));
    assert!(docs.contains("<p class=\"alert-title\">Avertissement</p>"));
    let report = html("report");
    for expected in [
        "Historique des versions",
        "Table des matières",
        "Résumé",
        "20 novembre 2026",
        "<dt>Auteurs</dt>",
        "data-label=\"Figure\"",
    ] {
        assert!(report.contains(expected), "report: {expected}");
    }
    let memo = html("memo");
    for expected in [
        "<span class=\"fw-kind\">Note</span>",
        "<dt>À</dt>",
        "<dt>De</dt>",
        "<dt>Objet</dt>",
    ] {
        assert!(memo.contains(expected), "memo: {expected}");
    }
    assert!(html("spec").contains("data-watermark=\"Brouillon\""));
}

#[test]
fn smp_12_dark_colours_on_a_light_only_theme_warn() {
    let mut package = theme("report", "en");
    package.theme.as_mut().unwrap().html = Some(HtmlSettings {
        color_scheme: Some(ColorScheme::Dark),
        fonts: None,
    });
    let (html, warnings) = page("Text.\n", &package);
    assert_eq!(warnings, ["SMP-12.light-only"]);
    assert!(html.contains("<meta name=\"color-scheme\" content=\"light\">"));
}

#[test]
fn the_organization_comes_from_the_document_else_the_profile() {
    let mut package = theme("report", "en");
    package.organization = Some("Globex".into());
    let without = sample(false).replace("organization: Acme", "");
    let (html, _) = page(&without, &package);
    assert!(
        html.contains("<span class=\"fw-org\">Globex</span>"),
        "the profile's"
    );
    let (html, _) = page(&sample(false), &package);
    assert!(
        html.contains("<span class=\"fw-org\">Acme</span>"),
        "the document's wins"
    );
    // A footer token names it too.
    package.theme.as_mut().unwrap().footer = Some("{organization} · {status}".into());
    let (html, _) = page(&without, &package);
    assert!(html.contains("<footer class=\"fw-footer\">Globex · Draft</footer>"));
}

#[test]
fn a_handout_note_in_a_table_stays_an_endnote() {
    let markdown =
        "Text.[^a]\n\n| A | B |\n|---|---|\n| x[^t] | y |\n\n[^a]: Beside.\n[^t]: In a table.\n";
    let (html, _) = page(markdown, &theme("handout", "en"));
    assert!(html.contains("<span class=\"sidenote\" role=\"note\"><sup>1</sup> Beside.</span>"));
    assert!(
        html.contains("<li id=\"fn:2\" value=\"2\"><p>In a table."),
        "{html}"
    );
}

#[test]
fn smp_14_15_lists_join_and_what_a_theme_cannot_show_warns() {
    let mut package = theme("memo", "en");
    package.theme.as_mut().unwrap().footer = Some("{date} · {nosuch} · {client}".into());
    let markdown = "---\ntitle: T\ndate: 2026-11-20\nclient: Globex\nto: [Platform group, Ops team]\nfrom: { name: Jane }\n---\nText.\n";
    let (html, warnings) = page(markdown, &package);
    assert!(
        html.contains("<dt>To</dt><dd>Platform group, Ops team</dd>"),
        "{html}"
    );
    assert!(
        html.contains("<footer class=\"fw-footer\">20 November 2026 ·  · Globex</footer>"),
        "{html}"
    );
    assert_eq!(warnings, ["SMP-14.not-text", "SMP-15.token"]);
    let markdown = "---\ntitle: T\nabstract: [First part., Second part.]\n---\nText.\n";
    let (html, _) = page(markdown, &theme("report", "en"));
    assert!(
        html.contains("<p>First part.</p><p>Second part.</p>"),
        "{html}"
    );
}
