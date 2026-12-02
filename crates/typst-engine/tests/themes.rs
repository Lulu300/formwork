//! The seven built-in themes on the theme sample (`tests/themes/sample.md`): each makes
//! its PDF with no warning the sample does not explain, the same bytes each time, and
//! its words in the document's language (V4-D11, SPEC §12).

use std::path::{Path, PathBuf};

use formwork_core::family::FamilyPackage;
use formwork_core::theme::BUILT_IN_THEMES;
use formwork_core::{Output, ProfilePackage};
use formwork_mermaid::MermaidRenderer;
use formwork_typst_engine::TypstEngine;
use formwork_typst_writer::{Render, TypstCompiler, TypstJob, compile_warnings, write};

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

/// The job of `markdown` in the theme `id`, with every warning's key.
fn job(markdown: &str, id: &str, lang: &str) -> (TypstJob, Vec<String>) {
    let Output { value, warnings } = write(
        markdown,
        &sample_dir(),
        &theme(id, lang),
        &[],
        false,
        &MermaidRenderer,
    )
    .unwrap();
    let keys = warnings.iter().map(|w| w.text.key().to_owned()).collect();
    (value, keys)
}

/// The text of every page of a PDF, without white space: letter-spaced capitals come
/// out of a PDF one letter at a time.
fn pdf_text(pdf: &[u8]) -> String {
    let document = lopdf::Document::load_mem(pdf).unwrap();
    let pages: Vec<u32> = document.get_pages().keys().copied().collect();
    let text = document.extract_text(&pages).unwrap();
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// `text` without white space, to look for it in [`pdf_text`].
fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn every_theme_makes_the_sample_the_same_each_time_without_warnings() {
    for built_in in BUILT_IN_THEMES {
        let (job, warnings) = job(&sample(false), built_in.id, "en");
        // The sample is clean: nothing dropped, every font shipped, every diagram drawn.
        assert!(warnings.is_empty(), "{}: {warnings:?}", built_in.id);
        let first = TypstEngine.compile(&job, Render::Pdf).unwrap();
        let compiled = compile_warnings(&job, &first);
        assert!(compiled.is_empty(), "{}: {compiled:?}", built_in.id);
        assert!(first.pages >= 2, "{}", built_in.id);
        let again = TypstEngine.compile(&job, Render::Pdf).unwrap();
        assert_eq!(
            first.files, again.files,
            "{}: not deterministic",
            built_in.id
        );
        let text = pdf_text(&first.files[0]);
        for expected in ["Orbis Telemetry Pipeline", "Capacity", "Rollout"] {
            assert!(
                text.contains(&compact(expected)),
                "{}: {expected}",
                built_in.id
            );
        }
    }
}

#[test]
fn each_theme_shows_what_its_manifest_reads() {
    let shows = |id: &str, fr: bool| {
        let lang = if fr { "fr" } else { "en" };
        let (job, _) = job(&sample(fr), id, lang);
        let rendered = TypstEngine.compile(&job, Render::Pdf).unwrap();
        pdf_text(&rendered.files[0])
    };
    let report = shows("report", false);
    for expected in ["ACME", "Revision history", "Page 1 of", "Figure 1"] {
        assert!(report.contains(&compact(expected)), "report: {expected}");
    }
    let memo = shows("memo", false);
    for expected in ["MEMO", "Platform steering group", "Subject"] {
        assert!(memo.contains(&compact(expected)), "memo: {expected}");
    }
    assert!(
        !memo.contains("Contents"),
        "memo has no contents by default"
    );
    assert!(shows("article", false).contains("Abstract"));
    assert!(shows("spec", false).contains("SPECIFICATION"));
    // The paper theme reads none of these keys.
    let paper = shows("paper", false);
    assert!(!paper.contains("Platformsteeringgroup") && !paper.contains("Abstract"));
}

#[test]
fn every_word_a_theme_shows_follows_the_document_language() {
    for (id, words) in [
        (
            "report",
            &["Historique des versions", "Table des matières", "sur"][..],
        ),
        ("memo", &["NOTE", "Objet", "Avertissement"][..]),
        ("article", &["Résumé", "Table des matières"][..]),
        ("spec", &["SPÉCIFICATION", "Historique des versions"][..]),
    ] {
        let (job, _) = job(&sample(true), id, "fr");
        let rendered = TypstEngine.compile(&job, Render::Pdf).unwrap();
        let text = pdf_text(&rendered.files[0]);
        for word in words {
            assert!(text.contains(&compact(word)), "{id}: {word}");
        }
        assert!(text.contains("20novembre2026"), "{id}: the date in French");
    }
}

#[test]
fn smp_12_a_theme_setting_for_a_later_version_warns() {
    let mut package = theme("report", "en");
    package.theme.as_mut().unwrap().logo = Some("theme/logo.svg".to_owned().try_into().unwrap());
    let warnings = write(
        "Text.\n",
        &sample_dir(),
        &package,
        &[],
        false,
        &MermaidRenderer,
    )
    .unwrap()
    .warnings;
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["SMP-12.not-yet"]);
}

/// A handout whose notes are too many for the margin beside their text: twelve long notes
/// on twelve short lines, one in a table and one in a list, then `filler` paragraphs.
fn dense_notes(filler: usize) -> String {
    let long = "This note is long on purpose, so that the margin fills up quickly: it \
                repeats a few words about the Acme pipeline and the Orbis sites, then a \
                few more, so that it takes several lines in the narrow column.";
    let mut markdown = String::from("---\ntitle: Dense notes\nlang: en\n---\n\nIntro.\n\n");
    for n in 1..=12 {
        markdown += &format!("Line {n}.[^n{n}]\n\n");
    }
    markdown += "| A | B |\n|---|---|\n| x[^t] | y |\n\n- an item[^l]\n\nEnd.\n\n";
    for n in 0..filler {
        markdown += &format!(
            "Paragraph {n} of filler text that runs on for a while, so that the document needs more pages.\n\n"
        );
    }
    for n in 1..=12 {
        markdown += &format!("[^n{n}]: Note {n}. {long}\n");
    }
    markdown + "[^t]: Note in a table.\n[^l]: Note in a list.\n"
}

#[test]
fn smp_13_sidenotes_never_overlap_and_never_vanish() {
    for (filler, expected) in [(0, vec!["SMP-13.sidenotes"]), (60, Vec::new())] {
        let (job, warnings) = job(&dense_notes(filler), "handout", "en");
        assert!(warnings.is_empty(), "{warnings:?}");
        let rendered = TypstEngine.compile(&job, Render::Pdf).unwrap();
        // One pass per page: Typst converges, so it gives no warning of its own.
        assert!(rendered.warnings.is_empty(), "{:?}", rendered.warnings);
        let keys: Vec<&str> = compile_warnings(&job, &rendered)
            .iter()
            .map(|w| w.text.key())
            .collect();
        assert_eq!(keys, expected, "{filler} filler paragraphs");
        // Beside its text, carried to a later page or after the body, every note shows.
        let text = pdf_text(&rendered.files[0]);
        for n in 1..=12 {
            assert!(text.contains(&format!("Note{n}.This")), "note {n}");
        }
        assert!(text.contains("Noteinatable.") && text.contains("Noteinalist."));
    }
}
