//! Profile commands: what the Profiles tab and the profile data layer of the window call
//! (SPEC §14). Each one forwards to `formwork-ops` and returns its warnings in the UI
//! language.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use formwork_core::layout::{Layout, PageNumbers};
use formwork_core::profile::Field;
use formwork_ops::{
    AddedVariant, BakeOutcome, BakeRequest, BundleEntry, CurrentPreview, EditedTexts, Error,
    FamilyInfo, ImportChoice, ImportedProfile, LayoutReport, LinkQuery, Mapping, MarkReport,
    Output, PdfEngine, Preview, Profile, ProfileFamily, ProfilePlace, ProfileStore, PropertyLink,
    Replaced, TemplateCheck, TemplateText, TemplateVersion, TextEdit, Typography,
};
use indexmap::IndexMap;
use tauri::State;

use crate::commands::job::{Job, JobCli, run_job};
use crate::commands::open::OpenablePaths;
use crate::commands::{CommandError, UiLanguage};
use crate::memory::{blocking, heavy};

/// The Formwork folder: previews and template copies live in its `cache/` folder.
#[derive(Debug, Clone)]
pub struct FormworkHome(pub PathBuf);

/// The fields of a variant, by key, in mapping order.
type Fields = IndexMap<String, Field>;

/// What the profile folder held when its list was last read: each package's name,
/// modification time and size, so a change shows without opening a package.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FolderSignature {
    dir: PathBuf,
    files: Vec<(String, Option<SystemTime>, u64)>,
}

impl FolderSignature {
    /// The signature of `dir`; `None` when it cannot be read, then nothing is reused.
    fn of(dir: PathBuf) -> Option<Self> {
        let mut files = Vec::new();
        for entry in fs::read_dir(&dir).ok()? {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".formwork-profile") {
                continue;
            }
            let meta = entry.metadata().ok()?;
            files.push((name, meta.modified().ok(), meta.len()));
        }
        files.sort();
        Some(Self { dir, files })
    }
}

/// The last profile list read and the folder it came from: a read of an unchanged folder
/// (window focus, most events) answers from it and opens no package.
#[derive(Debug, Clone, Default)]
pub struct ProfileListCache(Arc<Mutex<Option<ListedFolder>>>);

/// A profile list with the signature of the folder it was read from.
type ListedFolder = (FolderSignature, Output<Vec<ProfileFamily>>);

impl ProfileListCache {
    /// The list of `store`, read again only when its folder changed since the last read.
    fn list(&self, store: &ProfileStore) -> Result<Output<Vec<ProfileFamily>>, Error> {
        let signature = store.dir().ok().and_then(FolderSignature::of);
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(signature), Some((known, output))) = (&signature, &*last)
            && signature == known
        {
            return Ok(output.clone());
        }
        let output = store.list()?;
        *last = signature.map(|signature| (signature, output.clone()));
        Ok(output)
    }
}

/// The installed profile families and the built-in `default`, sorted by id, with the
/// PRF-01 warnings of the files that cannot be read.
#[tauri::command]
pub(crate) async fn list_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    cache: State<'_, ProfileListCache>,
) -> Result<Output<Vec<ProfileFamily>>, CommandError> {
    let (ui, store, cache) = (
        ui.inner().clone(),
        store.inner().clone(),
        cache.inner().clone(),
    );
    heavy(move || ui.output(cache.list(&store))).await
}

/// Whether a profile file is installed; the built-in `default` alone is not.
#[tauri::command]
pub(crate) async fn is_installed(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<bool, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || ui.value(store.is_installed(&id))).await
}

/// A readable id or field key for a label (SPEC §10), e.g. from a profile name.
#[tauri::command]
pub(crate) fn slug(text: String) -> String {
    formwork_ops::slug(&text)
}

/// Detects the fields, version table and body start of a template; the proposed profile
/// has an empty id, name and template. The window may then open the file in Word.
#[tauri::command]
pub(crate) async fn inspect_template(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    file: PathBuf,
) -> Result<Output<Profile>, CommandError> {
    let (ui, openable) = (ui.inner().clone(), openable.inner().clone());
    heavy(move || {
        let inspected = ui.output(formwork_ops::inspect_template(&file))?;
        openable.allow(file);
        Ok(inspected)
    })
    .await
}

/// The language a variant made from a template file gets, e.g. `fr`; `und` when the
/// template states none.
#[tauri::command]
pub(crate) async fn template_language(
    ui: State<'_, UiLanguage>,
    file: PathBuf,
) -> Result<String, CommandError> {
    let ui = ui.inner().clone();
    blocking(move || ui.value(formwork_ops::template_language(&file))).await
}

