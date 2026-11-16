//! Template inspection, profile files (list, new, save, import, export, remove) and the
//! profile folder (SPEC §6.1, §10, §12).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use formwork_core::family::{Mapping, Variant, built_in_default, primary_subtag, template_lang};
use formwork_core::home::{Config, default_profiles_dir, profiles_dir, write_atomic};
use formwork_core::profile::{DEFAULT_PROFILE_ID, DEFAULT_PROFILE_NAME, ProfileStore, package_id};
use formwork_core::{Error, FamilyPackage, Output, Profile, ProfileFamily, message};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::files::{ensure_absent, read, read_text, write};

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
/// by id, with the PRF-01 warnings of [`ProfileStore::list`].
pub fn list_profiles(
    store: &ProfileStore,
    filter: &ProfileFilter,
) -> Result<Output<Vec<ProfileFamily>>, Error> {
    let mut listed = store.list()?;
    listed.value.retain(|family| filter.matches(family));
    Ok(listed)
}

/// Detects the fields, version table and body start of a template (`formwork inspect`).
///
/// The proposed profile has an empty `id`, `name` and `template`.
pub fn inspect_template(path: &Path) -> Result<Output<Profile>, Error> {
    formwork_docx::inspect(&read(path)?)
}

/// The language of a template file, as a new variant made from it gets it: its default
/// proofing language reduced to its primary subtag (`fr-FR` → `fr`), else `und` (SPEC §6.1).
pub fn template_language(path: &Path) -> Result<String, Error> {
    Ok(template_lang(&read(path)?))
}

/// Creates a profile family from a template: inspects it, names the proposal and installs
/// it as the only variant, in the language of `info` or of the template.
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
    } = formwork_docx::inspect(&bytes)?;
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
/// styles gets them, with a TPL-15 warning, as in [`new_profile`]. Returns the saved
/// family and the warnings.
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

/// Installs a copy of the built-in `default` profile (its template and fields) under a new
/// `id` and `name`. An installed profile with the same id fails with
/// [`Error::ProfileExists`] unless `force` is set. Returns the saved family.
pub fn new_blank_profile(
    store: &ProfileStore,
    id: &str,
    name: &str,
    force: bool,
) -> Result<ProfileFamily, Error> {
    ensure_new(store, id, force)?;
    let mut package = built_in_default()?;
    package.family.id = id.to_string();
    package.family.name = name.to_string();
    store.save(&package)
}

/// Installs a new profile started from the built-in `default` and edited before its first
/// save (D14): `family` as given, each of its variants with the built-in template whatever
/// its language. Nothing is written when a field is wrong; an installed profile with the
/// same id fails with [`Error::ProfileExists`] unless `force` is set. Returns the saved
/// family.
pub fn save_blank_profile(
    store: &ProfileStore,
    mut family: ProfileFamily,
    force: bool,
) -> Result<ProfileFamily, Error> {
    ensure_new(store, &family.id, force)?;
    let mut package = built_in_default()?;
    let template = package.family.default_profile()?.template;
    for variant in family.variants.values_mut() {
        variant.template.clone_from(&template);
    }
    for key in family.variants.keys() {
        if let Some(profile) = family.profile(key) {
            check_fields(&profile)?;
        }
    }
    package.family = family;
    store.save(&package)
}

/// Saves an edited variant of an installed profile: `lang`, else the default variant. The
/// profile must keep its id; an unknown id fails with [`Error::ProfileNotFound`], a
/// missing variant with [`Error::Profile`]. The family takes the profile's name and output
/// name pattern; its other variants stay, and the variant keeps its template (a new one
/// goes through [`crate::replace_template`]). The built-in `default` is installed by its
/// first edit. Returns the saved variant, with the PRF-05 warnings of previews the save
/// leaves out because they cannot be read.
pub fn update_profile(
    store: &ProfileStore,
    profile: Profile,
    lang: Option<&str>,
) -> Result<Output<Profile>, Error> {
    let mut package = store.load(&profile.id)?;
    let key = variant_key(&package.family, lang)?;
    let saved = set_variant(&mut package, &key, profile)?;
    store.save(&package)?;
    Ok(Output {
        value: saved,
        warnings: package.warnings,
    })
}

/// Reads an edited `profile.yaml` for [`save_mapping`]: a whole family, or the settings
/// of one variant ([`Mapping::from_yaml`]).
pub fn read_mapping(path: &Path) -> Result<Mapping, Error> {
    Mapping::from_yaml(&read_text(path)?)
}

