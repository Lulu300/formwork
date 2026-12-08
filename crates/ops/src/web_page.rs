//! The fonts of a web page, embedded by the `formwork` CLI installed with the caller
//! (V4-D11): only the CLI links the shipped fonts, so every caller sends the faces its
//! page shows to the CLI's hidden [`HELPER_COMMAND`], which reduces the fonts to them, one
//! process per page, as for the theme PDF ([`crate::theme_pdf`]). The caller writes the
//! page itself: its body and pictures never travel.
//!
//! The protocol is one JSON request on the helper's stdin, of at most
//! [`MAX_REQUEST_BYTES`]. The helper answers with two JSON lines: a header with
//! [`PROTOCOL`] and the Formwork version (or why it read no request), then the
//! `@font-face` rules and the families Formwork does not ship, or why it made none. The client refuses a header
//! from another protocol or version, and stops a helper that takes longer than its time
//! limit.

use std::io::{self, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use formwork_core::archive::MEGABYTE;
use formwork_core::{Output, Warning, message};
use formwork_html_writer::{FaceRequest, FontEmbedder, PageJob};
use serde::{Deserialize, Serialize};

use crate::helper::{self, Cancel, NoLine};

/// The hidden CLI subcommand that embeds the fonts of web pages for another process.
pub const HELPER_COMMAND: &str = "render-page";

/// The version of the helper's JSON protocol.
pub const PROTOCOL: u32 = 2;

/// The largest request the helper reads: the faces and the characters each shows.
pub const MAX_REQUEST_BYTES: u64 = 64 * MEGABYTE;

/// The Formwork version on both sides of the protocol.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long a page may take: reducing the fonts of a page takes well under a second, so
/// this only stops a stuck helper.
const TIME_LIMIT: Duration = Duration::from_secs(60);

/// What the client writes on the helper's stdin.
#[derive(Serialize, Deserialize)]
struct WireRequest {
    protocol: u32,
    version: String,
    faces: Vec<FaceRequest>,
}

/// The first line the helper writes: who answers, and why it read no request if so.
#[derive(Serialize, Deserialize)]
struct WireHeader {
    protocol: u32,
    version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// The second line: the fonts, or why there are none.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum WireResult {
    Fonts {
        /// The `@font-face` rules.
        css: String,
        /// The families the page names that Formwork does not ship (SMP-03).
        missing: Vec<String>,
    },
    Failed(String),
}

/// The helper's side: reads one request from `input`, embeds the fonts of its faces with
/// `embedder` and writes the header and the fonts to `output`. A request the helper
/// cannot read gets a header that says why.
pub fn serve(
    embedder: &dyn FontEmbedder,
    input: impl Read,
    mut output: impl Write,
) -> io::Result<()> {
    let mut request = Vec::new();
    input
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut request)?;
    let (faces, error) = match read_request(&request) {
        Ok(faces) => (Some(faces), None),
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
    let Some(faces) = faces else {
        return Ok(());
    };
    let result = match embedder.embed(&faces) {
        Ok(fonts) => WireResult::Fonts {
            css: fonts.css,
            missing: fonts.missing,
        },
        Err(reason) => WireResult::Failed(reason),
    };
    write_line(&mut output, &result)
}

/// The faces of a request, or why it cannot be read.
fn read_request(request: &[u8]) -> Result<Vec<FaceRequest>, String> {
    if request.len() as u64 > MAX_REQUEST_BYTES {
        return Err("the request is larger than 64 MB".to_owned());
    }
    let request: WireRequest =
        serde_json::from_slice(request).map_err(|e| format!("unreadable request: {e}"))?;
    if request.protocol != PROTOCOL {
        return Err(format!(
            "protocol {} asked, this helper speaks {PROTOCOL}",
            request.protocol
        ));
    }
    Ok(request.faces)
}

/// Writes `value` as one JSON line and sends it at once.
fn write_line(output: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    output.write_all(b"\n")?;
    output.flush()
}

/// The page of `job` with its fonts and their warnings (SMP-03), embedded by the
/// `formwork` CLI at `cli`. A page that embeds no font needs no helper. Without a CLI, or
/// when the helper fails or takes too long, the page names its fonts without carrying
/// them, with an SMP-07 warning: its content is whole either way.
pub(crate) fn render_page(cli: Option<&Path>, job: &PageJob, cancel: &Cancel) -> Output<String> {
    if job.faces.is_empty() {
        return Output {
            value: job.page(""),
            warnings: Vec::new(),
        };
    }
    let embedded = match cli {
        Some(cli) => run(cli, &job.faces, TIME_LIMIT, cancel),
        None => Err("no formwork CLI to run the page helper".to_owned()),
    };
    match embedded {
        Ok((css, missing)) => Output {
            value: job.page(&css),
            warnings: job.font_warnings(&missing),
        },
        Err(reason) => Output {
            value: job.page(""),
            warnings: vec![Warning::new(message::smp_07_page_fonts(reason))],
        },
    }
}

/// Runs the helper of the CLI at `cli` on `faces`: their `@font-face` rules and the
/// families Formwork does not ship, or why there are none.
fn run(
    cli: &Path,
    faces: &[FaceRequest],
    limit: Duration,
    cancel: &Cancel,
) -> Result<(String, Vec<String>), String> {
    let mut child = helper::spawn(cli, HELPER_COMMAND)
        .map_err(|e| format!("cannot run the page helper {}: {e}", cli.display()))?;
    helper::send(&mut child, request(faces));
    let lines = helper::read_lines(&mut child);
    let outcome = receive(&lines, Instant::now() + limit, limit, cancel);
    helper::stop(&mut child, outcome.is_ok());
    outcome
}

/// The JSON request of `faces`.
fn request(faces: &[FaceRequest]) -> Vec<u8> {
    serde_json::to_vec(&WireRequest {
        protocol: PROTOCOL,
        version: VERSION.to_owned(),
        faces: faces.to_vec(),
    })
    .expect("a request serializes")
}

/// Reads the header, then the result, until `deadline`.
fn receive(
    lines: &std::sync::mpsc::Receiver<String>,
    deadline: Instant,
    limit: Duration,
    cancel: &Cancel,
) -> Result<(String, Vec<String>), String> {
    let next = || match helper::next_line(lines, deadline, cancel) {
        Ok(line) => Ok(line),
        Err(NoLine::TimedOut) => Err(format!(
            "the page helper took longer than {} s",
            limit.as_secs()
        )),
        Err(NoLine::Cancelled) => Err("the page helper was cancelled".to_owned()),
        Err(NoLine::Closed) => Err("the page helper stopped early".to_owned()),
    };
    let unreadable = |_| "the page helper gave an unreadable answer".to_owned();
    let header: WireHeader = serde_json::from_str(&next()?).map_err(unreadable)?;
    if header.protocol != PROTOCOL || header.version != VERSION {
        return Err(format!(
            "the page helper is Formwork {} (protocol {}), not {VERSION} (protocol {PROTOCOL})",
            header.version, header.protocol
        ));
    }
    if let Some(error) = header.error {
        return Err(format!("the page helper refused the request: {error}"));
    }
    match serde_json::from_str(&next()?).map_err(unreadable)? {
        WireResult::Fonts { css, missing } => Ok((css, missing)),
        WireResult::Failed(reason) => Err(reason),
    }
}

#[cfg(test)]
mod tests {
    use formwork_html_writer::{EmbeddedFonts, FaceRequest};

    use super::*;

    /// Embeds one rule per face; fails when a face shows no character; ships no family
    /// called "Glossy".
    struct Rules;

    impl FontEmbedder for Rules {
        fn embed(&self, faces: &[FaceRequest]) -> Result<EmbeddedFonts, String> {
            if faces.iter().any(|face| face.chars.is_empty()) {
                return Err("nothing to show".to_owned());
            }
            Ok(EmbeddedFonts {
                css: faces
                    .iter()
                    .map(|face| format!("@font-face {{ font-family: \"{}\"; }}\n", face.family))
                    .collect(),
                missing: faces
                    .iter()
                    .filter(|face| face.family == "Glossy")
                    .map(|face| face.family.clone())
                    .collect(),
            })
        }
    }

    fn job(family: &str, chars: &str) -> PageJob {
        PageJob {
            lang: "en".to_owned(),
            title: "Orbis".to_owned(),
            color_scheme: "light dark".to_owned(),
            css: "body {}".to_owned(),
            body: "<p>Orbis</p>".to_owned(),
            faces: vec![FaceRequest {
                family: family.to_owned(),
                fallback: "Inter".to_owned(),
                weight: 400,
                italic: false,
                chars: chars.to_owned(),
            }],
        }
    }

    /// The lines `serve` writes for `input`, as JSON.
    fn served(input: impl Read) -> Vec<serde_json::Value> {
        let mut output = Vec::new();
        serve(&Rules, input, &mut output).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn the_helper_embeds_the_fonts_of_the_faces() {
        let lines = served(&request(&job("Glossy", "Orbis").faces)[..]);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["version"], VERSION);
        assert_eq!(
            lines[1]["fonts"]["css"],
            "@font-face { font-family: \"Glossy\"; }\n"
        );
        assert_eq!(lines[1]["fonts"]["missing"][0], "Glossy");
        let lines = served(&request(&job("Inter", "").faces)[..]);
        assert_eq!(lines[1]["failed"], "nothing to show");
    }

    /// The request carries the faces only: a page with large inline pictures sends no
    /// more than one without, and the page the client writes embeds the same fonts.
    #[test]
    fn the_request_carries_the_faces_only() {
        let small = job("Glossy", "Orbis");
        let picture = format!(
            "<img src=\"data:image/png;base64,{}\">",
            "A".repeat(1 << 20)
        );
        let large = PageJob {
            body: format!("<p>Orbis</p>{picture}"),
            ..small.clone()
        };
        assert_eq!(request(&large.faces), request(&small.faces));
        assert!(request(&large.faces).len() < 1024);
        let lines = served(&request(&large.faces)[..]);
        let page = large.page(lines[1]["fonts"]["css"].as_str().unwrap());
        assert!(page.contains("@font-face { font-family: \"Glossy\"; }\nbody {}"));
        assert!(page.contains(&picture));
    }

    #[test]
    fn the_helper_says_why_it_reads_no_request() {
        let mut other =
            serde_json::from_slice::<serde_json::Value>(&request(&job("Inter", "a").faces))
                .unwrap();
        other["protocol"] = (PROTOCOL + 1).into();
        for lines in [
            served(&serde_json::to_vec(&other).unwrap()[..]),
            served(&b"not json"[..]),
        ] {
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(lines[0]["error"].is_string(), "{lines:?}");
        }
    }

    #[test]
    fn smp_07_without_a_helper_the_page_names_its_fonts() {
        let made = render_page(
            Some(Path::new("/no/such/formwork")),
            &job("Inter", "a"),
            &Cancel::default(),
        );
        assert_eq!(made.warnings[0].text.key(), "SMP-07.page-fonts");
        assert!(made.warnings[0].message.contains("/no/such/formwork"));
        assert!(made.value.contains("<p>Orbis</p>") && !made.value.contains("@font-face"));
        let none = render_page(None, &job("Inter", "a"), &Cancel::default());
        assert_eq!(none.warnings[0].text.key(), "SMP-07.page-fonts");
        // A page without faces needs no helper.
        let system = PageJob {
            faces: Vec::new(),
            ..job("Inter", "a")
        };
        assert!(
            render_page(None, &system, &Cancel::default())
                .warnings
                .is_empty()
        );
    }

    #[cfg(unix)]
    #[test]
    fn smp_07_a_slow_helper_is_stopped() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("formwork");
        let header = format!("echo '{{\"protocol\":{PROTOCOL},\"version\":\"{VERSION}\"}}'");
        std::fs::write(
            &path,
            format!("#!/bin/sh\ncat > /dev/null\n{header}\nexec sleep 30\n"),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let started = Instant::now();
        let limit = Duration::from_millis(200);
        let error = run(&path, &job("Inter", "a").faces, limit, &Cancel::default()).unwrap_err();
        assert!(error.contains("took longer"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
