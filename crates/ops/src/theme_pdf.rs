//! The theme PDF, compiled by the `formwork` CLI installed with the caller (V4-D10): only
//! the CLI links Typst, so every caller sends its Typst job to the CLI's hidden
//! [`HELPER_COMMAND`], one process per job, as for diagrams ([`crate::diagram`]).
//!
//! The protocol is one JSON request on the helper's stdin, of at most
//! [`MAX_REQUEST_BYTES`], with the files in base64. The helper answers with two JSON
//! lines: a header with [`PROTOCOL`] and the Formwork version (or why it read no request),
//! then the result. The client refuses a header from another protocol or version, and
//! stops a helper that takes longer than its time limit. The helper's memory goes with
//! its process, and a crash in it never takes the conversion with it.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use formwork_core::{Error, Output, message};
use formwork_typst_writer::{
    FontRequest, Render, Rendered, TypstCompiler, TypstJob, compile_warnings,
};
use serde::{Deserialize, Serialize};

use crate::helper::{self, Cancel, NoLine};

/// The hidden CLI subcommand that compiles Typst jobs for another process.
pub const HELPER_COMMAND: &str = "render-theme";

/// The version of the helper's JSON protocol.
pub const PROTOCOL: u32 = 1;

/// The largest request the helper reads: pictures travel inside it.
pub const MAX_REQUEST_BYTES: u64 = 256 * 1024 * 1024;

/// The Formwork version on both sides of the protocol.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long a job may take, from the start of the helper to its result: a 100-page
/// document takes about half a second (WP-51), so this only stops a stuck helper.
const TIME_LIMIT: Duration = Duration::from_secs(60);

/// The engine name the PDF messages show.
const ENGINE: &str = "Typst";

/// What the client writes on the helper's stdin.
#[derive(Serialize, Deserialize)]
struct WireRequest {
    protocol: u32,
    version: String,
    main: String,
    files: Vec<WireFile>,
    fonts: Vec<WireFont>,
    date: Option<(i32, u8, u8)>,
    /// The document's language tag (SMP-08).
    #[serde(default)]
    lang: String,
    render: WireRender,
}

/// One file of a [`WireRequest`].
#[derive(Serialize, Deserialize)]
struct WireFile {
    path: String,
    /// The bytes, in base64.
    data: String,
}

/// A font a theme names, with its fallback.
#[derive(Serialize, Deserialize)]
struct WireFont {
    family: String,
    fallback: String,
}

/// What to make of the job.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum WireRender {
    Pdf,
    Png { ppi: f32, pages: usize },
}

/// The first line the helper writes: who answers, and why it read no request if so.
#[derive(Serialize, Deserialize)]
struct WireHeader {
    protocol: u32,
    version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// The second line: the files made, or why none.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum WireResult {
    Rendered {
        /// The PDF or the PNG pages, in base64.
        files: Vec<String>,
        pages: usize,
        missing_fonts: Vec<String>,
        #[serde(default)]
        uncovered: Vec<String>,
        #[serde(default)]
        warnings: Vec<String>,
        /// The warnings the theme raised, by key (SMP-13).
        #[serde(default)]
        notices: Vec<String>,
    },
    Failed(String),
}

/// The helper's side: reads one request from `input`, compiles it with `compiler` and
/// writes the header and the result to `output`. A request the helper cannot read gets a
/// header that says why.
pub fn serve(
    compiler: &dyn TypstCompiler,
    input: impl Read,
    mut output: impl Write,
) -> io::Result<()> {
    let mut request = Vec::new();
    input
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut request)?;
    let (job, error) = match read_request(&request) {
        Ok(job) => (Some(job), None),
        Err(error) => (None, Some(error)),
    };
    write_line(
        &mut output,
        &WireHeader {
            protocol: PROTOCOL,
            version: VERSION.to_owned(),
            error,
        },
    )?;
    let Some((job, render)) = job else {
        return Ok(());
    };
    let result = match compiler.compile(&job, render) {
        Ok(rendered) => WireResult::Rendered {
            files: rendered.files.iter().map(|f| STANDARD.encode(f)).collect(),
            pages: rendered.pages,
            missing_fonts: rendered.missing_fonts,
            uncovered: rendered.uncovered,
            warnings: rendered.warnings,
            notices: rendered.notices,
        },
        Err(reason) => WireResult::Failed(reason),
    };
    write_line(&mut output, &result)
}

