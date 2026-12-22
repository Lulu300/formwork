//! Commands that convert a document and export a PDF made apart, with the files they
//! would write.

use std::path::{Path, PathBuf};

use formwork_ops::{
    BUILT_IN_THEMES, ConvertRequest, Converted, Error, Format, Language, OnExisting, Output,
    PdfEngine, ProfileStore,
};
use serde::Serialize;
use tauri::State;

use crate::commands::job::{DiagramCli, Job, JobCli, run_job};
use crate::commands::open::OpenablePaths;
use crate::commands::{CommandError, UiLanguage};
use crate::history;
use crate::memory::blocking;
use crate::settings::SettingsFile;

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
