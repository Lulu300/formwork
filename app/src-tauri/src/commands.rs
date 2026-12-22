//! Tauri commands: thin wrappers over `formwork-ops` and the OS opener.
//!
//! Commands that touch the disk, a network share or the engine run on Tokio's blocking
//! pool ([`crate::memory::blocking`]), off the main thread and off the async workers, so
//! the window and the other commands stay responsive. They take their state as cheap
//! shared handles, cloned into the work.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};

use formwork_core::home::{Config, default_profiles_dir};
use formwork_ops::app_job::{HELPER_COMMAND, PROTOCOL};
use formwork_ops::{
    BUILT_IN_THEMES, BumpRequest, ConvertRequest, Converted, DetectedLanguage, DocumentChoice,
    DocumentEdit, Error, FolderChange, FolderMode, Form, Format, Language, OnConflict, OnExisting,
    Output, PdfEngine, ProfileStore, TemplateStyle, Warning, message,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::FormworkHome;
use crate::history;
use crate::memory::{blocking, heavy};
use crate::settings::{LoadedSettings, Settings, SettingsFile};

/// A failed command, as the window receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CommandError {
    /// Readable explanation, in the UI language. A technical detail comes last, under its
    /// own label ("Détail technique"), never inside the sentence (SPEC §11).
    pub message: String,
    /// The explanation without its technical detail. Only with a detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// What a library, the OS or an engine reported, kept as it is. Only with a detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// What failed, so the window can ask before trying again.
    pub kind: ErrorKind,
    /// The existing output file (`output_exists`) or profile id (`profile_exists`).
    pub subject: Option<String>,
}

/// The failures the window handles itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorKind {
    /// The output file exists: the window asks before converting again with `force`.
    OutputExists,
    /// The profile is installed: the window asks before importing again with `force`.
    ProfileExists,
    /// A newer request superseded this one: the window ignores it.
    Cancelled,
    /// Any other failure: the window shows its message.
    Other,
}

impl CommandError {
    /// `error` with its message in `language`.
    fn new(error: &Error, language: Language) -> Self {
        let (kind, subject) = match error {
            Error::OutputExists(path) => {
                (ErrorKind::OutputExists, Some(path.display().to_string()))
            }
            Error::ProfileExists(id) => (ErrorKind::ProfileExists, Some(id.clone())),
            _ if formwork_ops::Cancel::caused(error) => (ErrorKind::Cancelled, None),
            _ => (ErrorKind::Other, None),
        };
        Self::with_text(&error.text(), language, kind, subject)
    }

    /// A file that the OS could not open or reveal, with its message in `language`.
    fn open(error: tauri_plugin_opener::Error, language: Language) -> Self {
        let text = message::error_open(error);
        Self::with_text(&text, language, ErrorKind::Other, None)
    }

    /// `text` in `language`, with its technical detail apart.
    fn with_text(
        text: &message::Text,
        language: Language,
        kind: ErrorKind,
        subject: Option<String>,
    ) -> Self {
        let (summary, detail) = text.render_apart(language);
        let Some(detail) = detail else {
            return Self {
                message: summary,
                summary: None,
                detail: None,
                kind,
                subject,
            };
        };
        Self {
            message: message::error_with_detail(&summary, &detail).render(language),
            summary: Some(summary),
            detail: Some(detail),
            kind,
            subject,
        }
    }
}

/// The UI language: the commands return their warnings and errors in it. A clone shares
/// the language, so a command's work sees a change the window makes meanwhile.
#[derive(Debug, Clone, Default)]
pub struct UiLanguage(Arc<Mutex<Language>>);

impl UiLanguage {
    pub(crate) fn get(&self) -> Language {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `result` as the window receives it: its error in the UI language.
    pub(crate) fn value<T>(&self, result: Result<T, Error>) -> Result<T, CommandError> {
        result.map_err(|error| CommandError::new(&error, self.get()))
    }

    /// `result` as the window receives it: its warnings and error in the UI language.
    pub(crate) fn output<T>(
        &self,
        result: Result<Output<T>, Error>,
    ) -> Result<Output<T>, CommandError> {
        let output = self.value(result)?;
        Ok(output.in_language(self.get()))
    }

    /// A conversion as the window receives it: its warnings, error and PDF failure in the
    /// UI language.
    fn converted(
        &self,
        result: Result<Output<Converted>, Error>,
    ) -> Result<Output<Converted>, CommandError> {
        let converted = self.output(result)?;
        Ok(self.pdf_failure(converted))
    }

    /// `converted` with the failure of its PDF in the UI language.
    fn pdf_failure(&self, mut converted: Output<Converted>) -> Output<Converted> {
        if let Some(failure) = &mut converted.value.pdf_error {
            // The window shows the detail apart; without one, it shows the message alone.
            let (summary, detail) = failure.text.render_apart(self.get());
            failure.detail = detail.unwrap_or_else(|| summary.clone());
            failure.message = summary;
        }
        converted
    }

    /// The result of a job of the app's CLI ([`run_job`]) as the window receives it: its
    /// warnings and error in the UI language, as [`UiLanguage::output`] gives them.
    pub(crate) fn job<T>(
        &self,
        result: Result<Output<T>, JobFailure>,
    ) -> Result<Output<T>, CommandError> {
        let output = result.map_err(|failure| {
            CommandError::with_text(&failure.text, self.get(), failure.kind, failure.subject)
        })?;
        Ok(output.in_language(self.get()))
    }
}

/// The Formwork version on both sides of the protocol.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The work the app hands to its CLI.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Job<'a> {
    /// A conversion, as `formwork_ops::convert` runs it, with the [`DiagramCli`] as its
    /// `diagram_cli`, which a request never carries in its JSON.
    Convert {
        request: &'a ConvertRequest,
        diagram_cli: Option<&'a Path>,
    },
    /// The preview images of a variant, as `formwork_ops::render_preview` renders them.
    RenderPreview {
        id: &'a str,
        lang: &'a str,
        engine: Option<PdfEngine>,
    },
}

/// What the app writes on the helper's stdin.
#[derive(Serialize)]
struct JobRequest<'a> {
    protocol: u32,
    version: &'static str,
    job: Job<'a>,
}

/// The first line of the helper: who answers, and why it read no job if so.
#[derive(Deserialize)]
struct JobHeader {
    protocol: u32,
    version: String,
    #[serde(default)]
    error: Option<String>,
}

/// The second line of the helper: the job's result, or its error.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum JobAnswer<T> {
    Done(Output<T>),
    Failed(JobFailure),
}

/// A job that failed, as the window receives an error: its kind, its subject and its
/// catalog text, the same as a [`CommandError`] made from the error of `formwork_ops`.
#[derive(Debug, Deserialize)]
pub(crate) struct JobFailure {
    kind: ErrorKind,
    subject: Option<String>,
    text: message::Text,
}

impl JobFailure {
    /// The CLI could not run the job, for the reason `detail` (`error.helper`).
    fn helper(detail: String) -> Self {
        Self {
            kind: ErrorKind::Other,
            subject: None,
            text: message::error_helper(detail),
        }
    }
}