/// The places of a template file that a field can target, each with the keys of `fields`
/// that write there: for a profile not installed yet.
#[tauri::command]
pub(crate) async fn template_places(
    ui: State<'_, UiLanguage>,
    file: PathBuf,
    fields: Fields,
) -> Result<Vec<ProfilePlace>, CommandError> {
    let ui = ui.inner().clone();
    heavy(move || {
        let places = ui.value(formwork_ops::template_places(&file))?;
        Ok(formwork_ops::places_used_by(places, &fields))
    })
    .await
}

/// The places of the template of a variant of an installed profile, each with the keys
/// of `fields`, the fields being edited, that write there.
#[tauri::command]
pub(crate) async fn profile_places(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    fields: Fields,
) -> Result<Vec<ProfilePlace>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let places = ui.value(formwork_ops::profile_places(&store, &id, Some(&lang)))?;
        let places = places.into_iter().map(|place| place.place).collect();
        Ok(formwork_ops::places_used_by(places, &fields))
    })
    .await
}

/// Whether each property `query` names can be linked to the places that show it in the
/// template of a variant of an installed profile, with the fields being edited, and the
/// TPL-40 reason when it cannot: the Fields tab shows it next to each property.
#[tauri::command]
pub(crate) async fn profile_links(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    query: LinkQuery,
) -> Result<Vec<PropertyLink>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::profile_links(&store, &id, Some(&lang), query))).await
}

/// [`profile_links`] for a template file: for a profile not installed yet.
#[tauri::command]
pub(crate) async fn template_links(
    ui: State<'_, UiLanguage>,
    file: PathBuf,
    query: LinkQuery,
) -> Result<Vec<PropertyLink>, CommandError> {
    let ui = ui.inner().clone();
    heavy(move || ui.value(formwork_ops::template_links(&file, query))).await
}

/// What the template of the variant `lang` of an installed profile already does for each
/// layout rule, as a conversion sees it: the editor's Layout tab shows it next to the rules.
#[tauri::command]
pub(crate) async fn template_layout(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<LayoutReport, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::template_layout(&store, &id, Some(&lang)))).await
}

/// The fields each variant's template suggests that no field uses yet, by language.
#[tauri::command]
pub(crate) async fn profile_suggestions(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
) -> Result<IndexMap<String, Fields>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.value(formwork_ops::profile_suggestions(&store, &id))).await
}

/// Installs a new profile started from the blank template and edited before its first
/// save, its variants in the languages the window chose, in one write: nothing is
/// installed when it fails. An empty name is the id, or `Default` for the built-in id. An
/// installed profile with the same id is replaced only with `force`.
#[tauri::command]
pub(crate) async fn save_blank_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    family: serde_json::Value,
    force: Option<bool>,
) -> Result<ProfileFamily, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let family = ui.value(parsed_family(family))?;
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&family.id));
        ui.value(formwork_ops::save_blank_profile(
            &store,
            family,
            force.unwrap_or(false),
        ))
    })
    .await
}

/// Installs a new profile: the variant edited after `inspect_template`, with the template
/// file it inspected, and the family data of `info` (its language detected from the
/// template when unset). An installed profile with the same id is replaced only with
/// `force`. Returns the saved family and the warnings of installing the template.
#[tauri::command]
pub(crate) async fn save_new_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    profile: serde_json::Value,
    file: PathBuf,
    info: Option<FamilyInfo>,
    force: Option<bool>,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let mut profile: Profile = ui.value(parsed(profile))?;
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&profile.id));
        if profile.name.trim().is_empty() {
            profile.name = formwork_ops::profile_name(&profile.id, None, &profile.id);
        }
        ui.output(formwork_ops::save_profile(
            &store,
            &file,
            profile,
            &info.unwrap_or_default(),
            force.unwrap_or(false),
        ))
    })
    .await
}

/// Saves an edited installed family: its data and the settings of each of its variants,
/// which keep their templates. An empty name becomes the id (`Default` for the built-in
/// id). Returns the saved family with the PRF-05 warnings of previews that cannot be read.
#[tauri::command]
pub(crate) async fn save_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    family: serde_json::Value,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let family = ui.value(parsed_family(family))?;
        let id = family.id.clone();
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::save_mapping(
            &store,
            &id,
            Mapping::Family(family),
            None,
        ))
    })
    .await
}

