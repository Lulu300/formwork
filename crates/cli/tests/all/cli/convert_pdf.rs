//! `formwork convert` to PDF, through an office engine or a theme, and to a web page.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::cli::{SPEC, formwork};
use crate::common::{Home, libreoffice_available, plain_docx};
use crate::pdf_check;

#[test]
fn convert_writes_the_docx_and_the_pdf_and_names_the_engine() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    home.write("spec.md", SPEC);
    let args = [
        "convert",
        "spec.md",
        "--to",
        "docx,pdf",
        "--pdf-engine",
        "libreoffice",
    ];
    let run = formwork(&home, &args);
    assert_ne!(run.code, 1, "{}", run.stderr);
    // A path built from the work folder prints with the platform separator.
    let here = |name: &str| Path::new(".").join(name).display().to_string();
    assert_eq!(
        run.stdout,
        format!(
            "{}\n{} (libreoffice)\n",
            here("Spec-V1.09.docx"),
            here("Spec-V1.09.pdf")
        )
    );
    assert!(home.work().join("Spec-V1.09.pdf").is_file());

    let again = formwork(&home, &[&args[..], &["--json"]].concat());
    assert_eq!(again.code, 1);
    assert!(again.json()["error"].as_str().unwrap().contains("--force"));

    let json = formwork(&home, &[&args[..], &["--force", "--json"]].concat()).json();
    assert_eq!(json["value"]["output"], here("Spec-V1.09.docx"));
    assert_eq!(json["value"]["pdf"], here("Spec-V1.09.pdf"));
    assert_eq!(json["value"]["pdf_engine"], "libreoffice");
}

#[test]
fn a_word_file_converts_to_pdf_without_a_markdown_file() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    home.write("report.docx", plain_docx());
    let run = formwork(
        &home,
        &[
            "convert",
            "report.docx",
            "--to",
            "pdf",
            "--pdf-engine",
            "libreoffice",
        ],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    assert_eq!(run.stdout, "report.pdf (libreoffice)\n");
    assert!(!home.work().join("report.md").exists());
}

/// A PDF made from Markdown with the built-in default profile has text and a table of
/// contents with the right page numbers (FLD-01, PDF-03).
#[test]
fn the_pdf_of_a_markdown_file_has_text_and_toc_page_numbers() {
    if !libreoffice_available() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let work = home.path().join("work");
    let paragraph = "Synthetic text for the PDF test. ".repeat(40);
    let mut markdown = String::from("---\ntitle: PDF test\ntoc: true\n---\n\n");
    for heading in ["Alpha", "Bravo", "Charlie", "Delta"] {
        markdown.push_str(&format!("# {heading}\n\n{paragraph}\n\n{paragraph}\n\n"));
    }
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("doc.md"), markdown).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_formwork"))
        .args([
            "convert",
            "doc.md",
            "--to",
            "docx,pdf",
            "--pdf-engine",
            "libreoffice",
        ])
        .current_dir(&work)
        .env("FORMWORK_HOME", home.path())
        .status()
        .unwrap();
    assert!(status.success() || status.code() == Some(2));
    assert!(work.join("doc.docx").is_file());
    let checked = pdf_check::check(&work.join("doc.pdf"), true).unwrap();
    assert_eq!(checked.toc_entries, 4);
    assert!(checked.pages > 4);
}

/// PDF-10: a PDF engine given for a conversion that makes no PDF has no effect, and says so.
#[test]
fn pdf_10_an_engine_without_a_pdf_is_warned() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let ids = |args: &[&str]| -> Vec<String> {
        let run = formwork(&home, args);
        assert_ne!(run.code, 1, "{}", run.stderr);
        run.json()["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let docx = ["convert", "spec.md", "--to", "docx", "--json", "--force"];
    assert!(!ids(&docx).contains(&"PDF-10".to_owned()));
    for engine in ["theme", "onlyoffice"] {
        let engine = [&docx[..], &["--pdf-engine", engine]].concat();
        assert!(ids(&engine).contains(&"PDF-10".to_owned()));
    }
}

/// PDF-10: the Markdown options given for a Word document have no effect, and one warning
/// names them; the same document converted without them gives none.
#[test]
fn pdf_10_markdown_options_for_a_docx_are_warned() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let made = formwork(&home, &["convert", "spec.md", "-o", "spec.docx"]);
    assert_ne!(made.code, 1, "{}", made.stderr);
    let back = ["convert", "spec.docx", "-o", "back.md", "--force", "--json"];
    let plain = formwork(&home, &back);
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    let options = [
        "--math",
        "off",
        "--mermaid",
        "on",
        "--layout",
        "off",
        "--typography",
        "off",
    ];
    let run = formwork(&home, &[&back[..], &options].concat());
    assert_eq!(run.code, 2, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["warnings"].as_array().unwrap().len(), 1, "{json}");
    let warning = &json["warnings"][0];
    assert_eq!(warning["key"], "PDF-10.options-unused", "{json}");
    assert_eq!(
        warning["args"]["options"],
        "math, mermaid, layout, typography"
    );
    assert!(home.work().join("back.md").is_file());
}

