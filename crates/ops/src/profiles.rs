//! Template inspection and profile files: new, save, import, export (SPEC §6.1, §10).

use std::path::Path;

use formwork_core::{Error, Output, Profile, ProfilePackage, profile::ProfileStore};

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
        value: bytes,
        warnings: styles,
    } = formwork_docx::add_missing_styles(&bytes, &profile)?;
    warnings.extend(styles);
    Ok(Output {
        value: install(store, template, bytes, profile)?,
        warnings,
    })
}

/// Installs `profile` with the template file at `template`, e.g. a mapping edited after
/// [`inspect_template`]. An installed profile with the same id fails with
/// [`Error::ProfileExists`] unless `force` is set. Returns the saved profile, whose
/// `template` names the copy inside the package.
pub fn save_profile(
    store: &ProfileStore,
    template: &Path,
    profile: Profile,
    force: bool,
) -> Result<Profile, Error> {
    ensure_new(store, &profile.id, force)?;
    install(store, template, read(template)?, profile)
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

/// Fails with [`Error::ProfileExists`] when a profile `id` is installed, unless `force` is
/// set. The built-in `default` is not installed, so it can always be overridden.
fn ensure_new(store: &ProfileStore, id: &str, force: bool) -> Result<(), Error> {
    if !force && store.is_installed(id)? {
        return Err(Error::ProfileExists(id.to_string()));
    }
    Ok(())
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
