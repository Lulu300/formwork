//! Automatic updates (SPEC §14, Settings › Advanced › Formwork): the one network call of
//! Formwork, which the user can turn off. The app asks GitHub Releases for `latest.json`;
//! a newer version shows a banner, and nothing installs before the user clicks "Install and
//! restart". On Linux the app installs a `.deb` (with an administrator prompt) or replaces
//! its AppImage; any other Linux build (a development build, a copied binary) only links to
//! the release page.
//!
//! Each request builds its own HTTP client and drops it when done: no connection, thread
//! or cache outlives a check.

use std::sync::{Mutex, PoisonError};

use semver::Version;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::memory::blocking;

/// The release pages of Formwork, one per tag `v<version>`.
const RELEASES: &str = "https://github.com/Lulu300/formwork/releases";

/// Whether this app installs an update itself, else the banner links to the release page.
pub(crate) fn installs() -> bool {
    installs_as(cfg!(target_os = "linux"), bundle_type())
}

/// Whether an app of `bundle` installs its updates: always on macOS and Windows; on Linux
/// only a `.deb` or an AppImage, the bundler's mark of a package the updater can replace
/// with the same format (`latest.json` names one file per format).
fn installs_as(linux: bool, bundle: Option<BundleType>) -> bool {
    !linux || matches!(bundle, Some(BundleType::Deb | BundleType::AppImage))
}

/// The update found by the last check, kept for "Install and restart".
#[derive(Default)]
pub(crate) struct PendingUpdate(Mutex<Option<Update>>);

/// A newer version, as the banner shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct UpdateOffer {
    /// The new version, e.g. `4.6.1`.
    pub version: String,
    /// Its release page, which says what is new.
    pub notes_url: String,
    /// Whether the app installs it ("Install and restart"), else the banner links to the
    /// release page.
    pub installs: bool,
}

/// The offer of `version`; `installs` is [`installs`] outside tests.
pub(crate) fn offer(version: &str, installs: bool) -> UpdateOffer {
    UpdateOffer {
        version: version.to_owned(),
        notes_url: release_page(version),
        installs,
    }
}

/// The release page of `version`.
fn release_page(version: &str) -> String {
    format!("{RELEASES}/tag/v{version}")
}

/// Whether `remote` is newer than `current`, by semantic versioning: `4.10.0` is newer
/// than `4.9.0`, a release newer than its pre-releases. Never an older version.
pub(crate) fn is_newer(current: &Version, remote: &Version) -> bool {
    remote > current
}

/// Why an update failed, as the window receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct UpdateFailure {
    /// `permission` when the app could not replace itself (on macOS, the administrator
    /// password was not given), else `other`.
    pub kind: &'static str,
    /// What the updater reported, in English.
    pub message: String,
}

impl From<tauri_plugin_updater::Error> for UpdateFailure {
    fn from(error: tauri_plugin_updater::Error) -> Self {
        let permission = matches!(&error, tauri_plugin_updater::Error::Io(io)
            if io.kind() == std::io::ErrorKind::PermissionDenied);
        Self {
            kind: if permission { "permission" } else { "other" },
            message: error.to_string(),
        }
    }
}

/// A step of "Install and restart", as the banner's progress bar shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "step", rename_all = "lowercase")]
pub(crate) enum InstallStep {
    /// The update file is downloading: the bytes received, out of `total` when the server
    /// gives the size.
    Download { received: u64, total: Option<u64> },
    /// The file is downloaded: its signature is checked and the installer runs.
    Install,
}

/// Counts the bytes of a download and tells when the progress bar moves: at the first
/// bytes, then at each new whole percent, so the window gets about a hundred messages
/// whatever the size. A download of unknown size only shows that it started.
#[derive(Debug, Default)]
pub(crate) struct DownloadProgress {
    received: u64,
    /// The percent last sent, once the first bytes are.
    sent: Option<Option<u64>>,
}

impl DownloadProgress {
    /// Adds a chunk of `chunk` bytes, out of `total`; the step to send, if the bar moves.
    pub(crate) fn add(&mut self, chunk: usize, total: Option<u64>) -> Option<InstallStep> {
        self.received += chunk as u64;
        let percent = total
            .filter(|total| *total > 0)
            .map(|total| self.received.min(total) * 100 / total);
        if self
            .sent
            .is_some_and(|sent| percent.is_none() || sent == percent)
        {
            return None;
        }
        self.sent = Some(percent);
        Some(InstallStep::Download {
            received: self.received,
            total,
        })
    }
}

/// Asks for the latest release. `None` when this version is the latest; an error when
/// offline or when the answer cannot be read. The window stays silent about errors at
/// start and shows them after "Check".
#[tauri::command]
pub(crate) async fn check_update<R: Runtime>(
    app: AppHandle<R>,
    pending: State<'_, PendingUpdate>,
) -> Result<Option<UpdateOffer>, UpdateFailure> {
    let builder = app
        .updater_builder()
        .version_comparator(|current, release| is_newer(&current, &release.version));
    // A debug build may ask a local server instead, to test an update end to end.
    #[cfg(debug_assertions)]
    let builder = match option_env!("FORMWORK_UPDATE_ENDPOINT") {
        Some(endpoint) => {
            builder.endpoints(vec![endpoint.parse().map_err(|_| UpdateFailure {
                kind: "other",
                message: format!("bad FORMWORK_UPDATE_ENDPOINT: {endpoint}"),
            })?])?
        }
        None => builder,
    };
    let checked = builder.build()?.check().await;
    crate::memory::trim_heap();
    let update = checked?;
    let found = update
        .as_ref()
        .map(|update| offer(&update.version, installs()));
    *pending.0.lock().unwrap_or_else(PoisonError::into_inner) = update;
    Ok(found)
}