/// Saves an edited `profile.yaml` over the installed profile `id`, keeping its templates
/// (`formwork profile save`, MCP `save_profile`). The settings of one variant go to the
/// variant `lang`, else the default one, and change only that variant: the family keeps
/// its id, name and other data. A whole family gives the installed one its family data and
/// the variants it holds: its id stays `id`, and each of its variants must be installed,
/// since it keeps that variant's template. A variant the file leaves out stays as
/// installed; only [`crate::remove_variant`] removes one. Returns the saved family, with
/// the PRF-05 warnings of previews that cannot be read.
pub fn save_mapping(
    store: &ProfileStore,
    id: &str,
    mapping: Mapping,
    lang: Option<&str>,
) -> Result<Output<ProfileFamily>, Error> {
    let mut package = store.load(id)?;
    let (mut family, edited) = match mapping {
        Mapping::Variant(variant) => {
            let key = variant_key(&package.family, lang)?;
            (package.family.clone(), IndexMap::from([(key, variant)]))
        }
        Mapping::Family(family) => {
            let edited = family.variants.clone();
            let family = ProfileFamily {
                id: id.to_owned(),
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
        *variant = Variant {
            template: variant.template.clone(),
            ..edited
        };
        if let Some(profile) = family.profile(&key) {
            check_fields(&profile)?;
        }
    }
    package.family = family;
    Ok(Output {
        value: store.save(&package)?,
        warnings: package.warnings,
    })
}

/// Installs a `.formwork-profile` file, format 1 (Formwork 2.0.0) or 2, and returns its
/// family; it is stored in format 2 and keeps its `modified`. An installed profile with
/// the same id fails with [`Error::ProfileExists`] unless `force` is set. Previews that
/// cannot be read are left out, each with a PRF-05 warning.
pub fn import_profile(
    store: &ProfileStore,
    file: &Path,
    force: bool,
) -> Result<Output<ProfileFamily>, Error> {
    let package = FamilyPackage::from_bytes(&read(file)?)?;
    ensure_new(store, &package.family.id, force)?;
    store.install(&package)?;
    Ok(Output {
        value: package.family,
        warnings: package.warnings,
    })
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
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let variant = package.resolve(Some(&key))?.value;
    ensure_absent(out, force)?;
    write(out, &variant.template)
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

/// The variant `key` of `package`, merged with the family data, and its template bytes.
pub(crate) fn variant_template(
    package: &FamilyPackage,
    key: &str,
) -> Result<(Profile, Vec<u8>), Error> {
    let family = &package.family;
    let profile = family
        .profile(key)
        .ok_or_else(|| Error::Profile(format!("profile {} has no {key} variant", family.id)))?;
    let template = package
        .templates
        .get(&profile.template)
        .cloned()
        .ok_or_else(|| Error::Profile(format!("package has no {}", profile.template)))?;
    Ok((profile, template))
}

/// Stores an edited variant `key` of `package`, which keeps its template. Returns the
/// stored variant.
fn set_variant(package: &mut FamilyPackage, key: &str, profile: Profile) -> Result<Profile, Error> {
    check_fields(&profile)?;
    let (current, _) = variant_template(package, key)?;
    let profile = Profile {
        template: current.template,
        ..profile
    };
    package.family.set_profile(key, profile.clone());
    Ok(profile)
}

/// Fails with [`Error::ProfileExists`] when a profile `id` is installed, unless `force` is
/// set. The built-in `default` is not installed, so it can always be overridden.
fn ensure_new(store: &ProfileStore, id: &str, force: bool) -> Result<(), Error> {
    if !force && store.is_installed(id)? {
        return Err(Error::ProfileExists(id.to_string()));
    }
    Ok(())
}

/// Fails with [`Error::Profile`] on a field without a key, or without a target unless it is
/// disabled (SPEC §6.1).
fn check_fields(profile: &Profile) -> Result<(), Error> {
    for (key, field) in &profile.fields {
        if key.trim().is_empty() {
            return Err(Error::Profile("a field has an empty key".into()));
        }
        if field.target.is_none() && !field.disabled {
            return Err(Error::Profile(format!("field {key:?} has no target")));
        }
    }
    Ok(())
}

/// Saves `profile` with the template bytes as a new family of one variant, after adding
/// the styles a template without any lacks (TPL-15).
fn install_new(
    store: &ProfileStore,
    source: &Path,
    template: Vec<u8>,
    profile: Profile,
    info: &FamilyInfo,
) -> Result<Output<ProfileFamily>, Error> {
    // The language comes from the template as the user made it, before styles are added.
    let lang = match info.lang.as_deref().filter(|lang| !lang.trim().is_empty()) {
        Some(lang) => primary_subtag(lang),
        None => template_lang(&template),
    };
    let Output {
        value: template,
        warnings,
    } = formwork_docx::add_missing_styles(&template, &profile)?;
    let profile = Profile {
        template: template_path(&lang, source),
        ..profile
    };
    let mut package = FamilyPackage::single(profile, lang, template);
    package.family.organization = non_blank(&info.organization);
    package.family.kind = non_blank(&info.kind);
    Ok(Output {
        value: store.save(&package)?,
        warnings,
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
fn non_blank(text: &Option<String>) -> Option<String> {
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
