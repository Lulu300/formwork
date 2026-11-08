//! Template inspection and profile files: new, save, import, export (SPEC §6.1, §10).

use std::path::{Path, PathBuf};

use formwork_core::profile::{
    DEFAULT_PROFILE_ID, DEFAULT_PROFILE_NAME, ProfileStore, built_in_default,
};
use formwork_core::{Error, Output, Profile, ProfilePackage};

use crate::files::{ensure_absent, read, write};

/// Detects the fields, version table and body start of a template (`formwork inspect`).
///
/// The proposed profile has an empty `id`, `name` and `template`.
pub fn inspect_template(path: &Path) -> Result<Output<Profile>, Error> {
    formwork_docx::inspect(&read(path)?)
}

/// Creates a profile from a template: inspects it, names the proposal and installs it.
///
/// An installed profile with the same id fails with [`Error::ProfileExists`] unless
/// `force` is set. Returns the saved profile and the inspection warnings.
pub fn new_profile(
    store: &ProfileStore,
    template: &Path,
    id: &str,
    name: &str,
    force: bool,
) -> Result<Output<Profile>, Error> {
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
    let Output {
        value: profile,
        warnings: styles,
    } = install_with_styles(store, template, bytes, profile)?;
    warnings.extend(styles);
    Ok(Output {
        value: profile,
        warnings,
    })
}

/// Installs `profile` with the template file at `template`, e.g. a mapping edited after
/// [`inspect_template`]. An installed profile with the same id fails with
/// [`Error::ProfileExists`] unless `force` is set. A template without styles gets them, with
/// a TPL-15 warning, as in [`new_profile`]. Returns the saved profile, whose `template` names
/// the copy inside the package, and the warnings.
pub fn save_profile(
    store: &ProfileStore,
    template: &Path,
    profile: Profile,
    force: bool,
) -> Result<Output<Profile>, Error> {
    ensure_new(store, &profile.id, force)?;
    check_fields(&profile)?;
    install_with_styles(store, template, read(template)?, profile)
}

/// Installs a copy of the built-in `default` profile (its template and fields) under a new
/// `id` and `name`. An installed profile with the same id fails with
/// [`Error::ProfileExists`] unless `force` is set. Returns the saved profile.
pub fn new_blank_profile(
    store: &ProfileStore,
    id: &str,
    name: &str,
    force: bool,
) -> Result<Profile, Error> {
    ensure_new(store, id, force)?;
    let ProfilePackage { profile, template } = built_in_default()?;
    let source = PathBuf::from(&profile.template);
    let profile = Profile {
        id: id.to_string(),
        name: name.to_string(),
        ..profile
    };
    install(store, &source, template, profile)
}

/// Saves an edited installed profile with the template it already has. The profile must
/// keep its id; an unknown id fails with [`Error::ProfileNotFound`]. The built-in `default`
/// is installed by its first edit. Returns the saved profile.
pub fn update_profile(store: &ProfileStore, profile: Profile) -> Result<Profile, Error> {
    check_fields(&profile)?;
    let current = store.load(&profile.id)?;
    let package = ProfilePackage {
        profile: Profile {
            template: current.profile.template,
            ..profile
        },
        template: current.template,
    };
    store.save(&package)?;
    Ok(package.profile)
}

/// Installs a `.formwork-profile` file and returns its profile. An installed profile with
/// the same id fails with [`Error::ProfileExists`] unless `force` is set.
pub fn import_profile(store: &ProfileStore, file: &Path, force: bool) -> Result<Profile, Error> {
    let package = ProfilePackage::from_bytes(&read(file)?)?;
    ensure_new(store, &package.profile.id, force)?;
    store.save(&package)?;
    Ok(package.profile)
}

/// Writes an installed profile to a `.formwork-profile` file. An existing file fails with
/// [`Error::OutputExists`] unless `force` is set.
pub fn export_profile(
    store: &ProfileStore,
    id: &str,
    out: &Path,
    force: bool,
) -> Result<(), Error> {
    let package = store.load(id)?;
    ensure_absent(out, force)?;
    write(out, &package.to_bytes()?)
}

/// Writes the template of a profile to a file, to open it in Word. An existing file fails
/// with [`Error::OutputExists`] unless `force` is set.
pub fn export_template(
    store: &ProfileStore,
    id: &str,
    out: &Path,
    force: bool,
) -> Result<(), Error> {
    let package = store.load(id)?;
    ensure_absent(out, force)?;
    write(out, &package.template)
}

/// Deletes an installed profile (`formwork profile remove`). Removing `default` brings back
/// the built-in one; the built-in itself cannot be removed ([`Error::Usage`]), and an
/// unknown id fails with [`Error::ProfileNotFound`].
pub fn remove_profile(store: &ProfileStore, id: &str) -> Result<(), Error> {
    store.remove(id)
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

/// Like [`install`], after adding the styles a template without any lacks (TPL-15).
fn install_with_styles(
    store: &ProfileStore,
    source: &Path,
    template: Vec<u8>,
    profile: Profile,
) -> Result<Output<Profile>, Error> {
    let Output {
        value: template,
        warnings,
    } = formwork_docx::add_missing_styles(&template, &profile)?;
    Ok(Output {
        value: install(store, source, template, profile)?,
        warnings,
    })
}

/// Saves `profile` with the template bytes, named `template.docx` or `template.dotx`
/// after the source file (WRD-10).
fn install(
    store: &ProfileStore,
    source: &Path,
    template: Vec<u8>,
    profile: Profile,
) -> Result<Profile, Error> {
    let dotx = source
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dotx"));
    let package = ProfilePackage {
        profile: Profile {
            template: format!("template.{}", if dotx { "dotx" } else { "docx" }),
            ..profile
        },
        template,
    };
    store.save(&package)?;
    Ok(package.profile)
}
