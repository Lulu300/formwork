//! The hidden `app-job` helper: runs one conversion or preview render for the app, from a JSON request
//! on stdin.

use std::path::PathBuf;

use formwork_ops::{ConvertRequest, Error, Output, PdfEngine, ProfileStore, message};
use serde::Serialize;

/// The most the [`formwork_ops::app_job`] helper reads: a request is a few kilobytes.
const MAX_APP_JOB_BYTES: u64 = 16 * 1024 * 1024;

/// What the app writes on the helper's stdin.
#[derive(serde::Deserialize)]
struct AppJobRequest {
    protocol: u32,
    version: String,
    job: AppJob,
}

/// The work of one [`AppJobRequest`]: what the app's `convert` and `render_preview` commands
/// ran in process before.
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum AppJob {
    /// `formwork_ops::convert` of `request`, whose Mermaid diagrams, theme PDF and web
    /// page fonts go to the helpers of the CLI `diagram_cli`, the app's: this executable
    /// in the app.
    Convert {
        request: Box<ConvertRequest>,
        diagram_cli: Option<PathBuf>,
    },
    /// `formwork_ops::render_preview` of the variant `lang` of the profile `id`.
    RenderPreview {
        id: String,
        lang: String,
        engine: Option<PdfEngine>,
    },
}

/// The first line the helper writes: who answers, and why it read no job if so.
#[derive(Serialize)]
struct AppJobHeader {
    protocol: u32,
    version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// The second line: the job's result with its warnings, or its error as kind, subject and
/// catalog text, which the app shows as it showed the error of `formwork_ops`.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum AppJobAnswer<T> {
    Done(Output<T>),
    Failed {
        kind: AppJobFailure,
        /// The existing output file (`output_exists`) or profile id (`profile_exists`).
        subject: Option<String>,
        text: message::Text,
    },
}

impl<T> From<Result<Output<T>, Error>> for AppJobAnswer<T> {
    fn from(result: Result<Output<T>, Error>) -> Self {
        let error = match result {
            Ok(output) => return Self::Done(output),
            Err(error) => error,
        };
        let (kind, subject) = match &error {
            Error::OutputExists(path) => (
                AppJobFailure::OutputExists,
                Some(path.display().to_string()),
            ),
            Error::ProfileExists(id) => (AppJobFailure::ProfileExists, Some(id.clone())),
            _ if formwork_ops::Cancel::caused(&error) => (AppJobFailure::Cancelled, None),
            _ => (AppJobFailure::Other, None),
        };
        Self::Failed {
            kind,
            subject,
            text: error.text(),
        }
    }
}

/// The failures the app's window handles itself, as the app's `ErrorKind` names them.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum AppJobFailure {
    OutputExists,
    ProfileExists,
    Cancelled,
    Other,
}

/// Answers the app's job on stdin with the profiles of `store`, as the hidden
/// [`formwork_ops::app_job`] helper that runs the app's conversions and preview renders:
/// one [`AppJobRequest`] on stdin, of at most [`MAX_APP_JOB_BYTES`]; on stdout an
/// [`AppJobHeader`] line, then one [`AppJobAnswer`] line. The Formwork folder is the
/// `FORMWORK_HOME` the app sets, so the profiles, the previews and the font watch are the
/// app's. Only an I/O failure is an error: a request the helper cannot read still gets a
/// header that says why.
pub(crate) fn serve_app_job(store: &ProfileStore) -> std::io::Result<()> {
    use std::io::Read;

    use formwork_ops::app_job::PROTOCOL;

    const VERSION: &str = env!("CARGO_PKG_VERSION");
    let mut input = Vec::new();
    std::io::stdin()
        .lock()
        .take(MAX_APP_JOB_BYTES + 1)
        .read_to_end(&mut input)?;
    let job = if input.len() as u64 > MAX_APP_JOB_BYTES {
        Err(format!("the request is over {MAX_APP_JOB_BYTES} bytes"))
    } else {
        serde_json::from_slice::<AppJobRequest>(&input)
            .map_err(|e| format!("unreadable request: {e}"))
            .and_then(|request| {
                if request.protocol == PROTOCOL && request.version == VERSION {
                    Ok(request.job)
                } else {
                    Err(format!(
                        "Formwork {} (protocol {}) asked, this helper is {VERSION} (protocol {PROTOCOL})",
                        request.version, request.protocol
                    ))
                }
            })
    };
    let mut stdout = std::io::stdout().lock();
    let header = AppJobHeader {
        protocol: PROTOCOL,
        version: VERSION,
        error: job.as_ref().err().cloned(),
    };
    json_line(&mut stdout, &header)?;
    match job {
        Err(_) => Ok(()),
        Ok(AppJob::Convert {
            mut request,
            diagram_cli,
        }) => {
            request.diagram_cli = diagram_cli;
            let converted = formwork_ops::convert(store, &request);
            json_line(&mut stdout, &AppJobAnswer::from(converted))
        }
        Ok(AppJob::RenderPreview { id, lang, engine }) => {
            let home = formwork_ops::formwork_home();
            let rendered = formwork_ops::render_preview(store, &home, &id, Some(&lang), engine);
            json_line(&mut stdout, &AppJobAnswer::from(rendered))
        }
    }
}

/// Writes `value` as one JSON line and sends it at once.
fn json_line(output: &mut impl std::io::Write, value: &impl Serialize) -> std::io::Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    output.write_all(b"\n")?;
    output.flush()
}
