//! `formwork profile import` and `profile export`: packages and bundles of profiles.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;
use formwork_ops::{
    BUNDLE_EXTENSION, BundleStatus, Error, ImportChoice, ImportedProfile, Output, ProfileStore,
    message,
};

use crate::output::{report, snake_case};

/// What `profile import` installs, and how.
#[derive(Args)]
pub(crate) struct ImportArgs {
    /// Profile package or bundle.
    file: PathBuf,
    /// Replace installed profiles with the same id.
    #[arg(long, group = "existing")]
    force: bool,
    /// Keep installed profiles and import the others under a new id (`<id>-2`).
    #[arg(long, group = "existing")]
    keep_both: bool,
    /// Keep installed profiles and skip the ones with the same id.
    #[arg(long, group = "existing")]
    skip_existing: bool,
    /// List what would be installed, replaced, kept or skipped, with the same flags,
    /// and write nothing.
    #[arg(long)]
    dry_run: bool,
}

/// What `profile export` writes.
#[derive(Args)]
pub(crate) struct ExportArgs {
    /// Profile ids.
    #[arg(required_unless_present = "all")]
    ids: Vec<String>,
    /// Export every installed profile.
    #[arg(long, conflicts_with = "ids")]
    all: bool,
    /// Output file. Default: `<id>.formwork-profile` for one profile, else
    /// `profiles.formwork-profiles`, in the current folder.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Overwrite an existing file.
    #[arg(long)]
    force: bool,
}

/// `profile import`: prints what each profile of the file became, or would with `--dry-run`.
pub(crate) fn run_import(
    store: &ProfileStore,
    args: ImportArgs,
    json: bool,
) -> Result<ExitCode, Error> {
    let ImportArgs {
        file,
        force,
        keep_both,
        skip_existing,
        dry_run,
    } = args;
    if dry_run {
        let choice = import_choice(force, keep_both, skip_existing);
        let planned = import_planned(store, &file, choice)?;
        return Ok(report(json, planned, |planned| {
            planned.iter().map(planned_row).collect()
        }));
    }
    let imported = import(store, &file, force, keep_both, skip_existing)?;
    // A custom theme can change what a document shows: say which profiles have one.
    Ok(report(json, imported, |imported| {
        imported
            .iter()
            .filter_map(|i| Some((i.installed_as.as_ref()?, i.custom_theme)))
            .map(|(id, custom)| match custom {
                true => format!("{id}\tcustom-theme\n"),
                false => format!("{id}\n"),
            })
            .collect()
    }))
}

/// `profile export`: writes the package or the bundle and prints its path.
pub(crate) fn export_profiles(
    store: &ProfileStore,
    args: ExportArgs,
    json: bool,
) -> Result<ExitCode, Error> {
    let ExportArgs {
        ids,
        all,
        output,
        force,
    } = args;
    let out = output.unwrap_or_else(|| match ids.as_slice() {
        [id] if !all => PathBuf::from(format!("{id}.formwork-profile")),
        _ => PathBuf::from(format!("profiles.{BUNDLE_EXTENSION}")),
    });
    let chosen = (!all).then_some(ids.as_slice());
    let exported = formwork_ops::export_profiles(store, chosen, &out, force)?;
    let written = Output {
        value: out,
        warnings: exported.warnings,
    };
    Ok(report(json, written, |out| format!("{}\n", out.display())))
}

/// What the `profile import` flags choose for each installed profile of the file.
fn import_choice(force: bool, keep_both: bool, skip_existing: bool) -> Option<ImportChoice> {
    match (force, keep_both, skip_existing) {
        (true, _, _) => Some(ImportChoice::Replace),
        (_, true, _) => Some(ImportChoice::KeepBoth),
        (_, _, true) => Some(ImportChoice::Skip),
        _ => None,
    }
}

/// `profile import --dry-run`: what the import would do with the same flags, nothing
/// written. Without a flag an installed profile is a conflict, as the real import stops.
fn import_planned(
    store: &ProfileStore,
    file: &Path,
    choice: Option<ImportChoice>,
) -> Result<Output<Vec<ImportedProfile>>, Error> {
    let choices = match choice {
        Some(choice) => formwork_ops::read_bundle(store, file)?
            .value
            .into_iter()
            .filter(|entry| entry.status == BundleStatus::Installed)
            .map(|entry| (entry.id, choice))
            .collect(),
        None => BTreeMap::new(),
    };
    formwork_ops::plan_import(store, file, &choices)
}

/// `profile import`: an installed profile with the same id stops the import before
/// anything is written, unless a flag gives the choice for every such profile.
fn import(
    store: &ProfileStore,
    file: &Path,
    force: bool,
    keep_both: bool,
    skip_existing: bool,
) -> Result<Output<Vec<ImportedProfile>>, Error> {
    let choice = import_choice(force, keep_both, skip_existing);
    let installed: Vec<String> = formwork_ops::read_bundle(store, file)?
        .value
        .into_iter()
        .filter(|entry| entry.status == BundleStatus::Installed)
        .map(|entry| entry.id)
        .collect();
    let Some(choice) = choice else {
        if installed.is_empty() {
            return formwork_ops::import_profiles(store, file, &BTreeMap::new());
        }
        return Err(Error::Usage(message::usage_import_installed(
            installed.join(", "),
        )));
    };
    // New profiles of the bundle are always imported: the flag only decides for the
    // installed ones.
    let choices = installed.into_iter().map(|id| (id, choice)).collect();
    formwork_ops::import_profiles(store, file, &choices)
}

/// One line of `profile import --dry-run`: id, outcome, the id it would be installed as
/// (`-` when it is not imported) and `custom-theme` when its theme has custom files.
fn planned_row(planned: &ImportedProfile) -> String {
    format!(
        "{}\t{}\t{}\t{}\n",
        planned.id,
        snake_case(&planned.outcome),
        planned.installed_as.as_deref().unwrap_or("-"),
        if planned.custom_theme {
            "custom-theme"
        } else {
            "-"
        }
    )
}