/// Runs `job` in the hidden [`formwork_ops::app_job`] helper of the app's CLI `cli`, so the app
/// process never loads the conversion engines, on the Formwork folder `home`, which the CLI takes as
/// its `FORMWORK_HOME`, so its profiles, previews and font watch are the app's. Waits as
/// long as the job takes, as the app did running it in process. A CLI that is missing,
/// cannot start, crashes, answers for another version or answers what cannot be read is a
/// [`JobFailure::helper`] that says which; nothing runs the job in its place.
pub(crate) fn run_job<T: DeserializeOwned>(
    cli: Option<&Path>,
    home: &Path,
    job: Job,
) -> Result<Output<T>, JobFailure> {
    let Some(cli) = cli else {
        return Err(JobFailure::helper(
            "the app cannot tell the folder it is installed in, where its formwork command line is"
                .to_owned(),
        ));
    };
    let request = JobRequest {
        protocol: PROTOCOL,
        version: VERSION,
        job,
    };
    // JSON holds UTF-8 text only: a path that is not, e.g. the diagram CLI's, cannot go.
    let input = serde_json::to_vec(&request)
        .map_err(|e| JobFailure::helper(format!("cannot write the request: {e}")))?;
    let mut command = formwork_ops::diagram::cli_command(cli);
    command
        .arg(HELPER_COMMAND)
        .env(formwork_ops::HOME_VARIABLE, home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Its own process group, which the engines it starts join, so that the app can stop
    // them all when it quits ([`stop_jobs`]).
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command
        .spawn()
        .map_err(|e| JobFailure::helper(format!("cannot run {}: {e}", cli.display())))?;
    let _running = RunningJob::new(child.id());
    // Written beside the reading, so that neither pipe fills up; the stdin closes once
    // written.
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let finished = child.wait_with_output();
    let _ = writer.join();
    let finished = finished
        .map_err(|e| JobFailure::helper(format!("{} did not finish: {e}", cli.display())))?;
    let stdout = String::from_utf8_lossy(&finished.stdout);
    let mut lines = stdout.lines();
    // Without an answer, what the CLI said on stderr, e.g. a panic, tells why.
    let stopped = || {
        let said = String::from_utf8_lossy(&finished.stderr);
        let said = said.trim();
        let mut reason = format!(
            "{} stopped without an answer ({})",
            cli.display(),
            finished.status
        );
        if !said.is_empty() {
            reason.push_str(": ");
            reason.push_str(said);
        }
        JobFailure::helper(reason)
    };
    let unreadable = || JobFailure::helper(format!("{} gave an unreadable answer", cli.display()));
    let header: JobHeader =
        serde_json::from_str(lines.next().ok_or_else(stopped)?).map_err(|_| unreadable())?;
    if header.protocol != PROTOCOL || header.version != VERSION {
        return Err(JobFailure::helper(format!(
            "{} is Formwork {} (protocol {}), not {VERSION} (protocol {PROTOCOL})",
            cli.display(),
            header.version,
            header.protocol
        )));
    }
    if let Some(error) = header.error {
        return Err(JobFailure::helper(format!(
            "{} refused the request: {error}",
            cli.display()
        )));
    }
    match serde_json::from_str(lines.next().ok_or_else(stopped)?).map_err(|_| unreadable())? {
        JobAnswer::Done(output) => Ok(output),
        JobAnswer::Failed(failure) => Err(failure),
    }
}

/// The `formwork` CLI that draws the Mermaid diagrams of the app's conversions (V4-D9): the
/// one installed with the app ([`formwork_ops::diagram::installed_cli`]), never one found
/// on `PATH`. `None` leaves each diagram as code, with a warning (MER-02).
#[derive(Debug, Clone, Default)]
pub struct DiagramCli(pub Option<PathBuf>);

/// The `formwork` CLI that runs the app's conversions and preview renders ([`run_job`]):
/// the one installed with the app ([`formwork_ops::diagram::installed_cli`]), never one
/// found on `PATH`. The conversion still draws its diagrams and compiles its theme PDF with
/// the [`DiagramCli`]; both are the same program in the app. `None`, when the OS cannot say
/// where the app is, fails the conversions and renders with a message.
#[derive(Debug, Clone, Default)]
pub struct JobCli(pub Option<PathBuf>);

/// The files the window may open or reveal, so a compromised webview cannot launch
/// arbitrary files: those of the last conversion, the newest template copied or inspected,
/// the files of the conversions in the history, and the files listed in pinned folders. A
/// clone shares the files.
#[derive(Debug, Clone, Default)]
pub struct OpenablePaths(Arc<Mutex<Openable>>);

/// How many listed files [`OpenablePaths`] keeps before it drops the older ones.
const MAX_LISTED: usize = 10_000;

/// What [`OpenablePaths`] holds.
#[derive(Debug, Default)]
struct Openable {
    conversion: Vec<PathBuf>,
    /// The DOCX of the last conversion: its output, or its Word input.
    docx: Option<PathBuf>,
    template: Option<PathBuf>,
    history: HashSet<PathBuf>,
    listed: HashSet<PathBuf>,
}

impl OpenablePaths {
    /// Replaces the openable files of a conversion with its input and outputs; the template
    /// stays.
    fn remember(&self, input: PathBuf, converted: &Converted) {
        let docx = [&converted.output, &input]
            .into_iter()
            .find(|path| is_docx(path))
            .cloned();
        let mut paths = vec![input, converted.output.clone()];
        paths.extend(converted.pdf.iter().cloned());
        paths.extend(converted.html.iter().cloned());
        paths.extend(converted.review.iter().cloned());
        paths.extend(converted.images.iter().cloned());
        let mut openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        openable.conversion = paths;
        openable.docx = docx;
    }

    /// Adds the files of a PDF exported after the last conversion (D18), from its DOCX or
    /// from the theme, to its openable files.
    fn add(&self, converted: &Converted) {
        let mut openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for path in converted.pdf.iter().chain([&converted.output]) {
            if !openable.conversion.contains(path) {
                openable.conversion.push(path.clone());
            }
        }
    }

    /// Makes a written template the openable one, in place of the previous template.
    pub(crate) fn allow(&self, path: PathBuf) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .template = Some(path);
    }

    /// Makes the files of the history the openable ones, in place of the previous history.
    pub(crate) fn allow_history(&self, paths: impl IntoIterator<Item = PathBuf>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .history = paths.into_iter().collect();
    }

    /// Adds files listed in a pinned folder, or a Markdown starter the window wrote, to the
    /// openable ones.
    pub(crate) fn allow_listed(&self, paths: impl IntoIterator<Item = PathBuf>) {
        let paths: Vec<PathBuf> = paths.into_iter().collect();
        let mut openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // When this listing would pass the cap, the older listings go first; the window
        // lists the folder it shows again.
        if openable.listed.len() + paths.len() > MAX_LISTED {
            openable.listed.clear();
            openable.listed.shrink_to_fit();
        }
        openable.listed.extend(paths);
    }

    /// Accepts the DOCX of the last conversion, the one its PDF comes from: another file
    /// of that conversion is [`Error::Unsupported`], any other path an [`Error::Usage`].
    fn check_docx(&self, path: &Path) -> Result<(), Error> {
        let openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if openable.docx.as_deref() == Some(path) {
            Ok(())
        } else if openable.conversion.iter().any(|known| known == path) {
            Err(Error::Unsupported(message::unsupported_extension(
                path.display(),
            )))
        } else {
            Err(Error::Usage(message::usage_not_openable(path.display())))
        }
    }

    /// Accepts a file of the last conversion, the newest template, a file of the history
    /// or a file listed in a pinned folder; any other path is an [`Error::Usage`].
    pub(crate) fn check(&self, path: &Path) -> Result<(), Error> {
        let openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if openable
            .conversion
            .iter()
            .chain(&openable.template)
            .any(|known| known == path)
            || openable.history.contains(path)
            || openable.listed.contains(path)
        {
            return Ok(());
        }
        Err(Error::Usage(message::usage_not_openable(path.display())))
    }
}

/// The OS language as a BCP 47 tag (`fr-FR`), empty when unknown.
#[tauri::command]
pub(crate) fn locale() -> String {
    sys_locale::get_locale().unwrap_or_default()
}

/// The screens a measuring tour visits (`FORMWORK_TOUR`, `scripts/app-memory.sh --tour`);
/// `None` in a normal run.
#[tauri::command]
pub(crate) fn tour() -> Option<String> {
    std::env::var("FORMWORK_TOUR")
        .ok()
        .filter(|steps| !steps.is_empty())
}

/// The window size a screenshot asks for during a tour (`FORMWORK_WINDOW`, e.g. `900x600`
/// in logical pixels, `scripts/app-screenshots.sh`); `None` in a normal run.
pub(crate) fn tour_window() -> Option<(f64, f64)> {
    tour()?;
    window_size(&std::env::var("FORMWORK_WINDOW").ok()?)
}

/// A `WIDTHxHEIGHT` size in logical pixels; `None` when it is not one.
fn window_size(text: &str) -> Option<(f64, f64)> {
    let (width, height) = text.split_once('x')?;
    let size = (width.trim().parse().ok()?, height.trim().parse().ok()?);
    (size.0 > 0.0 && size.1 > 0.0).then_some(size)
}

/// Sets the language of the messages the commands return.
#[tauri::command]
pub(crate) fn set_language(ui: State<'_, UiLanguage>, language: Language) {
    *ui.0.lock().unwrap_or_else(PoisonError::into_inner) = language;
}

