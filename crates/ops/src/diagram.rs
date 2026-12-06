//! Diagrams drawn by the `formwork` CLI installed with the caller (V4-D9): only the CLI
//! links the Mermaid renderer, so the app sends its diagrams to the CLI's hidden
//! [`HELPER_COMMAND`], one process per conversion.
//!
//! The protocol is one JSON request on the helper's stdin, of at most
//! [`MAX_REQUEST_BYTES`]. The helper answers on stdout with JSON lines: first a header
//! with [`PROTOCOL`] and the Formwork version (or why it read no request), then one line
//! per diagram as soon as it is drawn. The client refuses a header from another protocol
//! or another version, and when the helper is too slow it keeps the results already
//! received and refuses only the rest.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

pub use formwork_core::diagram::{
    DiagramFont, DiagramRenderer, DiagramRequest, DiagramResult, NoRenderer,
};
use serde::{Deserialize, Serialize};

use crate::helper;

/// The hidden CLI subcommand that draws diagrams for another process.
pub const HELPER_COMMAND: &str = "render-diagrams";

/// The version of the helper's JSON protocol.
pub const PROTOCOL: u32 = 1;

/// The largest request the helper reads.
pub const MAX_REQUEST_BYTES: u64 = 64 * 1024 * 1024;

/// The Formwork version on both sides of the protocol.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long the helper may take to start and send its header.
const TIME_TO_START: Duration = Duration::from_secs(5);

/// How long the helper may take per diagram, well above the renderer's own 2 s limit per
/// diagram, so that slow diagrams do not use up the time of the others.
const TIME_PER_DIAGRAM: Duration = Duration::from_secs(5);

/// How long a helper that sent every result may take to exit before it is stopped.
const TIME_TO_EXIT: Duration = Duration::from_secs(1);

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
    #[serde(default)]
    bold_file: Option<PathBuf>,
}

/// The first line the helper writes: who answers, and why it read no request if so.
#[derive(Serialize, Deserialize)]
struct WireHeader {
    protocol: u32,
    version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// One line per diagram after the header, in the request's order.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum WireResult {
    Svg {
        svg: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        notes: Vec<String>,
    },
    Refused(String),
}

/// The helper's side: reads one request from `input`, draws its diagrams with
/// `renderer` one by one and writes the header and each result to `output` as soon as
/// they are ready. A request the helper cannot read gets a header that says why.
pub fn serve(
    renderer: &dyn DiagramRenderer,
    input: impl Read,
    mut output: impl Write,
) -> io::Result<()> {
    let mut request = Vec::new();
    input
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut request)?;
    let (requests, error) = read_request(&request);
    write_line(
        &mut output,
        &WireHeader {
            protocol: PROTOCOL,
            version: VERSION.to_string(),
            error,
        },
    )?;
    for request in requests {
        for result in renderer.render(std::slice::from_ref(&request)) {
            write_line(&mut output, &to_wire(result))?;
        }
    }
    Ok(())
}

/// The diagrams of a request, or why it cannot be read.
fn read_request(request: &[u8]) -> (Vec<DiagramRequest>, Option<String>) {
    if request.len() as u64 > MAX_REQUEST_BYTES {
        return (
            Vec::new(),
            Some("the request is larger than 64 MB".to_string()),
        );
    }
    match serde_json::from_slice::<WireRequest>(request) {
        Ok(request) if request.protocol == PROTOCOL => {
            let requests = request
                .diagrams
                .into_iter()
                .map(|d| DiagramRequest {
                    source: d.source,
                    font: DiagramFont {
                        family: d.family,
                        file: d.file,
                        bold_file: d.bold_file,
                    },
                })
                .collect();
            (requests, None)
        }
        Ok(request) => {
            let error = format!(
                "protocol {} asked, this helper speaks {PROTOCOL}",
                request.protocol
            );
            (Vec::new(), Some(error))
        }
        Err(e) => (Vec::new(), Some(format!("unreadable request: {e}"))),
    }
}

/// A result as the protocol carries it.
fn to_wire(result: DiagramResult) -> WireResult {
    match result {
        DiagramResult::Svg { svg, notes } => match String::from_utf8(svg) {
            Ok(svg) => WireResult::Svg { svg, notes },
            Err(_) => WireResult::Refused("the SVG is not UTF-8".to_string()),
        },
        DiagramResult::Refused(reason) => WireResult::Refused(reason),
    }
}

/// Writes `value` as one JSON line and sends it at once.
fn write_line(output: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    output.write_all(b"\n")?;
    output.flush()
}

