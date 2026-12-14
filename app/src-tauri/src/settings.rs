//! The app settings (SPEC §14): `settings.json` in the Formwork folder. Only the app reads
//! them, except the font watch settings, which `config.json` also holds so that the CLI and
//! the MCP server use them too.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use formwork_core::home::Config;
use formwork_ops::{
    DEFAULT_PROFILE_ID, Error, Format, Language, OnExisting, PdfEngine, ProfileStore, message,
};
use serde::{Deserialize, Serialize};

use crate::json_file;

/// What the user chose on the Settings screen. A file written by an older version lacks
/// the newer settings: they take their defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Profile preselected when the document names none; `None` for `default`.
    pub default_profile: Option<String>,
    /// PDF engine; `None` for auto, so the document and the profile still decide (SPEC §11).
    pub pdf_engine: Option<PdfEngine>,
    /// Folder the outputs go to; `None` to write them next to the input.
    pub output_folder: Option<PathBuf>,
    /// The folder chosen last, kept while the outputs go next to the input, so turning
    /// "next to the input" off again brings it back.
    pub chosen_folder: Option<PathBuf>,
    /// UI language; `None` to follow the OS.
    pub language: Option<Language>,
    /// Colour theme of the window.
    pub theme: Theme,
    /// The dark theme the automatic theme uses when the OS is dark.
    pub dark_variant: DarkVariant,
    /// Interface size, in percent of the normal size.
    pub ui_scale: UiScale,
    /// The view of the Convert tab at start.
    pub start_view: StartView,
    /// The side of the folder column on the home page.
    pub folder_column: ColumnSide,
    /// How many recent files the home page lists.
    pub recent_count: u16,
    /// The formats checked at first on the work screen: `docx` (the document), `pdf` and
    /// `html` (the web page), each among what the profile variant allows.
    pub default_formats: Vec<Format>,
    /// What a conversion does when an output file exists (D17); [`OnExisting::Fail`]
    /// means the app asks.
    pub on_existing: OnExisting,
    /// What the app does once a conversion is done.
    pub after_conversion: AfterConversion,
    /// The organization whose profiles the lists show (D23): `None` for every
    /// organization, an empty text for the profiles without one.
    pub organization: Option<String>,
    /// Whether the app looks for a newer version a few seconds after it starts, its only
    /// network call (`updates`).
    pub check_updates: bool,
    /// Whether Formwork checks the font folders against the font list of ONLYOFFICE and
    /// refreshes the list before an ONLYOFFICE PDF (PDF-16).
    pub watch_fonts: bool,
    /// The font folders watched besides the default ones of the OS.
    pub font_folders: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_profile: None,
            pdf_engine: None,
            output_folder: None,
            chosen_folder: None,
            language: None,
            theme: Theme::default(),
            dark_variant: DarkVariant::default(),
            ui_scale: UiScale::default(),
            start_view: StartView::default(),
            folder_column: ColumnSide::default(),
            recent_count: 5,
            default_formats: vec![Format::Docx],
            on_existing: OnExisting::Fail,
            after_conversion: AfterConversion::default(),
            organization: None,
            check_updates: true,
            watch_fonts: true,
            font_folders: Vec::new(),
        }
    }
}

impl Settings {
    /// Gives the PDF engines the font watch these settings choose (PDF-16).
    pub fn apply_font_watch(&self) {
        formwork_pdf::set_font_watch(self.watch_fonts, self.font_folders.clone());
    }
}

/// The colour theme of the window (SPEC §14).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Light or dark, as the OS is.
    #[default]
    Auto,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
    /// Always dark, with a pure black background.
    Oled,
}

/// The dark theme used by [`Theme::Auto`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DarkVariant {
    /// The dark theme.
    #[default]
    Dark,
    /// The dark theme with a pure black background.
    Oled,
}

/// The interface size, in percent: the window snaps any other value to the nearest step
/// (90, 100, 110 or 120).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UiScale(pub u16);

impl Default for UiScale {
    fn default() -> Self {
        Self(100)
    }
}