/// The metadata form of a Markdown file: `profile`, else the document's one, in the
/// variant `lang`, else the document's language.
#[tauri::command]
pub(crate) async fn form(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    input: PathBuf,
    profile: Option<String>,
    lang: Option<String>,
) -> Result<Form, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        ui.value(formwork_ops::form(
            &store,
            &input,
            profile.as_deref(),
            lang.as_deref(),
        ))
    })
    .await
}

/// The styles of the Word template of a variant of an installed profile, in template
/// order: what the styles mapping of the Advanced tab picks from (TPL-15). A language
/// without a Word template fails with PRF-08.
#[tauri::command]
pub(crate) async fn template_styles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<Vec<TemplateStyle>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || ui.value(formwork_ops::template_styles(&store, &id, Some(&lang)))).await
}

/// Lints a Markdown file as `formwork check` does: the warnings, each with its line when
/// it has one, in the UI language. The app's CLI draws the Mermaid diagrams, as for a
/// conversion (MER-02); nothing is written.
#[tauri::command]
pub(crate) async fn check_file(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    cli: State<'_, DiagramCli>,
    input: PathBuf,
) -> Result<Vec<Warning>, CommandError> {
    let (ui, store, cli) = (ui.inner().clone(), store.inner().clone(), cli.0.clone());
    blocking(move || {
        let warnings = formwork_ops::check_file(&store, &input, cli.as_deref());
        let checked = warnings.map(|warnings| Output {
            value: (),
            warnings,
        });
        Ok(ui.output(checked)?.warnings)
    })
    .await
}

/// Gives a Markdown file its next version with a history entry, as `formwork version bump`
/// does (SPEC §10, ENC-06): the new version. The open file's watcher does not report this
/// write: the window reads the form again itself.
#[tauri::command]
pub(crate) async fn bump_version(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    input: PathBuf,
    request: BumpRequest,
) -> Result<Output<String>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::files([input.clone()]));
        ui.output(formwork_ops::bump_version(&store, &input, &request))
    })
    .await
}

/// Sets the `history`, the authors or `toc` of a Markdown file (the version history
/// editor), keeping the rest of its front matter as written (FMT-09, ENC-06). As for
/// [`bump_version`], the window reads the form again itself.
#[tauri::command]
pub(crate) async fn edit_document(
    ui: State<'_, UiLanguage>,
    input: PathBuf,
    edit: DocumentEdit,
) -> Result<Output<()>, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::files([input.clone()]));
        ui.output(formwork_ops::edit_document(&input, &edit))
    })
    .await
}

/// The language of a `.md` or `.docx` file and where it comes from; `None` when nothing
/// tells.
#[tauri::command]
pub(crate) async fn detect_language(
    ui: State<'_, UiLanguage>,
    input: PathBuf,
) -> Result<Option<DetectedLanguage>, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || ui.value(formwork_ops::detect_language(&input))).await
}

/// What the document asks of its conversion: the profile it names, installed or not, and
/// for Markdown the built-in theme and the PDF source of its front matter.
#[tauri::command]
pub(crate) async fn document_choice(
    ui: State<'_, UiLanguage>,
    input: PathBuf,
) -> Result<DocumentChoice, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || ui.value(formwork_ops::document_choice(&input))).await
}

/// The files `convert` would write for `request`: the document, then the PDF.
#[tauri::command]
pub(crate) async fn output_paths(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    request: ConvertRequest,
) -> Result<Vec<PathBuf>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || ui.value(formwork_ops::output_paths(&store, &request))).await
}

/// An output file that a conversion would write over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ExistingOutput {
    /// The file.
    pub path: PathBuf,
    /// When it was last modified, in milliseconds since 1970; `None` when the OS does not
    /// tell.
    pub modified: Option<u64>,
}

/// The files `convert` would write for `request` that exist already, the document first:
/// what the window asks about before replacing them (D17).
#[tauri::command]
pub(crate) async fn existing_outputs(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    request: ConvertRequest,
) -> Result<Vec<ExistingOutput>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        let paths = ui.value(formwork_ops::output_paths(&store, &request))?;
        Ok(paths
            .into_iter()
            .filter_map(|path| {
                let modified = std::fs::metadata(&path).ok()?.modified().ok();
                let millis = modified
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .and_then(|since| u64::try_from(since.as_millis()).ok());
                Some(ExistingOutput {
                    path,
                    modified: millis,
                })
            })
            .collect())
    })
    .await
}

/// The app settings, with what loading them found.
#[tauri::command]
pub(crate) async fn settings(
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
) -> Result<LoadedSettings, CommandError> {
    let (file, store) = (file.inner().clone(), store.inner().clone());
    Ok(blocking(move || file.load(&store)).await)
}

/// Saves the app settings, replacing the file.
#[tauri::command]
pub(crate) async fn save_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    settings: Settings,
) -> Result<(), CommandError> {
    let (ui, file) = (ui.inner().clone(), file.inner().clone());
    blocking(move || {
        settings.apply_font_watch();
        ui.value(file.save(&settings))
    })
    .await
}

/// The font folders of this OS that the font watch always includes, for Settings.
#[tauri::command]
pub(crate) fn default_font_folders() -> Vec<PathBuf> {
    formwork_pdf::default_font_folders()
}

/// A PDF engine found on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct FoundEngine {
    /// `word`, `libreoffice` or `onlyoffice`.
    pub engine: &'static str,
    /// Its version, e.g. `16.89`, when its files tell it.
    pub version: Option<String>,
    /// What is wrong with it, in the UI language: ONLYOFFICE with a font file missing from
    /// its font list (PDF-16).
    pub warning: Option<String>,
}

/// The PDF engines found on this computer, and what to do when there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PdfEngines {
    /// The engines found with their versions, in the order `auto` tries them.
    pub found: Vec<FoundEngine>,
    /// With no engine found, how to install LibreOffice (`pdf.no-engine`), in the UI
    /// language.
    pub install_help: Option<String>,
}

impl PdfEngines {
    /// `found`, with the install help in `language` when it is empty.
    fn new(found: Vec<FoundEngine>, language: Language) -> Self {
        let install_help = found
            .is_empty()
            .then(|| formwork_pdf::no_engine_help().render(language));
        Self {
            found,
            install_help,
        }
    }
}

/// The PDF engines found on this computer with their versions, in the order `auto` tries
/// them, and the install help when there is none. Looked up on each call, for "Redetect".
#[tauri::command]
pub(crate) async fn detect_pdf_engines(
    ui: State<'_, UiLanguage>,
) -> Result<PdfEngines, CommandError> {
    let language = ui.get();
    let found = blocking(move || {
        formwork_pdf::available()
            .into_iter()
            .map(|engine| FoundEngine {
                engine: engine.id(),
                version: formwork_pdf::version(engine),
                warning: formwork_pdf::engine_warning(engine).map(|text| text.render(language)),
            })
            .collect()
    })
    .await;
    Ok(PdfEngines::new(found, language))
}

/// The version of the app, e.g. `3.0.0`.
#[tauri::command]
pub(crate) fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Writes the settings in effect to `out`. An existing file is replaced only with `force`.
#[tauri::command]
pub(crate) async fn export_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
    out: PathBuf,
    force: Option<bool>,
) -> Result<(), CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    blocking(move || ui.value(file.export(&store, &out, force.unwrap_or(false)))).await
}

/// Replaces the settings with those of an exported file; its folders that do not exist
/// here are kept and named.
#[tauri::command]
pub(crate) async fn import_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
    from: PathBuf,
) -> Result<LoadedSettings, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    blocking(move || ui.value(file.import(&store, &from))).await
}

/// Puts every setting back to its default; the profiles, the profile folder and the
/// history stay.
#[tauri::command]
pub(crate) async fn reset_settings(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
) -> Result<LoadedSettings, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    blocking(move || ui.value(file.reset(&store))).await
}

/// The profile folder, as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ProfilesFolder {
    /// The folder in use, or the one `config.json` names when it cannot be reached.
    pub dir: PathBuf,
    /// `FORMWORK_HOME` is set: the folder is shown, not changed.
    pub fixed: bool,
    /// Why the folder cannot be used, in the UI language.
    pub problem: Option<String>,
}

/// The profile folder in use, and whether it can be changed here.
#[tauri::command]
pub(crate) async fn profiles_folder(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
) -> Result<ProfilesFolder, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    Ok(blocking(move || profiles_folder_of(&ui, &file, &store)).await)
}

