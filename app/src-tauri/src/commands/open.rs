//! Which files the window may open or reveal, and opening them with the OS.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use formwork_ops::{Converted, Error, message};
use tauri::State;

use crate::commands::{CommandError, UiLanguage};
use crate::memory::blocking;

/// The files the window may open or reveal, so a compromised webview cannot launch
/// arbitrary files: those of the last conversion, the newest template copied or inspected,
/// the files of the conversions in the history, and the files listed in pinned folders. A
/// clone shares the files.
#[derive(Debug, Clone, Default)]
pub struct OpenablePaths(pub(super) Arc<Mutex<Openable>>);

/// How many listed files [`OpenablePaths`] keeps before it drops the older ones.
pub(super) const MAX_LISTED: usize = 10_000;

/// What [`OpenablePaths`] holds.
#[derive(Debug, Default)]
pub(super) struct Openable {
    conversion: Vec<PathBuf>,
    /// The DOCX of the last conversion: its output, or its Word input.
    docx: Option<PathBuf>,
    template: Option<PathBuf>,
    history: HashSet<PathBuf>,
    pub(super) listed: HashSet<PathBuf>,
}

impl OpenablePaths {
    /// Replaces the openable files of a conversion with its input and outputs; the template
    /// stays.
    pub(super) fn remember(&self, input: PathBuf, converted: &Converted) {
        let docx = [&converted.output, &input]
            .into_iter()
            .find(|path| is_docx(path))
            .cloned();
        let mut paths = vec![input, converted.output.clone()];
        paths.extend(converted.pdf.iter().cloned());
        paths.extend(converted.html.iter().cloned());
        paths.extend(converted.review.iter().cloned());
        paths.extend(converted.images.iter().cloned());
        let mut openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        openable.conversion = paths;
        openable.docx = docx;
    }

    /// Adds the files of a PDF exported after the last conversion (D18), from its DOCX or
    /// from the theme, to its openable files.
    pub(super) fn add(&self, converted: &Converted) {
        let mut openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for path in converted.pdf.iter().chain([&converted.output]) {
            if !openable.conversion.contains(path) {
                openable.conversion.push(path.clone());
            }
        }
    }

    /// Makes a written template the openable one, in place of the previous template.
    pub(crate) fn allow(&self, path: PathBuf) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .template = Some(path);
    }

    /// Makes the files of the history the openable ones, in place of the previous history.
    pub(crate) fn allow_history(&self, paths: impl IntoIterator<Item = PathBuf>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .history = paths.into_iter().collect();
    }

    /// Adds files listed in a pinned folder, or a Markdown starter the window wrote, to the
    /// openable ones.
    pub(crate) fn allow_listed(&self, paths: impl IntoIterator<Item = PathBuf>) {
        let paths: Vec<PathBuf> = paths.into_iter().collect();
        let mut openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // When this listing would pass the cap, the older listings go first; the window
        // lists the folder it shows again.
        if openable.listed.len() + paths.len() > MAX_LISTED {
            openable.listed.clear();
            openable.listed.shrink_to_fit();
        }
        openable.listed.extend(paths);
    }

    /// Accepts the DOCX of the last conversion, the one its PDF comes from: another file
    /// of that conversion is [`Error::Unsupported`], any other path an [`Error::Usage`].
    pub(super) fn check_docx(&self, path: &Path) -> Result<(), Error> {
        let openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if openable.docx.as_deref() == Some(path) {
            Ok(())
        } else if openable.conversion.iter().any(|known| known == path) {
            Err(Error::Unsupported(message::unsupported_extension(
                path.display(),
            )))
        } else {
            Err(Error::Usage(message::usage_not_openable(path.display())))
        }
    }

    /// Accepts a file of the last conversion, the newest template, a file of the history
    /// or a file listed in a pinned folder; any other path is an [`Error::Usage`].
    pub(crate) fn check(&self, path: &Path) -> Result<(), Error> {
        let openable = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if openable
            .conversion
            .iter()
            .chain(&openable.template)
            .any(|known| known == path)
            || openable.history.contains(path)
            || openable.listed.contains(path)
        {
            return Ok(());
        }
        Err(Error::Usage(message::usage_not_openable(path.display())))
    }
}

/// Opens a file of a conversion or of a pinned folder with its default app.
#[tauri::command]
pub(crate) async fn open_path(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    path: PathBuf,
) -> Result<(), CommandError> {
    ui.value(openable.check(&path))?;
    let ui = ui.inner().clone();
    blocking(move || {
        open_with_default_app(&path).map_err(|error| CommandError::open(error, ui.get()))
    })
    .await
}

/// Opens `path`, a file or a folder, with its default app; from an AppImage the app gets
/// the user's environment, not the AppImage's (PDF-11).
pub(super) fn open_with_default_app(path: &Path) -> Result<(), tauri_plugin_opener::Error> {
    #[cfg(target_os = "linux")]
    if formwork_core::appimage::running() {
        path.metadata()?;
        return xdg_open(path.as_os_str());
    }
    tauri_plugin_opener::open_path(path, None::<&str>)
}

/// Opens `url` in the default browser; from an AppImage the browser gets the user's
/// environment, not the AppImage's (PDF-11).
pub(crate) fn open_in_browser(url: &str) -> Result<(), tauri_plugin_opener::Error> {
    #[cfg(target_os = "linux")]
    if formwork_core::appimage::running() {
        return xdg_open(url.as_ref());
    }
    tauri_plugin_opener::open_url(url, None::<&str>)
}

/// Opens `target` through the desktop's `xdg-open` in the user's environment, which the
/// opener plugin cannot set. Fails when `xdg-open` fails within a second; past that it
/// is left running, since it can wait for the app it started.
#[cfg(target_os = "linux")]
fn xdg_open(target: &std::ffi::OsStr) -> Result<(), tauri_plugin_opener::Error> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let mut child = formwork_core::appimage::user_environment(&mut Command::new("xdg-open"))
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(1);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            return Err(std::io::Error::other(format!("xdg-open failed ({status})")).into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Shows a file of a conversion or of a pinned folder in the OS file manager.
#[tauri::command]
pub(crate) async fn reveal_path(
    ui: State<'_, UiLanguage>,
    openable: State<'_, OpenablePaths>,
    path: PathBuf,
) -> Result<(), CommandError> {
    ui.value(openable.check(&path))?;
    let ui = ui.inner().clone();
    blocking(move || {
        tauri_plugin_opener::reveal_item_in_dir(path)
            .map_err(|error| CommandError::open(error, ui.get()))
    })
    .await
}

/// Whether `path` names a Word document by its extension, as `formwork-ops` reads it.
fn is_docx(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("docx") || extension.eq_ignore_ascii_case("docm")
        })
}