/// The file name of the `formwork` CLI on this OS.
const CLI_NAME: &str = if cfg!(windows) {
    "formwork.exe"
} else {
    "formwork"
};

/// The `formwork` CLI installed with the running program, as [`cli_beside`] its
/// executable finds it; `None` when the OS cannot say where the program is.
pub fn installed_cli() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // A link to the app's executable still finds the CLI beside the real one (macOS does
    // not resolve it). Windows apps are not started through links, and its canonical
    // paths take a `\\?\` prefix that would show in the warnings.
    let exe = if cfg!(windows) {
        exe
    } else {
        exe.canonicalize().unwrap_or(exe)
    };
    cli_beside(&exe)
}

/// The `formwork` CLI installed with the program at `exe`, never one found on `PATH`. On
/// macOS and Linux it sits beside the program: the bundle's `Contents/MacOS`, the
/// package's `/usr/bin`, a development build's `target/<profile>`. On Windows it is in the
/// `bin` folder of the install folder, else beside the program in a development build.
/// A missing CLI is still named, so that the warning of each diagram says where it was
/// looked for (MER-02).
pub fn cli_beside(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let beside = dir.join(CLI_NAME);
    if !cfg!(windows) {
        return Some(beside);
    }
    let in_bin = dir.join("bin").join(CLI_NAME);
    Some(if !in_bin.is_file() && beside.is_file() {
        beside
    } else {
        in_bin
    })
}