/// The job of a request, or why it cannot be read.
fn read_request(request: &[u8]) -> Result<(TypstJob, Render), String> {
    if request.len() as u64 > MAX_REQUEST_BYTES {
        return Err("the request is larger than 256 MB".to_owned());
    }
    let request: WireRequest =
        serde_json::from_slice(request).map_err(|e| format!("unreadable request: {e}"))?;
    if request.protocol != PROTOCOL {
        return Err(format!(
            "protocol {} asked, this helper speaks {PROTOCOL}",
            request.protocol
        ));
    }
    let files = request
        .files
        .into_iter()
        .map(|file| {
            let data = STANDARD
                .decode(&file.data)
                .map_err(|e| format!("unreadable file {}: {e}", file.path))?;
            Ok((file.path, data))
        })
        .collect::<Result<_, String>>()?;
    let job = TypstJob {
        main: request.main,
        files,
        fonts: request
            .fonts
            .into_iter()
            .map(|font| FontRequest {
                family: font.family,
                fallback: font.fallback,
            })
            .collect(),
        date: request.date,
        lang: request.lang,
    };
    let render = match request.render {
        WireRender::Pdf => Render::Pdf,
        WireRender::Png { ppi, pages } => Render::Png { ppi, pages },
    };
    Ok((job, render))
}

/// Writes `value` as one JSON line and sends it at once.
fn write_line(output: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    output.write_all(b"\n")?;
    output.flush()
}

/// Why the helper gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelperError {
    /// It did not answer within the time limit and was stopped.
    TimedOut(Duration),
    /// The caller cancelled the render ([`crate::Cancel`]) and the helper was stopped.
    Cancelled,
    /// It could not run, answered for another version, stopped early, or failed: why.
    Failed(String),
}

/// Compiles Typst jobs by running a `formwork` CLI with [`HELPER_COMMAND`].
#[derive(Debug, Clone)]
pub struct CliCompiler {
    cli: PathBuf,
    time_limit: Duration,
    cancel: Cancel,
}

impl CliCompiler {
    /// A compiler that runs the `formwork` CLI at `cli`.
    pub fn new(cli: impl Into<PathBuf>) -> Self {
        Self {
            cli: cli.into(),
            time_limit: TIME_LIMIT,
            cancel: Cancel::default(),
        }
    }

    /// The same compiler with another time limit per job.
    pub fn with_time_limit(mut self, limit: Duration) -> Self {
        self.time_limit = limit;
        self
    }

    /// The same compiler, which gives up when `cancel` is cancelled: the helper is killed.
    pub fn with_cancel(mut self, cancel: Cancel) -> Self {
        self.cancel = cancel;
        self
    }

    /// Runs the helper on `job`.
    pub fn run(&self, job: &TypstJob, render: Render) -> Result<Rendered, HelperError> {
        let mut child = helper::spawn(&self.cli, HELPER_COMMAND).map_err(|e| {
            HelperError::Failed(format!(
                "cannot run the theme helper {}: {e}",
                self.cli.display()
            ))
        })?;
        helper::send(&mut child, request(job, render));
        let lines = helper::read_lines(&mut child);
        let deadline = Instant::now() + self.time_limit;
        let outcome = receive(&lines, deadline, self.time_limit, &self.cancel);
        // A finished helper exits by itself; a slow or confused one is stopped.
        let _ = child.kill();
        let _ = child.wait();
        outcome
    }
}

impl TypstCompiler for CliCompiler {
    fn compile(&self, job: &TypstJob, render: Render) -> Result<Rendered, String> {
        self.run(job, render).map_err(|error| match error {
            HelperError::TimedOut(limit) => {
                format!("the theme helper took longer than {} s", limit.as_secs())
            }
            HelperError::Cancelled => "the theme helper was cancelled".to_owned(),
            HelperError::Failed(reason) => reason,
        })
    }
}