/// Downloads the update the last check found, checks its signature, installs it and
/// restarts the app. On macOS, an app the user cannot replace (the package installs it as
/// root) asks for the administrator password; refused, it fails as `permission`. The
/// window follows the download and the install through `on_step`.
#[tauri::command]
pub(crate) async fn install_update<R: Runtime>(
    app: AppHandle<R>,
    pending: State<'_, PendingUpdate>,
    on_step: Channel<InstallStep>,
) -> Result<(), UpdateFailure> {
    let update = pending
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .filter(|_| installs())
        .ok_or_else(|| UpdateFailure {
            kind: "other",
            message: "no update to install".into(),
        })?;
    let mut progress = DownloadProgress::default();
    // A window that stopped listening only misses the bar.
    update
        .download_and_install(
            |chunk, total| {
                if let Some(step) = progress.add(chunk, total) {
                    let _ = on_step.send(step);
                }
            },
            || {
                let _ = on_step.send(InstallStep::Install);
            },
        )
        .await?;
    #[cfg(target_os = "macos")]
    open_bundle_to_all();
    app.restart()
}

/// Lets every user read and run the new bundle again: the updater moves it into place from
/// a private temporary folder, whose mode it keeps. Best effort: the app runs either way.
#[cfg(target_os = "macos")]
fn open_bundle_to_all() {
    use std::os::unix::fs::PermissionsExt;
    let bundle = std::env::current_exe()
        .ok()
        .and_then(|exe| tauri_plugin_updater::extract_path_from_executable(&exe).ok());
    if let Some(bundle) = bundle {
        let _ = std::fs::set_permissions(bundle, std::fs::Permissions::from_mode(0o755));
    }
}

/// Opens the release page of `version` in the browser: what is new, and for a Linux build
/// that does not install, the packages to download. Off the UI thread: opening a browser
/// can wait on another process (up to a second on a Linux AppImage).
#[tauri::command]
pub(crate) async fn open_release_page(version: String) -> Result<(), UpdateFailure> {
    let failure = |error: String| UpdateFailure {
        kind: "other",
        message: error,
    };
    let version = Version::parse(&version).map_err(|error| failure(error.to_string()))?;
    blocking(move || {
        crate::commands::open::open_in_browser(&release_page(&version.to_string()))
            .map_err(|error| failure(error.to_string()))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).expect("version")
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        assert!(is_newer(&version("4.6.0"), &version("4.6.1")));
        assert!(is_newer(&version("4.9.0"), &version("4.10.0")));
        assert!(is_newer(&version("4.6.0-dev.1"), &version("4.6.0-dev.2")));
        assert!(is_newer(&version("4.6.0-dev.2"), &version("4.6.0")));
        assert!(!is_newer(&version("4.6.0"), &version("4.6.0")));
        assert!(!is_newer(&version("4.6.1"), &version("4.6.0")));
        assert!(!is_newer(&version("4.6.0"), &version("4.6.0-dev.2")));
    }

    #[test]
    fn the_progress_moves_at_each_percent_or_once_when_the_size_is_unknown() {
        let download = |received, total| Some(InstallStep::Download { received, total });
        let mut known = DownloadProgress::default();
        assert_eq!(known.add(5, Some(1000)), download(5, Some(1000)));
        assert_eq!(known.add(4, Some(1000)), None, "still 0 %");
        assert_eq!(known.add(1, Some(1000)), download(10, Some(1000)));
        assert_eq!(known.add(990, Some(1000)), download(1000, Some(1000)));
        let mut unknown = DownloadProgress::default();
        assert_eq!(unknown.add(5, None), download(5, None));
        assert_eq!(unknown.add(5, None), None);
        assert_eq!(
            serde_json::to_value(InstallStep::Install).expect("json"),
            serde_json::json!({ "step": "install" })
        );
    }

    #[test]
    fn the_offer_links_to_the_release_page() {
        let page = "https://github.com/Lulu300/formwork/releases/tag/v4.6.1";
        let installs = offer("4.6.1", true);
        assert_eq!(installs.notes_url, page);
        assert!(installs.installs);
        let links = offer("4.6.1", false);
        assert_eq!(links.notes_url, page);
        assert!(!links.installs);
    }

    #[test]
    fn linux_installs_only_a_deb_or_an_appimage() {
        for bundle in [None, Some(BundleType::App), Some(BundleType::Nsis)] {
            assert!(installs_as(false, bundle));
        }
        assert!(installs_as(true, Some(BundleType::Deb)));
        assert!(installs_as(true, Some(BundleType::AppImage)));
        // A development build, or a package the updater would replace with the wrong format.
        assert!(!installs_as(true, None));
        assert!(!installs_as(true, Some(BundleType::Rpm)));
    }
}
