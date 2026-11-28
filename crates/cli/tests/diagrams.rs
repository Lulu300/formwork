//! The hidden diagram helper, end to end through the client the app uses (V4-D9).

use std::process::Command;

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
