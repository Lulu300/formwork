//! Tauri commands: thin wrappers over `formwork-ops` and the OS opener. This file holds
//! what every command shares (the failure the window receives, the UI language) and the
//! commands about the app itself; the others are grouped by subject in the modules.
//!
//! Commands that touch the disk, a network share or the engine run on Tokio's blocking
//! pool ([`crate::memory::blocking`]), off the main thread and off the async workers, so
//! the window and the other commands stay responsive. They take their state as cheap
//! shared handles, cloned into the work.

use std::sync::{Arc, Mutex, PoisonError};

use formwork_ops::{Converted, Error, Language, Output, message};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::job::JobFailure;

pub(crate) mod app_settings;
pub(crate) mod convert;
pub(crate) mod document;
pub(crate) mod job;
pub(crate) mod open;
pub(crate) mod profiles_folder;
#[cfg(test)]
mod tests;

/// A failed command, as the window receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CommandError {
    /// Readable explanation, in the UI language. A technical detail comes last, under its
    /// own label ("Détail technique"), never inside the sentence (SPEC §11).
    pub message: String,
    /// The explanation without its technical detail. Only with a detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// What a library, the OS or an engine reported, kept as it is. Only with a detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// What failed, so the window can ask before trying again.
    pub kind: ErrorKind,
    /// The existing output file (`output_exists`) or profile id (`profile_exists`).
    pub subject: Option<String>,
}

/// The failures the window handles itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorKind {
    /// The output file exists: the window asks before converting again with `force`.
    OutputExists,
    /// The profile is installed: the window asks before importing again with `force`.
    ProfileExists,
    /// A newer request superseded this one: the window ignores it.
    Cancelled,
    /// Any other failure: the window shows its message.
    Other,
}

impl CommandError {
    /// `error` with its message in `language`.
    fn new(error: &Error, language: Language) -> Self {
        let (kind, subject) = match error {
            Error::OutputExists(path) => {
                (ErrorKind::OutputExists, Some(path.display().to_string()))
            }
            Error::ProfileExists(id) => (ErrorKind::ProfileExists, Some(id.clone())),
            _ if formwork_ops::Cancel::caused(error) => (ErrorKind::Cancelled, None),
            _ => (ErrorKind::Other, None),
        };
        Self::with_text(&error.text(), language, kind, subject)
    }

    /// A file that the OS could not open or reveal, with its message in `language`.
    fn open(error: tauri_plugin_opener::Error, language: Language) -> Self {
        let text = message::error_open(error);
        Self::with_text(&text, language, ErrorKind::Other, None)
    }

    /// `text` in `language`, with its technical detail apart.
    fn with_text(
        text: &message::Text,
        language: Language,
        kind: ErrorKind,
        subject: Option<String>,
    ) -> Self {
        let (summary, detail) = text.render_apart(language);
        let Some(detail) = detail else {
            return Self {
                message: summary,
                summary: None,
                detail: None,
                kind,
                subject,
            };
        };
        Self {
            message: message::error_with_detail(&summary, &detail).render(language),
            summary: Some(summary),
            detail: Some(detail),
            kind,
            subject,
        }
    }
}

/// The UI language: the commands return their warnings and errors in it. A clone shares
/// the language, so a command's work sees a change the window makes meanwhile.
#[derive(Debug, Clone, Default)]
pub struct UiLanguage(Arc<Mutex<Language>>);

impl UiLanguage {
    pub(crate) fn get(&self) -> Language {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `result` as the window receives it: its error in the UI language.
    pub(crate) fn value<T>(&self, result: Result<T, Error>) -> Result<T, CommandError> {
        result.map_err(|error| CommandError::new(&error, self.get()))
    }

    /// `result` as the window receives it: its warnings and error in the UI language.
    pub(crate) fn output<T>(
        &self,
        result: Result<Output<T>, Error>,
    ) -> Result<Output<T>, CommandError> {
        let output = self.value(result)?;
        Ok(output.in_language(self.get()))
    }

    /// A conversion as the window receives it: its warnings, error and PDF failure in the
    /// UI language.
    fn converted(
        &self,
        result: Result<Output<Converted>, Error>,
    ) -> Result<Output<Converted>, CommandError> {
        let converted = self.output(result)?;
        Ok(self.pdf_failure(converted))
    }

    /// `converted` with the failure of its PDF in the UI language.
    fn pdf_failure(&self, mut converted: Output<Converted>) -> Output<Converted> {
        if let Some(failure) = &mut converted.value.pdf_error {
            // The window shows the detail apart; without one, it shows the message alone.
            let (summary, detail) = failure.text.render_apart(self.get());
            failure.detail = detail.unwrap_or_else(|| summary.clone());
            failure.message = summary;
        }
        converted
    }

    /// The result of a job of the app's CLI ([`job::run_job`]) as the window receives it: its
    /// warnings and error in the UI language, as [`UiLanguage::output`] gives them.
    pub(crate) fn job<T>(
        &self,
        result: Result<Output<T>, JobFailure>,
    ) -> Result<Output<T>, CommandError> {
        let output = result.map_err(|failure| {
            CommandError::with_text(&failure.text, self.get(), failure.kind, failure.subject)
        })?;
        Ok(output.in_language(self.get()))
    }
}

/// The OS language as a BCP 47 tag (`fr-FR`), empty when unknown.
#[tauri::command]
pub(crate) fn locale() -> String {
    sys_locale::get_locale().unwrap_or_default()
}

/// The screens a measuring tour visits (`FORMWORK_TOUR`, `scripts/app-memory.sh --tour`);
/// `None` in a normal run.
#[tauri::command]
pub(crate) fn tour() -> Option<String> {
    std::env::var("FORMWORK_TOUR")
        .ok()
        .filter(|steps| !steps.is_empty())
}

/// The window size a screenshot asks for during a tour (`FORMWORK_WINDOW`, e.g. `900x600`
/// in logical pixels, `scripts/app-screenshots.sh`); `None` in a normal run.
pub(crate) fn tour_window() -> Option<(f64, f64)> {
    tour()?;
    window_size(&std::env::var("FORMWORK_WINDOW").ok()?)
}

/// A `WIDTHxHEIGHT` size in logical pixels; `None` when it is not one.
fn window_size(text: &str) -> Option<(f64, f64)> {
    let (width, height) = text.split_once('x')?;
    let size = (width.trim().parse().ok()?, height.trim().parse().ok()?);
    (size.0 > 0.0 && size.1 > 0.0).then_some(size)
}

/// Sets the language of the messages the commands return.
#[tauri::command]
pub(crate) fn set_language(ui: State<'_, UiLanguage>, language: Language) {
    *ui.0.lock().unwrap_or_else(PoisonError::into_inner) = language;
}

/// The version of the app, e.g. `3.0.0`.
#[tauri::command]
pub(crate) fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
