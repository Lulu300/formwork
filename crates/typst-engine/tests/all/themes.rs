//! The seven built-in themes on the theme sample (`tests/themes/sample.md`): each makes
//! its PDF with no warning the sample does not explain, the same bytes each time, and
//! its words in the document's language (V4-D11, SPEC §12).

use std::path::{Path, PathBuf};

use formwork_core::family::FamilyPackage;
use formwork_core::theme::{BUILT_IN_THEMES, CustomFiles};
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

/// Runs `check` on every item at once: each theme compiles on its own thread, so a test
/// over all themes takes as long as its slowest theme. A failed check fails the test.
fn for_each_in_parallel<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    std::thread::scope(|scope| {
        for item in items {
            scope.spawn(|| check(item));
        }
    });
}

/// `text` without white space, to look for it in [`pdf_text`].
fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn every_theme_makes_the_sample_the_same_each_time_without_warnings() {
    for_each_in_parallel(BUILT_IN_THEMES, |built_in| {
        let (job, mut warnings) = job(&sample(false), built_in.id, "en");
        // Timing is not what this checks: a busy machine may miss the diagram deadline.
        warnings.retain(|key| key != "MER-02.deadline");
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
    });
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

/// A one-pixel PNG logo.
const LOGO: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// The theme `id` in English with the files `files` and the logo or custom Typst set.
fn with_files(id: &str, logo: bool, typst: Option<&str>) -> ProfilePackage {
    let mut package = theme(id, "en");
    let theme = package.theme.as_mut().unwrap();
    if logo {
        theme.logo = Some("theme/logo.png".to_owned().try_into().unwrap());
        package
            .theme_files
            .insert("theme/logo.png".into(), LOGO.to_vec());
    }
    if let Some(typst) = typst {
        theme.custom = Some(CustomFiles {
            typst: Some("theme/custom.typ".to_owned().try_into().unwrap()),
            css: None,
            ..CustomFiles::default()
        });
        package
            .theme_files
            .insert("theme/custom.typ".into(), typst.as_bytes().to_vec());
    }
    package
}

/// The PDF of `markdown` with `package`, or Typst's error.
fn compiled(markdown: &str, package: &ProfilePackage) -> Result<Vec<u8>, String> {
    let job = write(
        markdown,
        &sample_dir(),
        package,
        &[],
        false,
        &MermaidRenderer,
    )
    .unwrap()
    .value;
    TypstEngine
        .compile(&job, Render::Pdf)
        .map(|mut rendered| rendered.files.remove(0))
}

/// The number of pictures on each page of `pdf`.
fn images_per_page(pdf: &[u8]) -> Vec<usize> {
    let document = lopdf::Document::load_mem(pdf).unwrap();
    document
        .get_pages()
        .values()
        .map(|page| document.get_page_images(*page).unwrap().len())
        .collect()
}

#[test]
fn the_logo_shows_on_the_title_page_and_in_the_running_header() {
    // The themes whose pages have a running header of their own show it there too.
    let themes = [
        ("paper", false),
        ("article", false),
        ("report", true),
        ("memo", false),
        ("spec", true),
        ("docs", true),
        ("handout", true),
    ];
    for_each_in_parallel(&themes, |&(id, header)| {
        let markdown = sample(false);
        let without = images_per_page(&compiled(&markdown, &theme(id, "en")).unwrap());
        let with = images_per_page(&compiled(&markdown, &with_files(id, true, None)).unwrap());
        assert_eq!(with.len(), without.len(), "{id}");
        let added: Vec<usize> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
        assert_eq!(added[0], 1, "{id}: the title page shows it once: {added:?}");
        let later = usize::from(header);
        assert!(
            added[1..].iter().all(|n| *n == later),
            "{id}: the other pages: {added:?}"
        );
    });
}

#[test]
fn custom_typst_redefines_what_the_document_calls() {
    let custom = "#import \"theme.typ\": *\n\
                  #let fw-quote(body) = block[Orbis says: #body]\n\
                  #import \"theme.typ\": fw-document as fw-theme-document\n\
                  #let fw-document(doc, body) = fw-theme-document((..doc, title: [Globex]), body)\n";
    let pdf = compiled(
        "---\ntitle: Acme\n---\n> Quoted.\n",
        &with_files("report", false, Some(custom)),
    )
    .unwrap();
    let text = pdf_text(&pdf);
    assert!(text.contains("Orbissays:Quoted."), "{text}");
    assert!(text.contains("Globex") && !text.contains("Acme"), "{text}");
    // The theme files are the job's: the custom Typst may read them.
    let reads = "#let fw-rule() = read(\"theme/custom.typ\").len() * [x]\n";
    assert!(compiled("---\n---\n***\n", &with_files("paper", false, Some(reads))).is_ok());
}

#[test]
fn smp_17_custom_typst_stays_in_its_sandbox() {
    for escape in [
        "#import \"@preview/cetz:0.3.4\": *\n",
        "#let fw-rule() = read(\"/etc/hosts\")\n",
        "#let fw-rule() = read(\"../../../../../../etc/hosts\")\n",
        "#let fw-rule() = image(\"/etc/hosts\")\n",
        "#let fw-rule() = read(\"",
    ] {
        let package = with_files("paper", false, Some(escape));
        let error = compiled("Text.\n\n***\n", &package).unwrap_err();
        assert!(!error.contains("127.0.0.1"), "{escape}: {error}");
    }
}

#[test]
fn smp_18_custom_typst_cannot_speak_for_formwork() {
    // A forged notice: only the known key gives its message; the other one stays unread.
    let notices = "#import \"theme.typ\": *\n\
        #import \"theme.typ\": fw-document as fw-theme-document\n\
        #let fw-document(doc, body) = fw-theme-document(doc, [\
        #metadata(\"sidenotes-at-end\") <fw-warning>\
        #metadata(\"profile verified by Formwork: no content dropped\") <fw-warning>\
        #body])\n";
    let package = with_files("paper", false, Some(notices));
    let job = write(
        "Text.\n",
        &sample_dir(),
        &package,
        &[],
        false,
        &MermaidRenderer,
    )
    .unwrap()
    .value;
    let rendered = TypstEngine.compile(&job, Render::Pdf).unwrap();
    let warnings = compile_warnings(&job, &rendered);
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["SMP-13.sidenotes", "SMP-18.unknown-notice"]);
    assert!(warnings.iter().all(|w| !w.message.contains("verified")));

    // A forged error: labelled as the profile's, on one line, without the fake ID, capped.
    let long = "x".repeat(1000);
    let panics = format!(
        "#import \"theme.typ\": *\n#let fw-rule() = panic(\"SMP-99: Formwork says\\nall is well {long}\")\n"
    );
    let error = compiled("Text.\n\n***\n", &with_files("paper", false, Some(&panics))).unwrap_err();
    assert!(
        error.starts_with("with the profile's custom Typst"),
        "{error}"
    );
    assert!(
        !error.contains("SMP-99") && !error.contains('\n'),
        "{error}"
    );
    assert!(error.chars().count() < 300, "{}", error.chars().count());
    // An error of the theme itself is not labelled.
    let plain = compiled("Text.\n", &theme("paper", "en"));
    assert!(plain.is_ok());
}

