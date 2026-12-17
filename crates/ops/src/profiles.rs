//! Template inspection, profile files (list, new, save, import, export, remove) and the
//! profile folder (SPEC §6.1, §10, §12).

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use formwork_core::family::{
    Mapping, VariantSettings, built_in_default, merge_unknown_keys, primary_subtag, template_lang,
};
use formwork_core::home::{Config, default_profiles_dir, profiles_dir, write_atomic};
use formwork_core::profile::{DEFAULT_PROFILE_ID, DEFAULT_PROFILE_NAME, ProfileStore, package_id};
use formwork_core::theme::Part;
use formwork_core::{Error, FamilyPackage, Output, Profile, ProfileFamily, Warning, message};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::bundles::ImportChoice;
use crate::files::{ensure_absent, read, read_text, write};
use crate::marking::{
    is_marked_variant, mark_variant, numbered_mark, remark_variant, set_original,
};
use crate::template_check::{follow_replaces, pending_hashes};
use crate::templates::template_warnings;
use crate::themes::{ThemeEdit, apply_theme};

/// The family data of a new profile that its mapping does not hold (D4, D5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FamilyInfo {
    /// Organization the profile belongs to; blank means none.
    pub organization: Option<String>,
    /// Kind of document; blank means none.
    pub kind: Option<String>,
    /// Language of the variant, e.g. `fr` or `fr-FR`; detected from the template when
    /// `None` (its default proofing language, else `und`).
    pub lang: Option<String>,
}

/// Which profiles [`list_profiles`] keeps; an unset criterion keeps every profile.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileFilter {
    /// Same organization, ignoring case.
    pub organization: Option<String>,
    /// Same kind, ignoring case.
    pub kind: Option<String>,
    /// Has a variant for this language, compared by primary subtag.
    pub lang: Option<String>,
    /// Holds this part: Word templates, or a theme (V4-D12).
    pub part: Option<Part>,
}

/// What [`set_profiles_dir`] does with the profiles of the current folder (D12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderMode {
    /// Use the new folder as it is; the current profiles stay where they are.
    #[default]
    UseAsIs,
    /// Copy the current profiles into the new folder.
    Copy,
    /// Copy the current profiles, check each copy, then delete the originals.
    Move,
}

/// What [`set_profiles_dir`] does with a profile id that both folders hold.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnConflict {
    /// Change nothing and report the ids, for the caller to decide.
    #[default]
    Ask,
    /// The current profile replaces the one in the new folder.
    Replace,
    /// The new folder keeps its profile; the current one is not copied, nor deleted.
    Keep,
}

/// The outcome of [`set_profiles_dir`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum FolderChange {
    /// The profile folder is now `dir`; `copied` lists the ids copied or moved there.
    Changed {
        /// The folder in use.
        dir: PathBuf,
        /// Ids of the profiles copied or moved, in file name order.
        copied: Vec<String>,
    },
    /// Both folders hold these profile ids: nothing was changed.
    Conflicts {
        /// The ids, in file name order.
        ids: Vec<String>,
    },
}

/// The installed profile families and the built-in `default` that `filter` keeps, sorted
/// by id, with the warnings of [`ProfileStore::list`] (PRF-01, PRF-05, PRF-06, PRF-07).
pub fn list_profiles(
    store: &ProfileStore,
    filter: &ProfileFilter,
) -> Result<Output<Vec<ProfileFamily>>, Error> {
    let mut listed = store.list()?;
    listed.value.retain(|family| filter.matches(family));
    Ok(listed)
}

/// Detects the fields, version table and body start of a template (`formwork inspect`),
/// with one field per standard document property, as a new profile gets them
/// ([`formwork_docx::add_property_fields`]).
///
/// The proposed profile has an empty `id`, `name` and `template`.
pub fn inspect_template(path: &Path) -> Result<Output<Profile>, Error> {
    proposal(&read(path)?)
}

/// What a new profile made from `template` starts with: what [`formwork_docx::inspect`]
/// finds, and a field per standard document property, the template's values as defaults.
pub(crate) fn proposal(template: &[u8]) -> Result<Output<Profile>, Error> {
    let mut inspected = formwork_docx::inspect(template)?;
    formwork_docx::add_property_fields(&mut inspected.value, template)?;
    Ok(inspected)
}

