//! Commands for what the editor previews: page images, file names, dates and typography.

use formwork_ops::{
    CurrentPreview, Output, PdfEngine, Preview, ProfileFamily, ProfileStore, Typography,
};
use indexmap::IndexMap;
use tauri::State;

use crate::commands::job::{Job, JobCli, run_job};
use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};
use crate::profiles::{FormworkHome, parsed};

/// The preview images of a variant as files under the Formwork folder, which the window
/// shows through the asset protocol; `None` when the variant has none.
#[tauri::command]
pub(crate) async fn profile_previews(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    id: String,
    lang: String,
) -> Result<Output<Option<crate::thumbnails::AppPreview<CurrentPreview>>>, CommandError> {
    let (ui, store, home) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
    );
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::preview(&id, &lang));
        let loaded = ui.output(formwork_ops::current_previews(
            &store,
            &home.0,
            &id,
            Some(&lang),
        ))?;
        let value = loaded.value.map(|current| {
            let files = current.preview.files.clone();
            crate::thumbnails::AppPreview::from_files(current, &files)
        });
        Ok(Output {
            value,
            warnings: loaded.warnings,
        })
    })
    .await
}

/// Renders the preview images of a variant through Word or LibreOffice (`engine`, else the
/// variant's, else auto), stores them in the profile and returns them as files. It takes
/// seconds; a failure keeps the template and the earlier images. The render runs in the
/// app's CLI ([`crate::commands::job::run_job`]), so the app process never loads the engines.
#[tauri::command]
pub(crate) async fn render_preview(
    ui: State<'_, UiLanguage>,
    home: State<'_, FormworkHome>,
    cli: State<'_, JobCli>,
    id: String,
    lang: String,
    engine: Option<PdfEngine>,
) -> Result<Output<crate::thumbnails::AppPreview<Preview>>, CommandError> {
    let (ui, home, cli) = (ui.inner().clone(), home.inner().clone(), cli.0.clone());
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        let _job = crate::memory::track_job(false);
        let job = Job::RenderPreview {
            id: &id,
            lang: &lang,
            engine,
        };
        let rendered = ui.job(run_job::<Preview>(cli.as_deref(), &home.0, job))?;
        let files = rendered.value.files.clone();
        Ok(Output {
            value: crate::thumbnails::AppPreview::from_files(rendered.value, &files),
            warnings: rendered.warnings,
        })
    })
    .await
}

/// The output file name, without extension, that the variant `lang` of the edited
/// `family` gives a document with these field values, cleaned unless the variant turns
/// clean names off; `None` when the family has no pattern or a key lacks a value.
#[tauri::command]
pub(crate) async fn output_name_preview(
    ui: State<'_, UiLanguage>,
    family: serde_json::Value,
    lang: String,
    values: IndexMap<String, String>,
) -> Result<Option<String>, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || {
        let family: ProfileFamily = ui.value(parsed(family))?;
        Ok(family
            .profile(&lang)
            .and_then(|profile| formwork_ops::output_name_preview(&profile, &values)))
    })
    .await
}

/// An ISO date written with a date format in the language `lang`, e.g. to show what a
/// format gives; FMT-07 when the format cannot be written in that language.
#[tauri::command]
pub(crate) fn date_example(
    ui: State<'_, UiLanguage>,
    date: String,
    format: String,
    lang: String,
) -> Output<String> {
    formwork_ops::format_date(&date, &format, Some(&lang)).in_language(ui.get())
}

/// `text` as the `typography` record of a variant in the language `lang` writes it.
#[tauri::command]
pub(crate) async fn typeset_sample(
    ui: State<'_, UiLanguage>,
    typography: Typography,
    lang: String,
    text: String,
) -> Result<Output<String>, CommandError> {
    let language = ui.get();
    Ok(
        blocking(move || formwork_ops::typeset_sample(&typography, &lang, &text))
            .await
            .in_language(language),
    )
}

/// The typography record that a variant in the language `lang` follows when it sets no
/// rule: every rule at the language default.
#[tauri::command]
pub(crate) fn typography_defaults(lang: String) -> Typography {
    formwork_ops::typography_defaults(&lang)
}
