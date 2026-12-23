//! Tests of the diagram helper protocol, on scripts that stand for the CLI.

use super::*;

/// Draws every diagram as its source, and refuses an empty one.
struct Echo;

impl DiagramRenderer for Echo {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        requests
            .iter()
            .map(|r| match r.source.as_str() {
                "" => DiagramResult::Refused("empty".to_string()),
                source => DiagramResult::Svg {
                    svg: format!("<svg>{source}</svg>").into_bytes(),
                    notes: Vec::new(),
                },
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
                bold_file: None,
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

/// The lines `serve` writes for `request`, as JSON.
fn served(request: impl Read) -> Vec<serde_json::Value> {
    let mut output = Vec::new();
    serve(&Echo, request, &mut output).unwrap();
    String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn the_helper_sends_its_header_then_one_line_per_diagram() {
    let lines = served(&wire_request(PROTOCOL)[..]);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["protocol"], PROTOCOL);
    assert_eq!(lines[0]["version"], VERSION);
    assert_eq!(lines[1]["svg"]["svg"], "<svg>Acme</svg>");
}

#[test]
fn the_helper_says_why_it_reads_no_request() {
    let too_large = io::repeat(b' ').take(MAX_REQUEST_BYTES + 1);
    for lines in [
        served(&wire_request(PROTOCOL + 1)[..]),
        served(&b"not json"[..]),
        served(too_large),
    ] {
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0]["error"].is_string(), "{lines:?}");
    }
}

/// Fails unless the results from `from` on are refusals that say `reason`.
fn assert_refused_from(results: &[DiagramResult], from: usize, reason: &str) {
    assert_eq!(results.len(), requests().len());
    for result in &results[from..] {
        let DiagramResult::Refused(said) = result else {
            panic!("not refused: {result:?}");
        };
        assert!(said.contains(reason), "{said}");
    }
}

#[test]
fn the_cli_is_the_one_this_os_installs_with_the_program() {
    let folder = tempfile::tempdir().unwrap();
    let exe = folder.path().join("formwork-app");
    let beside = folder.path().join(CLI_NAME);
    let in_bin = folder.path().join("bin").join(CLI_NAME);
    let installed = if cfg!(windows) { &in_bin } else { &beside };
    assert_eq!(cli_beside(&exe).as_ref(), Some(installed));
    // A development build: the CLI beside the program, and no `bin` folder.
    std::fs::write(&beside, "").unwrap();
    assert_eq!(cli_beside(&exe).as_ref(), Some(&beside));
    // Installed, the `bin` folder wins on Windows; elsewhere it is never read.
    std::fs::create_dir(folder.path().join("bin")).unwrap();
    std::fs::write(&in_bin, "").unwrap();
    assert_eq!(cli_beside(&exe).as_ref(), Some(installed));
}

/// Counts its calls and the requests it draws, drawing as [`Echo`] does.
#[derive(Default)]
struct Counting {
    calls: std::cell::Cell<usize>,
    drawn: std::cell::Cell<usize>,
}

impl DiagramRenderer for Counting {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        self.calls.set(self.calls.get() + 1);
        self.drawn.set(self.drawn.get() + requests.len());
        Echo.render(requests)
    }
}

#[test]
fn a_shared_renderer_draws_each_request_once() {
    let counting = Counting::default();
    let shared = Shared::new(&counting);
    let first = shared.render(&requests());
    assert_eq!(shared.render(&requests()), first);
    assert_eq!(counting.calls.get(), 1);
    assert!(matches!(first[1], DiagramResult::Refused(_)));
    // The same source in another font is another request; the known ones are not
    // drawn again.
    let mut other_font = requests()[0].clone();
    other_font.font.file = Some("orbis.ttf".into());
    let mixed = [requests(), vec![other_font]].concat();
    assert_eq!(shared.render(&mixed), Echo.render(&mixed));
    assert_eq!((counting.calls.get(), counting.drawn.get()), (2, 3));
}

#[test]
fn a_missing_helper_refuses_every_diagram() {
    let results = CliRenderer::new("/no/such/formwork").render(&requests());
    assert_refused_from(&results, 0, "cannot run the diagram helper");
}

/// A missing CLI tells that no start was tried: its reason would be another one.
#[test]
fn no_helper_starts_after_a_cancel() {
    let cancel = Cancel::default();
    cancel.cancel();
    let renderer = CliRenderer::new("/no/such/formwork").with_cancel(cancel);
    assert_refused_from(&renderer.render(&requests()), 0, "was cancelled");
}

