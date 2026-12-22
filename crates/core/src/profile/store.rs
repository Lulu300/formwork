//! The store of installed profiles: listing, loading, saving and removing the packages of
//! the Formwork folder.

use std::collections::BTreeMap;
use std::fs;
use std::fs::File;
use std::io::{BufReader, Cursor, ErrorKind, Read};
use std::path::PathBuf;

use chrono::Utc;

use crate::family::{
    FamilyPackage, PackageSummary, ProfileFamily, VariantPackage, VariantPreviews,
    built_in_default, needs_later_formwork,
};
use crate::warning::{Output, Warning};
use crate::{Error, home, message};

/// The folder where installed profiles live, one `<id>.formwork-profile` file each.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    location: Location,
}

/// Where a [`ProfileStore`] finds its folder.
#[derive(Debug, Clone)]
enum Location {
    /// This folder.
    Folder(PathBuf),
    /// The profile folder of this Formwork folder, read from its `config.json` at each use.
    Home(PathBuf),
}

/// File extension of a profile package.
const PACKAGE_EXTENSION: &str = "formwork-profile";

/// Id of the profile built into Formwork, used when neither the caller nor the document
/// names a profile.
pub const DEFAULT_PROFILE_ID: &str = "default";

/// Display name of the built-in `default` profile; a profile that replaces it keeps it.
pub const DEFAULT_PROFILE_NAME: &str = "Default";

