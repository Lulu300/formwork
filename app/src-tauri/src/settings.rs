//! The app settings (SPEC §14): `settings.json` in the Formwork folder. Only the app reads
//! them; the CLI and the MCP server never do.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use formwork_ops::{DEFAULT_PROFILE_ID, Error, Language, PdfEngine, ProfileStore};
use serde::{Deserialize, Serialize};

/// What the user chose on the Settings screen. `None` everywhere is the default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Profile preselected when the document names none; `None` for `default`.
    pub default_profile: Option<String>,
    /// PDF engine; `None` for auto, so the document and the profile still decide (SPEC §11).
    pub pdf_engine: Option<PdfEngine>,
    /// Folder the outputs go to; `None` to write them next to the input.
    pub output_folder: Option<PathBuf>,
    /// UI language; `None` to follow the OS.
    pub language: Option<Language>,
}

/// The settings as the Settings screen shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LoadedSettings {
    /// The settings in effect.
    pub settings: Settings,
    /// The settings file.
    pub file: PathBuf,
    /// The file exists but could not be read: the defaults are in effect, and the next
    /// change replaces the file.
    pub unreadable: bool,
    /// The default profile the file names, which is no longer installed: `default` is
    /// used instead.
    pub missing_profile: Option<String>,
}

/// The settings file of the app.
#[derive(Debug, Clone)]
pub struct SettingsFile(PathBuf);

impl SettingsFile {
    /// `settings.json` in `folder`, the Formwork folder.
    pub fn in_folder(folder: &Path) -> Self {
        Self(folder.join("settings.json"))
    }

    /// Reads the settings. A missing file gives the defaults; so does a file that cannot
    /// be read, which [`LoadedSettings::unreadable`] tells. A default profile that is not
    /// installed is dropped and named in [`LoadedSettings::missing_profile`].
    pub fn load(&self, store: &ProfileStore) -> LoadedSettings {
        let (mut settings, unreadable) = match fs::read(&self.0) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(settings) => (settings, false),
                Err(_) => (Settings::default(), true),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => (Settings::default(), false),
            Err(_) => (Settings::default(), true),
        };
        let missing_profile = settings
            .default_profile
            .take_if(|id| id != DEFAULT_PROFILE_ID && !store.is_installed(id).unwrap_or(true));
        LoadedSettings {
            settings,
            file: self.0.clone(),
            unreadable,
            missing_profile,
        }
    }

    /// Replaces the file with `settings`, atomically: a crash leaves the old file or the
    /// new one, never half of it.
    pub fn save(&self, settings: &Settings) -> Result<(), Error> {
        let folder = self.0.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(folder)?;
        let mut file = tempfile::Builder::new()
            .prefix("formwork-settings")
            .tempfile_in(folder)?;
        serde_json::to_writer_pretty(&mut file, settings).map_err(io::Error::from)?;
        file.persist(&self.0).map_err(|error| error.error)?;
        Ok(())
    }
}