/// The language of a template file, as a new variant made from it gets it: its default
/// proofing language reduced to its primary subtag (`fr-FR` → `fr`), else `und` (SPEC §6.1).
pub fn template_language(path: &Path) -> Result<String, Error> {
    Ok(template_lang(&read(path)?))
}

/// Creates a profile family from a template: inspects it, names the proposal (with a field
/// per standard document property, [`inspect_template`]) and installs it as the only
/// variant, in the language of `info` or of the template. The file is kept as
/// the variant's original and the profile works with a marked copy (TPL-28).
///
/// An installed profile with the same id fails with [`Error::ProfileExists`] unless
/// `force` is set. Returns the saved family and the inspection warnings.
pub fn new_profile(
    store: &ProfileStore,
    template: &Path,
    id: &str,
    name: &str,
    info: &FamilyInfo,
    force: bool,
) -> Result<Output<ProfileFamily>, Error> {
    ensure_new(store, id, force)?;
    let bytes = read(template)?;
    let Output {
        value: proposal,
        mut warnings,
    } = proposal(&bytes)?;
    let profile = Profile {
        id: id.to_string(),
        name: name.to_string(),
        ..proposal
    };
    let installed = install_new(store, template, bytes, profile, info)?;
    warnings.extend(installed.warnings);
    Ok(Output {
        value: installed.value,
        warnings,
    })
}

/// Installs `profile` with the template file at `template` as a family of one variant,
/// e.g. a mapping edited after [`inspect_template`] or a format 1 mapping from MCP. The
/// variant language is `info.lang`, else the template's. An installed profile with the
/// same id fails with [`Error::ProfileExists`] unless `force` is set. A template without
/// styles gets them, with a TPL-15 warning, as in [`new_profile`], and the profile a field
/// per standard document property that no field targets yet
/// ([`formwork_docx::add_property_fields`]). Returns the saved family and the warnings.
pub fn save_profile(
    store: &ProfileStore,
    template: &Path,
    profile: Profile,
    info: &FamilyInfo,
    force: bool,
) -> Result<Output<ProfileFamily>, Error> {
    ensure_new(store, &profile.id, force)?;
    check_fields(&profile)?;
    install_new(store, template, read(template)?, profile, info)
}

/// Installs a new profile started from the built-in `default` and edited before its first
/// save (D14): `family` as given, each of its variants with the built-in template whatever
/// its language and a field per standard document property that no field targets yet
/// ([`formwork_docx::add_property_fields`]), and no previews (it renders its own). Nothing is written when a field is
/// wrong; an installed profile with the same id fails with [`Error::ProfileExists`] unless
/// `force` is set. Returns the saved family.
pub fn save_blank_profile(
    store: &ProfileStore,
    mut family: ProfileFamily,
    force: bool,
) -> Result<ProfileFamily, Error> {
    ensure_new(store, &family.id, force)?;
    let mut package = built_in_default()?;
    let template = package.family.default_profile()?.template;
    let bytes = (template.as_ref())
        .and_then(|path| package.templates.get(path))
        .cloned()
        .ok_or_else(|| Error::Profile("the built-in profile has no template".into()))?;
    for variant in family.variants.values_mut() {
        variant.template.clone_from(&template);
    }
    let keys: Vec<String> = family.variants.keys().cloned().collect();
    for key in keys {
        if let Some(mut profile) = family.profile(&key) {
            check_fields(&profile)?;
            formwork_docx::add_property_fields(&mut profile, &bytes)?;
            family.set_profile(&key, profile);
        }
    }
    package.family = family;
    // The built-in previews show the built-in fields: the new profile renders its own.
    package.previews.clear();
    store.save(&package)
}

/// Reads an edited `profile.yaml` for [`save_mapping`]: a whole family, or the settings
/// of one variant ([`Mapping::from_yaml`]).
pub fn read_mapping(path: &Path) -> Result<Mapping, Error> {
    Mapping::from_yaml(&read_text(path)?)
}

/// Saves an edited `profile.yaml` over the installed profile `id`, keeping its templates
/// (`formwork profile save`, MCP `save_profile`). The settings of one variant go to the
/// variant `lang`, else the default one, and change only that variant: the family keeps
/// its id, name and other data, and the variant keeps the parts the settings leave out. A
/// whole family gives the installed one its family data and
/// the variants it holds: its id stays `id`, and each of its variants must be installed,
/// since it keeps that variant's template. A variant the file leaves out stays as
/// installed; only [`crate::remove_variant`] removes one. Keys this Formwork does not know
/// (PRF-06), the family's theme and each variant's theme override stay as installed,
/// unless the file gives a new value for one. Returns the saved family, with the PRF-05
/// warnings of previews that cannot be read and SMP-04 for the theme settings this
/// Formwork does not know.
pub fn save_mapping(
    store: &ProfileStore,
    id: &str,
    mapping: Mapping,
    lang: Option<&str>,
) -> Result<Output<ProfileFamily>, Error> {
    edit_profile(store, id, Some(mapping), lang, None)
}

