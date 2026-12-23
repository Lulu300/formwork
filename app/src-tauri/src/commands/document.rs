//! Commands on a Markdown or Word document before it is converted: its form, its checks,
//! its front matter, and a new one from a profile.

use std::path::{Path, PathBuf};

use formwork_ops::job::Job;
use formwork_ops::{
    BumpRequest, DetectedLanguage, DocumentChoice, DocumentEdit, Error, Form, Output, ProfileStore,
    TemplateStyle, Warning,
};
use tauri::State;

use crate::commands::job::{DiagramCli, JobCli, run_job};
use crate::commands::open::OpenablePaths;
use crate::commands::{CommandError, UiLanguage};
use crate::memory::blocking;
use crate::profiles::FormworkHome;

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
/// it has one, in the UI language. The check runs in the app's CLI ([`run_job`]), which
/// also draws the Mermaid diagrams, as for a conversion (MER-02); nothing is written.
#[tauri::command]
pub(crate) async fn check_file(
    ui: State<'_, UiLanguage>,
    home: State<'_, FormworkHome>,
    cli: State<'_, DiagramCli>,
    job_cli: State<'_, JobCli>,
    input: PathBuf,
) -> Result<Vec<Warning>, CommandError> {
    let (ui, home) = (ui.inner().clone(), home.inner().clone());
    let (diagram_cli, job_cli) = (cli.0.clone(), job_cli.0.clone());
    blocking(move || {
        let job = Job::CheckFile { input, diagram_cli };
        let checked = run_job::<()>(job_cli.as_deref(), &home.0, &job);
        Ok(ui.job(checked)?.warnings)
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
pub(super) fn write_starter(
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