/// The results of a stand-in for the CLI, a shell script running `body`, within
/// `per_diagram` and until `cancel`.
#[cfg(unix)]
fn render_until(body: &str, per_diagram: Duration, cancel: Cancel) -> Vec<DiagramResult> {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("formwork");
    std::fs::write(&path, format!("#!/bin/sh\ncat > /dev/null\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let renderer = CliRenderer {
        time_per_diagram: per_diagram,
        ..CliRenderer::new(path).with_cancel(cancel)
    };
    renderer.render(&requests())
}

/// [`render_until`], never cancelled.
#[cfg(unix)]
fn render_with(body: &str, per_diagram: Duration) -> Vec<DiagramResult> {
    render_until(body, per_diagram, Cancel::default())
}

/// The helper's lines for a header of `version` and one drawn diagram.
#[cfg(unix)]
fn header_and_one_result(version: &str) -> String {
    format!(
        "echo '{{\"protocol\":1,\"version\":\"{version}\"}}'\necho '{{\"svg\":{{\"svg\":\"<svg/>\"}}}}'"
    )
}

#[cfg(unix)]
#[test]
fn a_helper_that_draws_every_diagram_exits_by_itself() {
    let result = r#"echo '{"svg":{"svg":"<svg/>"}}'"#;
    let body = format!("{}\n{result}", header_and_one_result(VERSION));
    let results = render_with(&body, TIME_PER_DIAGRAM);
    assert!(
        results
            .iter()
            .all(|result| matches!(result, DiagramResult::Svg { .. })),
        "{results:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_helper_that_does_not_exit_after_its_results_is_stopped() {
    let result = r#"echo '{"svg":{"svg":"<svg/>"}}'"#;
    let body = format!(
        "{}\n{result}\nexec sleep 120",
        header_and_one_result(VERSION)
    );
    let started = Instant::now();
    let results = render_with(&body, TIME_PER_DIAGRAM);
    assert!(
        results
            .iter()
            .all(|result| matches!(result, DiagramResult::Svg { .. })),
        "{results:?}"
    );
    // Stopped, not waited for: the helper would have run for two minutes.
    assert!(started.elapsed() < Duration::from_secs(60));
}

#[cfg(unix)]
#[test]
fn a_helper_of_another_version_refuses_every_diagram() {
    let results = render_with(&header_and_one_result("0.0.1"), TIME_PER_DIAGRAM);
    assert_refused_from(&results, 0, "Formwork 0.0.1");
}

#[cfg(unix)]
#[test]
fn a_crashed_helper_refuses_the_diagrams_it_did_not_draw() {
    let body = format!("{}\nexit 3", header_and_one_result(VERSION));
    let results = render_with(&body, TIME_PER_DIAGRAM);
    assert!(matches!(results[0], DiagramResult::Svg { .. }));
    assert_refused_from(&results, 1, "stopped early");
}

#[cfg(unix)]
#[test]
fn a_slow_helper_keeps_the_diagrams_already_drawn() {
    let body = format!("{}\nexec sleep 30", header_and_one_result(VERSION));
    let started = Instant::now();
    let results = render_with(&body, Duration::from_millis(100));
    assert!(matches!(results[0], DiagramResult::Svg { .. }));
    assert_refused_from(&results, 1, "took too long");
    assert!(started.elapsed() < Duration::from_secs(10));
}

/// A cancel kills the helper, which would draw for two minutes.
#[cfg(unix)]
#[test]
fn a_cancelled_helper_is_killed() {
    let folder = tempfile::tempdir().unwrap();
    let id = folder.path().join("id");
    let body = format!(
        "{}\necho $$ > '{}'\nexec sleep 120",
        header_and_one_result(VERSION),
        id.display()
    );
    let cancel = Cancel::default();
    let results = std::thread::scope(|scope| {
        let results = scope.spawn(|| render_until(&body, TIME_PER_DIAGRAM, cancel.clone()));
        // Until the line is whole.
        while !std::fs::read_to_string(&id).is_ok_and(|id| id.ends_with('\n')) {
            assert!(!results.is_finished(), "the helper did not run");
            std::thread::sleep(Duration::from_millis(10));
        }
        cancel.cancel();
        results.join().unwrap()
    });
    assert_refused_from(&results, 1, "was cancelled");
    // Waited for, so its process id is gone.
    let id = std::fs::read_to_string(id).unwrap();
    let running = Command::new("kill").args(["-0", id.trim()]).output();
    assert!(!running.unwrap().status.success(), "the helper still runs");
}
