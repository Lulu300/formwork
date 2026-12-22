//! Commands on the stored Word template of a variant: replace, edit, check, accept, bake,
//! mark and copy out.

use std::path::{Path, PathBuf};

use formwork_core::layout::{Layout, PageNumbers};
use formwork_ops::{
    BakeOutcome, BakeRequest, EditedTexts, MarkReport, Output, ProfileFamily, ProfileStore,
    Replaced, TemplateCheck, TemplateText, TemplateVersion, TextEdit,
};
use tauri::State;

use crate::commands::open::OpenablePaths;
use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};
use crate::profiles::FormworkHome;

/// Gives a variant of an installed profile the template `file`, reports the fields found,
/// lost and new, and checks the new template, whose previous one is kept until accepted
/// or restored (TPL-23); with `dry_run`, only reports and checks.
#[tauri::command]
pub(crate) async fn replace_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    file: PathBuf,
    dry_run: Option<bool>,
) -> Result<Output<Replaced>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        let mut replaced = ui.output(formwork_ops::replace_template(
            &store,
            &id,
            Some(&lang),
            &file,
            dry_run.unwrap_or(false),
        ))?;
        replaced.value.check = replaced.value.check.in_language(ui.get());
        Ok(replaced)
    })
    .await
}

/// Gives the variant `lang` the Word template of the language `from` (TPL-36): a replace
/// with the other language's template, reported and checked as [`replace_template`]
/// reports it, pending until accepted or restored; with `dry_run`, only reports.
#[tauri::command]
pub(crate) async fn copy_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    from: String,
    dry_run: bool,
) -> Result<Output<Replaced>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        let mut copied = ui.output(formwork_ops::copy_template(
            &store,
            &id,
            &from,
            Some(&lang),
            dry_run,
        ))?;
        copied.value.check = copied.value.check.in_language(ui.get());
        Ok(copied)
    })
    .await
}

/// The fixed texts of the Word template of the variant `lang` (SPEC §10, "Template
/// texts"), each with its text in the variant's original.
#[tauri::command]
pub(crate) async fn template_texts(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<Vec<TemplateText>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::template_texts(&store, &id, Some(&lang)))).await
}

/// Writes new fixed texts, by id, into the Word template of the variant `lang` and saves
/// the profile at once (TPL-31 to TPL-35); an edit that loses a token saves nothing.
#[tauri::command]
pub(crate) async fn edit_template_texts(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    edits: Vec<TextEdit>,
) -> Result<Output<EditedTexts>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::edit_template_texts(
            &store,
            &id,
            Some(&lang),
            &edits,
            false,
        ))
    })
    .await
}

/// Checks the Word template of the variant `lang` (TPL-23), its problems in the UI
/// language.
#[tauri::command]
pub(crate) async fn check_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<TemplateCheck, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let check = ui.value(formwork_ops::check_template(&store, &id, Some(&lang)))?;
        Ok(check.in_language(ui.get()))
    })
    .await
}

/// Repairs the broken SharePoint properties part in the stored template of the variant
/// `lang` (TPL-39); returns whether the template changed.
#[tauri::command]
pub(crate) async fn repair_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<bool, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.value(formwork_ops::repair_template(&store, &id, Some(&lang)))
    })
    .await
}

/// The languages of a profile whose new template is not accepted yet.
#[tauri::command]
pub(crate) async fn pending_templates(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<Vec<String>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || ui.value(formwork_ops::pending_templates(&store, &id))).await
}

/// Keeps the new template of the variant `lang`: its previous one is deleted.
#[tauri::command]
pub(crate) async fn accept_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<(), CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.value(formwork_ops::accept_template(&store, &id, Some(&lang)))
    })
    .await
}

/// Goes back to the template, fields and settings the variant `lang` had before its last
/// replace; returns the saved profile.
#[tauri::command]
pub(crate) async fn restore_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::restore_template(&store, &id, Some(&lang)))
    })
    .await
}

/// Bakes the layout rules of the variant `lang` into its template (L5): the rules as the
/// editor shows them, `layout` and `page_numbers`, and the styles of `align` aligned to the
/// variant's language. With `dry_run`, only reports; with `out`, writes the fixed template
/// there and installs nothing (the save dialog already asked before replacing a file).
#[allow(
    clippy::too_many_arguments,
    reason = "a Tauri command takes the window's arguments one by one"
)]
#[tauri::command]
pub(crate) async fn bake_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    layout: Layout,
    page_numbers: PageNumbers,
    align: Vec<String>,
    dry_run: Option<bool>,
    out: Option<PathBuf>,
) -> Result<Output<BakeOutcome>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        let request = BakeRequest {
            lang: Some(lang),
            dry_run: dry_run.unwrap_or(false),
            force: out.is_some(),
            output: out,
            align_language: align,
            layout: Some(layout),
            page_numbers: Some(page_numbers),
        };
        ui.output(formwork_ops::bake_template(&store, &id, &request))
    })
    .await
}

/// Writes the template of the variant `lang` to `out`, chosen in the save dialog, which
/// already asked before replacing a file: with `original`, the file as the user gave it,
/// else the copy the profile works with, marked (TPL-28). The warnings tell when the
/// original is lost (PRF-11).
#[tauri::command]
pub(crate) async fn export_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    original: bool,
    out: PathBuf,
) -> Result<Output<()>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::files([out.clone()]));
        let version = if original {
            TemplateVersion::Original
        } else {
            TemplateVersion::Marked
        };
        ui.output(formwork_ops::export_template_as(
            &store,
            &id,
            Some(&lang),
            version,
            &out,
            true,
        ))
    })
    .await
}

/// Marks the fields of the variant `lang` of an installed profile in its template; with
/// `dry_run`, only tells what would be marked (`formwork profile template mark`).
#[tauri::command]
pub(crate) async fn mark_template(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    dry_run: bool,
) -> Result<Output<MarkReport>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::mark_template(
            &store,
            &id,
            Some(&lang),
            dry_run,
        ))
    })
    .await
}

/// Writes a copy of a variant's template to `cache/templates/` in the Formwork folder, to
/// open it in Word, and allows the window to open it. Returns its path; each call replaces
/// the copy.
#[tauri::command]
pub(crate) async fn template_copy(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    openable: State<'_, OpenablePaths>,
    id: String,
    lang: String,
) -> Result<PathBuf, CommandError> {
    let (ui, store, home, openable) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
        openable.inner().clone(),
    );
    heavy(move || {
        let family = ui.value(store.load_family(&id))?;
        let extension = family
            .variants
            .get(&lang)
            .and_then(|variant| variant.template.as_deref())
            .and_then(|template| Path::new(template).extension())
            .map_or_else(|| "docx".into(), |ext| ext.to_string_lossy().into_owned());
        let out = home
            .0
            .join("cache")
            .join("templates")
            .join(format!("{id}-{lang}.{extension}"));
        ui.value(formwork_ops::export_template(
            &store,
            &id,
            Some(&lang),
            &out,
            true,
        ))?;
        openable.allow(out.clone());
        Ok(out)
    })
    .await
}
