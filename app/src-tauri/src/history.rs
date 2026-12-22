//! The conversion history of the app (SPEC §14, V3 D20): `history.json` next to
//! `settings.json`. It feeds the recent files of the home page, the status of the files in
//! pinned folders and the "most used" profiles of the picker. Only the app writes it; the
//! CLI and the MCP server never read it.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use formwork_ops::{ConvertRequest, Converted, Error, Format};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::open::OpenablePaths;
use crate::commands::{CommandError, UiLanguage};
use crate::json_file;
use crate::memory::blocking;
use crate::settings::SettingsFile;

/// The most conversions the history keeps; the oldest go first.
const MAX_ENTRIES: usize = 500;

/// Read, change and write the history one command at a time.
static WRITING: Mutex<()> = Mutex::new(());

/// One conversion done in the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    /// The file converted.
    pub input: PathBuf,
    /// When, in milliseconds since the Unix epoch.
    pub time: u64,
    /// The profile used.
    pub profile: String,
    /// The language of its variant, e.g. `fr`.
    pub lang: String,
    /// The formats asked for: the document format first, then PDF, then the web page.
    pub formats: Vec<Format>,
    /// The document written, else the PDF, else the web page.
    pub output: PathBuf,
    /// The PDF, when one was written.
    pub pdf: Option<PathBuf>,
    /// The review file of a Word input, when one was written.
    pub review: Option<PathBuf>,
    /// The web page, when one was written (4.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<PathBuf>,
    /// What made the PDF, or was to make the PDF that failed: `word`, `libreoffice` or
    /// `theme`, so the lists say "PDF (Word)" or "PDF (thème)" and "Retry the PDF" uses the
    /// same source. `None` without a PDF, and in a history written before 4.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf_engine: Option<String>,
    /// The built-in theme used instead of a profile; `profile` is then empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// The field values the conversion was given, kept only while its theme PDF failed, so
    /// that the theme PDF made again from the Markdown shows the same fields. Empty
    /// otherwise, and in a history written before 4.1.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub values: IndexMap<String, String>,
    /// The conversion ran with required fields left empty (`allow_missing`); kept, like
    /// `values`, only while its theme PDF failed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_missing: bool,
    /// The catalog key of the error of a PDF asked for that failed (D18), e.g. `pdf.failed`,
    /// until a PDF of the document is made; `None` when no PDF failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf_error: Option<String>,
    /// The input right after the conversion, write-back included, so a file is "modified"
    /// only when it changed since.
    pub state: FileState,
}

/// What tells whether a file changed: its size and modification time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FileState {
    /// Size in bytes.
    pub size: u64,
    /// Nanoseconds since the Unix epoch.
    pub modified: u64,
}

impl FileState {
    /// The state of the file at `path`; `None` when it cannot be read.
    pub(crate) fn of(path: &Path) -> Option<Self> {
        Self::from_metadata(&fs::metadata(path).ok()?)
    }

    /// The state of a file read as `metadata`; `None` for anything else.
    pub(crate) fn from_metadata(metadata: &fs::Metadata) -> Option<Self> {
        if !metadata.is_file() {
            return None;
        }
        let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            size: metadata.len(),
            modified: u64::try_from(modified.as_nanos()).unwrap_or(u64::MAX),
        })
    }
}

/// Where a converted file stands against its last conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    /// Unchanged since the conversion.
    UpToDate,
    /// Changed since the conversion.
    Modified,
    /// Moved or deleted.
    Missing,
}

impl Entry {
    /// Where the input stands now against this conversion.
    pub(crate) fn status(&self) -> Status {
        self.status_of(FileState::of(&self.input))
    }

    /// [`Entry::status`] when the input is now in `state` (`None`: missing), e.g. read
    /// with the listing of its folder.
    pub(crate) fn status_of(&self, state: Option<FileState>) -> Status {
        match state {
            None => Status::Missing,
            Some(state) if state == self.state => Status::UpToDate,
            Some(_) => Status::Modified,
        }
    }

    /// The files the conversion wrote: the document (or PDF or web page alone), the PDF,
    /// the web page, the review file.
    fn written(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.output)
            .chain(&self.pdf)
            .chain(self.html.iter().filter(|html| **html != self.output))
            .chain(&self.review)
    }

    /// Every file of the conversion: the input, then the files written.
    fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.input).chain(self.written())
    }

    /// Whether `source` is what this conversion's PDF comes from: its DOCX (its document,
    /// or its Word input), or its Markdown input for a theme PDF.
    fn has_source(&self, source: &Path) -> bool {
        self.output == source || self.input == source
    }
}

/// The last conversion of a file as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Recent {
    /// The conversion.
    #[serde(flatten)]
    pub entry: Entry,
    /// Where its input stands now.
    pub status: Status,
    /// The files written that still exist.
    pub existing: Vec<PathBuf>,
}

impl From<Entry> for Recent {
    fn from(entry: Entry) -> Self {
        let existing = entry
            .written()
            .filter(|path| path.is_file())
            .cloned()
            .collect();
        Self {
            status: entry.status(),
            existing,
            entry,
        }
    }
}