/// [`profiles_folder`] of these states.
fn profiles_folder_of(
    ui: &UiLanguage,
    file: &SettingsFile,
    store: &ProfileStore,
) -> ProfilesFolder {
    let fixed = std::env::var_os(formwork_ops::HOME_VARIABLE).is_some_and(|home| !home.is_empty());
    match store.dir() {
        Ok(dir) => ProfilesFolder {
            dir,
            fixed,
            problem: None,
        },
        Err(error) => {
            let home = file.home();
            let dir = Config::load(home)
                .ok()
                .and_then(|config| config.profiles_dir)
                .unwrap_or_else(|| default_profiles_dir(home));
            ProfilesFolder {
                dir,
                fixed,
                problem: Some(CommandError::new(&error, ui.get()).message),
            }
        }
    }
}

/// The ids of the profiles installed in `dir`, or in the profile folder in use when `None`.
#[tauri::command]
pub(crate) async fn installed_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    dir: Option<PathBuf>,
) -> Result<Vec<String>, CommandError> {
    let ui = ui.inner().clone();
    let store = dir.map_or_else(|| store.inner().clone(), ProfileStore::new);
    blocking(move || ui.value(store.list_ids())).await
}

/// Changes the profile folder to `dir` (`None`: the default one) and copies or moves the
/// current profiles there with `mode` (D12). When both folders hold a profile id, nothing
/// changes until `choices` says, for each such id, whether the current profile replaces
/// the other one or the new folder keeps its own.
#[tauri::command]
pub(crate) async fn change_profiles_dir(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    store: State<'_, ProfileStore>,
    dir: Option<PathBuf>,
    mode: FolderMode,
    choices: BTreeMap<String, OnConflict>,
) -> Result<Output<FolderChange>, CommandError> {
    let (ui, file, store) = (
        ui.inner().clone(),
        file.inner().clone(),
        store.inner().clone(),
    );
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::every_profile());
        // Nothing holds the old folder open while it moves; the new one is watched after.
        crate::watch::pause();
        let changed = ui.output(formwork_ops::change_profiles_dir(
            file.home(),
            &store,
            dir.as_deref(),
            mode,
            &choices,
            OnConflict::Ask,
        ));
        crate::watch::retarget();
        changed
    })
    .await
}

/// Shows the profile folder in the OS file manager, creating it when missing.
#[tauri::command]
pub(crate) async fn open_profiles_dir(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
) -> Result<(), CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        let dir = ui.value(store.dir())?;
        ui.value(std::fs::create_dir_all(&dir).map_err(Error::from))?;
        open_with_default_app(&dir).map_err(|error| CommandError::open(error, ui.get()))
    })
    .await
}

/// Writes every installed profile to `out`, a bundle (D13). An existing file is replaced
/// only with `force`. Returns the ids written.
#[tauri::command]
pub(crate) async fn export_all_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    out: PathBuf,
    force: Option<bool>,
) -> Result<Output<Vec<String>>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        ui.output(formwork_ops::export_profiles(
            &store,
            None,
            &out,
            force.unwrap_or(false),
        ))
    })
    .await
}

/// Deletes every installed profile; the built-in `default` stays. Returns the ids deleted.
#[tauri::command]
pub(crate) async fn remove_all_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
) -> Result<Vec<String>, CommandError> {
    let (ui, store, home) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
    );
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::every_profile());
        let removed = ui.value(formwork_ops::remove_all_profiles(&store))?;
        // The previews of a profile are a convenience: they never fail the removal.
        crate::themes::prune_caches(&store, &home.0);
        Ok(removed)
    })
    .await
}

/// The process ids of the helpers [`run_job`] waits for, which [`stop_jobs`] stops.
static RUNNING_JOBS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A helper listed in [`RUNNING_JOBS`] while its job runs.
struct RunningJob(u32);

impl RunningJob {
    fn new(pid: u32) -> Self {
        RUNNING_JOBS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(pid);
        Self(pid)
    }
}

impl Drop for RunningJob {
    fn drop(&mut self) {
        RUNNING_JOBS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|pid| *pid != self.0);
    }
}

/// Stops the helpers of the jobs still running and every process they started (a PDF
/// engine): the app calls it when it quits, so that none outlives it, as they died with
/// the app when it ran them in process. On macOS and Linux each helper leads its own
/// process group, which its engines join; on Windows its process tree goes. The job's
/// command then fails, which no window sees any more.
pub(crate) fn stop_jobs() {
    let pids = RUNNING_JOBS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    stop(&pids);
}

/// Stops the helpers `pids` with the processes they started, as [`stop_jobs`] says.
fn stop(pids: &[u32]) {
    for pid in pids {
        #[cfg(unix)]
        let mut command = {
            let mut command = std::process::Command::new("kill");
            command.args(["-s", "KILL", "--", &format!("-{pid}")]);
            command
        };
        #[cfg(windows)]
        let mut command = {
            use std::os::windows::process::CommandExt;
            /// `CREATE_NO_WINDOW`, from the Windows process creation flags.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let mut command = std::process::Command::new("taskkill");
            command
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW);
            command
        };
        let _ = formwork_core::appimage::user_environment(&mut command)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Converts a file and writes the result, then adds the conversion to the history. A PDF
/// that failed after the document was written comes back in `pdf_error`, its message in
/// the UI language (D18). The conversion runs in the app's CLI ([`run_job`]), which also
/// draws the Mermaid diagrams of a Markdown input, renders its theme PDF and embeds the
/// fonts of its web page: the app process never loads the conversion engines.
#[tauri::command]
pub(crate) async fn convert(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    openable: State<'_, OpenablePaths>,
    file: State<'_, SettingsFile>,
    cli: State<'_, DiagramCli>,
    job_cli: State<'_, JobCli>,
    request: ConvertRequest,
) -> Result<Output<Converted>, CommandError> {
    let (ui, store, openable) = (
        ui.inner().clone(),
        store.inner().clone(),
        openable.inner().clone(),
    );
    let (file, cli, job_cli) = (file.inner().clone(), cli.0.clone(), job_cli.0.clone());
    blocking(move || {
        // The input too: its front matter may be written back.
        let outputs = formwork_ops::output_paths(&store, &request).unwrap_or_default();
        let written = outputs.into_iter().chain([request.input.clone()]);
        let _own = crate::watch::own_write(crate::watch::Writes::files(written));
        let _job = crate::memory::track_job(true);
        let job = Job::Convert {
            request: &request,
            diagram_cli: cli.as_deref(),
        };
        let converted = run_job(job_cli.as_deref(), file.home(), job);
        let converted = ui.pdf_failure(ui.job(converted)?);
        // The history is a convenience of the home page: the files are written either way.
        let _ = history::record(file.home(), &request, &converted.value);
        openable.remember(request.input, &converted.value);
        Ok(converted)
    })
    .await
}

/// Makes the theme PDF of a Markdown file apart, e.g. to retry the PDF of a partial result
/// (D18): `request` as its conversion asked it, with `output` naming the PDF. Only the PDF
/// is written, from the theme, through the app's CLI; the input is not written back. The
/// input must be openable (the last conversion's, or one of the history), and the PDF, or
/// its failure, joins the newest conversion of that input in the history.
#[tauri::command]
pub(crate) async fn export_theme_pdf(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    openable: State<'_, OpenablePaths>,
    file: State<'_, SettingsFile>,
    cli: State<'_, DiagramCli>,
    mut request: ConvertRequest,
) -> Result<Output<Converted>, CommandError> {
    let (ui, store, openable) = (
        ui.inner().clone(),
        store.inner().clone(),
        openable.inner().clone(),
    );
    let file = file.inner().clone();
    request.to = vec![Format::Pdf];
    request.pdf_engine = Some(PdfEngine::Theme);
    request.write_back = false;
    request.diagram_cli = cli.0.clone();
    blocking(move || {
        let _job = crate::memory::track_job(true);
        ui.value(openable.check(&request.input))?;
        let result = formwork_ops::convert(&store, &request);
        finish_pdf_export(&ui, &openable, file.home(), &request.input, result)
    })
    .await
}

/// A built-in theme as the window lists it (V4-D12): not a profile, but a look to convert
/// with instead of one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BuiltInThemeInfo {
    /// Id, as a conversion's `theme` names it, e.g. `paper`.
    pub id: &'static str,
    /// Its name in the language asked for.
    pub name: &'static str,
    /// What it is for, in the language asked for.
    pub purpose: &'static str,
}

