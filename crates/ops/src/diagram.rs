//! Diagrams drawn by the `formwork` CLI installed with the caller (V4-D9): only the CLI
//! links the Mermaid renderer, so the app sends its diagrams to the CLI's hidden
//! [`HELPER_COMMAND`], one process per conversion.
//!
//! The protocol is one JSON request on the helper's stdin and one JSON answer on its
//! stdout. Both carry [`PROTOCOL`] and the Formwork version, and the client refuses an
//! answer from another protocol or another version.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub use formwork_core::diagram::{DiagramFont, DiagramRenderer, DiagramRequest, DiagramResult};
use serde::{Deserialize, Serialize};

/// The hidden CLI subcommand that draws diagrams for another process.
pub const HELPER_COMMAND: &str = "render-diagrams";

/// The version of the helper's JSON protocol.
pub const PROTOCOL: u32 = 1;

/// The Formwork version on both sides of the protocol.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long the helper may take per diagram, before the client stops it. The renderer
/// gives up on one diagram after 2 s.
const TIME_PER_DIAGRAM: Duration = Duration::from_secs(3);

/// What the client writes on the helper's stdin.
#[derive(Serialize, Deserialize)]
struct WireRequest {
    protocol: u32,
    version: String,
    diagrams: Vec<WireDiagram>,
}

/// One diagram of a [`WireRequest`].
#[derive(Serialize, Deserialize)]
struct WireDiagram {
    source: String,
    family: String,
    file: Option<PathBuf>,
}

/// What the helper writes on its stdout: one result per diagram, or why it read none.
#[derive(Serialize, Deserialize)]
struct WireAnswer {
    protocol: u32,
    version: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    results: Vec<WireResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// One result of a [`WireAnswer`].
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum WireResult {
    Svg(String),
    Refused(String),
}

/// The helper's side: the JSON answer to the JSON `request`, drawn with `renderer`.
/// A request the helper cannot read gets an answer with an error and no results.
pub fn answer(renderer: &dyn DiagramRenderer, request: &[u8]) -> Vec<u8> {
    let mut answer = WireAnswer {
        protocol: PROTOCOL,
        version: VERSION.to_string(),
        results: Vec::new(),
        error: None,
    };
    match serde_json::from_slice::<WireRequest>(request) {
        Ok(request) if request.protocol == PROTOCOL => {
            let requests: Vec<DiagramRequest> = request
                .diagrams
                .into_iter()
                .map(|d| DiagramRequest {
                    source: d.source,
                    font: DiagramFont {
                        family: d.family,
                        file: d.file,
                    },
                })
                .collect();
            answer.results = renderer
                .render(&requests)
                .into_iter()
                .map(|result| match result {
                    DiagramResult::Svg(svg) => match String::from_utf8(svg) {
                        Ok(svg) => WireResult::Svg(svg),
                        Err(_) => WireResult::Refused("the SVG is not UTF-8".to_string()),
                    },
                    DiagramResult::Refused(reason) => WireResult::Refused(reason),
                })
                .collect();
        }
        Ok(request) => {
            answer.error = Some(format!(
                "protocol {} asked, this helper speaks {PROTOCOL}",
                request.protocol
            ));
        }
        Err(e) => answer.error = Some(format!("unreadable request: {e}")),
    }
    serde_json::to_vec(&answer).expect("an answer serializes")
}

/// Draws diagrams by running a `formwork` CLI with [`HELPER_COMMAND`]. Any failure of the
/// helper (missing, another version, a crash, too slow) refuses every diagram of the
/// batch with the reason, so that the caller keeps their sources.
#[derive(Debug, Clone)]
pub struct CliRenderer {
    cli: PathBuf,
    time_per_diagram: Duration,
}

impl CliRenderer {
    /// A renderer that runs the `formwork` CLI at `cli`.
    pub fn new(cli: impl Into<PathBuf>) -> Self {
        Self {
            cli: cli.into(),
            time_per_diagram: TIME_PER_DIAGRAM,
        }
    }

    /// The same renderer with another time limit: a batch of `n` diagrams may take
    /// `n + 1` times `per_diagram`, the extra one for starting the process.
    pub fn with_time_limit(mut self, per_diagram: Duration) -> Self {
        self.time_per_diagram = per_diagram;
        self
    }

    /// The helper's results for `requests`, or why there are none.
    fn ask(&self, requests: &[DiagramRequest]) -> Result<Vec<DiagramResult>, String> {
        let request = WireRequest {
            protocol: PROTOCOL,
            version: VERSION.to_string(),
            diagrams: requests
                .iter()
                .map(|r| WireDiagram {
                    source: r.source.clone(),
                    family: r.font.family.clone(),
                    file: r.font.file.clone(),
                })
                .collect(),
        };
        let input = serde_json::to_vec(&request).expect("a request serializes");
        let limit =
            self.time_per_diagram * (u32::try_from(requests.len()).unwrap_or(u32::MAX - 1) + 1);
        let output = self.run(input, limit)?;
        let answer: WireAnswer = serde_json::from_slice(&output)
            .map_err(|_| "the diagram helper gave an unreadable answer".to_string())?;
        if answer.protocol != PROTOCOL || answer.version != VERSION {
            return Err(format!(
                "the diagram helper is Formwork {} (protocol {}), not {VERSION} (protocol {PROTOCOL})",
                answer.version, answer.protocol
            ));
        }
        if let Some(error) = answer.error {
            return Err(format!("the diagram helper refused the request: {error}"));
        }
        if answer.results.len() != requests.len() {
            return Err("the diagram helper gave a wrong number of results".to_string());
        }
        Ok(answer
            .results
            .into_iter()
            .map(|result| match result {
                WireResult::Svg(svg) => DiagramResult::Svg(svg.into_bytes()),
                WireResult::Refused(reason) => DiagramResult::Refused(reason),
            })
            .collect())
    }

