//! Bundles of profiles (V3 D13): a `.formwork-profiles` file is a zip of
//! `.formwork-profile` packages. Wherever a bundle is read, a single package works too.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::Path;

use formwork_core::archive::{MEGABYTE, read_limited};
use formwork_core::family::{MAX_ENTRY_BYTES, PROFILE_YAML, needs_later_formwork};
use formwork_core::profile::{ProfileStore, package_file, package_id};
use formwork_core::theme::Parts;
use formwork_core::{Error, FamilyPackage, Output, ProfileFamily, Warning, message};
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::files::{ensure_absent, read, write};
use crate::profiles::{export_profile, flush_warning};

/// File extension of a bundle of profiles.
pub const BUNDLE_EXTENSION: &str = "formwork-profiles";

/// A profile of a bundle, as [`read_bundle`] lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BundleEntry {
    /// Profile id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Organization, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// Kind of document, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The languages of its variants.
    pub languages: Vec<String>,
    /// What it can produce: from Word templates, a theme, or both.
    pub parts: Parts,
    /// Whether its theme carries custom Typst or CSS (theme API 1), which can change or
    /// hide what a document shows: import it only from someone you trust.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub custom_theme: bool,
    /// When it was last saved, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
    /// Whether a profile with this id is installed.
    pub status: BundleStatus,
    /// When the installed profile with this id was last saved, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_modified: Option<String>,
}

/// Whether a profile of a bundle is already installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BundleStatus {
    /// No installed profile has its id.
    New,
    /// An installed profile has its id.
    Installed,
}

/// What [`import_profiles`] does with a profile whose id is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportChoice {
    /// The imported profile replaces the installed one.
    Replace,
    /// Both stay: the imported one gets the id `<id>-2` (or `-3`…) and the name `<name> (2)`.
    KeepBoth,
    /// The profile is not imported.
    Skip,
}

/// What [`import_profiles`] did with one profile of a bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportedProfile {
    /// Its id in the bundle.
    pub id: String,
    /// The id it is installed under; `None` when it was not imported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_as: Option<String>,
    /// What happened to it.
    pub outcome: ImportOutcome,
    /// Whether its theme carries custom Typst or CSS, as [`BundleEntry::custom_theme`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub custom_theme: bool,
}

/// The outcome of importing one profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportOutcome {
    /// Installed; no profile had its id.
    Added,
    /// Installed over the profile with its id.
    Replaced,
    /// Installed under a new id, next to the profile with its id.
    KeptBoth,
    /// Not imported, as chosen.
    Skipped,
    /// Not imported: a profile has its id and no choice was given.
    Conflict,
}

/// Writes installed profiles to `out`: the profiles `ids`, or every installed one when
/// `None`; with none installed, that fails with [`Error::Usage`]. One profile makes a
/// `.formwork-profile` package, unless `out` ends in `.formwork-profiles`; several make a
/// bundle. An existing file fails with [`Error::OutputExists`] unless `force` is set.
/// Returns the ids written, with the PRF-01 warnings of listing the installed profiles
/// and a PRF-05 warning for each variant whose previews cannot be read and are left out.
pub fn export_profiles(
    store: &ProfileStore,
    ids: Option<&[String]>,
    out: &Path,
    force: bool,
) -> Result<Output<Vec<String>>, Error> {
    let listed_all = ids.is_none();
    let mut warnings = Vec::new();
    let ids: Vec<String> = match ids {
        Some(ids) => {
            let mut unique: Vec<String> = Vec::new();
            for id in ids {
                if !unique.contains(id) {
                    unique.push(id.clone());
                }
            }
            unique
        }
        None => {
            let listed = store.list()?;
            warnings = listed.warnings;
            // The built-in `default` is listed too, but is not a file to export.
            let files = store.list_ids()?;
            let installed: Vec<String> = (listed.value.into_iter())
                .map(|family| family.id)
                .filter(|id| files.contains(id))
                .collect();
            if installed.is_empty() {
                return Err(Error::Usage(message::usage_nothing_to_export()));
            }
            installed
        }
    };
    let bundle = out
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(BUNDLE_EXTENSION));
    match ids.as_slice() {
        [id] if !bundle => {
            let exported = export_profile(store, id, out, force)?;
            // Listing the profiles already gave these warnings.
            if !listed_all {
                warnings.extend(exported.warnings);
            }
        }
        _ => {
            let mut packages = Vec::new();
            for id in &ids {
                let package = store.load(id)?;
                packages.push((package_file(id)?, package.to_bytes()?));
                if !listed_all {
                    warnings.extend(package.warnings);
                }
            }
            ensure_absent(out, force)?;
            write(out, &zip_of(&packages)?)?;
        }
    }
    Ok(Output {
        value: ids,
        warnings,
    })
}

