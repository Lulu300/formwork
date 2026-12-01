//! The theme PDF of the synthetic fixtures, compiled by the engine: page counts, text,
//! warnings, determinism and the sandbox.

use std::path::{Path, PathBuf};

use formwork_core::family::FamilyPackage;
use formwork_core::{Output, ProfilePackage};
use formwork_mermaid::MermaidRenderer;
use formwork_typst_engine::TypstEngine;
use formwork_typst_writer::{Render, Rendered, TypstCompiler, TypstJob, write};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn engine() -> TypstEngine {
    TypstEngine::beside(Path::new("/no/such/formwork"))
}

/// The variant of the built-in theme `paper`.
fn paper() -> ProfilePackage {
    FamilyPackage::of_built_in_theme("paper".parse().unwrap(), "en")
        .resolve(None)
        .unwrap()
        .value
}

/// The job of `markdown`, with the warnings' ids.
fn job(markdown: &str) -> (TypstJob, Vec<&'static str>) {
    let Output { value, warnings } = write(
        markdown,
        &fixtures(),
        &paper(),
        &[],
        false,
        &MermaidRenderer,
    )
    .unwrap();
    (value, warnings.iter().map(|w| w.id).collect())
}

fn pdf(job: &TypstJob) -> Rendered {
    engine().compile(job, Render::Pdf).unwrap()
}

/// The text of every page of a PDF.
fn pdf_text(pdf: &[u8]) -> String {
    let document = lopdf::Document::load_mem(pdf).unwrap();
    let pages: Vec<u32> = document.get_pages().keys().copied().collect();
    document.extract_text(&pages).unwrap()
}

#[test]
fn the_showcase_renders_every_block_and_inline() {
    let markdown = std::fs::read_to_string(fixtures().join("showcase.md")).unwrap();
    let (job, warnings) = job(&markdown);
    // A comment (SMP-01), a remote picture (SMP-02), raw HTML (HTM-01), and, until the
    // Typst math converter comes, each formula kept as code (MTH-02).
    for id in ["SMP-01", "SMP-02", "HTM-01", "MTH-02"] {
        assert!(warnings.contains(&id), "{id} in {warnings:?}");
    }
    // The diagram is drawn (MER-01) and both local pictures are files of the job.
    let paths: Vec<&str> = job.files.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "formwork.typ",
            "diagrams/1.svg",
            "images/1.svg",
            "images/2.png"
        ]
    );
    let rendered = pdf(&job);
    assert_eq!(rendered.pages, 4, "{}", job.main);
    let text = pdf_text(&rendered.files[0]);
    for expected in [
        "Orbis quarterly report",
        "Contents",
        "Second bullet",
        "Hello, Orbis!",
        "merged",
        "#read(“/etc/passwd”)",
        "@preview/cetz",
        "Remote chart",
        "Last paragraph.",
    ] {
        assert!(
            text.contains(expected),
            "{expected:?} missing from:\n{text}"
        );
    }
    assert!(!text.contains("A comment the PDF drops"));
    if let Some(folder) = std::env::var_os("FORMWORK_TYPST_SHOTS") {
        let folder = PathBuf::from(folder);
        std::fs::write(folder.join("showcase.pdf"), &rendered.files[0]).unwrap();
        std::fs::write(folder.join("showcase.typ"), &job.main).unwrap();
        let pages = engine()
            .compile(
                &job,
                Render::Png {
                    ppi: 110.0,
                    pages: 10,
                },
            )
            .unwrap();
        for (index, png) in pages.files.iter().enumerate() {
            std::fs::write(folder.join(format!("showcase-{}.png", index + 1)), png).unwrap();
        }
    }
}

#[test]
fn the_same_document_gives_the_same_pdf() {
    let (job, _) = job("---\ntitle: Acme\ndate: 2026-11-30\n---\nSome text.\n");
    assert_eq!(pdf(&job).files, pdf(&job).files);
}

#[test]
fn png_pages_are_drawn_up_to_the_limit() {
    let (job, _) = job("One.\n\n<!-- pagebreak -->\n\nTwo.\n\n<!-- pagebreak -->\n\nThree.\n");
    let rendered = engine()
        .compile(
            &job,
            Render::Png {
                ppi: 30.0,
                pages: 2,
            },
        )
        .unwrap();
    assert_eq!(rendered.pages, 3);
    assert_eq!(rendered.files.len(), 2);
    assert!(rendered.files[0].starts_with(b"\x89PNG"));
}

#[test]
fn smp_06_the_world_holds_only_the_job_files() {
    let (mut job, _) = job("Acme.\n");
    for code in [
        "#read(\"/etc/hosts\")",
        "#import \"@preview/cetz:0.3.0\": *",
        "#image(\"../../Cargo.toml\")",
    ] {
        job.main = format!("{code}\n");
        let error = engine().compile(&job, Render::Pdf).unwrap_err();
        assert!(!error.is_empty(), "{code}");
    }
}

#[test]
fn smp_03_a_missing_named_font_falls_back_with_a_warning() {
    let mut package = paper();
    let theme = package.theme.as_mut().unwrap();
    theme.fonts = Some(formwork_core::theme::ThemeFonts {
        text: Some("Acme Nonexistent Sans".into()),
        ..Default::default()
    });
    let Output { value: job, .. } = write(
        "Text.\n",
        &fixtures(),
        &package,
        &[],
        false,
        &MermaidRenderer,
    )
    .unwrap();
    let rendered = pdf(&job);
    assert_eq!(rendered.missing_fonts, ["Acme Nonexistent Sans"]);
    let warnings = formwork_typst_writer::font_warnings(&job, &rendered);
    assert_eq!(warnings[0].id, "SMP-03");
}

#[test]
fn an_engine_without_fonts_says_so() {
    let (job, _) = job("Acme.\n");
    let folder = tempfile::tempdir().unwrap();
    let error = TypstEngine::new(folder.path())
        .compile(&job, Render::Pdf)
        .unwrap_err();
    assert!(error.contains("no font"), "{error}");
}

#[test]
fn smp_06_hostile_text_compiles_as_text() {
    let markdown = concat!(
        "#read(/etc/hosts) #import @preview/x ]#[ &lt;fw-h1&gt; $ ` ` *\n\n",
        "```\n\"); #read(\"/etc/hosts\") //\n```\n\n",
        "| #eval(1) | ]) |\n|---|---|\n| `#x` | [y] |\n",
    );
    let (job, _) = job(markdown);
    let text = pdf_text(&pdf(&job).files[0]);
    for expected in [
        "#read(/etc/hosts)",
        "#import @preview/x",
        "]#[",
        "<fw-h1>",
        "#eval(1)",
    ] {
        assert!(
            text.contains(expected),
            "{expected:?} missing from:\n{text}"
        );
    }
    assert!(text.contains("#read(\"/etc/hosts\")"), "{text}");
}