impl ProfileStore {
    /// Opens the store in `dir`. The folder is created on first save.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            location: Location::Folder(dir.into()),
        }
    }

    /// Opens the store of the Formwork folder `home`: its profile folder
    /// ([`home::profiles_dir`]), looked up again at each use, so that a changed folder
    /// takes effect at once.
    pub fn in_home(home: impl Into<PathBuf>) -> Self {
        Self {
            location: Location::Home(home.into()),
        }
    }

    /// The folder in use. A folder set in `config.json` that cannot be reached is an
    /// error naming it.
    pub fn dir(&self) -> Result<PathBuf, Error> {
        match &self.location {
            Location::Folder(dir) => Ok(dir.clone()),
            Location::Home(home) => home::profiles_dir(home),
        }
    }

    /// Lists the installed profile families and the built-in `default`, sorted by id. An
    /// installed profile with the id `default` replaces the built-in one.
    ///
    /// A package that cannot be read or parsed, or whose file name differs from its id
    /// (`load` could not find it), is skipped with a `PRF-01` warning naming the file; the
    /// other profiles stay available. A package of a later format than this Formwork reads
    /// is skipped with a `PRF-06` warning. An unknown theme setting adds its `SMP-04`, an
    /// option that asks for the theme PDF its `PRF-09`, previews that cannot be read their
    /// `PRF-05` and unsafe entries their `PRF-07`. A missing folder lists as empty; only an
    /// existing folder that cannot be read is an error.
    pub fn list(&self) -> Result<Output<Vec<ProfileFamily>>, Error> {
        let mut profiles = Vec::new();
        let mut warnings = Vec::new();
        match fs::read_dir(self.dir()?) {
            Ok(entries) => {
                for entry in entries {
                    let path = entry?.path();
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let Some(file_id) = package_id(&name) else {
                        continue;
                    };
                    let loaded = File::open(&path)
                        .map_err(Error::from)
                        .and_then(|file| FamilyPackage::family_from_reader(BufReader::new(file)));
                    match loaded {
                        // `load` finds a package by its file name, so `list` must agree.
                        Ok(read) if file_id != read.value.id => {
                            let id = &read.value.id;
                            warnings.push(Warning::new(message::prf_01_misnamed(
                                path.display(),
                                format!("{id:?}"),
                                format!("{id}.{PACKAGE_EXTENSION}"),
                            )));
                        }
                        Ok(read) => {
                            warnings.extend(read.warnings);
                            profiles.push(read.value);
                        }
                        Err(e) if needs_later_formwork(&e) => warnings
                            .push(Warning::new(message::prf_06_newer_format(path.display()))),
                        Err(e) => warnings
                            .push(Warning::new(message::prf_01_unreadable(path.display(), e))),
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        if !profiles.iter().any(|p| p.id == DEFAULT_PROFILE_ID) {
            profiles.push(built_in_default()?.family);
        }
        profiles.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Output {
            value: profiles,
            warnings,
        })
    }

    /// The ids of the installed profile packages, sorted, from their file names alone: a
    /// package is not opened, so one that `list` would skip is named here. The built-in
    /// `default` is not in it unless installed. A missing folder lists as empty.
    pub fn list_ids(&self) -> Result<Vec<String>, Error> {
        let mut ids = Vec::new();
        match fs::read_dir(self.dir()?) {
            Ok(entries) => {
                for entry in entries {
                    let name = entry?.file_name();
                    ids.extend(package_id(&name.to_string_lossy()).map(str::to_owned));
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        ids.sort();
        Ok(ids)
    }

    /// This store with its folder resolved now: for an operation that tests many profiles,
    /// so that `config.json` is read once, not at each test.
    pub fn pinned(&self) -> Result<Self, Error> {
        Ok(Self::new(self.dir()?))
    }

    /// The family of an installed profile, as [`ProfileStore::load`] reads it but without
    /// the templates and the other files, and with the same errors: what a caller that
    /// needs only its settings, such as `modified`, opens. The id `default` gives the
    /// built-in profile when none is installed.
    pub fn load_family(&self, id: &str) -> Result<ProfileFamily, Error> {
        match self.open(id)? {
            Some(file) => Ok(FamilyPackage::family_from_reader(file)?.value),
            None => Ok(built_in_default()?.family),
        }
    }

    /// Reads a single entry (e.g. one variant template or a theme logo) from an installed
    /// profile package without unpacking the rest of the archive; `None` when absent.
    pub fn read_entry(&self, id: &str, entry: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(file) = self.open(id)? else {
            let default = built_in_default()?;
            return Ok(default
                .templates
                .get(entry)
                .or_else(|| default.theme_files.get(entry))
                .or_else(|| default.unknown_files.get(entry))
                .cloned());
        };
        FamilyPackage::read_entry_from_reader(file, entry)
    }

    /// Reads only the `theme/` files of an installed profile without unpacking templates,
    /// originals or previews.
    pub fn load_theme_files(&self, id: &str) -> Result<BTreeMap<String, Vec<u8>>, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::theme_files_from_reader(file),
            None => Ok(built_in_default()?.theme_files),
        }
    }

    /// Loads one profile family with its templates; [`Error::ProfileNotFound`] if absent.
    /// The id `default` loads the built-in profile when none is installed. A format 1 file
    /// loads as a family of one variant, and stays as it is on disk until it is saved.
    pub fn load(&self, id: &str) -> Result<FamilyPackage, Error> {
        let Some(mut file) = self.open(id)? else {
            return built_in_default();
        };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        FamilyPackage::from_bytes(&bytes)
    }

    /// One language of an installed profile, `lang` else the default one, as
    /// [`ProfileStore::load`] followed by [`FamilyPackage::variant`] gives it, with the same
    /// errors and warnings, but reading of the package only `profile.yaml`, the zip
    /// directories, and that language's template and previews and the theme files whole:
    /// never the originals, the other languages' previews or the entries this Formwork does
    /// not know, and the other templates only a piece at a time through the hash. What a
    /// conversion or a theme render needs. A language the profile lacks gives the
    /// default one with a PRF-03 warning; a damaged entry that only a whole read finds,
    /// such as another language's preview image, gives the warning a load gives only when
    /// it is that language's.
    pub fn load_variant(
        &self,
        id: &str,
        lang: Option<&str>,
    ) -> Result<Output<VariantPackage>, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::variant_from_reader(file, lang),
            None => built_in_default()?.variant(lang),
        }
    }

    /// The previews of one language of an installed profile, `lang` else the default one,
    /// and the Word hash they are current with, as [`ProfileStore::load`] followed by
    /// [`FamilyPackage::variant_previews`] gives them, with the same errors and warnings,
    /// but reading of the package only `profile.yaml`, the zip directories and that
    /// language's previews whole, and the templates a piece at a time through the hash.
    pub fn load_previews(
        &self,
        id: &str,
        lang: Option<&str>,
    ) -> Result<Output<VariantPreviews>, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::previews_from_reader(file, lang),
            None => built_in_default()?.variant_previews(lang),
        }
    }

    /// The [`PackageSummary`] of an installed profile: its family, its warnings as
    /// [`ProfileStore::list`] gives them, its preview records and the digests that stand
    /// for its hashes, read from `profile.yaml` and the zip directories alone. What finding
    /// a render made before needs. The id `default` gives the built-in profile when none is
    /// installed.
    pub fn load_summary(&self, id: &str) -> Result<PackageSummary, Error> {
        match self.open(id)? {
            Some(file) => FamilyPackage::summary_from_reader(file),
            None => {
                FamilyPackage::summary_from_reader(Cursor::new(built_in_default()?.to_bytes()?))
            }
        }
    }

    /// The package file of the installed profile `id`, buffered; `None` for the built-in
    /// `default` when none is installed, and [`Error::ProfileNotFound`] for another id.
    fn open(&self, id: &str) -> Result<Option<BufReader<File>>, Error> {
        match File::open(self.path_of(id)?) {
            Ok(file) => Ok(Some(BufReader::new(file))),
            Err(e) if e.kind() == ErrorKind::NotFound && id == DEFAULT_PROFILE_ID => Ok(None),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Error::ProfileNotFound(id.to_owned())),
            Err(e) => Err(e.into()),
        }
    }

    /// Whether a profile file with this id is installed. The built-in `default` alone is not.
    pub fn is_installed(&self, id: &str) -> Result<bool, Error> {
        Ok(self.path_of(id)?.is_file())
    }

    /// Deletes an installed profile and its pending templates; [`Error::ProfileNotFound`]
    /// if absent. Removing an installed `default` brings back the built-in one; the
    /// built-in itself, installed nowhere, cannot be removed.
    pub fn remove(&self, id: &str) -> Result<(), Error> {
        self.drop_all_pending(id)?;
        match fs::remove_file(self.path_of(id)?) {
            Err(e) if e.kind() == ErrorKind::NotFound && id == DEFAULT_PROFILE_ID => Err(
                Error::Usage(message::usage_built_in_profile(DEFAULT_PROFILE_ID)),
            ),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Error::ProfileNotFound(id.to_owned())),
            Err(e) => Err(e.into()),
            Ok(()) => Ok(()),
        }
    }

    /// Installs or replaces a profile, in format 2, stamped with the time of the save
    /// (`modified`, UTC). Returns the saved family. The package goes to a temporary file in
    /// the same folder, renamed over the old one, so a reader never sees half a package.
    pub fn save(&self, package: &FamilyPackage) -> Result<ProfileFamily, Error> {
        self.save_flushed(package).map(|(family, _)| family)
    }

    /// As [`ProfileStore::save`], and also returns the file when its file system could not
    /// confirm a full flush to disk (see [`home::write_atomic_flushed`]), so that the
    /// caller can warn (ENC-06.flush-weakened).
    pub fn save_flushed(
        &self,
        package: &FamilyPackage,
    ) -> Result<(ProfileFamily, Option<PathBuf>), Error> {
        let mut stamped = package.clone();
        stamped.family.modified = Some(Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());
        let weakened = self.install_flushed(&stamped)?;
        Ok((stamped.family, weakened))
    }

    /// Installs or replaces a profile as it is, keeping its `modified`, e.g. one imported
    /// from a file. Atomic, as [`ProfileStore::save`].
    pub fn install(&self, package: &FamilyPackage) -> Result<(), Error> {
        self.install_flushed(package).map(|_| ())
    }

    /// As [`ProfileStore::install`], and also returns the file when its file system could
    /// not confirm a full flush to disk, as [`ProfileStore::save_flushed`] does.
    pub fn install_flushed(&self, package: &FamilyPackage) -> Result<Option<PathBuf>, Error> {
        let path = self.path_of(&package.family.id)?;
        let full_flush = home::write_atomic_flushed(&path, &package.to_bytes()?)?;
        Ok((!full_flush).then_some(path))
    }

    /// File of the profile `id`; an id that is not a plain file name is rejected.
    pub(crate) fn path_of(&self, id: &str) -> Result<PathBuf, Error> {
        Ok(self.dir()?.join(package_file(id)?))
    }
}