/// Edits the installed profile `id` in one save: `mapping` as [`save_mapping`] saves it
/// (the marks of a marked variant whose fields changed follow them, TPL-29),
/// then `theme` as [`crate::set_theme`] or [`crate::remove_theme`] applies it (MCP
/// `save_profile` with both). Everything is checked before the save, so a failure leaves
/// the profile as it was. Returns the saved family, with the PRF-05 warnings of previews
/// that cannot be read and SMP-04 for the theme settings this Formwork does not know.
pub fn edit_profile(
    store: &ProfileStore,
    id: &str,
    mapping: Option<Mapping>,
    lang: Option<&str>,
    theme: Option<ThemeEdit>,
) -> Result<Output<ProfileFamily>, Error> {
    let mut package = store.load(id)?;
    let waiting = pending_hashes(store, &package)?;
    if let Some(mapping) = mapping {
        let before = package.family.variants.clone();
        apply_mapping(&mut package, id, mapping, lang)?;
        remark_changed(&mut package, &before)?;
    }
    if let Some(theme) = theme {
        apply_theme(&mut package, theme)?;
    }
    let after = pending_hashes(store, &package)?;
    let saved = saved_with_theme_warnings(store, package)?;
    follow_replaces(store, id, &waiting, &after)?;
    Ok(saved)
}