/// A command that runs the `formwork` CLI at `cli` from the app or a script. On Windows it
/// opens no console window, which a GUI app would otherwise flash on each run.
pub fn cli_command(cli: &Path) -> Command {
    #[cfg_attr(not(windows), expect(unused_mut))]
    let mut command = Command::new(cli);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW`, from the Windows process creation flags.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// The renderer of one conversion or check: the `formwork` CLI at `cli`, or without one a
/// renderer that refuses every diagram, which then stays code with a warning (MER-02).
pub(crate) fn renderer(cli: Option<&Path>) -> Box<dyn DiagramRenderer> {
    match cli {
        Some(cli) => Box::new(CliRenderer::new(cli)),
        None => Box::new(NoRenderer),
    }
}

/// A renderer that draws each request once per conversion: the DOCX and the theme PDF of
/// one document ask for the same diagrams in the same font, so the second asks no
/// process.
pub(crate) struct Shared<'r> {
    renderer: &'r dyn DiagramRenderer,
    /// What was drawn, by source, then by font: the diagrams of a document share one.
    drawn: RefCell<HashMap<String, Vec<(DiagramFont, DiagramResult)>>>,
}

impl<'r> Shared<'r> {
    /// A renderer that draws through `renderer` what it has not drawn yet.
    pub(crate) fn new(renderer: &'r dyn DiagramRenderer) -> Self {
        Self {
            renderer,
            drawn: RefCell::new(HashMap::new()),
        }
    }

    /// What `look` reads from the result of `request`, when drawn already.
    fn known<T>(
        &self,
        request: &DiagramRequest,
        look: impl FnOnce(&DiagramResult) -> T,
    ) -> Option<T> {
        self.drawn
            .borrow()
            .get(&request.source)?
            .iter()
            .find(|(font, _)| *font == request.font)
            .map(|(_, result)| look(result))
    }
}

impl DiagramRenderer for Shared<'_> {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        let new: Vec<DiagramRequest> = requests
            .iter()
            .filter(|request| self.known(request, |_| ()).is_none())
            .cloned()
            .collect();
        if !new.is_empty() {
            let results = self.renderer.render(&new);
            let mut drawn = self.drawn.borrow_mut();
            for (request, result) in new.into_iter().zip(results) {
                drawn
                    .entry(request.source)
                    .or_default()
                    .push((request.font, result));
            }
        }
        requests
            .iter()
            .map(|request| {
                self.known(request, DiagramResult::clone)
                    .unwrap_or_else(|| {
                        DiagramResult::Refused("no result from the renderer".to_owned())
                    })
            })
            .collect()
    }
}

/// Draws diagrams by running a `formwork` CLI with [`HELPER_COMMAND`]. When the helper
/// fails (missing, another version, a crash, too slow), each diagram it did not draw is
/// refused with the reason, so that the caller keeps their sources.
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

    /// The same renderer with another time limit: a batch of `n` diagrams may take 5 s
    /// to start plus `n` times `per_diagram`.
    pub fn with_time_limit(mut self, per_diagram: Duration) -> Self {
        self.time_per_diagram = per_diagram;
        self
    }

    /// Runs the helper on `requests`: its results, and why the rest are missing when
    /// fewer came back.
    fn ask(&self, requests: &[DiagramRequest]) -> (Vec<DiagramResult>, String) {
        let mut child = match helper::spawn(&self.cli, HELPER_COMMAND) {
            Ok(child) => child,
            Err(e) => {
                let reason = format!("cannot run the diagram helper {}: {e}", self.cli.display());
                return (Vec::new(), reason);
            }
        };
        send(&mut child, requests);
        let lines = helper::read_lines(&mut child);
        let count = u32::try_from(requests.len()).unwrap_or(u32::MAX);
        let deadline = Instant::now() + TIME_TO_START + self.time_per_diagram.saturating_mul(count);
        let (results, reason) = receive(&lines, deadline, requests.len());
        // A helper that sent every result exits by itself; a slow or confused one is
        // stopped.
        let grace = if reason.is_empty() {
            TIME_TO_EXIT
        } else {
            Duration::ZERO
        };
        stop(&mut child, Instant::now() + grace);
        (results, reason)
    }
}

/// Waits for the helper to exit until `exit_by`, then kills it if it still runs.
fn stop(child: &mut Child, exit_by: Instant) {
    let running = |child: &mut Child| matches!(child.try_wait(), Ok(None));
    while running(child) && Instant::now() < exit_by {
        thread::sleep(Duration::from_millis(10));
    }
    if running(child) {
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// Writes the request on the helper's stdin, beside the reading, so that neither pipe
/// fills up.
fn send(child: &mut Child, requests: &[DiagramRequest]) {
    let request = WireRequest {
        protocol: PROTOCOL,
        version: VERSION.to_string(),
        diagrams: requests
            .iter()
            .map(|r| WireDiagram {
                source: r.source.clone(),
                family: r.font.family.clone(),
                file: r.font.file.clone(),
                bold_file: r.font.bold_file.clone(),
            })
            .collect(),
    };
    let input = serde_json::to_vec(&request).expect("a request serializes");
    helper::send(child, input);
}

/// Reads the header, then up to `expected` results, until `deadline`: the results, and
/// why the rest are missing.
fn receive(
    lines: &mpsc::Receiver<String>,
    deadline: Instant,
    expected: usize,
) -> (Vec<DiagramResult>, String) {
    let next = || match lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(line) => Ok(line),
        Err(RecvTimeoutError::Timeout) => Err("the diagram helper took too long".to_string()),
        Err(RecvTimeoutError::Disconnected) => Err("the diagram helper stopped early".to_string()),
    };
    let header = match next().and_then(|line| {
        serde_json::from_str::<WireHeader>(&line)
            .map_err(|_| "the diagram helper gave an unreadable answer".to_string())
    }) {
        Ok(header) => header,
        Err(reason) => return (Vec::new(), reason),
    };
    if header.protocol != PROTOCOL || header.version != VERSION {
        let reason = format!(
            "the diagram helper is Formwork {} (protocol {}), not {VERSION} (protocol {PROTOCOL})",
            header.version, header.protocol
        );
        return (Vec::new(), reason);
    }
    if let Some(error) = header.error {
        return (
            Vec::new(),
            format!("the diagram helper refused the request: {error}"),
        );
    }
    let mut results = Vec::with_capacity(expected);
    while results.len() < expected {
        let result = next().and_then(|line| {
            serde_json::from_str::<WireResult>(&line)
                .map_err(|_| "the diagram helper gave an unreadable answer".to_string())
        });
        match result {
            Ok(WireResult::Svg { svg, notes }) => results.push(DiagramResult::Svg {
                svg: svg.into_bytes(),
                notes,
            }),
            Ok(WireResult::Refused(reason)) => results.push(DiagramResult::Refused(reason)),
            Err(reason) => return (results, reason),
        }
    }
    (results, String::new())
}

impl DiagramRenderer for CliRenderer {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        if requests.is_empty() {
            return Vec::new();
        }
        let (mut results, reason) = self.ask(requests);
        results.resize(requests.len(), DiagramResult::Refused(reason));
        results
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

    /// The results of a stand-in for the CLI, a shell script running `body`, within
    /// `per_diagram`.
    #[cfg(unix)]
    fn render_with(body: &str, per_diagram: Duration) -> Vec<DiagramResult> {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("formwork");
        std::fs::write(&path, format!("#!/bin/sh\ncat > /dev/null\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        CliRenderer::new(path)
            .with_time_limit(per_diagram)
            .render(&requests())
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
            "{}\n{result}\nexec sleep 30",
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
        assert!(started.elapsed() < TIME_TO_EXIT + Duration::from_secs(3));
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
}