/// How many conversions used a profile, for the "most used" profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ProfileUse {
    /// The profile id.
    pub profile: String,
    /// How many conversions used it.
    pub count: usize,
}

/// The history file of the Formwork folder `home`.
pub(crate) fn path(home: &Path) -> PathBuf {
    home.join("history.json")
}

/// The conversions, oldest first. A missing or unreadable file is an empty history: it is
/// a convenience, and the next conversion starts it again.
pub(crate) fn read(home: &Path) -> Vec<Entry> {
    json_file::read(&path(home)).unwrap_or_default()
}

/// Changes the history with `change` and writes it back.
fn update(home: &Path, change: impl FnOnce(&mut Vec<Entry>)) -> Result<(), Error> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut entries = read(home);
    change(&mut entries);
    let excess = entries.len().saturating_sub(MAX_ENTRIES);
    entries.drain(..excess);
    json_file::write(&path(home), &entries)
}

/// Adds the conversion `request` asked for, with the files it wrote, the values of a theme
/// PDF that failed and the state of its input now, after the write-back. A PDF that failed is recorded as asked
/// for, with its error and the engine it was asked of.
pub(crate) fn record(
    home: &Path,
    request: &ConvertRequest,
    converted: &Converted,
) -> Result<(), Error> {
    let input = request.input.clone();
    let theme_retry =
        converted.pdf_error.is_some() && converted.pdf_engine.as_deref() == Some("theme");
    let state = FileState::of(&input)
        .ok_or_else(|| Error::Io(std::io::Error::from(ErrorKind::NotFound)))?;
    let formats = asked_formats(converted);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        });
    let entry = Entry {
        input,
        time,
        profile: converted.profile.clone(),
        lang: converted.lang.clone(),
        formats,
        output: converted.output.clone(),
        pdf: converted.pdf.clone(),
        review: converted.review.clone(),
        html: converted.html.clone(),
        pdf_engine: converted.pdf_engine.clone(),
        theme: converted.theme.clone(),
        // Only a theme PDF to make again needs them: they stay out of the history otherwise.
        values: if theme_retry {
            request.values.clone()
        } else {
            IndexMap::new()
        },
        allow_missing: theme_retry && request.allow_missing,
        pdf_error: converted
            .pdf_error
            .as_ref()
            .map(|failure| failure.text.key().to_owned()),
        state,
    };
    update(home, |entries| entries.push(entry))
}

/// The formats a conversion asked for: the document, unless only a PDF or a web page was
/// asked for, then the PDF when it was written or failed, then the web page.
fn asked_formats(converted: &Converted) -> Vec<Format> {
    let mut formats = Vec::new();
    // A PDF or a web page alone is the output, and `format_of` refuses it.
    formats.extend(formwork_ops::format_of(&converted.output).ok());
    if converted.pdf.is_some() || converted.pdf_error.is_some() {
        formats.push(Format::Pdf);
    }
    if converted.html.is_some() {
        formats.push(Format::Html);
    }
    formats
}

/// Adds a PDF exported apart (the second step of a conversion, or "Retry the PDF") by
/// `engine` to the newest conversion whose document or input is `source` (see
/// [`Entry::has_source`]); an earlier PDF failure of that conversion is over, and the
/// values kept for its retry go.
pub(crate) fn record_pdf(
    home: &Path,
    source: &Path,
    pdf: &Path,
    engine: Option<&str>,
) -> Result<(), Error> {
    update_pdf(home, source, |entry| {
        entry.pdf = Some(pdf.to_path_buf());
        entry.pdf_engine = engine.map(str::to_owned);
        entry.pdf_error = None;
        // No PDF waits for a retry any more: the typed values leave the history.
        entry.values.clear();
        entry.allow_missing = false;
    })
}

/// Says that the PDF of `source` failed with the error `key`, exported apart (the second
/// step of a conversion, or "Retry the PDF"): the newest conversion of `source` keeps it,
/// so the home page offers "Retry the PDF" after a restart.
pub(crate) fn record_pdf_failure(home: &Path, source: &Path, key: &str) -> Result<(), Error> {
    update_pdf(home, source, |entry| entry.pdf_error = Some(key.to_owned()))
}

/// Changes the newest conversion whose document or input is `source` with `change`, and
/// adds PDF to the formats it asked for.
fn update_pdf(home: &Path, source: &Path, change: impl FnOnce(&mut Entry)) -> Result<(), Error> {
    update(home, |entries| {
        if let Some(entry) = entries
            .iter_mut()
            .rev()
            .find(|entry| entry.has_source(source))
        {
            change(entry);
            if !entry.formats.contains(&Format::Pdf) {
                entry.formats.push(Format::Pdf);
            }
        }
    })
}

/// Whether the newest conversion of `source` (its document or its input) has a PDF that
/// failed: "Retry the PDF" may then export it, after a restart too.
pub(crate) fn pdf_failed(entries: &[Entry], source: &Path) -> bool {
    entries
        .iter()
        .rev()
        .find(|entry| entry.has_source(source))
        .is_some_and(|entry| entry.pdf_error.is_some())
}