/// The built-in themes, the default first, named in `language`.
#[tauri::command]
pub(crate) fn built_in_themes(language: Language) -> Vec<BuiltInThemeInfo> {
    BUILT_IN_THEMES
        .iter()
        .map(|theme| BuiltInThemeInfo {
            id: theme.id,
            name: theme.name(language),
            purpose: theme.purpose(language),
        })
        .collect()
}

/// Exports the PDF of the last conversion's DOCX (its output, or its Word input), or of a
/// DOCX whose newest conversion in the history has a failed PDF, e.g. to retry a failed PDF
/// (D18): next to it, or in `output_dir` under the same name, where the conversion of a Word
/// input puts its outputs. Any other file is refused. The PDF, or its failure, joins the
/// conversion of that DOCX in the history.
#[tauri::command]
#[allow(
    clippy::too_many_arguments,
    reason = "Tauri injects four state handles alongside the window's arguments"
)]
pub(crate) async fn export_pdf(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    openable: State<'_, OpenablePaths>,
    file: State<'_, SettingsFile>,
    docx: PathBuf,
    engine: Option<PdfEngine>,
    on_existing: Option<OnExisting>,
    output_dir: Option<PathBuf>,
) -> Result<Output<Converted>, CommandError> {
    let (ui, store, openable) = (
        ui.inner().clone(),
        store.inner().clone(),
        openable.inner().clone(),
    );
    let file = file.inner().clone();
    blocking(move || {
        let _job = crate::memory::track_job(false);
        if !history::pdf_failed(&history::read(file.home()), &docx) {
            ui.value(openable.check_docx(&docx))?;
        }
        let on_existing = on_existing.unwrap_or_default();
        // `export_pdf` converts the same request, without `output_dir`.
        let request = ConvertRequest {
            input: docx.clone(),
            output_dir,
            to: vec![Format::Pdf],
            pdf_engine: engine,
            on_existing,
            ..ConvertRequest::default()
        };
        let pdf = formwork_ops::output_paths(&store, &request).unwrap_or_default();
        let _own = crate::watch::own_write(crate::watch::Writes::files(pdf));
        let result = match request.output_dir {
            None => formwork_ops::export_pdf(&store, &docx, engine, on_existing),
            Some(_) => formwork_ops::convert(&store, &request),
        };
        finish_pdf_export(&ui, &openable, file.home(), &docx, result)
    })
    .await
}

/// What follows a PDF made apart (`export_pdf`, `export_theme_pdf`): a failure, other than
/// an existing PDF the user did not want replaced, stays recorded on the newest conversion
/// of `source` in the Formwork folder `home`, so the home page offers to retry it; a PDF
/// made joins that conversion, with its engine, and the openable files.
fn finish_pdf_export(
    ui: &UiLanguage,
    openable: &OpenablePaths,
    home: &Path,
    source: &Path,
    result: Result<Output<Converted>, Error>,
) -> Result<Output<Converted>, CommandError> {
    if let Err(error) = &result
        && !matches!(error, Error::OutputExists(_))
    {
        let _ = history::record_pdf_failure(home, source, error.text().key());
    }
    let exported = ui.converted(result)?;
    openable.add(&exported.value);
    let pdf = exported
        .value
        .pdf
        .as_ref()
        .unwrap_or(&exported.value.output);
    // The history is a convenience of the home page: the PDF is written either way.
    let _ = history::record_pdf(home, source, pdf, exported.value.pdf_engine.as_deref());
    Ok(exported)
}

/// Opens a file of a conversion or of a pinned folder with its default app.
#[tauri::command]
pub(crate) async fn open_path(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    path: PathBuf,
) -> Result<(), CommandError> {
    ui.value(openable.check(&path))?;
    let ui = ui.inner().clone();
    blocking(move || {
        open_with_default_app(&path).map_err(|error| CommandError::open(error, ui.get()))
    })
    .await
}

/// Opens `path`, a file or a folder, with its default app; from an AppImage the app gets
/// the user's environment, not the AppImage's (PDF-11).
fn open_with_default_app(path: &Path) -> Result<(), tauri_plugin_opener::Error> {
    #[cfg(target_os = "linux")]
    if formwork_core::appimage::running() {
        path.metadata()?;
        return xdg_open(path.as_os_str());
    }
    tauri_plugin_opener::open_path(path, None::<&str>)
}

/// Opens `url` in the default browser; from an AppImage the browser gets the user's
/// environment, not the AppImage's (PDF-11).
pub(crate) fn open_in_browser(url: &str) -> Result<(), tauri_plugin_opener::Error> {
    #[cfg(target_os = "linux")]
    if formwork_core::appimage::running() {
        return xdg_open(url.as_ref());
    }
    tauri_plugin_opener::open_url(url, None::<&str>)
}

/// Opens `target` through the desktop's `xdg-open` in the user's environment, which the
/// opener plugin cannot set. Fails when `xdg-open` fails within a second; past that it
/// is left running, since it can wait for the app it started.
#[cfg(target_os = "linux")]
fn xdg_open(target: &std::ffi::OsStr) -> Result<(), tauri_plugin_opener::Error> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let mut child = formwork_core::appimage::user_environment(&mut Command::new("xdg-open"))
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(1);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            return Err(std::io::Error::other(format!("xdg-open failed ({status})")).into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Writes the Markdown starter of the variant `lang` of the profile `id` to `out`, replacing
/// a file there (the save dialog asked first), and lets the window show it in its folder.
#[tauri::command]
pub(crate) async fn new_document(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    openable: State<'_, OpenablePaths>,
    id: String,
    lang: String,
    out: PathBuf,
) -> Result<Output<PathBuf>, CommandError> {
    let (ui, store, openable) = (
        ui.inner().clone(),
        store.inner().clone(),
        openable.inner().clone(),
    );
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::files([out.clone()]));
        ui.output(write_starter(&store, &openable, &id, &lang, &out))
    })
    .await
}

/// [`new_document`] without the window state.
fn write_starter(
    store: &ProfileStore,
    openable: &OpenablePaths,
    id: &str,
    lang: &str,
    out: &Path,
) -> Result<Output<PathBuf>, Error> {
    let written = formwork_ops::new_document(store, out, id, Some(lang), true)?;
    openable.allow_listed([written.value.clone()]);
    Ok(written)
}

/// Shows a file of a conversion or of a pinned folder in the OS file manager.
#[tauri::command]
pub(crate) async fn reveal_path(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    path: PathBuf,
) -> Result<(), CommandError> {
    ui.value(openable.check(&path))?;
    let ui = ui.inner().clone();
    blocking(move || {
        tauri_plugin_opener::reveal_item_in_dir(path)
            .map_err(|error| CommandError::open(error, ui.get()))
    })
    .await
}