/// The view of the Convert tab at start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartView {
    /// The folder column next to the drop zone and the recent files.
    #[default]
    Advanced,
    /// The drop zone and the recent files, without the folder column.
    Simple,
}

/// The side of the window the folder column sits on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnSide {
    /// On the left.
    #[default]
    Left,
    /// On the right.
    Right,
}

/// What the app does once a conversion is done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterConversion {
    /// Show the result on the work screen.
    #[default]
    ShowResult,
    /// Open the document written with its default app.
    OpenFile,
    /// Show the document written in the OS file manager.
    OpenFolder,
    /// Nothing more than a message.
    Nothing,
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
    /// The folders the settings name that do not exist on this computer, e.g. after an
    /// import from another one. They stay in the settings.
    pub missing_folders: Vec<PathBuf>,
}

/// The settings file of the app.
#[derive(Debug, Clone)]
pub struct SettingsFile(PathBuf);

impl SettingsFile {
    /// `settings.json` in `folder`, the Formwork folder.
    pub fn in_folder(folder: &Path) -> Self {
        Self(folder.join("settings.json"))
    }

    /// The settings file at `path`, e.g. a copy the user exports or imports.
    pub fn at(path: PathBuf) -> Self {
        Self(path)
    }

    /// The Formwork folder: the folder of the app's settings file.
    pub fn home(&self) -> &Path {
        self.0.parent().unwrap_or(Path::new("."))
    }

    /// Reads the settings. A missing file gives the defaults; so does a file that cannot
    /// be read, which [`LoadedSettings::unreadable`] tells. A default profile that is not
    /// installed is dropped and named in [`LoadedSettings::missing_profile`].
    pub fn load(&self, store: &ProfileStore) -> LoadedSettings {
        let (mut settings, unreadable) = match self.read() {
            Ok(settings) => (settings, false),
            Err(error) if error.kind() == ErrorKind::NotFound => (Settings::default(), false),
            Err(_) => (Settings::default(), true),
        };
        let missing_profile = settings
            .default_profile
            .take_if(|id| id != DEFAULT_PROFILE_ID && !store.is_installed(id).unwrap_or(true));
        let mut missing_folders: Vec<PathBuf> = Vec::new();
        for folder in [&settings.output_folder, &settings.chosen_folder]
            .into_iter()
            .flatten()
        {
            if !folder.is_dir() && !missing_folders.contains(folder) {
                missing_folders.push(folder.clone());
            }
        }
        if !unreadable {
            self.share_font_watch(&mut settings);
        }
        settings.apply_font_watch();
        LoadedSettings {
            settings,
            file: self.0.clone(),
            unreadable,
            missing_profile,
            missing_folders,
        }
    }

    /// Makes `config.json` the home of the font watch settings: its values win when it
    /// has them; else the ones of `settings.json` move there, once. A `config.json` that
    /// cannot be read or written is left alone.
    fn share_font_watch(&self, settings: &mut Settings) {
        let Ok(mut config) = Config::load(self.home()) else {
            return;
        };
        if config.watch_fonts.is_none() && config.font_folders.is_none() {
            config.watch_fonts = Some(settings.watch_fonts);
            config.font_folders = Some(settings.font_folders.clone());
            let _ = config.save(self.home());
        } else {
            settings.watch_fonts = config.watch_fonts.unwrap_or(settings.watch_fonts);
            settings.font_folders = config.font_folders.unwrap_or_default();
        }
    }

    /// Reads the settings of the file; a file that is not settings JSON is an
    /// [`ErrorKind::InvalidData`] error.
    fn read(&self) -> io::Result<Settings> {
        json_file::read::<StoredSettings>(&self.0).map(Settings::from)
    }

