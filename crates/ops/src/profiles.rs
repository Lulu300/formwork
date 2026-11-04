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
/// A profile with the same id is replaced. Returns the saved profile and the
/// inspection warnings.
pub fn new_profile(
    store: &ProfileStore,
    template: &Path,
    id: &str,
    name: &str,
) -> Result<Output<Profile>, Error> {
    let bytes = read(template)?;
    let Output {
        value: proposal,
        warnings,
    } = formwork_docx::inspect(&bytes)?;
    let profile = Profile {
        id: id.to_string(),
        name: name.to_string(),
        ..proposal
    };
    Ok(Output {
        value: install(store, template, bytes, profile)?,
        warnings,
    })
}

/// Installs `profile` with the template file at `template`, e.g. a mapping edited after
/// [`inspect_template`]. A profile with the same id is replaced. Returns the saved profile,
/// whose `template` names the copy inside the package.
pub fn save_profile(
    store: &ProfileStore,
    template: &Path,
    profile: Profile,
) -> Result<Profile, Error> {
    install(store, template, read(template)?, profile)
}

/// Installs a `.formwork-profile` file and returns its profile. A profile with the same id
/// is replaced.
pub fn import_profile(store: &ProfileStore, file: &Path) -> Result<Profile, Error> {
    let package = ProfilePackage::from_bytes(&read(file)?)?;
    store.save(&package)?;
    Ok(package.profile)
}

/// Writes an installed profile to a `.formwork-profile` file. An existing file fails with
/// an [`std::io::ErrorKind::AlreadyExists`] error unless `force` is set.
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