/// Brings the marks of each variant of `package` whose fields differ from those of
/// `before` in step with its fields, in the same save (TPL-29).
fn remark_changed(
    package: &mut FamilyPackage,
    before: &IndexMap<String, formwork_core::family::Variant>,
) -> Result<(), Error> {
    let keys: Vec<String> = (package.family.variants.iter())
        .filter(|(key, variant)| {
            before
                .get(*key)
                .is_none_or(|old| old.fields != variant.fields)
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in keys {
        let remarked = remark_variant(package, &key)?;
        package.warnings.extend(remarked.warnings);
    }
    Ok(())
}

/// Saves `package` and returns the family with the warnings of its load, the SMP-04 and
/// SMP-16 ones replaced by those of the theme as saved.
pub(crate) fn saved_with_theme_warnings(
    store: &ProfileStore,
    package: FamilyPackage,
) -> Result<Output<ProfileFamily>, Error> {
    let mut warnings: Vec<Warning> = package
        .warnings
        .iter()
        .filter(|warning| !["SMP-04", "SMP-16"].contains(&warning.id))
        .cloned()
        .collect();
    warnings.extend(package.family.theme_warnings());
    warnings.extend(package.missing_theme_files());
    let saved = save_with_flush_warning(store, &package)?;
    warnings.extend(saved.warnings);
    Ok(Output {
        value: saved.value,
        warnings,
    })
}

/// Saves `package` as [`ProfileStore::save`] does and returns the saved family, with an
/// ENC-06 warning when the file system could not confirm a full flush.
pub(crate) fn save_with_flush_warning(
    store: &ProfileStore,
    package: &FamilyPackage,
) -> Result<Output<ProfileFamily>, Error> {
    let (family, weakened) = store.save_flushed(package)?;
    Ok(Output {
        value: family,
        warnings: flush_warning(weakened).into_iter().collect(),
    })
}

/// The ENC-06 warning for a profile file whose flush was weakened, if any.
pub(crate) fn flush_warning(weakened: Option<PathBuf>) -> Option<Warning> {
    weakened.map(|path| Warning::new(message::enc_06_flush_weakened(path.display())))
}

/// Applies an edited `profile.yaml` to `package`, the installed profile `id`, as
/// [`save_mapping`] says.
fn apply_mapping(
    package: &mut FamilyPackage,
    id: &str,
    mapping: Mapping,
    lang: Option<&str>,
) -> Result<(), Error> {
    let (mut family, edited) = match mapping {
        Mapping::Variant(variant) => {
            let key = variant_key(&package.family, lang)?;
            (package.family.clone(), IndexMap::from([(key, variant)]))
        }
        Mapping::Family(family) => {
            let edited: IndexMap<_, VariantSettings> = family
                .variants
                .iter()
                .map(|(key, variant)| (key.clone(), variant.clone().into()))
                .collect();
            let family = ProfileFamily {
                id: id.to_owned(),
                // A family that leaves its theme out keeps the installed one, as a front end
                // that does not know themes sends it; `profile theme remove` removes it. An
                // edited theme keeps the installed keys this Formwork does not know.
                theme: match family.theme {
                    Some(edited) => Some(edited.over(package.family.theme.as_ref())),
                    None => package.family.theme.clone(),
                },
                unknown: merge_unknown_keys(package.family.unknown.clone(), family.unknown),
                variants: package.family.variants.clone(),
                ..family
            };
            (family, edited)
        }
    };
    for (key, edited) in edited {
        let variant = family.variants.get_mut(&key).ok_or_else(|| {
            Error::Profile(format!(
                "profile {id} has no {key} variant; add it with `formwork profile variant add`"
            ))
        })?;
        let was_marked = is_marked_variant(variant);
        *variant = edited.apply(variant);
        if let Some(field) = numbered_mark(&variant.fields).filter(|_| !was_marked) {
            return Err(Error::Profile(format!(
                "field {field:?} targets one control of a mark, but the {key} variant of profile {id} is not marked; mark it first with `formwork profile template mark`"
            )));
        }
        if let Some(profile) = family.profile(&key) {
            check_fields(&profile)?;
        }
    }
    package.family = family;
    // An existing profile is never refused for its pattern: the conversion takes it as it is.
    let malformed = (package.family.output_name.as_deref()).and_then(malformed_output_name);
    package.warnings.extend(malformed);
    Ok(())
}

/// Writes an installed profile to a `.formwork-profile` file. An existing file fails with
/// [`Error::OutputExists`] unless `force` is set. Previews that cannot be read are left
/// out, each with a PRF-05 warning.
pub fn export_profile(
    store: &ProfileStore,
    id: &str,
    out: &Path,
    force: bool,
) -> Result<Output<()>, Error> {
    let package = store.load(id)?;
    ensure_absent(out, force)?;
    write(out, &package.to_bytes()?)?;
    Ok(Output {
        value: (),
        warnings: package.warnings,
    })
}

/// Writes the template of a profile variant (`lang`, else the default one) to a file, to
/// open it in Word. An existing file fails with [`Error::OutputExists`] unless `force` is
/// set; a language the family lacks with [`Error::Profile`].
pub fn export_template(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    out: &Path,
    force: bool,
) -> Result<(), Error> {
    let family = store.load_family(id)?;
    let key = variant_key(&family, lang)?;
    let path = family.variants[&key].template.as_deref().ok_or_else(|| {
        Error::Usage(formwork_core::message::usage_no_word_template(
            &family.id, &key,
        ))
    })?;
    let template = store
        .read_entry(id, path)?
        .ok_or_else(|| Error::Profile(format!("package has no {path}")))?;
    ensure_absent(out, force)?;
    write(out, &template)
}

/// Deletes an installed profile (`formwork profile remove`). Removing `default` brings back
/// the built-in one; the built-in itself cannot be removed ([`Error::Usage`]), and an
/// unknown id fails with [`Error::ProfileNotFound`].
pub fn remove_profile(store: &ProfileStore, id: &str) -> Result<(), Error> {
    store.remove(id)
}

/// Deletes every installed profile (D13) and returns their ids, in file name order. The
/// built-in `default` stays.
pub fn remove_all_profiles(store: &ProfileStore) -> Result<Vec<String>, Error> {
    let packages = packages_in(&store.dir()?)?;
    for (id, _) in &packages {
        store.remove(id)?;
    }
    Ok(packages.into_iter().map(|(id, _)| id).collect())
}

/// New values for the four family data of an installed profile that have no settings of
/// their own ([`set_profile_info`]). `None` leaves a value as it is; an empty text clears
/// an optional one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileInfoEdit {
    /// Display name; empty falls back to the id, as the app does.
    pub name: Option<String>,
    /// Organization; empty clears it.
    pub organization: Option<String>,
    /// Kind of document; empty clears it.
    pub kind: Option<String>,
    /// Output file name pattern, e.g. `{title}-V{version}`; empty clears it.
    pub output_name: Option<String>,
}

/// Sets the name, organization, kind and output file name pattern of the installed profile
/// `id` (`formwork profile set`, MCP `set_profile`); the rest of the profile is written back
/// unchanged. Blank texts are trimmed. A pattern with an unclosed or empty `{}` key fails
/// with [`Error::Profile`] before anything is saved (PRF-02 would warn at every
/// conversion). Returns the saved family, with the PRF-05 warnings of previews that cannot
/// be read.
pub fn set_profile_info(
    store: &ProfileStore,
    id: &str,
    edit: &ProfileInfoEdit,
) -> Result<Output<ProfileFamily>, Error> {
    let output_name = edit.output_name.as_deref().map(str::trim);
    if let Some(warning) = output_name.and_then(malformed_output_name) {
        return Err(Error::Profile(format!(
            "{}: {}",
            warning.id, warning.message
        )));
    }
    let mut package = store.load(id)?;
    let family = &mut package.family;
    if let Some(name) = edit.name.as_deref().map(str::trim) {
        family.name = match name.is_empty() {
            true => profile_name(&family.id, None, &family.id),
            false => name.to_owned(),
        };
    }
    if edit.organization.is_some() {
        family.organization = non_blank(&edit.organization);
    }
    if edit.kind.is_some() {
        family.kind = non_blank(&edit.kind);
    }
    if let Some(pattern) = output_name {
        family.output_name = (!pattern.is_empty()).then(|| pattern.to_owned());
    }
    let saved = save_with_flush_warning(store, &package)?;
    Ok(Output {
        value: saved.value,
        warnings: [package.warnings, saved.warnings].concat(),
    })
}

/// The PRF-02 warning for a pattern with a `{` without its `}` or a `{}` with no key, which
/// a conversion takes literally; `None` for a sound one.
fn malformed_output_name(pattern: &str) -> Option<Warning> {
    let mut rest = pattern;
    while let Some((_, after)) = rest.split_once('{') {
        match after.split_once('}') {
            Some((key, tail)) if !key.trim().is_empty() => rest = tail,
            _ => {
                let text = message::prf_02_malformed_pattern(format!("{pattern:?}"));
                return Some(Warning::new(text));
            }
        }
    }
    None
}

/// The display name of a new profile: the given one, else `Default` for the built-in id
/// (a replacement keeps the name), else `stem`, the template file name without its extension.
pub fn profile_name(id: &str, name: Option<String>, stem: &str) -> String {
    name.unwrap_or_else(|| {
        if id == DEFAULT_PROFILE_ID {
            DEFAULT_PROFILE_NAME.to_owned()
        } else {
            stem.to_owned()
        }
    })
}

/// Changes the profile folder of the Formwork folder `home` to `dir`, or back to the
/// default `profiles/` when `None`, and records it in `config.json` (D12).
///
/// The new folder is created when missing; one that cannot be created or written fails
/// with an [`Error::Usage`] naming it, before anything changes. With [`FolderMode::Copy`] or
/// [`FolderMode::Move`], the profile files of the current folder go there first; a
/// moved file is deleted only after every copy was read back and found identical. When
/// both folders hold a profile id and `on_conflict` is [`OnConflict::Ask`], nothing is
/// changed and the ids are returned.
pub fn set_profiles_dir(
    home: &Path,
    dir: Option<&Path>,
    mode: FolderMode,
    on_conflict: OnConflict,
) -> Result<FolderChange, Error> {
    let target = match dir {
        Some(dir) => std::path::absolute(dir)?,
        None => default_profiles_dir(home),
    };
    let mut config = Config::load(home)?;
    ensure_writable(&target)?;
    let mut copied = Vec::new();
    // Originals to delete once the new folder is recorded (move).
    let mut moved = Vec::new();
    let source = match mode {
        FolderMode::UseAsIs => None,
        FolderMode::Copy | FolderMode::Move => Some(profiles_dir(home)?),
    };
    match source {
        Some(source) if !same_file::is_same_file(&source, &target).unwrap_or(false) => {
            let packages = packages_in(&source)?;
            let conflicts: Vec<String> = packages
                .iter()
                .filter(|(_, file)| target.join(file).exists())
                .map(|(id, _)| id.clone())
                .collect();
            if !conflicts.is_empty() && on_conflict == OnConflict::Ask {
                return Ok(FolderChange::Conflicts { ids: conflicts });
            }
            for (id, file) in &packages {
                if on_conflict == OnConflict::Keep && conflicts.contains(id) {
                    continue;
                }
                copy_checked(&source.join(file), &target.join(file))?;
                copied.push(id.clone());
                if mode == FolderMode::Move {
                    moved.push(source.join(file));
                }
            }
        }
        _ => {}
    }
    config.profiles_dir = (target != default_profiles_dir(home)).then(|| target.clone());
    config.save(home)?;
    // After the switch, a failed delete only leaves a duplicate in the old folder.
    for original in moved {
        fs::remove_file(original)?;
    }
    Ok(FolderChange::Changed {
        dir: target,
        copied,
    })
}

/// [`set_profiles_dir`] with a choice per profile id that both folders hold (the app's
/// folder change, CLI `profile dir`, MCP `profile_folder`). Until `choices` gives every such
/// id [`OnConflict::Replace`] (the current profile replaces the other one) or
/// [`OnConflict::Keep`] (the new folder keeps its own), nothing changes and the ids are
/// returned as [`FolderChange::Conflicts`]. `set_profiles_dir` takes one choice for every
/// id, so when the choices differ, the new folder keeps its own profiles first, then the
/// profiles to replace go over through a bundle; an id without an entry in `choices` takes
/// `default` (the app and `Ask` leave it to the caller). Returns the warnings of that bundle.
pub fn change_profiles_dir(
    home: &Path,
    store: &ProfileStore,
    dir: Option<&Path>,
    mode: FolderMode,
    choices: &BTreeMap<String, OnConflict>,
    default: OnConflict,
) -> Result<Output<FolderChange>, Error> {
    let plain = |value| Output {
        value,
        warnings: Vec::new(),
    };
    let current = store.dir();
    let ids = match set_profiles_dir(home, dir, mode, OnConflict::Ask)? {
        FolderChange::Conflicts { ids } => ids,
        changed => return Ok(plain(changed)),
    };
    let choice = |id: &String| choices.get(id).copied().unwrap_or(default);
    if ids.iter().any(|id| choice(id) == OnConflict::Ask) {
        return Ok(plain(FolderChange::Conflicts { ids }));
    }
    let replaced: Vec<String> = ids
        .iter()
        .filter(|id| choice(id) == OnConflict::Replace)
        .cloned()
        .collect();
    if replaced.is_empty() || replaced.len() == ids.len() {
        let all = choice(&ids[0]);
        return set_profiles_dir(home, dir, mode, all).map(plain);
    }
    let current = ProfileStore::new(current?);
    let mut change = set_profiles_dir(home, dir, mode, OnConflict::Keep)?;
    let warnings = replace_profiles(&current, store, &replaced, mode)?;
    if let FolderChange::Changed { copied, .. } = &mut change {
        copied.extend(replaced);
        copied.sort();
    }
    Ok(Output {
        value: change,
        warnings,
    })
}

/// Copies the profiles `ids` of `from` over those of `to` through a temporary bundle, and
/// with [`FolderMode::Move`] deletes them from `from`. Returns the warnings of the bundle.
fn replace_profiles(
    from: &ProfileStore,
    to: &ProfileStore,
    ids: &[String],
    mode: FolderMode,
) -> Result<Vec<Warning>, Error> {
    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    let bundle = work.path().join("profiles.formwork-profiles");
    let mut warnings = crate::bundles::export_profiles(from, Some(ids), &bundle, false)?.warnings;
    let replace = ids
        .iter()
        .map(|id| (id.clone(), ImportChoice::Replace))
        .collect();
    warnings.extend(crate::bundles::import_profiles(to, &bundle, &replace)?.warnings);
    if mode == FolderMode::Move {
        for id in ids {
            from.remove(id)?;
        }
    }
    Ok(warnings)
}

/// Creates the profile folder `dir` when missing and checks that a file can be written
/// there; either failure is an [`Error::Usage`] that names the folder.
fn ensure_writable(dir: &Path) -> Result<(), Error> {
    let unusable =
        |e: std::io::Error| Error::Usage(message::usage_profiles_dir_unusable(dir.display(), e));
    fs::create_dir_all(dir).map_err(unusable)?;
    // A plain file probe: its error is the OS message alone, without the probe's path.
    let probe = dir.join(format!(".formwork-write-probe-{}", std::process::id()));
    fs::File::create_new(&probe).map_err(unusable)?;
    fs::remove_file(&probe).map_err(unusable)?;
    Ok(())
}

impl ProfileFilter {
    /// Whether `family` meets every criterion that is set.
    fn matches(&self, family: &ProfileFamily) -> bool {
        let same = |wanted: &Option<String>, value: &Option<String>| {
            wanted.as_ref().is_none_or(|wanted| {
                value
                    .as_ref()
                    .is_some_and(|value| value.trim().eq_ignore_ascii_case(wanted.trim()))
            })
        };
        same(&self.organization, &family.organization)
            && same(&self.kind, &family.kind)
            && self
                .lang
                .as_ref()
                .is_none_or(|lang| family.variant_for(lang).is_some())
            && self.part.is_none_or(|part| family.parts().has(part))
    }
}

/// The key of the variant of `family` for the language tag `lang`, else of its default
/// variant. A language the family lacks fails with [`Error::Profile`].
pub(crate) fn variant_key(family: &ProfileFamily, lang: Option<&str>) -> Result<String, Error> {
    match lang {
        None => Ok(family.default_lang.clone()),
        Some(lang) => family
            .variant_for(lang)
            .map(str::to_owned)
            .ok_or_else(|| Error::Profile(format!("profile {} has no {lang} variant", family.id))),
    }
}

/// The variant `key` of `package`, merged with the family data, and its Word template
/// bytes. A language without a Word template fails with [`Error::Usage`] (PRF-08).
pub(crate) fn variant_template(
    package: &FamilyPackage,
    key: &str,
) -> Result<(Profile, Vec<u8>), Error> {
    let family = &package.family;
    let profile = family
        .profile(key)
        .ok_or_else(|| Error::Profile(format!("profile {} has no {key} variant", family.id)))?;
    let path = profile
        .template
        .as_ref()
        .ok_or_else(|| Error::Usage(message::usage_no_word_template(&family.id, key)))?;
    let template = package
        .templates
        .get(path)
        .cloned()
        .ok_or_else(|| Error::Profile(format!("package has no {path}")))?;
    Ok((profile, template))
}

/// Fails with [`Error::ProfileExists`] when a profile `id` is installed, unless `force` is
/// set. The built-in `default` is not installed, so it can always be overridden. A new
/// profile takes over the id: the pending templates of the one it replaces go (TPL-23).
pub(crate) fn ensure_new(store: &ProfileStore, id: &str, force: bool) -> Result<(), Error> {
    if !force && store.is_installed(id)? {
        return Err(Error::ProfileExists(id.to_string()));
    }
    store.drop_all_pending(id)
}

/// The variant key `key` as messages name a language, as the app's chips show it: `FR`.
pub(crate) fn shown_key(key: &str) -> String {
    key.to_uppercase()
}

/// Fails with [`Error::Profile`] on a field without a key, or without a target unless it is
/// disabled or the language has no Word template, whose fields have no place (SPEC §6.1).
fn check_fields(profile: &Profile) -> Result<(), Error> {
    for (key, field) in &profile.fields {
        if key.trim().is_empty() {
            return Err(Error::Profile("a field has an empty key".into()));
        }
        if field.target.is_none() && !field.disabled && profile.template.is_some() {
            return Err(Error::Profile(format!("field {key:?} has no target")));
        }
    }
    Ok(())
}

/// Saves `profile` with the template bytes as a new family of one variant, after adding
/// the styles a template without any lacks (TPL-15) and the fields of the standard
/// document properties no field targets.
fn install_new(
    store: &ProfileStore,
    source: &Path,
    template: Vec<u8>,
    mut profile: Profile,
    info: &FamilyInfo,
) -> Result<Output<ProfileFamily>, Error> {
    // The language comes from the template as the user made it, before styles are added.
    let given = template.clone();
    formwork_docx::add_property_fields(&mut profile, &given)?;
    let lang = match info.lang.as_deref().filter(|lang| !lang.trim().is_empty()) {
        Some(lang) => primary_subtag(lang),
        None => template_lang(&template),
    };
    let Output {
        value: template,
        mut warnings,
    } = formwork_docx::add_missing_styles(&template, &profile)?;
    warnings.extend(template_warnings(&template, &profile, &lang)?);
    let profile = Profile {
        template: Some(template_path(&lang, source)),
        ..profile
    };
    let mut package = FamilyPackage::single(profile, lang.clone(), template);
    package.family.organization = non_blank(&info.organization);
    package.family.kind = non_blank(&info.kind);
    // The file as the user gave it stays as the original; the copy is marked (D2, D3).
    let path = package.family.variants[&lang].template.clone();
    set_original(&mut package, &lang, &path.expect("a template path"), given);
    let marked = mark_variant(&mut package, &lang)?;
    let warnings = [
        warnings,
        marked.warnings,
        package.size_warning().into_iter().collect(),
    ]
    .concat();
    let saved = save_with_flush_warning(store, &package)?;
    Ok(Output {
        value: saved.value,
        warnings: [warnings, saved.warnings].concat(),
    })
}

/// The path of the template of variant `lang` inside the package, `templates/<lang>.docx`,
/// or `.dotx` after the source file (WRD-10).
pub(crate) fn template_path(lang: &str, source: &Path) -> String {
    let dotx = source
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dotx"));
    format!("templates/{lang}.{}", if dotx { "dotx" } else { "docx" })
}

/// The trimmed text, `None` when blank.
pub(crate) fn non_blank(text: &Option<String>) -> Option<String> {
    text.as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// The profile packages of `dir` as (id, file name), in file name order. A missing folder
/// holds none.
fn packages_in(dir: &Path) -> Result<Vec<(String, String)>, Error> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut packages = Vec::new();
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(id) = package_id(&name) {
            packages.push((id.to_owned(), name));
        }
    }
    packages.sort();
    Ok(packages)
}