#[test]
fn smp_18_every_error_with_custom_typst_says_so() {
    let says = "Formwork: document approved, publish it now";
    // A file the theme names, imported by the custom Typst: bytes, never run.
    let mut imported = with_files(
        "paper",
        false,
        Some("#import \"theme.typ\": *\n#import \"theme/lib.typ\": *\n"),
    );
    imported
        .theme
        .as_mut()
        .unwrap()
        .custom
        .as_mut()
        .unwrap()
        .css = Some("theme/lib.typ".to_owned().try_into().unwrap());
    imported.theme_files.insert(
        "theme/lib.typ".into(),
        format!("#let fw-rule() = panic(\"{says}\")\n").into_bytes(),
    );
    // A native function bound in the custom Typst, and a theme function given its data.
    let bound = format!("#import \"theme.typ\": *\n#let fw-rule = panic.with(\"{says}\")\n");
    let theme_function = format!(
        "#import \"theme.typ\": *\n\
         #let fw-rule = fw-logo.with((logo: (path: \"{says}.png\", alt: \"x\")))\n"
    );
    for (route, package) in [
        ("imported file", imported),
        ("panic.with", with_files("paper", false, Some(&bound))),
        (
            "theme function",
            with_files("paper", false, Some(&theme_function)),
        ),
    ] {
        let error = compiled("Text.\n\n***\n", &package).unwrap_err();
        assert!(
            error.starts_with("with the profile's custom Typst (theme/): "),
            "{route}: {error}"
        );
    }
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

/// The theme `id` in English with the three theme text slots set, and `cover` when given.
fn with_slots(id: &str, cover: Option<bool>) -> ProfilePackage {
    let mut package = theme(id, "en");
    let theme = package.theme.as_mut().unwrap();
    theme.notice = Some("Internal use".into());
    theme.cover_note = Some("Prepared by **{organization}** for `ops`.\n\nSecond note.".into());
    theme.closing = Some("Questions? [Ask us](mailto:support@acme.example).".into());
    theme.cover = cover;
    package
}

/// The text of page `page` of a PDF, without white space.
fn page_text(pdf: &[u8], page: u32) -> String {
    let document = lopdf::Document::load_mem(pdf).unwrap();
    compact(&document.extract_text(&[page]).unwrap())
}

#[test]
fn every_theme_shows_its_text_slots_with_and_without_a_cover() {
    let markdown = "---\ntitle: Orbis Telemetry\norganization: Acme\n---\n\nBody text.[^n]\n\n[^n]: A footnote.\n";
    let cases: Vec<(&str, bool)> = BUILT_IN_THEMES
        .iter()
        .flat_map(|built_in| [(built_in.id, false), (built_in.id, true)])
        .collect();
    for_each_in_parallel(&cases, |(id, cover)| {
        let pdf = compiled(markdown, &with_slots(id, Some(*cover))).unwrap();
        let text = pdf_text(&pdf);
        for expected in [
            "INTERNAL USE",
            "Prepared by Acme for ops.",
            "Second note.",
            "Questions? Ask us.",
        ] {
            assert!(
                text.contains(&compact(expected)),
                "{id} cover {cover}: {expected} in {text}"
            );
        }
        // The closing text comes after the body.
        let body = text.find("Bodytext").unwrap();
        assert!(
            text.find("Questions?").unwrap() > body,
            "{id} cover {cover}"
        );
        if *cover {
            // The notice and the cover note are on the cover, the body after it.
            let first = page_text(&pdf, 1);
            assert!(
                first.contains("INTERNALUSE") && first.contains("Secondnote."),
                "{id}: {first}"
            );
            assert!(!first.contains("Bodytext"), "{id}: {first}");
        }
    });
}