/// Whether `path` names a Word document by its extension, as `formwork-ops` reads it.
fn is_docx(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("docx") || extension.eq_ignore_ascii_case("docm")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context};
    use tauri::webview::InvokeRequest;
    use tauri::{App, WebviewWindow, WebviewWindowBuilder};

    /// The app on the temporary Formwork home `home`, with its window, and a way to call
    /// its commands as the window does.
    struct MockApp {
        _app: App<MockRuntime>,
        window: WebviewWindow<MockRuntime>,
    }

    /// The CLI built beside this test binary (`cargo build -p formwork`), which runs the
    /// conversions and preview renders of the app.
    fn built_cli() -> PathBuf {
        let exe = std::env::current_exe().expect("test binary");
        // The test binary is in a folder under `target/<profile>`, the CLI in that folder.
        exe.ancestors()
            .skip(1)
            .filter_map(|dir| formwork_ops::diagram::cli_beside(&dir.join("app")))
            .find(|cli| cli.is_file())
            .unwrap_or_else(|| {
                panic!(
                    "build the CLI first, `cargo build -p formwork`, for {}",
                    exe.display()
                )
            })
    }

    impl MockApp {
        fn new(home: &Path) -> Self {
            Self::with_cli(home, Some(built_cli()))
        }

        /// The app whose conversions and preview renders run in the CLI `cli`.
        fn with_cli(home: &Path, cli: Option<PathBuf>) -> Self {
            let app = mock_builder()
                .manage(ProfileStore::in_home(home))
                .manage(OpenablePaths::default())
                .manage(UiLanguage::default())
                .manage(FormworkHome(home.to_path_buf()))
                .manage(JobCli(cli))
                .manage(DiagramCli(None))
                .manage(SettingsFile::in_folder(home))
                .invoke_handler(crate::handler())
                .build(mock_context(tauri::test::noop_assets()))
                .expect("mock app");
            let window = WebviewWindowBuilder::new(&app, "main", Default::default())
                .build()
                .expect("window");
            Self { _app: app, window }
        }

        fn invoke(&self, cmd: &str, args: Value) -> Value {
            self.call(cmd, args).expect(cmd)
        }

        /// The command's answer, or the error the window receives.
        fn call(&self, cmd: &str, args: Value) -> Result<Value, Value> {
            let origin = if cfg!(windows) {
                "http://tauri.localhost"
            } else {
                "tauri://localhost"
            };
            let request = InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: origin.parse().expect("url"),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.into(),
            };
            get_ipc_response(&self.window, request)
                .map(|body| body.deserialize().expect("JSON response"))
        }
    }

    /// The styles of a variant's template reach the Advanced tab as `{id, name, kind,
    /// built_in}`, and a language without a Word template fails (TPL-15, PRF-08).
    #[test]
    fn the_styles_of_a_variant_template_are_listed() {
        let home = tempfile::tempdir().expect("home");
        let app = MockApp::new(home.path());
        let default = formwork_core::family::built_in_default().expect("default");
        ProfileStore::in_home(home.path())
            .save(&default)
            .expect("profile");

        let styles = app.invoke("template_styles", json!({ "id": "default", "lang": "en" }));
        let styles = styles.as_array().expect("list");
        let heading = styles
            .iter()
            .find(|style| style["name"] == "Heading 1")
            .expect("Heading 1");
        assert_eq!(heading["kind"], "paragraph");
        assert_eq!(heading["built_in"], true);
        assert!(styles.iter().any(|style| style["kind"] == "table"));

        let missing = app.call("template_styles", json!({ "id": "default", "lang": "zz" }));
        assert!(missing.is_err());
    }

    /// The document tools of the work screen: check, new version, the history editor, and
    /// the keys outside the profile fields written back with the other values (FMT-06).
    #[test]
    fn a_markdown_file_is_checked_bumped_and_its_history_and_keys_edited() {
        let home = tempfile::tempdir().expect("home");
        let app = MockApp::new(home.path());
        let input = home.path().join("doc.md");
        std::fs::write(
            &input,
            "\n---\nlang: fr-FR\nauthor: Ann\nversion: \"1.00\"\nhistory:\n  - { version: \"1.00\", date: 2026-01-02, author: Bob, changes: Draft }\n---\nBody\n",
        )
        .expect("input");

        let warnings = app.invoke("check_file", json!({ "input": input }));
        assert_eq!(warnings[0]["id"], "FMT-03");
        assert_eq!(warnings[0]["location"], json!({ "line": 1 }));

        let form = app.invoke("form", json!({ "input": input }));
        assert_eq!(form["author"], json!(["Ann"]));
        assert_eq!(
            (&form["toc"], &form["lang"]),
            (&Value::Null, &json!("fr-FR"))
        );
        assert_eq!(form["history"][0]["author"], "Bob");

        let request = json!({ "changes": "Review", "author": "Bob", "major": true });
        let bumped = app.invoke(
            "bump_version",
            json!({ "input": input, "request": request }),
        );
        assert_eq!(bumped["value"], "2.00");

        let opened = app.invoke("form", json!({ "input": input }));
        let mut history = opened["history"].clone();
        assert_eq!(history[1]["changes"], "Review");
        history[0]["changes"] = json!("First draft");
        let edit = json!({ "history": history, "expected": opened["hash"] });
        app.invoke("edit_document", json!({ "input": input, "edit": edit }));
        // The same edit again: the file no longer holds what the editor read (ENC-06).
        let before = std::fs::read_to_string(&input).expect("input");
        let refused = app
            .call("edit_document", json!({ "input": input, "edit": edit }))
            .expect_err("stale edit");
        assert!(
            refused["message"]
                .as_str()
                .unwrap()
                .contains("doc.md changed"),
            "{refused}"
        );
        assert_eq!(std::fs::read_to_string(&input).expect("input"), before);
        let text = std::fs::read_to_string(&input).expect("input");
        assert!(text.contains("changes: First draft }"), "{text}");
        assert!(text.contains("version: \"2.00\""), "{text}");

        let request = json!({
            "input": input,
            "values": { "author": "Ann\nEve", "toc": "true" },
            "write_back": true,
            "allow_missing": true,
        });
        let done = app.invoke("convert", json!({ "request": request }));
        assert_eq!(done["value"]["input_updated"], true);
        let text = std::fs::read_to_string(&input).expect("input");
        assert!(text.contains("author:\n  - Ann\n  - Eve\n"), "{text}");
        assert!(text.contains("toc: true\n"), "{text}");

        // A profile without an author field: the authors cleared in the Document group go,
        // and "No" table of contents writes `toc: false`.
        let mut plain = formwork_core::family::built_in_default().expect("default");
        plain.family.id = "plain".into();
        for variant in plain.family.variants.values_mut() {
            variant.fields.shift_remove("author");
        }
        ProfileStore::in_home(home.path())
            .save(&plain)
            .expect("profile");
        let input = home.path().join("plain.md");
        std::fs::write(
            &input,
            "---\nprofile: plain\nauthor: [Ann, Bob]\ntoc: true\n---\nBody\n",
        )
        .expect("input");
        let request = json!({
            "input": input,
            "values": { "author": "", "toc": "false" },
            "write_back": true,
            "allow_missing": true,
        });
        app.invoke("convert", json!({ "request": request }));
        let text = std::fs::read_to_string(&input).expect("input");
        assert_eq!(text, "---\nprofile: plain\ntoc: false\n---\nBody\n");
    }

    /// The conversion and the preview render run in the CLI and come back as they did in
    /// process: an existing output is `output_exists` with its path, so the window asks
    /// before replacing it, and the messages are in the UI language.
    #[test]
    fn a_conversion_and_a_preview_in_the_cli_fail_as_they_did_in_process() {
        let home = tempfile::tempdir().expect("home");
        let app = MockApp::new(home.path());
        let input = home.path().join("doc.md");
        std::fs::write(&input, "---\ntitle: Doc\n---\n![Logo](logo.png)\n").expect("input");
        let request = json!({ "input": input });
        let done = app.invoke("convert", json!({ "request": request }));
        assert_eq!(done["warnings"][0]["id"], "IMG-01");
        let output = done["value"]["output"].as_str().expect("output");
        assert!(Path::new(output).is_file());

        app.invoke("set_language", json!({ "language": "fr" }));
        let exists = app
            .call("convert", json!({ "request": request }))
            .expect_err("existing output");
        assert_eq!(exists["kind"], "output_exists");
        assert_eq!(exists["subject"], output);
        assert_eq!(exists["message"], format!("{output} existe déjà"));
        let replaced = json!({ "input": input, "on_existing": "replace" });
        let again = app.invoke("convert", json!({ "request": replaced }));
        assert!(
            again["warnings"][0]["message"]
                .as_str()
                .expect("message")
                .contains("introuvable"),
            "{again}"
        );

        let missing = app
            .call(
                "render_preview",
                json!({ "id": "nosuch", "lang": "en", "engine": null }),
            )
            .expect_err("unknown profile");
        assert_eq!(missing["kind"], "other");
        assert_eq!(missing["message"], "Profil introuvable : nosuch");
    }

    /// A CLI that is missing, or that cannot answer, fails the conversion with a message
    /// that names it; nothing runs in its place.
    #[test]
    fn a_missing_or_broken_cli_fails_with_a_clear_message() {
        let home = tempfile::tempdir().expect("home");
        let input = home.path().join("doc.md");
        std::fs::write(&input, "Body\n").expect("input");
        let request = json!({ "request": { "input": input } });
        let refused = |cli: Option<PathBuf>| {
            let app = MockApp::with_cli(home.path(), cli);
            let error = app.call("convert", request.clone()).expect_err("no CLI");
            assert_eq!(error["kind"], "other", "{error}");
            error["message"].as_str().expect("message").to_owned()
        };

        let unknown = refused(None);
        assert!(
            unknown.contains("command line installed with the app"),
            "{unknown}"
        );
        let gone = home.path().join("no-formwork");
        let missing = refused(Some(gone.clone()));
        assert!(
            missing.contains(&format!("cannot run {}", gone.display())),
            "{missing}"
        );
        assert!(!home.path().join("doc.docx").exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = |name: &str, body: &str| {
                let path = home.path().join(name);
                std::fs::write(&path, format!("#!/bin/sh\ncat >/dev/null\n{body}\n"))
                    .expect("script");
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                    .expect("mode");
                path
            };
            let crashed = refused(Some(script("crashed", "echo boom >&2; exit 101")));
            assert!(crashed.contains("stopped without an answer"), "{crashed}");
            assert!(crashed.contains("boom"), "{crashed}");
            let old = script("old", r#"echo '{"protocol":1,"version":"0.1.0"}'"#);
            let old = refused(Some(old));
            assert!(old.contains("is Formwork 0.1.0 (protocol 1)"), "{old}");
            let header = format!(r#"{{"protocol":{PROTOCOL},"version":"{VERSION}"}}"#);
            let garbled = script("garbled", &format!("echo '{header}'; echo 'not JSON'"));
            let garbled = refused(Some(garbled));
            assert!(garbled.contains("gave an unreadable answer"), "{garbled}");
        }
    }

    /// A partial result comes through the CLI as it did in process: the web page written,
    /// and the theme PDF that failed beside it in `pdf_error`, in the UI language (D18).
    #[test]
    fn a_partial_result_comes_back_with_its_pdf_failure() {
        let home = tempfile::tempdir().expect("home");
        let app = MockApp::new(home.path());
        app.invoke("set_language", json!({ "language": "fr" }));
        let input = home.path().join("notes.md");
        std::fs::write(&input, "---\ntitle: Notes\n---\n# Scope\n\nBody.\n").expect("input");
        let request = json!({
            "input": input, "theme": "paper", "to": ["pdf", "html"], "pdf_engine": "theme",
        });
        // The app's diagram CLI is `None` here, so the theme PDF cannot be compiled.
        let partial = app.invoke("convert", json!({ "request": request }));
        let html = home.path().join("notes.html");
        assert_eq!(partial["value"]["html"], json!(html));
        assert!(html.is_file());
        let failure = &partial["value"]["pdf_error"];
        assert!(
            failure["key"].as_str().is_some_and(|key| !key.is_empty()),
            "{failure}"
        );
        assert!(failure["detail"].is_string(), "{failure}");
        let expected: message::Text = serde_json::from_value(failure.clone()).expect("text");
        let (summary, _) = expected.render_apart(Language::Fr);
        assert_eq!(failure["message"], summary);
    }

    /// An answer of thousands of warnings comes back whole: the helper writes one long
    /// line, which the app reads to its end.
    #[test]
    fn a_large_answer_comes_back_whole() {
        let home = tempfile::tempdir().expect("home");
        let app = MockApp::new(home.path());
        let pictures: String = (0..3000)
            .map(|n| format!("![P{n}](missing-{n}.png)\n\n"))
            .collect();
        let input = home.path().join("many.md");
        std::fs::write(&input, format!("---\ntitle: Many\n---\n{pictures}")).expect("input");
        let done = app.invoke("convert", json!({ "request": { "input": input } }));
        let warnings = done["warnings"].as_array().expect("warnings");
        let missing: Vec<&Value> = warnings.iter().filter(|w| w["id"] == "IMG-01").collect();
        assert_eq!(missing.len(), 3000);
        assert_eq!(missing[2999]["args"]["src"], "missing-2999.png");
    }

    /// A path JSON cannot hold, one that is not UTF-8, fails the job with `error.helper`
    /// instead of stopping the app.
    #[cfg(unix)]
    #[test]
    fn a_request_that_cannot_be_written_fails_with_a_clear_message() {
        use std::os::unix::ffi::OsStrExt;
        let home = tempfile::tempdir().expect("home");
        let request = ConvertRequest {
            input: home.path().join("doc.md"),
            ..ConvertRequest::default()
        };
        let odd = Path::new(std::ffi::OsStr::from_bytes(b"/opt/\xff/formwork"));
        let job = Job::Convert {
            request: &request,
            diagram_cli: Some(odd),
        };
        let failure =
            run_job::<Converted>(Some(&built_cli()), home.path(), job).expect_err("no JSON");
        assert_eq!(failure.kind, ErrorKind::Other);
        assert_eq!(failure.text.key(), "error.helper");
        let detail = failure.text.arg("detail").expect("detail");
        assert!(detail.contains("cannot write the request"), "{detail}");
    }

    /// The helper of a job that runs when the app quits is listed, and stopping it stops
    /// the processes it started too, as an engine would be; the job then fails.
    #[cfg(unix)]
    #[test]
    fn a_running_job_stops_with_the_processes_it_started() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().expect("home");
        let pids = home.path().join("pids");
        let cli = home.path().join("formwork");
        let script = format!(
            "#!/bin/sh\ncat >/dev/null\nsleep 60 &\necho $$ $! > {}.tmp\nmv {0}.tmp {0}\nwait\n",
            pids.display()
        );
        std::fs::write(&cli, script).expect("script");
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let request = ConvertRequest::default();
        let (job_home, job_cli) = (home.path().to_path_buf(), cli.clone());
        let job = std::thread::spawn(move || {
            let job = Job::Convert {
                request: &request,
                diagram_cli: None,
            };
            run_job::<Converted>(Some(&job_cli), &job_home, job)
        });
        let started = std::time::Instant::now();
        while !pids.is_file() {
            assert!(started.elapsed().as_secs() < 30, "the helper did not start");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let text = std::fs::read_to_string(&pids).expect("pids");
        let ids: Vec<u32> = text
            .split_whitespace()
            .map(|id| id.parse().expect("pid"))
            .collect();
        let (helper, engine) = (ids[0], ids[1]);
        assert!(RUNNING_JOBS.lock().unwrap().contains(&helper));

        // Only this test's helper: the other tests' jobs run beside it.
        stop(&[helper]);
        let failure = job.join().expect("job").expect_err("stopped");
        assert!(
            failure
                .text
                .arg("detail")
                .unwrap()
                .contains("stopped without an answer")
        );
        assert!(!RUNNING_JOBS.lock().unwrap().contains(&helper));
        // The kill reaches the engine a moment later, and a container without an init leaves
        // it a zombie, which `kill -0` still finds: wait for it to be gone or a zombie.
        let started = std::time::Instant::now();
        while process_is_running(engine) {
            assert!(
                started.elapsed().as_secs() < 5,
                "the engine {engine} outlived its helper"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Whether the process `pid` runs: a process that is gone, or a zombie that only waits
    /// for its parent to reap it, does not.
    #[cfg(unix)]
    fn process_is_running(pid: u32) -> bool {
        let state = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .stderr(Stdio::null())
            .output()
            .expect("ps");
        let state = String::from_utf8_lossy(&state.stdout);
        let state = state.trim();
        !state.is_empty() && !state.starts_with('Z')
    }

    #[test]
    fn a_screenshot_window_size_is_width_by_height() {
        assert_eq!(window_size("900x600"), Some((900.0, 600.0)));
        assert_eq!(window_size(" 1200 x 680 "), Some((1200.0, 680.0)));
        assert_eq!(window_size("900"), None);
        assert_eq!(window_size("0x600"), None);
        assert_eq!(window_size("wide x tall"), None);
    }

    #[test]
    fn listed_files_past_the_cap_drop_the_older_listings() {
        let openable = OpenablePaths::default();
        openable.allow_listed((0..=MAX_LISTED).map(|n| PathBuf::from(format!("/work/{n}.md"))));
        assert!(openable.check(Path::new("/work/0.md")).is_ok());
        openable.allow_listed([PathBuf::from("/work/new.md")]);
        assert!(openable.check(Path::new("/work/0.md")).is_err());
        assert!(openable.check(Path::new("/work/new.md")).is_ok());

        // A listing that would pass the cap drops the older ones before it is added.
        let openable = OpenablePaths::default();
        openable.allow_listed((1..MAX_LISTED).map(|n| PathBuf::from(format!("/work/{n}.md"))));
        openable.allow_listed(["/work/a.md".into(), "/work/b.md".into()]);
        assert!(openable.check(Path::new("/work/1.md")).is_err());
        assert!(openable.check(Path::new("/work/b.md")).is_ok());
        assert_eq!(openable.0.lock().unwrap().listed.len(), 2);
    }

    #[test]
    fn only_the_files_of_the_last_conversion_are_openable() {
        let openable = OpenablePaths::default();
        assert!(openable.check(Path::new("/work/a.md")).is_err());

        let converted = |output: &str| Converted {
            output: output.into(),
            images: vec!["/work/img/one.png".into()],
            review: Some("/work/a.review.md".into()),
            profile: "default".into(),
            lang: "en".into(),
            input_updated: false,
            pdf: Some("/work/a.pdf".into()),
            pdf_engine: Some("libreoffice".into()),
            pdf_error: None,
            html: Some("/work/a.html".into()),
            theme: None,
        };
        openable.remember("/work/a.md".into(), &converted("/work/a.docx"));
        for path in [
            "/work/a.md",
            "/work/a.docx",
            "/work/a.pdf",
            "/work/a.html",
            "/work/a.review.md",
            "/work/img/one.png",
        ] {
            assert!(openable.check(Path::new(path)).is_ok(), "{path}");
        }
        assert!(openable.check(Path::new("/etc/passwd")).is_err());

        openable.remember("/work/b.md".into(), &converted("/work/b.docx"));
        assert!(openable.check(Path::new("/work/a.docx")).is_err());
    }

    #[test]
    fn files_of_the_history_and_of_pinned_folder_listings_are_openable() {
        let openable = OpenablePaths::default();
        openable.allow_history(["/work/a.md".into(), "/work/a.docx".into()]);
        openable.allow_listed(["/pinned/b.md".into()]);
        openable.allow_listed(["/pinned/sub/c.docx".into()]);
        for path in [
            "/work/a.md",
            "/work/a.docx",
            "/pinned/b.md",
            "/pinned/sub/c.docx",
        ] {
            assert!(openable.check(Path::new(path)).is_ok(), "{path}");
        }
        // Only the files themselves: not their folders, nor other files next to them.
        for path in ["/pinned", "/pinned/other.txt", "/work/a.pdf", "/etc/passwd"] {
            assert!(openable.check(Path::new(path)).is_err(), "{path}");
        }

        // The history read again replaces the previous one; listed files stay.
        openable.allow_history(["/work/z.md".into()]);
        assert!(openable.check(Path::new("/work/a.md")).is_err());
        assert!(openable.check(Path::new("/work/z.md")).is_ok());
        assert!(openable.check(Path::new("/pinned/b.md")).is_ok());
    }

    #[test]
    fn only_the_docx_of_the_last_conversion_can_give_a_pdf() {
        let openable = OpenablePaths::default();
        let markdown = Converted {
            output: "/work/a.md".into(),
            images: vec!["/work/img/one.png".into()],
            review: Some("/work/a.review.md".into()),
            profile: "default".into(),
            lang: "en".into(),
            input_updated: false,
            pdf: None,
            pdf_engine: None,
            pdf_error: None,
            html: None,
            theme: None,
        };
        // A Word input: the input is the DOCX.
        openable.remember("/work/a.DOCX".into(), &markdown);
        openable.allow("/work/template.docx".into());
        assert!(openable.check_docx(Path::new("/work/a.DOCX")).is_ok());
        for other in ["/work/a.md", "/work/a.review.md", "/work/img/one.png"] {
            let refused = openable.check_docx(Path::new(other));
            assert!(matches!(refused, Err(Error::Unsupported(_))), "{other}");
        }
        let refused = openable.check_docx(Path::new("/work/template.docx"));
        assert!(matches!(refused, Err(Error::Usage(_))));

        // A Markdown input: the output is the DOCX.
        let docx = Converted {
            output: "/work/b.docx".into(),
            ..markdown
        };
        openable.remember("/work/b.md".into(), &docx);
        assert!(openable.check_docx(Path::new("/work/b.docx")).is_ok());
        assert!(openable.check_docx(Path::new("/work/a.DOCX")).is_err());
    }

    #[test]
    fn a_pdf_exported_again_joins_the_files_of_the_last_conversion() {
        let openable = OpenablePaths::default();
        let docx = Converted {
            output: "/work/a.docx".into(),
            images: vec![],
            review: None,
            profile: "default".into(),
            lang: "en".into(),
            input_updated: false,
            pdf: None,
            pdf_engine: None,
            pdf_error: None,
            html: None,
            theme: None,
        };
        openable.remember("/work/a.md".into(), &docx);
        let pdf = Converted {
            output: "/work/a.pdf".into(),
            pdf: Some("/work/a.pdf".into()),
            ..docx
        };
        openable.add(&pdf);
        for path in ["/work/a.md", "/work/a.docx", "/work/a.pdf"] {
            assert!(openable.check(Path::new(path)).is_ok(), "{path}");
        }
    }

    #[test]
    fn only_the_newest_written_template_is_openable_next_to_the_conversion_files() {
        let openable = OpenablePaths::default();
        openable.allow("/work/corp.docx".into());
        assert!(openable.check(Path::new("/work/corp.docx")).is_ok());
        assert!(openable.check(Path::new("/work/other.docx")).is_err());

        // A new template replaces the previous one; a conversion keeps the template.
        openable.allow("/work/memo.dotx".into());
        assert!(openable.check(Path::new("/work/corp.docx")).is_err());
        let converted = Converted {
            output: "/work/a.docx".into(),
            images: vec![],
            review: None,
            profile: "default".into(),
            lang: "en".into(),
            input_updated: false,
            pdf: None,
            pdf_engine: None,
            pdf_error: None,
            html: None,
            theme: None,
        };
        openable.remember("/work/a.md".into(), &converted);
        assert!(openable.check(Path::new("/work/memo.dotx")).is_ok());
        assert!(openable.check(Path::new("/work/a.docx")).is_ok());
    }

    #[test]
    fn a_written_starter_can_be_shown_in_its_folder() {
        let home = tempfile::Builder::new()
            .prefix("formwork-")
            .tempdir()
            .unwrap();
        let store = ProfileStore::new(home.path().join("profiles"));
        let openable = OpenablePaths::default();
        let out = home.path().join("new.md");
        let written = write_starter(&store, &openable, "default", "en", &out).unwrap();
        assert_eq!(written.value, out);
        assert!(
            std::fs::read_to_string(&out)
                .unwrap()
                .contains("profile: default\n")
        );
        assert!(openable.check(&out).is_ok());
        // The save dialog asked before replacing: the window always replaces.
        assert!(write_starter(&store, &openable, "default", "en", &out).is_ok());
    }

    #[test]
    fn the_install_help_comes_only_without_any_engine() {
        let none = PdfEngines::new(Vec::new(), Language::Fr);
        let help = none.install_help.expect("help");
        assert!(help.starts_with("Aucun moteur PDF trouvé"), "{help}");
        assert!(
            help.contains("https://www.libreoffice.org/download/"),
            "{help}"
        );
        let word = FoundEngine {
            engine: "word",
            version: None,
            warning: None,
        };
        assert_eq!(PdfEngines::new(vec![word], Language::En).install_help, None);
    }

    #[test]
    fn a_technical_detail_comes_apart_from_the_sentence() {
        let failed = Error::Pdf(message::pdf_failed(
            "Word",
            "Error: Can’t get object. (-1728)",
        ));
        let error = CommandError::new(&failed, Language::Fr);
        assert_eq!(
            error.message,
            "Word n’a pas pu exporter le PDF. Détail technique : Error: Can’t get object. (-1728)"
        );
        assert_eq!(
            error.summary.as_deref(),
            Some("Word n’a pas pu exporter le PDF")
        );
        assert_eq!(
            error.detail.as_deref(),
            Some("Error: Can’t get object. (-1728)")
        );

        // A file failure is said by its kind; the OS text is the detail.
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let error = CommandError::new(&Error::Io(denied), Language::Fr);
        assert_eq!(
            error.message,
            "Accès refusé à un fichier ou à un dossier. Détail technique : permission denied"
        );

        // A message without a detail stays as it is.
        let error = CommandError::new(&Error::Pdf(message::pdf_no_message("Word")), Language::Fr);
        assert_eq!(
            error.message,
            "Word n’a pas pu exporter le PDF et s’est arrêté sans message"
        );
        assert_eq!((error.summary, error.detail), (None, None));
    }
}
