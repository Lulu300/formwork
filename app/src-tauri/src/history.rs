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
mod tests {
    use super::*;

    #[test]
    fn a_cleared_history_no_longer_makes_its_files_openable() {
        let home = tempfile::tempdir().expect("home");
        let input = home.path().join("spec.md");
        update(home.path(), |entries| {
            entries.push(entry(&input, "corp", 1))
        })
        .expect("record");
        let openable = OpenablePaths::default();
        let entries = read(home.path());
        shown_recents(&openable, &entries, &latest_by_input(&entries), 5);
        assert!(openable.check(&input).is_ok());

        clear(home.path(), &openable).expect("clear");
        assert!(read(home.path()).is_empty());
        assert!(openable.check(&input).is_err());
    }

    fn entry(input: &Path, profile: &str, time: u64) -> Entry {
        Entry {
            input: input.to_path_buf(),
            time,
            profile: profile.into(),
            lang: "fr".into(),
            formats: vec![Format::Docx],
            output: input.with_extension("docx"),
            pdf: None,
            review: None,
            html: None,
            pdf_engine: None,
            theme: None,
            values: IndexMap::new(),
            allow_missing: false,
            pdf_error: None,
            state: FileState::of(input).unwrap_or(FileState {
                size: 0,
                modified: 0,
            }),
        }
    }

    /// A conversion of `input` with every other setting at its default.
    fn asked(input: &Path) -> ConvertRequest {
        ConvertRequest {
            input: input.to_path_buf(),
            ..ConvertRequest::default()
        }
    }

