//! Diagrams drawn by the `formwork` CLI installed with the caller: only the CLI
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
use std::sync::mpsc;
use std::time::{Duration, Instant};

use formwork_core::Error;
use formwork_core::archive::MEGABYTE;
pub use formwork_core::diagram::{
    DiagramFont, DiagramRenderer, DiagramRequest, DiagramResult, NoRenderer,
};
use serde::{Deserialize, Serialize};

use crate::helper::{self, Cancel, NoLine};

/// The hidden CLI subcommand that draws diagrams for another process.
pub const HELPER_COMMAND: &str = "render-diagrams";

/// The version of the helper's JSON protocol.
pub const PROTOCOL: u32 = 1;

/// The largest request the helper reads.
pub const MAX_REQUEST_BYTES: u64 = 64 * MEGABYTE;

/// The Formwork version on both sides of the protocol.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long the helper may take to start and send its header.
const TIME_TO_START: Duration = Duration::from_secs(5);

/// How long the helper may take per diagram, well above the renderer's own limit per
/// diagram (2 s, 30 s in an unoptimised build), so that slow diagrams do not use up the
/// time of the others. It shares one deadline with [`TIME_TO_START`], so the wide margin
/// of an unoptimised build on a loaded machine covers a slow start too.
const TIME_PER_DIAGRAM: Duration = Duration::from_secs(if cfg!(debug_assertions) { 60 } else { 5 });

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
/// opens no console window, which a GUI app would otherwise flash on each run; from an
/// AppImage it runs in the user's environment (PDF-11).
pub fn cli_command(cli: &Path) -> Command {
    let mut command = Command::new(cli);
    formwork_core::appimage::user_environment(&mut command);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW`, from the Windows process creation flags.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// The renderer of one conversion or check: the `formwork` CLI at `cli`, which `cancel`
/// stops, or without one a renderer that refuses every diagram, which then stays code with
/// a warning (MER-02).
pub(crate) fn renderer(cli: Option<&Path>, cancel: &Cancel) -> Box<dyn DiagramRenderer> {
    match cli {
        Some(cli) => Box::new(CliRenderer::new(cli).with_cancel(cancel.clone())),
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

    /// Fails once `cancel` is cancelled when the document has diagrams: those not drawn yet
    /// would stay code.
    pub(crate) fn finished(&self, cancel: &Cancel) -> Result<(), Error> {
        if cancel.is_cancelled() && !self.drawn.borrow().is_empty() {
            return Err(Cancel::error());
        }
        Ok(())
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
/// fails (missing, another version, a crash, too slow, cancelled), each diagram it did not draw is
/// refused with the reason, so that the caller keeps their sources.
#[derive(Debug, Clone)]
pub struct CliRenderer {
    cli: PathBuf,
    /// A batch of `n` diagrams may take [`TIME_TO_START`] plus `n` times this.
    time_per_diagram: Duration,
    cancel: Cancel,
}

/// Why diagrams are missing after a cancel.
const CANCELLED: &str = "the diagram helper was cancelled";

impl CliRenderer {
    /// A renderer that runs the `formwork` CLI at `cli`.
    pub fn new(cli: impl Into<PathBuf>) -> Self {
        Self {
            cli: cli.into(),
            time_per_diagram: TIME_PER_DIAGRAM,
            cancel: Cancel::default(),
        }
    }

    /// The same renderer, which gives up when `cancel` is cancelled: the helper is killed.
    pub fn with_cancel(mut self, cancel: Cancel) -> Self {
        self.cancel = cancel;
        self
    }

    /// Runs the helper on `requests`: its results, and why the rest are missing when
    /// fewer came back.
    fn ask(&self, requests: &[DiagramRequest]) -> (Vec<DiagramResult>, String) {
        if self.cancel.is_cancelled() {
            return (Vec::new(), CANCELLED.to_string());
        }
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
        let (results, reason) = receive(&lines, deadline, &self.cancel, requests.len());
        helper::stop(&mut child, reason.is_empty());
        (results, reason)
    }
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

/// Reads the header, then up to `expected` results, until `deadline` or `cancel`: the
/// results, and why the rest are missing.
fn receive(
    lines: &mpsc::Receiver<String>,
    deadline: Instant,
    cancel: &Cancel,
    expected: usize,
) -> (Vec<DiagramResult>, String) {
    let next = || {
        helper::next_line(lines, deadline, cancel).map_err(|none| {
            match none {
                NoLine::TimedOut => "the diagram helper took too long",
                NoLine::Closed => "the diagram helper stopped early",
                NoLine::Cancelled => CANCELLED,
            }
            .to_string()
        })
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
mod tests;