#[test]
fn d18_a_failed_pdf_export_exits_with_1_and_keeps_the_document() {
    let home = Home::new();
    // The default profile gets a theme; the document asks for its PDF, which the CLI
    // compiles through its own helper, beside the DOCX.
    let run = formwork(&home, &["profile", "theme", "set", "default", "paper"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    home.write("doc.md", "---\nformwork:\n  pdf: theme\n---\nBody\n");
    let run = formwork(&home, &["convert", "doc.md", "--to", "docx,pdf", "--json"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.json()["value"]["pdf_engine"], "theme");
    assert!(home.work().join("doc.docx").is_file());
    fs::remove_file(home.work().join("doc.pdf")).unwrap();

    // A DOCX whose front matter asks for the theme PDF: the Markdown is written, the PDF
    // fails, and the command exits with 1.
    let args = ["convert", "doc.docx", "--to", "md,pdf", "-o", "back.md"];
    let run = formwork(&home, &args);
    assert_eq!(run.code, 1);
    assert_eq!(Path::new(run.stdout.trim_end()), Path::new("back.md"));
    assert!(
        run.stderr.contains("error: ") && run.stderr.contains("Markdown first"),
        "{}",
        run.stderr
    );
    assert!(home.work().join("back.md").is_file());

    // With --json, both: the written document and the PDF error.
    let run = formwork(&home, &[&args[..], &["--force", "--json"][..]].concat());
    assert_eq!(run.code, 1);
    let value = &run.json()["value"];
    assert_eq!(
        Path::new(value["output"].as_str().unwrap()),
        Path::new("back.md")
    );
    assert_eq!(value["pdf_error"]["key"], "usage.theme-from-docx");
    assert!(value["pdf"].is_null());

    // A PDF alone writes nothing.
    let run = formwork(&home, &["convert", "doc.docx", "--to", "pdf"]);
    assert_eq!(run.code, 1);
    assert!(!home.work().join("doc.pdf").exists());
}

#[test]
fn convert_to_pdf_with_a_theme_profile_or_a_built_in_theme() {
    let home = Home::new();
    let created = formwork(
        &home,
        &[
            "profile",
            "new",
            "--theme",
            "report",
            "--id",
            "acme",
            "--name",
            "Rapport Acme",
            "--lang",
            "fr",
        ],
    );
    assert_eq!(created.code, 0, "{}", created.stderr);
    let markdown = "---\nprofile: acme\ntitle: Bilan Orbis\n---\n# Partie\n\nTexte <!-- note -->.\n\n<!-- pagebreak -->\n\nSuite.\n";
    home.write("note.md", markdown);
    let pages = |name: &str| {
        let pdf = fs::read(home.work().join(name)).unwrap();
        lopdf::Document::load_mem(&pdf).unwrap().get_pages().len()
    };

    // A theme-only profile: the PDF comes from its theme, through the CLI's own helper.
    let run = formwork(&home, &["convert", "note.md", "--to", "pdf", "--json"]);
    assert_eq!(run.code, 2, "SMP-01 for the comment: {}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["pdf_engine"], "theme");
    assert_eq!(json["value"]["profile"], "acme");
    assert_eq!(json["warnings"][0]["id"], "SMP-01");
    // The report theme's cover, then the two pages the page break makes.
    assert_eq!(pages("note.pdf"), 3);
    assert_eq!(
        fs::read_dir(home.work()).unwrap().count(),
        2,
        "no DOCX is written"
    );

    // A built-in theme, without a profile.
    home.write("plain.md", "# Acme\n\nText.\n");
    let run = formwork(
        &home,
        &["convert", "plain.md", "--theme", "paper", "--json"],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["theme"], "paper");
    assert_eq!(json["value"]["pdf_engine"], "theme");
    assert_eq!(pages("plain.pdf"), 1);
    let help = formwork(&home, &["--help"]);
    assert!(
        !help.stdout.contains("render-theme"),
        "the helper stays hidden"
    );
}

/// `--to html` writes one self-contained page, from a theme profile or a built-in theme
/// (`--theme`), with its Mermaid diagram drawn by the CLI's own helper. Acme is made up.
#[test]
fn convert_to_html_writes_one_page() {
    let home = Home::new();
    let created = formwork(
        &home,
        &[
            "profile", "new", "--theme", "report", "--id", "acme", "--lang", "en",
        ],
    );
    assert_eq!(created.code, 0, "{}", created.stderr);
    home.write(
        "note.md",
        "---\nprofile: acme\ntitle: Orbis <plan>\n---\n# Scope\n\nSee [scope](#scope).\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    let run = formwork(&home, &["convert", "note.md", "--to", "html", "--json"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let json = run.json();
    let page = home.work().join("note.html");
    // Compared as paths: Windows writes `.\note.html`.
    assert_eq!(
        Path::new(json["value"]["html"].as_str().unwrap()),
        Path::new("./note.html")
    );
    assert_eq!(json["value"]["profile"], "acme");
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(
        html.contains("<h1 class=\"title\">Orbis &lt;plan&gt;</h1>"),
        "{html}"
    );
    assert!(html.contains("<h1 id=\"scope\">Scope</h1>"));
    assert!(
        html.contains("<figure class=\"diagram\""),
        "the helper draws it"
    );
    assert!(!html.contains("<script"));

    // A built-in theme instead of the profile, with a warning that names both (SMP-05).
    let run = formwork(
        &home,
        &[
            "convert",
            "note.md",
            "--to",
            "html",
            "--theme",
            "paper",
            "-o",
            "paper.html",
        ],
    );
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert!(run.stderr.contains("SMP-05"), "{}", run.stderr);
    assert!(home.work().join("paper.html").is_file());
    // The existing page is never replaced silently.
    let again = formwork(&home, &["convert", "note.md", "--to", "html"]);
    assert_eq!(again.code, 1);
}
