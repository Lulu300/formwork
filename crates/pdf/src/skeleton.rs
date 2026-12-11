//! The LibreOffice profile skeleton (PDF-04): a profile `soffice` filled on its first start,
//! kept in the temp folder so that later exports copy it instead of starting `soffice`
//! twice. Each export still runs on its own copy.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The skeleton's folder in the temp folder. Its name does not start with the prefix of
/// the export folders, which an export removes as left by a killed run.
const FOLDER: &str = "formwork-libreoffice-profile";

/// The file that holds the key of the `soffice` the skeleton was made with.
const KEY_FILE: &str = "key.txt";

/// The skeleton of one `soffice`.
pub(crate) struct Skeleton {
    dir: PathBuf,
    key: String,
}

impl Skeleton {
    /// The skeleton in `temp` for `soffice`.
    pub(crate) fn new(temp: &Path, soffice: &Path) -> Self {
        Self {
            dir: temp.join(FOLDER),
            key: key(soffice),
        }
    }

    /// Copies the skeleton to `profile`. False when there is no skeleton, when it was made
    /// by another `soffice` or another Formwork, or when the copy fails: `profile` is then
    /// removed, for a new one. `owned` is a folder this process made: on Unix, a
    /// skeleton another user could have written is not used.
    pub(crate) fn copy_to(&self, profile: &Path, owned: &Path) -> bool {
        let current = private(&self.dir, owned)
            && fs::read_to_string(self.dir.join(KEY_FILE)).is_ok_and(|key| key == self.key);
        if !current {
            return false;
        }
        if copy_dir(&self.dir.join("profile"), profile).is_err() {
            let _ = fs::remove_dir_all(profile);
            return false;
        }
        true
    }

    /// The folder for the font cache of the runs (PDF-12): it lives and dies with the
    /// skeleton, which is private to the user.
    pub(crate) fn font_cache(&self) -> PathBuf {
        self.dir.join("fontcache")
    }

    /// Keeps `profile`, just filled by `soffice`, as the skeleton in place of the old one.
    /// Best effort: without a skeleton, the next export fills its own profile.
    pub(crate) fn save(&self, profile: &Path) {
        let _ = fs::remove_dir_all(&self.dir);
        let saved = create_private_dir(&self.dir)
            .and_then(|()| copy_dir(profile, &self.dir.join("profile")))
            // Last, so that a skeleton a killed run left half-copied has no key.
            .and_then(|()| fs::write(self.dir.join(KEY_FILE), &self.key));
        if saved.is_err() {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

/// What a new profile depends on: this Formwork, and the path, version, size and date of
/// `soffice`, so that a LibreOffice update makes a new skeleton.
fn key(soffice: &Path) -> String {
    let program = fs::canonicalize(soffice).unwrap_or_else(|_| soffice.to_path_buf());
    let metadata = fs::metadata(&program).ok();
    let modified = metadata
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    format!(
        "formwork {}\nsoffice {}\nversion {}\nsize {}\nmodified {modified}\n",
        env!("CARGO_PKG_VERSION"),
        program.display(),
        crate::version::libreoffice(soffice).unwrap_or_default(),
        metadata.map_or(0, |m| m.len()),
    )
}

/// Copies the folder `from` to the new folder `to`, with everything in it.
fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Creates `dir`, readable by its owner only on Unix, where the temp folder may be shared.
fn create_private_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    let builder = {
        let mut builder = fs::DirBuilder::new();
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    #[cfg(not(unix))]
    let builder = fs::DirBuilder::new();
    builder.create(dir)
}

/// Whether `dir` belongs to the owner of `owned` and is closed to everyone else. Always
/// true off Unix, where the temp folder is the user's own.
fn private(dir: &Path, owned: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let (Ok(dir), Ok(owned)) = (fs::symlink_metadata(dir), fs::metadata(owned)) else {
            return false;
        };
        dir.is_dir() && dir.uid() == owned.uid() && dir.mode() & 0o077 == 0
    }
    #[cfg(not(unix))]
    {
        let _ = owned;
        dir.is_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temp folder, a fake `soffice` and a filled profile in it.
    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let soffice = temp.path().join("soffice");
        fs::write(&soffice, "program").unwrap();
        let filled = temp.path().join("filled");
        fs::create_dir_all(filled.join("user/basic/Standard")).unwrap();
        fs::write(filled.join("user/registrymodifications.xcu"), "xcu").unwrap();
        fs::write(filled.join("user/basic/Standard/script.xlb"), "xlb").unwrap();
        (temp, soffice, filled)
    }

    #[test]
    fn pdf_04_each_export_gets_its_own_copy_of_the_saved_profile() {
        let (temp, soffice, filled) = setup();
        let skeleton = Skeleton::new(temp.path(), &soffice);
        let first = temp.path().join("first");
        assert!(!skeleton.copy_to(&first, temp.path()), "no skeleton yet");
        skeleton.save(&filled);
        let name = skeleton.dir.file_name().unwrap().to_string_lossy();
        assert!(!name.starts_with("formwork-pdf-libreoffice-"), "{name}");

        assert!(skeleton.copy_to(&first, temp.path()));
        let script = first.join("user/basic/Standard/script.xlb");
        assert_eq!(fs::read_to_string(&script).unwrap(), "xlb");
        // A run changes its copy only.
        fs::write(&script, "changed").unwrap();
        let second = temp.path().join("second");
        assert!(Skeleton::new(temp.path(), &soffice).copy_to(&second, temp.path()));
        assert_eq!(
            fs::read_to_string(second.join("user/basic/Standard/script.xlb")).unwrap(),
            "xlb"
        );
        assert_eq!(
            fs::read_to_string(second.join("user/registrymodifications.xcu")).unwrap(),
            "xcu"
        );
    }

    #[test]
    fn pdf_04_a_skeleton_of_another_soffice_or_half_saved_is_not_used() {
        let (temp, soffice, filled) = setup();
        let skeleton = Skeleton::new(temp.path(), &soffice);
        skeleton.save(&filled);
        // A LibreOffice update changes the program.
        fs::write(&soffice, "updated program").unwrap();
        let updated = Skeleton::new(temp.path(), &soffice);
        assert_ne!(updated.key, skeleton.key);
        let profile = temp.path().join("profile");
        assert!(!updated.copy_to(&profile, temp.path()));
        assert!(!profile.exists());

        // A save a killed run left without its key.
        updated.save(&filled);
        assert!(updated.copy_to(&temp.path().join("kept"), temp.path()));
        fs::remove_file(updated.dir.join(KEY_FILE)).unwrap();
        assert!(!updated.copy_to(&profile, temp.path()));
    }

    #[test]
    fn pdf_04_a_failed_copy_leaves_no_profile_behind() {
        let (temp, soffice, filled) = setup();
        let skeleton = Skeleton::new(temp.path(), &soffice);
        skeleton.save(&filled);
        fs::remove_dir_all(skeleton.dir.join("profile")).unwrap();
        let profile = temp.path().join("profile");
        assert!(!skeleton.copy_to(&profile, temp.path()));
        assert!(!profile.exists());
    }

    #[cfg(unix)]
    #[test]
    fn pdf_04_a_skeleton_others_can_write_is_not_used() {
        use std::os::unix::fs::PermissionsExt;

        let (temp, soffice, filled) = setup();
        let skeleton = Skeleton::new(temp.path(), &soffice);
        skeleton.save(&filled);
        let mode = fs::metadata(&skeleton.dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        fs::set_permissions(&skeleton.dir, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(!skeleton.copy_to(&temp.path().join("profile"), temp.path()));
    }
}