/// The profiles of a bundle or of a single package, each with its status in `store`. A
/// package of a bundle that needs a newer Formwork is left out of the list with a PRF-06
/// warning, and so is one larger than [`MAX_ENTRY_BYTES`] (PRF-07). An installed profile
/// that cannot be loaded, such as one that needs a newer Formwork, has no
/// `installed_modified`.
pub fn read_bundle(store: &ProfileStore, file: &Path) -> Result<Output<Vec<BundleEntry>>, Error> {
    let Output {
        value: packages,
        warnings,
    } = packages(file)?;
    let store = store.pinned()?;
    let mut entries = Vec::new();
    for package in packages {
        let family = package.family;
        let installed = store.is_installed(&family.id)?;
        let installed_modified = if installed {
            store
                .load_family(&family.id)
                .ok()
                .and_then(|installed| installed.modified)
        } else {
            None
        };
        entries.push(BundleEntry {
            languages: family.variants.keys().cloned().collect(),
            parts: family.parts(),
            custom_theme: has_custom_theme(&family),
            status: if installed {
                BundleStatus::Installed
            } else {
                BundleStatus::New
            },
            installed_modified,
            id: family.id,
            name: family.name,
            organization: family.organization,
            kind: family.kind,
            modified: family.modified,
        });
    }
    Ok(Output {
        value: entries,
        warnings,
    })
}

/// Installs the profiles of a bundle or of a single package, keeping their `modified`.
/// A profile whose id is installed follows its choice in `choices`; without one, nothing
/// is written for it ([`ImportOutcome::Conflict`]). A profile chosen as
/// [`ImportChoice::Skip`] is never imported. A package of a bundle that needs Formwork 4.1
/// is skipped with a PRF-06 warning, and the others are imported; a single such package
/// fails with [`Error::Unsupported`]. Returns what was done with each profile, in bundle
/// order, with a PRF-05 warning for each imported variant whose previews cannot be read
/// and are left out, a PRF-07 warning for each file with an unsafe path, and a PRF-12
/// warning for each enabled field without a target, which is disabled.
pub fn import_profiles(
    store: &ProfileStore,
    file: &Path,
    choices: &BTreeMap<String, ImportChoice>,
) -> Result<Output<Vec<ImportedProfile>>, Error> {
    import(store, file, choices, true)
}

/// What [`import_profiles`] would do with the same `choices`, with the same outcomes,
/// installed ids and warnings, and nothing written (`formwork profile import --dry-run`).
pub fn plan_import(
    store: &ProfileStore,
    file: &Path,
    choices: &BTreeMap<String, ImportChoice>,
) -> Result<Output<Vec<ImportedProfile>>, Error> {
    import(store, file, choices, false)
}

/// [`import_profiles`], writing the profiles only when `write_files` is set.
fn import(
    store: &ProfileStore,
    file: &Path,
    choices: &BTreeMap<String, ImportChoice>,
    write_files: bool,
) -> Result<Output<Vec<ImportedProfile>>, Error> {
    let Output {
        value: packages,
        mut warnings,
    } = packages(file)?;
    let store = &store.pinned()?;
    let bundled: Vec<String> = packages.iter().map(|p| p.family.id.clone()).collect();
    let mut imported = Vec::new();
    for mut package in packages {
        let id = package.family.id.clone();
        let installed = store.is_installed(&id)?;
        let outcome = match (installed, choices.get(&id)) {
            (_, Some(ImportChoice::Skip)) => ImportOutcome::Skipped,
            (false, _) => ImportOutcome::Added,
            (true, None) => ImportOutcome::Conflict,
            (true, Some(ImportChoice::Replace)) => ImportOutcome::Replaced,
            (true, Some(ImportChoice::KeepBoth)) => {
                let n = free_number(store, &id, &bundled)?;
                package.family.id = format!("{id}-{n}");
                package.family.name = format!("{} ({n})", package.family.name);
                ImportOutcome::KeptBoth
            }
        };
        let write = matches!(
            outcome,
            ImportOutcome::Added | ImportOutcome::Replaced | ImportOutcome::KeptBoth
        );
        if write {
            warnings.extend(disable_unplaced_fields(&mut package.family));
            if write_files {
                // The profile it replaces, or one removed by an older Formwork, leaves no
                // pending template behind (TPL-23).
                store.drop_all_pending(&package.family.id)?;
                warnings.extend(flush_warning(store.install_flushed(&package)?));
            }
            warnings.append(&mut package.warnings);
        }
        imported.push(ImportedProfile {
            id,
            custom_theme: has_custom_theme(&package.family),
            installed_as: write.then_some(package.family.id),
            outcome,
        });
    }
    Ok(Output {
        value: imported,
        warnings,
    })
}