    /// Replaces the file with `settings`, atomically: a crash leaves the old file or the
    /// new one, never half of it. An engine Formwork 4.9 cannot read goes apart
    /// ([`StoredSettings`]).
    ///
    /// The font watch settings go to `config.json` too, for the CLI and the MCP server.
    pub fn save(&self, settings: &Settings) -> Result<(), Error> {
        self.write(settings)?;
        let mut config = Config::load(self.home())?;
        let watch_fonts = Some(settings.watch_fonts);
        let font_folders = Some(settings.font_folders.clone());
        // Most saves change neither: `config.json` is then not written (and synced) again.
        if config.watch_fonts == watch_fonts && config.font_folders == font_folders {
            return Ok(());
        }
        config.watch_fonts = watch_fonts;
        config.font_folders = font_folders;
        config.save(self.home())
    }

    /// Writes `settings.json` only.
    fn write(&self, settings: &Settings) -> Result<(), Error> {
        json_file::write(&self.0, &StoredSettings::from(settings))
    }

    /// Writes the settings in effect to `out`, for another computer or a backup. An
    /// existing file fails with [`Error::OutputExists`] unless `force` is set.
    pub fn export(&self, store: &ProfileStore, out: &Path, force: bool) -> Result<(), Error> {
        if !force && out.exists() {
            return Err(Error::OutputExists(out.to_path_buf()));
        }
        Self::at(out.to_path_buf()).write(&self.load(store).settings)
    }

    /// Replaces the settings with those of the file `from`. Folders that do not exist
    /// here are kept and named in [`LoadedSettings::missing_folders`]. A file that cannot
    /// be read as settings fails with an [`Error::Usage`] naming it, and the settings stay
    /// as they were.
    pub fn import(&self, store: &ProfileStore, from: &Path) -> Result<LoadedSettings, Error> {
        let settings = read_export(from).map_err(|reason| {
            Error::Usage(message::usage_config_unreadable(from.display(), reason))
        })?;
        self.save(&settings)?;
        Ok(self.load(store))
    }

    /// Puts every setting back to its default. The profiles, the profile folder (in
    /// `config.json`) and the other files of the Formwork folder stay as they are.
    pub fn reset(&self, store: &ProfileStore) -> Result<LoadedSettings, Error> {
        self.save(&Settings::default())?;
        Ok(self.load(store))
    }
}

/// The settings of an exported file. It must be a JSON object holding at least one
/// setting of this version, so an empty object or another tool's file is refused rather
/// than resetting every setting. The error is the reason, in English as OS errors are.
fn read_export(path: &Path) -> Result<Settings, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    let known = serde_json::to_value(Settings::default()).map_err(|error| error.to_string())?;
    let holds_a_setting = value
        .as_object()
        .zip(known.as_object())
        .is_some_and(|(object, known)| object.keys().any(|key| known.contains_key(key)));
    if !holds_a_setting {
        return Err("it holds no Formwork setting".into());
    }
    serde_json::from_value::<StoredSettings>(value)
        .map(Settings::from)
        .map_err(|error| error.to_string())
}

/// [`Settings`] as `settings.json` holds them. Formwork 4.9 reads that file too, and fails
/// on a `pdf_engine` it does not know, which would reset every setting: so a later engine
/// (`onlyoffice`) goes under `newer_pdf_engine`, which 4.9 ignores, and `pdf_engine` stays
/// unset, which 4.9 reads as Automatic.
#[derive(Serialize, Deserialize)]
struct StoredSettings {
    #[serde(flatten)]
    settings: Settings,
    /// The engine Formwork 4.9 cannot read, when the user chose one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    newer_pdf_engine: Option<PdfEngine>,
}

impl From<&Settings> for StoredSettings {
    fn from(settings: &Settings) -> Self {
        let mut settings = settings.clone();
        let newer_pdf_engine = settings
            .pdf_engine
            .take_if(|engine| *engine == PdfEngine::Onlyoffice);
        Self {
            settings,
            newer_pdf_engine,
        }
    }
}

impl From<StoredSettings> for Settings {
    fn from(stored: StoredSettings) -> Self {
        let mut settings = stored.settings;
        settings.pdf_engine = stored.newer_pdf_engine.or(settings.pdf_engine);
        settings
    }
}