    /// The helper's stdout for `input` on its stdin, when it exits successfully within
    /// `limit`. A helper past the limit is killed.
    fn run(&self, input: Vec<u8>, limit: Duration) -> Result<Vec<u8>, String> {
        let mut child = Command::new(&self.cli)
            .arg(HELPER_COMMAND)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run the diagram helper {}: {e}", self.cli.display()))?;
        // Writing and reading run beside each other, so that neither pipe fills up.
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let writer = thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let reader = thread::spawn(move || {
            let mut output = Vec::new();
            stdout.read_to_end(&mut output).map(|_| output)
        });
        let deadline = Instant::now() + limit;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "the diagram helper took longer than {} s",
                        limit.as_secs_f32()
                    ));
                }
                Err(e) => return Err(format!("the diagram helper failed: {e}")),
            }
        };
        let _ = writer.join();
        let output = reader
            .join()
            .ok()
            .and_then(Result::ok)
            .ok_or("the diagram helper's answer could not be read")?;
        if !status.success() {
            return Err(format!("the diagram helper failed ({status})"));
        }
        Ok(output)
    }
}

impl DiagramRenderer for CliRenderer {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        if requests.is_empty() {
            return Vec::new();
        }
        self.ask(requests)
            .unwrap_or_else(|reason| vec![DiagramResult::Refused(reason); requests.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws every diagram as its source, and refuses an empty one.
    struct Echo;

    impl DiagramRenderer for Echo {
        fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
            requests
                .iter()
                .map(|r| match r.source.as_str() {
                    "" => DiagramResult::Refused("empty".to_string()),
                    source => DiagramResult::Svg(format!("<svg>{source}</svg>").into_bytes()),
                })
                .collect()
        }
    }

    fn requests() -> Vec<DiagramRequest> {
        ["Acme", ""]
            .map(|source| DiagramRequest {
                source: source.to_string(),
                font: DiagramFont {
                    family: "Orbis Sans".to_string(),
                    file: None,
                },
            })
            .to_vec()
    }

    fn wire_request(protocol: u32) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "protocol": protocol,
            "version": VERSION,
            "diagrams": [{"source": "Acme", "family": "Orbis Sans", "file": null}],
        }))
        .unwrap()
    }

    #[test]
    fn the_helper_answers_with_its_protocol_and_version() {
        let answer: serde_json::Value =
            serde_json::from_slice(&answer(&Echo, &wire_request(PROTOCOL))).unwrap();
        assert_eq!(answer["protocol"], PROTOCOL);
        assert_eq!(answer["version"], VERSION);
        assert_eq!(answer["results"][0]["svg"], "<svg>Acme</svg>");
    }

    #[test]
    fn the_helper_says_why_it_reads_no_request() {
        for request in [wire_request(PROTOCOL + 1), b"not json".to_vec()] {
            let answer: serde_json::Value =
                serde_json::from_slice(&answer(&Echo, &request)).unwrap();
            assert!(answer["error"].is_string(), "{answer}");
            assert!(answer.get("results").is_none(), "{answer}");
        }
    }

    /// Fails unless every result is a refusal that says `reason`.
    fn assert_all_refused(results: &[DiagramResult], reason: &str) {
        assert_eq!(results.len(), requests().len());
        for result in results {
            let DiagramResult::Refused(said) = result else {
                panic!("not refused: {result:?}");
            };
            assert!(said.contains(reason), "{said}");
        }
    }

    #[test]
    fn a_missing_helper_refuses_every_diagram() {
        let results = CliRenderer::new("/no/such/formwork").render(&requests());
        assert_all_refused(&results, "cannot run the diagram helper");
    }

    /// A stand-in for the CLI: a shell script running `body`.
    #[cfg(unix)]
    fn fake_cli(folder: &std::path::Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join("formwork");
        std::fs::write(&path, format!("#!/bin/sh\ncat > /dev/null\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn a_helper_of_another_version_refuses_every_diagram() {
        let folder = tempfile::tempdir().unwrap();
        let answer =
            r#"{"protocol":1,"version":"0.0.1","results":[{"svg":"<svg/>"},{"svg":"<svg/>"}]}"#;
        let cli = fake_cli(folder.path(), &format!("echo '{answer}'"));
        let results = CliRenderer::new(cli).render(&requests());
        assert_all_refused(&results, "Formwork 0.0.1");
    }

    #[cfg(unix)]
    #[test]
    fn a_crashed_helper_refuses_every_diagram() {
        let folder = tempfile::tempdir().unwrap();
        let cli = fake_cli(folder.path(), "echo '{\"protocol\":1'; exit 3");
        let results = CliRenderer::new(cli).render(&requests());
        assert_all_refused(&results, "failed");
    }

    #[cfg(unix)]
    #[test]
    fn a_slow_helper_is_stopped_and_refuses_every_diagram() {
        let folder = tempfile::tempdir().unwrap();
        let cli = fake_cli(folder.path(), "exec sleep 30");
        let started = Instant::now();
        let results = CliRenderer::new(cli)
            .with_time_limit(Duration::from_millis(100))
            .render(&requests());
        assert_all_refused(&results, "took longer");
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