/// Adds the language `lang` to an installed profile: a copy of the variant `copy_from`
/// (else the default one), with the template `template` when given, and then the report
/// of what became of its fields (TPL-22, TPL-20).
#[tauri::command]
pub(crate) async fn add_variant(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
    copy_from: Option<String>,
    template: Option<PathBuf>,
) -> Result<Output<AddedVariant>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::add_variant(
            &store,
            &id,
            &lang,
            copy_from.as_deref(),
            template.as_deref(),
        ))
    })
    .await
}

/// Removes a language from an installed profile; the last one cannot be removed.
#[tauri::command]
pub(crate) async fn remove_variant(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    lang: String,
) -> Result<Output<ProfileFamily>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.output(formwork_ops::remove_variant(&store, &id, &lang))
    })
    .await
}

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

/// Writes an installed profile to a `.formwork-profile` file. An existing file is replaced
/// only with `force`. The warnings name the previews left out (PRF-05).
#[tauri::command]
pub(crate) async fn export_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    id: String,
    out: PathBuf,
    force: Option<bool>,
) -> Result<Output<()>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        ui.output(formwork_ops::export_profile(
            &store,
            &id,
            &out,
            force.unwrap_or(false),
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

/// Deletes an installed profile; removing `default` brings back the built-in one.
#[tauri::command]
pub(crate) async fn remove_profile(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    home: State<'_, FormworkHome>,
    id: String,
) -> Result<(), CommandError> {
    let (ui, store, home) = (
        ui.inner().clone(),
        store.inner().clone(),
        home.inner().clone(),
    );
    blocking(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::profile(&id));
        ui.value(formwork_ops::remove_profile(&store, &id))?;
        // The previews of a profile are a convenience: they never fail the removal.
        crate::themes::prune_caches(&store, &home.0);
        Ok(())
    })
    .await
}

/// The profiles of a `.formwork-profiles` bundle or a `.formwork-profile` file, each new
/// or already installed, with both modification dates, and a warning for each package left
/// out.
#[tauri::command]
pub(crate) async fn read_bundle(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    file: PathBuf,
) -> Result<Output<Vec<BundleEntry>>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || ui.output(formwork_ops::read_bundle(&store, &file))).await
}

/// Installs the profiles of a bundle or a single package; an installed id follows its
/// choice (replace, keep both, skip) and, without one, is left out.
#[tauri::command]
pub(crate) async fn import_profiles(
    ui: State<'_, UiLanguage>,
    store: State<'_, ProfileStore>,
    file: PathBuf,
    choices: BTreeMap<String, ImportChoice>,
) -> Result<Output<Vec<ImportedProfile>>, CommandError> {
    let (ui, store) = (ui.inner().clone(), store.inner().clone());
    heavy(move || {
        let _own = crate::watch::own_write(crate::watch::Writes::every_profile());
        ui.output(formwork_ops::import_profiles(&store, &file, &choices))
    })
    .await
}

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

/// A family edited in the window; an empty name becomes the id (`Default` for the
/// built-in id).
pub(crate) fn parsed_family(value: serde_json::Value) -> Result<ProfileFamily, Error> {
    let mut family: ProfileFamily = parsed(value)?;
    if family.name.trim().is_empty() {
        family.name = formwork_ops::profile_name(&family.id, None, &family.id);
    }
    Ok(family)
}

/// A profile or family sent by the window, parsed here so a bad target is an ops error in
/// the UI language.
fn parsed<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T, Error> {
    serde_json::from_value(value).map_err(|e| Error::Profile(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_list_is_read_again_only_when_the_folder_changed() {
        let dir = tempfile::tempdir().expect("dir");
        let store = ProfileStore::new(dir.path().to_path_buf());
        let cache = ProfileListCache::default();
        let warnings = |cache: &ProfileListCache| cache.list(&store).expect("list").warnings.len();
        assert_eq!(warnings(&cache), 0);

        // A package that cannot be read raises PRF-01 as soon as the folder shows it.
        fs::write(dir.path().join("bad.formwork-profile"), "not a zip").expect("package");
        assert_eq!(warnings(&cache), 1);
        let signature = FolderSignature::of(dir.path().to_path_buf());
        assert_eq!(signature, FolderSignature::of(dir.path().to_path_buf()));

        // Other files do not count; a changed size does.
        fs::write(dir.path().join("notes.txt"), "x").expect("note");
        assert_eq!(signature, FolderSignature::of(dir.path().to_path_buf()));
        fs::write(dir.path().join("bad.formwork-profile"), "not a zip, longer").expect("package");
        assert_ne!(signature, FolderSignature::of(dir.path().to_path_buf()));
    }
}