/// The JSON request of `job`.
fn request(job: &TypstJob, render: Render) -> Vec<u8> {
    let request = WireRequest {
        protocol: PROTOCOL,
        version: VERSION.to_owned(),
        main: job.main.clone(),
        files: job
            .files
            .iter()
            .map(|(path, data)| WireFile {
                path: path.clone(),
                data: STANDARD.encode(data),
            })
            .collect(),
        fonts: job
            .fonts
            .iter()
            .map(|font| WireFont {
                family: font.family.clone(),
                fallback: font.fallback.clone(),
            })
            .collect(),
        date: job.date,
        lang: job.lang.clone(),
        render: match render {
            Render::Pdf => WireRender::Pdf,
            Render::Png { ppi, pages } => WireRender::Png { ppi, pages },
        },
    };
    serde_json::to_vec(&request).expect("a request serializes")
}

/// Reads the header, then the result, until `deadline`.
fn receive(
    lines: &std::sync::mpsc::Receiver<String>,
    deadline: Instant,
    limit: Duration,
    cancel: &Cancel,
) -> Result<Rendered, HelperError> {
    let next = || match helper::next_line(lines, deadline, cancel) {
        Ok(line) => Ok(line),
        Err(NoLine::TimedOut) => Err(HelperError::TimedOut(limit)),
        Err(NoLine::Cancelled) => Err(HelperError::Cancelled),
        Err(NoLine::Closed) => Err(HelperError::Failed(
            "the theme helper stopped early".to_owned(),
        )),
    };
    let unreadable = || HelperError::Failed("the theme helper gave an unreadable answer".into());
    let header: WireHeader = serde_json::from_str(&next()?).map_err(|_| unreadable())?;
    if header.protocol != PROTOCOL || header.version != VERSION {
        return Err(HelperError::Failed(format!(
            "the theme helper is Formwork {} (protocol {}), not {VERSION} (protocol {PROTOCOL})",
            header.version, header.protocol
        )));
    }
    if let Some(error) = header.error {
        return Err(HelperError::Failed(format!(
            "the theme helper refused the request: {error}"
        )));
    }
    match serde_json::from_str(&next()?).map_err(|_| unreadable())? {
        WireResult::Rendered {
            files,
            pages,
            missing_fonts,
            uncovered,
            warnings,
            notices,
        } => {
            let files = files
                .iter()
                .map(|file| STANDARD.decode(file).map_err(|_| unreadable()))
                .collect::<Result<_, _>>()?;
            Ok(Rendered {
                files,
                pages,
                missing_fonts,
                uncovered,
                warnings,
                notices,
            })
        }
        WireResult::Failed(reason) => Err(HelperError::Failed(reason)),
    }
}