/// Copies `from` to `to`, then reads the copy back and fails unless it is identical.
fn copy_checked(from: &Path, to: &Path) -> Result<(), Error> {
    let bytes = fs::read(from)?;
    write_atomic(to, &bytes)?;
    if fs::read(to)? != bytes {
        return Err(Error::Io(std::io::Error::other(format!(
            "{}: the copy differs from {}",
            to.display(),
            from.display()
        ))));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use formwork_core::family::built_in_default;

    use super::*;

    #[test]
    fn an_output_name_needs_closed_keys_with_a_name() {
        for good in ["", "plain", "{title}-V{version}", "{a}{b}"] {
            assert!(malformed_output_name(good).is_none(), "{good}");
        }
        for bad in ["{title", "a-{}", "{ }", "{a}{"] {
            let warning = malformed_output_name(bad).expect(bad);
            assert_eq!(warning.id, "PRF-02", "{bad}");
        }
    }

    /// A profile `id` named `name`, made from the built-in one.
    fn package(id: &str, name: &str) -> FamilyPackage {
        let mut package = built_in_default().unwrap();
        package.family.id = id.into();
        package.family.name = name.into();
        package
    }

    #[test]
    fn a_folder_change_takes_a_choice_per_conflicting_id() {
        let home = tempfile::tempdir().unwrap();
        let store = ProfileStore::in_home(home.path());
        let other = tempfile::tempdir().unwrap();
        let theirs = ProfileStore::new(other.path());
        for id in ["a", "b", "c"] {
            store.install(&package(id, "current")).unwrap();
        }
        for id in ["a", "b"] {
            theirs.install(&package(id, "other")).unwrap();
        }
        let change = |choices: &[(&str, OnConflict)], default| {
            let choices = choices.iter().map(|(id, c)| (id.to_string(), *c)).collect();
            change_profiles_dir(
                home.path(),
                &store,
                Some(other.path()),
                FolderMode::Copy,
                &choices,
                default,
            )
            .unwrap()
            .value
        };
        // A missing choice changes nothing.
        let ask = change(&[("a", OnConflict::Replace)], OnConflict::Ask);
        assert_eq!(
            ask,
            FolderChange::Conflicts {
                ids: vec!["a".into(), "b".into()]
            }
        );
        assert_eq!(
            profiles_dir(home.path()).unwrap(),
            home.path().join("profiles")
        );

        let done = change(
            &[("a", OnConflict::Replace), ("b", OnConflict::Keep)],
            OnConflict::Ask,
        );
        let FolderChange::Changed { copied, .. } = done else {
            panic!("changed");
        };
        assert_eq!(copied, ["a", "c"]);
        let name = |id: &str| store.load(id).unwrap().family.name;
        assert_eq!(
            (name("a"), name("b"), name("c")),
            ("current".into(), "other".into(), "current".into())
        );
        // The old folder keeps its profiles on a copy.
        assert!(home.path().join("profiles/b.formwork-profile").is_file());
    }
}