/// The last conversion of each file, newest first: one reverse scan of `entries`, which
/// are in the order of the conversions.
pub(crate) fn latest_by_input(entries: &[Entry]) -> Vec<&Entry> {
    let mut seen = HashSet::new();
    entries
        .iter()
        .rev()
        .filter(|entry| seen.insert(entry.input.as_path()))
        .collect()
}

/// The first `limit` of `latest` ([`latest_by_input`]): the files converted last.
pub(crate) fn recent(latest: &[&Entry], limit: usize) -> Vec<Entry> {
    latest
        .iter()
        .take(limit)
        .map(|entry| (*entry).clone())
        .collect()
}

/// How many conversions used each profile, most used first, then by id.
pub(crate) fn profile_uses(entries: &[Entry]) -> Vec<ProfileUse> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries {
        *counts.entry(&entry.profile).or_default() += 1;
    }
    let mut uses: Vec<ProfileUse> = counts
        .into_iter()
        .map(|(profile, count)| ProfileUse {
            profile: profile.to_owned(),
            count,
        })
        .collect();
    uses.sort_by_key(|used| std::cmp::Reverse(used.count));
    uses
}

/// Lets the window open the files of every conversion of the history.
fn allow_all(openable: &OpenablePaths, entries: &[Entry]) {
    openable.allow_history(entries.iter().flat_map(Entry::paths).cloned());
}

/// The last conversion of the `limit` files converted last, newest first, with their
/// status. Their files can then be opened.
#[tauri::command]
pub(crate) async fn recent_files(
    file: State<'_, SettingsFile>,
    openable: State<'_, OpenablePaths>,
    limit: usize,
) -> Result<Vec<Recent>, CommandError> {
    let (file, openable) = (file.inner().clone(), openable.inner().clone());
    Ok(blocking(move || {
        let entries = read(file.home());
        shown_recents(&openable, &entries, &latest_by_input(&entries), limit)
    })
    .await)
}

/// [`recent_files`] of `entries` already read, whose last conversions are `latest`
/// ([`latest_by_input`]): the files of the history become openable.
pub(crate) fn shown_recents(
    openable: &OpenablePaths,
    entries: &[Entry],
    latest: &[&Entry],
    limit: usize,
) -> Vec<Recent> {
    allow_all(openable, entries);
    recent(latest, limit)
        .into_iter()
        .map(Recent::from)
        .collect()
}

/// How many conversions used each profile, most used first: the "most used" profiles of
/// the picker.
#[tauri::command]
pub(crate) async fn most_used_profiles(
    file: State<'_, SettingsFile>,
) -> Result<Vec<ProfileUse>, CommandError> {
    let file = file.inner().clone();
    Ok(blocking(move || profile_uses(&read(file.home()))).await)
}

/// Removes every conversion of `input` from the history ("Remove from list").
#[tauri::command]
pub(crate) async fn forget_file(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    input: PathBuf,
) -> Result<(), CommandError> {
    let (ui, file) = (ui.inner().clone(), file.inner().clone());
    blocking(move || {
        ui.value(update(file.home(), |entries| {
            entries.retain(|entry| entry.input != input);
        }))
    })
    .await
}

/// Says that `from` now lives at `to` ("Locate…"): its conversions follow it.
#[tauri::command]
pub(crate) async fn relocate_file(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    from: PathBuf,
    to: PathBuf,
) -> Result<(), CommandError> {
    let (ui, file) = (ui.inner().clone(), file.inner().clone());
    blocking(move || ui.value(relocate(file.home(), &from, &to))).await
}

/// [`relocate_file`] in the Formwork folder `home`. The history files become openable, so
/// `to` must be an existing Markdown or Word file: any other path is refused.
fn relocate(home: &Path, from: &Path, to: &Path) -> Result<(), Error> {
    formwork_ops::format_of(to)?;
    if !to.is_file() {
        return Err(Error::Io(std::io::Error::from(ErrorKind::NotFound)));
    }
    update(home, |entries| {
        for entry in entries.iter_mut().filter(|entry| entry.input == from) {
            entry.input = to.to_path_buf();
        }
    })
}

/// Empties the history; its files can no longer be opened from it. The files stay on
/// disk.
#[tauri::command]
pub(crate) async fn clear_history(
    ui: State<'_, UiLanguage>,
    file: State<'_, SettingsFile>,
    openable: State<'_, OpenablePaths>,
) -> Result<(), CommandError> {
    let (ui, file, openable) = (
        ui.inner().clone(),
        file.inner().clone(),
        openable.inner().clone(),
    );
    blocking(move || ui.value(clear(file.home(), &openable))).await
}

/// [`clear_history`] in the Formwork folder `home`.
fn clear(home: &Path, openable: &OpenablePaths) -> Result<(), Error> {
    update(home, Vec::clear)?;
    allow_all(openable, &[]);
    Ok(())
}

#[cfg(test)]
mod tests;