/// The theme PDF of `job`, compiled by the `formwork` CLI at `cli`, with the warnings of
/// the compilation ([`compile_warnings`]). Without a CLI, a helper failure or a timeout,
/// an [`Error::Pdf`] says why.
pub(crate) fn render_pdf(
    cli: Option<&Path>,
    job: &TypstJob,
    cancel: &Cancel,
) -> Result<Output<Vec<u8>>, Error> {
    let Some(cli) = cli else {
        return Err(Error::Pdf(message::pdf_failed(
            ENGINE,
            "no formwork CLI to run the theme helper",
        )));
    };
    match CliCompiler::new(cli)
        .with_cancel(cancel.clone())
        .run(job, Render::Pdf)
    {
        Ok(mut rendered) => Ok(Output {
            warnings: compile_warnings(job, &rendered),
            value: rendered.files.pop().unwrap_or_default(),
        }),
        Err(HelperError::TimedOut(limit)) => {
            Err(Error::Pdf(message::pdf_timeout(ENGINE, limit.as_secs())))
        }
        Err(HelperError::Cancelled) => Err(Cancel::error()),
        Err(HelperError::Failed(reason)) => Err(Error::Pdf(message::pdf_failed(ENGINE, reason))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes a one-page "PDF" holding the main source, and fails on an empty one.
    struct Echo;

    impl TypstCompiler for Echo {
        fn compile(&self, job: &TypstJob, _render: Render) -> Result<Rendered, String> {
            if job.main.is_empty() {
                return Err("empty".to_owned());
            }
            Ok(Rendered {
                files: vec![job.main.clone().into_bytes()],
                pages: 1,
                missing_fonts: job.fonts.iter().map(|f| f.family.clone()).collect(),
                ..Rendered::default()
            })
        }
    }

    fn job(main: &str) -> TypstJob {
        TypstJob {
            main: main.to_owned(),
            files: vec![("images/1.png".to_owned(), vec![0, 1, 2, 255])],
            fonts: vec![FontRequest {
                family: "Acme Sans".to_owned(),
                fallback: "Inter".to_owned(),
            }],
            date: Some((2026, 11, 30)),
            lang: "en".to_owned(),
        }
    }

    /// The lines `serve` writes for `input`, as JSON.
    fn served(input: impl Read) -> Vec<serde_json::Value> {
        let mut output = Vec::new();
        serve(&Echo, input, &mut output).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn the_helper_sends_its_header_then_the_result() {
        let lines = served(&request(&job("= Acme"), Render::Pdf)[..]);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["version"], VERSION);
        let files = &lines[1]["rendered"]["files"];
        assert_eq!(
            STANDARD.decode(files[0].as_str().unwrap()).unwrap(),
            b"= Acme"
        );
        let lines = served(&request(&job(""), Render::Pdf)[..]);
        assert_eq!(lines[1]["failed"], "empty");
    }

    #[test]
    fn the_helper_says_why_it_reads_no_request() {
        let mut other =
            serde_json::from_slice::<serde_json::Value>(&request(&job("x"), Render::Pdf)).unwrap();
        other["protocol"] = (PROTOCOL + 1).into();
        let too_large = io::repeat(b' ').take(MAX_REQUEST_BYTES + 1);
        for lines in [
            served(&serde_json::to_vec(&other).unwrap()[..]),
            served(&b"not json"[..]),
            served(too_large),
        ] {
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(lines[0]["error"].is_string(), "{lines:?}");
        }
    }

    #[test]
    fn smp_07_a_missing_helper_fails_with_its_path() {
        let error = CliCompiler::new("/no/such/formwork")
            .run(&job("x"), Render::Pdf)
            .unwrap_err();
        assert!(
            matches!(&error, HelperError::Failed(reason) if reason.contains("/no/such/formwork")),
            "{error:?}"
        );
        let error = render_pdf(None, &job("x"), &Cancel::default()).unwrap_err();
        assert_eq!(error.text().key(), "pdf.failed");
    }

    /// The result of a stand-in for the CLI, a shell script running `body`.
    #[cfg(unix)]
    fn run_with(body: &str, limit: Duration) -> Result<Rendered, HelperError> {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("formwork");
        std::fs::write(&path, format!("#!/bin/sh\ncat > /dev/null\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        CliCompiler::new(path)
            .with_time_limit(limit)
            .run(&job("x"), Render::Pdf)
    }

    #[cfg(unix)]
    fn header(version: &str) -> String {
        format!("echo '{{\"protocol\":1,\"version\":\"{version}\"}}'")
    }

    #[cfg(unix)]
    #[test]
    fn smp_07_a_helper_of_another_version_is_refused() {
        let body = format!(
            "{}\necho '{{\"rendered\":{{\"files\":[],\"pages\":0,\"missing_fonts\":[]}}}}'",
            header("0.0.1")
        );
        let error = run_with(&body, TIME_LIMIT).unwrap_err();
        assert!(
            matches!(&error, HelperError::Failed(reason) if reason.contains("Formwork 0.0.1")),
            "{error:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn smp_07_a_crashed_helper_fails_and_a_slow_one_is_stopped() {
        let crashed = run_with(&format!("{}\nexit 3", header(VERSION)), TIME_LIMIT);
        assert_eq!(
            crashed.unwrap_err(),
            HelperError::Failed("the theme helper stopped early".to_owned())
        );
        let started = Instant::now();
        let limit = Duration::from_millis(200);
        let slow = run_with(&format!("{}\nexec sleep 30", header(VERSION)), limit);
        assert_eq!(slow.unwrap_err(), HelperError::TimedOut(limit));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn the_wire_keeps_the_job() {
        let sent = job("= Orbis");
        let (read, render) = read_request(&request(
            &sent,
            Render::Png {
                ppi: 72.0,
                pages: 2,
            },
        ))
        .unwrap();
        assert_eq!(read, sent);
        assert_eq!(
            render,
            Render::Png {
                ppi: 72.0,
                pages: 2
            }
        );
    }
}