/// Disables each enabled field without a target in a variant with a Word template, which
/// a save would refuse (PRF-12), with a warning for each.
fn disable_unplaced_fields(family: &mut ProfileFamily) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for (lang, variant) in &mut family.variants {
        if variant.template.is_none() {
            continue;
        }
        for (key, field) in &mut variant.fields {
            if field.target.is_none() && !field.disabled {
                field.disabled = true;
                let warning = message::prf_12_field_unplaced(&family.id, lang, key);
                warnings.push(Warning::new(warning));
            }
        }
    }
    warnings
}

/// Whether the theme of `family` names custom Typst or CSS.
fn has_custom_theme(family: &ProfileFamily) -> bool {
    let custom = family
        .theme
        .as_ref()
        .and_then(|theme| theme.custom.as_ref());
    custom.is_some_and(|custom| custom.typst.is_some() || custom.css.is_some())
}

/// The first number `n` from 2 such that `<id>-<n>` is neither installed nor in the bundle.
fn free_number(store: &ProfileStore, id: &str, bundled: &[String]) -> Result<u32, Error> {
    let mut n = 2;
    loop {
        let candidate = format!("{id}-{n}");
        if !bundled.contains(&candidate) && !store.is_installed(&candidate)? {
            return Ok(n);
        }
        n += 1;
    }
}

/// The packages of a bundle, in its order, or the one package of a `.formwork-profile`
/// file. A bundle that holds an id twice fails with [`Error::Profile`]. A package of a
/// bundle that needs Formwork 4.1 is left out with a PRF-06 warning, and one larger than
/// [`MAX_ENTRY_BYTES`] with a PRF-07 warning.
fn packages(file: &Path) -> Result<Output<Vec<FamilyPackage>>, Error> {
    let bytes = read(file)?;
    let not_profiles = |e: zip::result::ZipError| {
        Error::Profile(format!(
            "{}: not a profile or bundle file: {e}",
            file.display()
        ))
    };
    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).map_err(not_profiles)?;
    if archive.index_for_name(PROFILE_YAML).is_some() {
        return Ok(Output {
            value: vec![FamilyPackage::from_bytes(&bytes)?],
            warnings: Vec::new(),
        });
    }
    let mut packages: Vec<FamilyPackage> = Vec::new();
    let mut warnings = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(not_profiles)?;
        let name = entry.name().map_err(not_profiles)?.into_owned();
        let file_name = name.rsplit('/').next().unwrap_or_default();
        if package_id(file_name).is_none() {
            continue;
        }
        let size = entry.size();
        let Some(data) = read_limited(entry, size, MAX_ENTRY_BYTES)? else {
            let path = format!("{}: {name}", file.display());
            warnings.push(Warning::new(message::prf_07_package_too_large(
                path,
                MAX_ENTRY_BYTES / MEGABYTE,
            )));
            continue;
        };
        let package = match FamilyPackage::from_bytes(&data) {
            Ok(package) => package,
            Err(e) if needs_later_formwork(&e) => {
                let path = format!("{}: {name}", file.display());
                warnings.push(Warning::new(message::prf_06_newer_format(path)));
                continue;
            }
            Err(e) => return Err(Error::Profile(format!("{}: {name}: {e}", file.display()))),
        };
        if packages.iter().any(|p| p.family.id == package.family.id) {
            return Err(Error::Profile(format!(
                "{}: holds profile {} twice",
                file.display(),
                package.family.id
            )));
        }
        packages.push(package);
    }
    Ok(Output {
        value: packages,
        warnings,
    })
}

/// A zip of named entries, stored as they are: packages are zips already.
fn zip_of(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Error> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut add = |name: &str, data: &[u8]| -> Result<(), Box<dyn std::error::Error>> {
        writer.start_file(name, options)?;
        writer.write_all(data)?;
        Ok(())
    };
    entries
        .iter()
        .try_for_each(|(name, data)| add(name, data))
        .map_err(|e| Error::Profile(format!("cannot write bundle: {e}")))?;
    let cursor = writer
        .finish()
        .map_err(|e| Error::Profile(format!("cannot write bundle: {e}")))?;
    Ok(cursor.into_inner())
}