    #[test]
    fn the_history_is_written_atomically_and_read_back() {
        let home = tempfile::tempdir().expect("home");
        assert!(read(home.path()).is_empty());
        let first = entry(Path::new("/work/a.md"), "corp", 1);
        update(home.path(), |entries| entries.push(first.clone())).expect("write");
        assert_eq!(read(home.path()), vec![first]);
        // Only the history file is left: the temporary file was renamed over it.
        let names: Vec<_> = fs::read_dir(home.path())
            .expect("folder")
            .map(|item| item.expect("item").file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("history.json")]);
    }

    #[test]
    fn an_unreadable_history_counts_as_empty() {
        let home = tempfile::tempdir().expect("home");
        fs::write(path(home.path()), "not json").expect("file");
        assert!(read(home.path()).is_empty());
    }

    #[test]
    fn the_history_keeps_the_newest_conversions() {
        let home = tempfile::tempdir().expect("home");
        update(home.path(), |entries| {
            for n in 0..MAX_ENTRIES as u64 + 3 {
                entries.push(entry(Path::new("/work/a.md"), "corp", n));
            }
        })
        .expect("write");
        let kept = read(home.path());
        assert_eq!(kept.len(), MAX_ENTRIES);
        assert_eq!(kept[0].time, 3);
    }

    #[test]
    fn recent_files_are_the_last_conversion_of_each_file_newest_first() {
        let a = Path::new("/work/a.md");
        let b = Path::new("/work/b.md");
        let c = Path::new("/work/c.md");
        let entries = vec![
            entry(a, "corp", 1),
            entry(b, "corp", 2),
            entry(a, "memo", 3),
            entry(c, "corp", 4),
        ];
        let recents = recent(&latest_by_input(&entries), 2);
        assert_eq!(
            recents.iter().map(|e| e.time).collect::<Vec<_>>(),
            vec![4, 3]
        );
        assert_eq!(recents[1].profile, "memo");
        assert_eq!(recent(&latest_by_input(&entries), 10).len(), 3);
    }

    #[test]
    fn the_status_compares_the_input_with_its_state_after_the_conversion() {
        let work = tempfile::tempdir().expect("work");
        let input = work.path().join("a.md");
        fs::write(&input, "---\ntitle: A\n---\nText.\n").expect("input");
        // The write-back rewrites the input during the conversion; the state is taken
        // after it, so the file is up to date.
        fs::write(&input, "---\ntitle: A\nauthor: Me\n---\nText.\n").expect("write-back");
        let converted = entry(&input, "corp", 1);
        assert_eq!(converted.status(), Status::UpToDate);

        fs::write(&input, "---\ntitle: A\nauthor: Me\n---\nText, edited.\n").expect("edit");
        assert_eq!(converted.status(), Status::Modified);

        fs::remove_file(&input).expect("remove");
        assert_eq!(converted.status(), Status::Missing);
    }

    #[test]
    fn a_recorded_conversion_keeps_the_formats_and_files_written() {
        let home = tempfile::tempdir().expect("home");
        let input = home.path().join("a.md");
        fs::write(&input, "text").expect("input");
        let converted = Converted {
            output: home.path().join("a.docx"),
            images: vec![],
            review: None,
            profile: "corp".into(),
            lang: "fr".into(),
            input_updated: true,
            pdf: None,
            pdf_engine: None,
            pdf_error: None,
            html: None,
            theme: None,
        };
        record(home.path(), &asked(&input), &converted).expect("record");
        let with_pdf = Converted {
            pdf: Some(home.path().join("a.pdf")),
            ..converted.clone()
        };
        record(home.path(), &asked(&input), &with_pdf).expect("record");

        let entries = read(home.path());
        assert_eq!(entries[0].formats, vec![Format::Docx]);
        assert_eq!(entries[1].formats, vec![Format::Docx, Format::Pdf]);
        assert_eq!(entries[1].output, converted.output);
        assert_eq!(
            (entries[1].profile.as_str(), entries[1].lang.as_str()),
            ("corp", "fr")
        );
        assert_eq!(Some(entries[1].state), FileState::of(&input));
        assert_eq!(
            profile_uses(&entries),
            vec![ProfileUse {
                profile: "corp".into(),
                count: 2
            }]
        );
    }

    #[test]
    fn only_the_files_written_are_recorded_and_a_pdf_made_apart_joins_its_conversion() {
        let home = tempfile::tempdir().expect("home");
        let input = home.path().join("a.md");
        fs::write(&input, "text").expect("input");
        let docx = home.path().join("a.docx");
        let converted = Converted {
            output: docx.clone(),
            images: vec![],
            review: None,
            profile: "corp".into(),
            lang: "fr".into(),
            input_updated: false,
            pdf: None,
            pdf_engine: None,
            pdf_error: None,
            html: None,
            theme: None,
        };
        // A document alone records only its format.
        record(home.path(), &asked(&input), &converted).expect("record");
        assert_eq!(read(home.path())[0].formats, vec![Format::Docx]);

        // A PDF exported apart joins the newest conversion of its DOCX, once.
        let pdf = home.path().join("a.pdf");
        record_pdf(home.path(), &docx, &pdf, Some("libreoffice")).expect("PDF");
        record_pdf(home.path(), &docx, &pdf, Some("libreoffice")).expect("PDF again");
        let entry = &read(home.path())[0];
        assert_eq!(entry.formats, vec![Format::Docx, Format::Pdf]);
        assert_eq!(entry.pdf.as_deref(), Some(pdf.as_path()));

        // A Word input is its own DOCX; a PDF alone records only the PDF.
        let word = home.path().join("b.docx");
        fs::write(&word, "x").expect("word");
        let only_pdf = Converted {
            output: home.path().join("b.pdf"),
            pdf: Some(home.path().join("b.pdf")),
            ..converted.clone()
        };
        record(home.path(), &asked(&word), &only_pdf).expect("record");
        assert_eq!(read(home.path())[1].formats, vec![Format::Pdf]);
        let to_markdown = Converted {
            output: home.path().join("b.md"),
            ..converted
        };
        record(home.path(), &asked(&word), &to_markdown).expect("record");
        record_pdf(home.path(), &word, &home.path().join("b.pdf"), None).expect("PDF");
        assert_eq!(read(home.path())[2].formats, vec![Format::Md, Format::Pdf]);
    }

    #[test]
    fn a_failed_pdf_is_recorded_until_a_pdf_of_the_document_is_made() {
        let home = tempfile::tempdir().expect("home");
        let input = home.path().join("a.md");
        fs::write(&input, "text").expect("input");
        let docx = home.path().join("a.docx");
        let failure = Error::Io(std::io::Error::other("the engine stopped"));
        let partial = Converted {
            output: docx.clone(),
            images: vec![],
            review: None,
            profile: "corp".into(),
            lang: "fr".into(),
            input_updated: false,
            pdf: None,
            pdf_engine: None,
            pdf_error: Some(formwork_ops::PdfError::from(&failure)),
            html: None,
            theme: None,
        };
        // The PDF was asked for and failed: the entry says so, with the error key, and
        // keeps it in the file, so a restart still knows.
        record(home.path(), &asked(&input), &partial).expect("record");
        let entries = read(home.path());
        assert_eq!(entries[0].formats, vec![Format::Docx, Format::Pdf]);
        assert_eq!(entries[0].pdf, None);
        assert_eq!(entries[0].pdf_error.as_deref(), Some(failure.text().key()));
        assert!(pdf_failed(&entries, &docx));
        assert!(!pdf_failed(&entries, &home.path().join("other.docx")));
        let recent = serde_json::to_value(Recent::from(entries[0].clone())).expect("JSON");
        assert_eq!(recent["pdf_error"], failure.text().key());

        // "Retry the PDF" failed again: the entry keeps the new key.
        record_pdf_failure(home.path(), &docx, "pdf.failed").expect("failure");
        assert_eq!(
            read(home.path())[0].pdf_error.as_deref(),
            Some("pdf.failed")
        );

        // A PDF made at last ends the failure.
        let pdf = home.path().join("a.pdf");
        record_pdf(home.path(), &docx, &pdf, Some("word")).expect("PDF");
        let entries = read(home.path());
        assert_eq!(entries[0].pdf_error, None);
        assert_eq!(entries[0].pdf.as_deref(), Some(pdf.as_path()));
        assert_eq!(entries[0].formats, vec![Format::Docx, Format::Pdf]);
        assert!(!pdf_failed(&entries, &docx));
    }

    #[test]
    fn a_theme_conversion_records_its_web_page_and_the_source_of_its_pdf() {
        let home = tempfile::tempdir().expect("home");
        let input = home.path().join("a.md");
        fs::write(&input, "text").expect("input");
        let html = home.path().join("a.html");
        let failure = Error::Io(std::io::Error::other("the theme helper stopped"));
        // A built-in theme: a web page, and a theme PDF that failed beside it (D18).
        let partial = Converted {
            output: html.clone(),
            images: vec![],
            review: None,
            profile: String::new(),
            lang: "en".into(),
            input_updated: false,
            pdf: None,
            pdf_engine: Some("theme".into()),
            pdf_error: Some(formwork_ops::PdfError::from(&failure)),
            html: Some(html.clone()),
            theme: Some("paper".into()),
        };
        // The values typed in the form come back for a retry, with `allow_missing`.
        let mut request = asked(&input);
        request.values.insert("title".into(), "Notes".into());
        request.allow_missing = true;
        record(home.path(), &request, &partial).expect("record");
        let entry = &read(home.path())[0];
        assert_eq!(entry.formats, vec![Format::Pdf, Format::Html]);
        assert_eq!(entry.pdf_engine.as_deref(), Some("theme"));
        assert_eq!(entry.theme.as_deref(), Some("paper"));
        assert_eq!(entry.values.get("title").map(String::as_str), Some("Notes"));
        assert!(entry.allow_missing);
        assert_eq!(Recent::from(entry.clone()).existing, Vec::<PathBuf>::new());

        // "Retry the PDF" of a theme PDF joins the conversion of the Markdown input.
        assert!(pdf_failed(&read(home.path()), &input));
        let pdf = home.path().join("a.pdf");
        fs::write(&pdf, "%PDF").expect("PDF");
        fs::write(&html, "<html>").expect("page");
        record_pdf(home.path(), &input, &pdf, Some("theme")).expect("PDF");
        let entry = &read(home.path())[0];
        assert_eq!(entry.pdf.as_deref(), Some(pdf.as_path()));
        assert_eq!(entry.pdf_error, None);
        assert!(entry.values.is_empty() && !entry.allow_missing);
        assert_eq!(Recent::from(entry.clone()).existing, vec![html, pdf]);

        // A Word document with a web page beside it records the three formats.
        let both = Converted {
            output: home.path().join("a.docx"),
            pdf: Some(home.path().join("a.pdf")),
            pdf_engine: Some("libreoffice".into()),
            pdf_error: None,
            html: Some(home.path().join("a.html")),
            theme: None,
            profile: "acme-report".into(),
            ..partial
        };
        // Typed values stay out of the history once no theme PDF waits for a retry.
        let mut typed = asked(&input);
        typed.values.insert("author".into(), "Jeanne".into());
        record(home.path(), &typed, &both).expect("record");
        let entry = &read(home.path())[1];
        assert_eq!(entry.formats, vec![Format::Docx, Format::Pdf, Format::Html]);
        assert_eq!(entry.pdf_engine.as_deref(), Some("libreoffice"));
        assert!(entry.values.is_empty() && !entry.allow_missing);
    }

    #[test]
    fn a_history_written_before_pdf_failures_were_recorded_still_reads() {
        let home = tempfile::tempdir().expect("home");
        let old = r#"[{"input":"/work/a.md","time":1,"profile":"corp","lang":"fr","formats":["docx"],"output":"/work/a.docx","pdf":null,"review":null,"state":{"size":1,"modified":2}}]"#;
        fs::write(path(home.path()), old).expect("file");
        let entries = read(home.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].pdf_error, None);
    }

    #[test]
    fn a_file_is_located_only_at_an_existing_markdown_or_word_file() {
        let home = tempfile::tempdir().expect("home");
        let gone = home.path().join("a.md");
        update(home.path(), |entries| entries.push(entry(&gone, "corp", 1))).expect("write");
        let text = home.path().join("notes.txt");
        fs::write(&text, "x").expect("text");
        let app = home.path().join("Tool.app");
        fs::create_dir(&app).expect("bundle");
        let folder_named_md = home.path().join("folder.md");
        fs::create_dir(&folder_named_md).expect("folder");
        for refused in [
            &text,
            &app,
            &folder_named_md,
            &home.path().join("missing.md"),
        ] {
            assert!(
                relocate(home.path(), &gone, refused).is_err(),
                "{}",
                refused.display()
            );
        }
        assert_eq!(read(home.path())[0].input, gone);

        let moved = home.path().join("moved.md");
        fs::write(&moved, "x").expect("moved");
        relocate(home.path(), &gone, &moved).expect("locate");
        assert_eq!(read(home.path())[0].input, moved);
    }

    #[test]
    fn profiles_are_counted_most_used_first() {
        let a = Path::new("/work/a.md");
        let entries = vec![
            entry(a, "memo", 1),
            entry(a, "corp", 2),
            entry(a, "corp", 3),
        ];
        let uses = profile_uses(&entries);
        assert_eq!(uses[0].profile, "corp");
        assert_eq!((uses[1].profile.as_str(), uses[1].count), ("memo", 1));
    }
}
