//! The hidden diagram helper, end to end through the client the app uses (V4-D9), and
//! conversions and checks that draw their diagrams through the CLI itself (MER-01, MER-02).

#[path = "../../ops/tests/common/mod.rs"]
mod common;

use std::process::Command;

use common::Home;
use serde_json::Value;

use formwork_ops::diagram::{
    CliRenderer, DiagramFont, DiagramRenderer, DiagramRequest, DiagramResult, HELPER_COMMAND,
};

const CLI: &str = env!("CARGO_BIN_EXE_formwork");

fn request(source: &str) -> DiagramRequest {
    DiagramRequest {
        source: source.to_string(),
        font: DiagramFont {
            family: "Acme Sans".to_string(),
            file: None,
            bold_file: None,
        },
    }
}

#[test]
fn the_client_gets_one_result_per_diagram_from_the_cli() {
    let results = CliRenderer::new(CLI).render(&[
        request("flowchart LR\n  A[Acme] --> B[Orbis]"),
        request("flowchart LR\n  A[Globex"),
        request("pie\n  \"Acme\": 2\n  \"Orbis\": 1"),
    ]);
    assert_eq!(results.len(), 3);
    let DiagramResult::Svg { svg, .. } = &results[0] else {
        panic!("{:?}", results[0]);
    };
    assert!(String::from_utf8_lossy(svg).starts_with("<svg"));
    assert!(matches!(&results[1], DiagramResult::Refused(r) if r.contains("parse error")));
    assert!(matches!(results[2], DiagramResult::Svg { .. }));
}

#[test]
fn the_helper_is_not_listed_in_the_help() {
    let help = Command::new(CLI).arg("--help").output().unwrap();
    assert!(!String::from_utf8_lossy(&help.stdout).contains(HELPER_COMMAND));
}

/// Runs `formwork` with `args` and `--json` in the `work/` folder of `home`: its exit code
/// and its JSON output.
fn formwork(home: &Home, args: &[&str]) -> (i32, Value) {
    let output = Command::new(CLI)
        .args(args)
        .arg("--json")
        .current_dir(home.work())
        .env("FORMWORK_HOME", home.root())
        .output()
        .expect("run formwork");
    let json = serde_json::from_slice(&output.stdout).expect("JSON on stdout");
    (output.status.code().expect("exit code"), json)
}

/// The keys of the MER-01 and MER-02 warnings of a JSON result: the font warnings
/// (MER-03) depend on the test template and the fonts of the machine.
fn mermaid_keys(json: &Value) -> Vec<String> {
    json["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .map(|w| w["key"].as_str().unwrap_or_default().to_owned())
        .filter(|key| key.starts_with("MER-01") || key.starts_with("MER-02"))
        .collect()
}

const DOCUMENT: &str = "---\ntitle: Acme\n---\n\nOrders:\n\n```mermaid\nflowchart LR\n  A[Acme] --> B[Orbis]\n```\n\n```mermaid\nflowchart LR\n  A[Globex\n```\n";

#[test]
fn mer_01_convert_draws_through_the_cli_itself_and_reads_the_fences_back() {
    let home = Home::new();
    home.write("orders.md", DOCUMENT);
    let (code, json) = formwork(&home, &["convert", "orders.md"]);
    assert_eq!(code, 2, "{json}");
    // The second diagram has a syntax error: kept as code, with its reason.
    assert_eq!(mermaid_keys(&json), ["MER-02.syntax"], "{json}");

    let docx = std::fs::read(home.work().join("orders.docx")).unwrap();
    let metadata = formwork_docx::read_metadata(&docx).unwrap().unwrap();
    assert_eq!(metadata.mermaid.len(), 1);
    assert_eq!(
        metadata.mermaid[0].source,
        "flowchart LR\n  A[Acme] --> B[Orbis]"
    );
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&docx)).unwrap();
    let svg = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().into_owned())
        .find(|name| name.ends_with(".svg"))
        .expect("an SVG part");
    let mut drawn = String::new();
    std::io::Read::read_to_string(&mut archive.by_name(&svg).unwrap(), &mut drawn).unwrap();
    assert!(drawn.starts_with("<svg"), "{drawn}");

    let (code, json) = formwork(&home, &["convert", "orders.docx", "-o", "back.md"]);
    assert_eq!(code, 0, "{json}");
    let back = std::fs::read_to_string(home.work().join("back.md")).unwrap();
    assert!(
        back.ends_with(DOCUMENT.split_once("---\n\n").unwrap().1),
        "{back}"
    );
}

#[test]
fn mer_02_check_draws_the_diagrams_and_reports_the_same_refusals() {
    let home = Home::new();
    home.write("orders.md", DOCUMENT);
    let (code, json) = formwork(&home, &["check", "orders.md"]);
    assert_eq!(code, 2, "{json}");
    assert_eq!(mermaid_keys(&json), ["MER-02.syntax"], "{json}");
    assert!(
        !home.work().join("orders.docx").exists(),
        "check writes nothing"
    );
}

/// The MER-03 keys of a JSON result.
fn font_keys(json: &Value) -> Vec<String> {
    json["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .map(|w| w["key"].as_str().unwrap_or_default().to_owned())
        .filter(|key| key.starts_with("MER-03"))
        .collect()
}

#[test]
fn mer_03_theme_outputs_alone_say_nothing_of_a_template_without_a_body_font() {
    let home = Home::new();
    let store = home.store();
    let mut profile = common::default_profile();
    profile.id = "acme".into();
    let package = formwork_core::FamilyPackage::single(
        profile,
        "en".into(),
        common::template_without_styles(),
    );
    store.save(&package).unwrap();
    formwork_ops::set_theme(
        &store,
        "acme",
        None,
        Some(formwork_ops::Theme::default().into()),
    )
    .unwrap();
    home.write("orders.md", DOCUMENT);
    let (_, json) = formwork(
        &home,
        &[
            "convert",
            "orders.md",
            "--profile",
            "acme",
            "--to",
            "docx,html",
        ],
    );
    assert_eq!(font_keys(&json), ["MER-03.no-font"], "{json}");
    let (_, json) = formwork(
        &home,
        &[
            "convert",
            "orders.md",
            "--profile",
            "acme",
            "--to",
            "html",
            "--force",
        ],
    );
    assert!(font_keys(&json).is_empty(), "{json}");
}