/// The file name of the package of profile `id`, `<id>.formwork-profile`. An id that is
/// not a plain file name is rejected.
pub fn package_file(id: &str) -> Result<String, Error> {
    Ok(format!(
        "{}.{PACKAGE_EXTENSION}",
        plain_name(id, "profile id")?
    ))
}

/// `name` when it is a plain file name on every system, so that joined to a folder it
/// stays inside it: one normal path component, without a character Windows forbids in a
/// file name (`:` makes `C:` a drive). Else an error naming it as `what`, e.g. "language".
pub(crate) fn plain_name<'a>(name: &'a str, what: &str) -> Result<&'a str, Error> {
    let forbidden = |c: char| c.is_control() || r#"<>:"|?*/\"#.contains(c);
    let mut components = std::path::Path::new(name).components();
    let single = matches!(
        (components.next(), components.next()),
        (Some(std::path::Component::Normal(_)), None)
    );
    if !single || name.contains(forbidden) {
        return Err(Error::Profile(format!("invalid {what} {name:?}")));
    }
    Ok(name)
}

/// The profile id a package file name stands for; `None` for another file.
pub fn package_id(file_name: &str) -> Option<&str> {
    file_name
        .strip_suffix(PACKAGE_EXTENSION)?
        .strip_suffix('.')
        .filter(|id| !id.is_empty())
}
