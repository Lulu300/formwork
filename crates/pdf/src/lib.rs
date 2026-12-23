//! PDF export through the engine chain: Microsoft Word, then LibreOffice, then ONLYOFFICE
//! (or Euro-Office). The PDF of a
//! theme is made from Markdown by the theme engine, not exported from a DOCX. Also draws
//! the pages of a PDF as images, for profile previews.
//! See SPEC §11 (`docs/spec/pdf.md`) and docs/pitfalls/PDF.md.
//!
//! Public library API: `formwork-core`, `formwork-docx`, `formwork-ops` and `formwork-pdf`
//! are the crates a library calls. Changes to them are listed under "Library API" in
//! `CHANGELOG.md`.

use std::fmt;
use std::path::Path;

use formwork_core::message::{self, Text};
use formwork_core::profile::PdfEngine;
use formwork_core::{Error, Output};

mod found;
mod libreoffice;
mod onlyoffice;
mod process;
mod raster;
mod skeleton;
mod version;
mod word;
#[cfg(any(target_os = "macos", test))]
mod word_macos;
#[cfg(any(windows, test))]
mod word_windows;
mod workspace;

pub use raster::{PageImages, page_images_owned};

/// A PDF engine Formwork can drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// Microsoft Word: COM on Windows, JXA on macOS.
    Word,
    /// LibreOffice, run headless.
    LibreOffice,
    /// The `x2t` converter of ONLYOFFICE Desktop Editors or Euro-Office, run headless.
    OnlyOffice,
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Engine::Word => "Word",
            Engine::LibreOffice => "LibreOffice",
            Engine::OnlyOffice => "ONLYOFFICE",
        })
    }
}

impl Engine {
    /// The engine in file names and results: `word`, `libreoffice` or `onlyoffice`.
    pub fn id(self) -> &'static str {
        match self {
            Engine::Word => "word",
            Engine::LibreOffice => "libreoffice",
            Engine::OnlyOffice => "onlyoffice",
        }
    }
}

/// The order `auto` tries the engines in: Word, whose PDF is the one of the template, then
/// LibreOffice, then ONLYOFFICE, which updates no field itself: it needs extra passes for
/// the TOC page numbers and leaves other page references as stored (PDF-15).
const AUTO_ORDER: [Engine; 3] = [Engine::Word, Engine::LibreOffice, Engine::OnlyOffice];

/// Removes the work folders that killed exports left in the temp folder, as the next export
/// of the same engine does: for the caller of a process that was killed. An engine that
/// another export uses now is left alone.
pub fn remove_killed_exports() {
    for engine in AUTO_ORDER {
        if let Some(_turn) = process::lock_if_free(engine) {
            let _ = workspace::remove_killed(&std::env::temp_dir(), engine);
        }
    }
}

/// The engines found on this computer, looked up now, so that an engine installed or
/// removed since the last call is seen. Exports reuse the answer.
pub fn available() -> Vec<Engine> {
    engines(
        word::search(),
        libreoffice::search().is_some(),
        onlyoffice::search().is_some(),
    )
}

/// The engines the last search found, for an export.
fn found() -> Vec<Engine> {
    engines(
        word::is_installed(),
        libreoffice::find().is_some(),
        onlyoffice::find().is_some(),
    )
}

/// The engines, in the order of [`Engine`], that `word`, `libreoffice` and `onlyoffice`
/// say are found.
fn engines(word: bool, libreoffice: bool, onlyoffice: bool) -> Vec<Engine> {
    [
        (Engine::Word, word),
        (Engine::LibreOffice, libreoffice),
        (Engine::OnlyOffice, onlyoffice),
    ]
    .into_iter()
    .filter_map(|(engine, found)| found.then_some(engine))
    .collect()
}

/// A warning about `engine` as found on this computer, for the engine list: ONLYOFFICE
/// with a font file missing from its font list (PDF-16). Checked when called, never in the
/// background.
pub fn engine_warning(engine: Engine) -> Option<Text> {
    match engine {
        Engine::OnlyOffice => onlyoffice::list_warning(),
        Engine::Word | Engine::LibreOffice => None,
    }
}

/// Turns the ONLYOFFICE font watch (PDF-16) on or off, and adds `extra` to the font folders
/// it watches. On with no extra folder until called; the CLI and the MCP server never call
/// it.
pub fn set_font_watch(enabled: bool, extra: Vec<std::path::PathBuf>) {
    onlyoffice::set_font_watch(enabled, extra);
}

/// The font folders of this OS that the font watch always includes.
pub fn default_font_folders() -> Vec<std::path::PathBuf> {
    onlyoffice::default_font_folders()
}

/// What to do when no engine is found (`pdf.no-engine`): install LibreOffice from its
/// download page or with the install command of this OS.
pub fn no_engine_help() -> Text {
    message::pdf_no_engine(libreoffice::install_command())
}

/// The version of `engine` on this computer, e.g. `16.89`, where it can be read from its
/// files without starting it: on macOS for every engine, and on Linux for the
/// libreoffice.org packages. `None` otherwise. For ONLYOFFICE it also names the suite
/// found, e.g. `ONLYOFFICE 10.0.0` or `Euro-Office 9.3.8`, with or without a version.
pub fn version(engine: Engine) -> Option<String> {
    version::of(engine)
}

/// Exports `docx` to `pdf` with the engine `choice` names, replacing `pdf` if it exists.
///
/// Returns the engine used, with the warnings about what its PDF misses (ONLYOFFICE:
/// PDF-14 to PDF-17). Only one export runs at a time per engine, across processes, and
/// each export stops after 120 s, all ONLYOFFICE passes included; the ONLYOFFICE font-list
/// refresh before them has its own limit (PDF-16). Nothing is left behind in the temp
/// folder but the lock files and
/// the LibreOffice profile skeleton (PDF-04).
pub fn export(docx: &Path, pdf: &Path, choice: PdfEngine) -> Result<Output<Engine>, Error> {
    export_with(docx, pdf, engine_for(choice)?)
}

/// [`export`] with the engine already chosen by [`engine_for`], for a caller that needs to
/// know it before the export, so that the engines are searched once.
pub fn export_with(docx: &Path, pdf: &Path, engine: Engine) -> Result<Output<Engine>, Error> {
    export_cancellable(docx, pdf, engine, &|| false)
}

/// [`export_with`] that gives up as soon as `cancelled` returns true, which it asks every
/// 50 ms or so, e.g. when the client of an MCP call cancels it (SPEC §13). LibreOffice and
/// ONLYOFFICE are stopped with every process they started; Word is asked to close the
/// document, and a Word that Formwork started and that does not answer is stopped. `pdf`
/// is not written then, and the error is an interrupted I/O error
/// (`std::io::ErrorKind::Interrupted`), no message for the user, unless Word kept the
/// document open: that error says so.
pub fn export_cancellable(
    docx: &Path,
    pdf: &Path,
    engine: Engine,
    cancelled: &dyn Fn() -> bool,
) -> Result<Output<Engine>, Error> {
    let _lock = process::lock(engine, cancelled)?;
    let warnings = match engine {
        Engine::Word => word::export(docx, pdf, cancelled).map(|()| Vec::new())?,
        Engine::LibreOffice => libreoffice::export(docx, pdf, cancelled).map(|()| Vec::new())?,
        Engine::OnlyOffice => onlyoffice::export(docx, pdf, cancelled)?,
    };
    Ok(Output {
        value: engine,
        warnings,
    })
}

/// The error of an export its caller cancelled ([`export_cancellable`]).
fn cancelled_error() -> Error {
    Error::Io(std::io::Error::new(
        std::io::ErrorKind::Interrupted,
        "cancelled",
    ))
}

/// The engine [`export`] uses for `choice` on this computer, e.g. to prepare the DOCX for
/// it.
pub fn engine_for(choice: PdfEngine) -> Result<Engine, Error> {
    // An engine installed since the last search is found by a new one.
    choose(choice, &found(), &AUTO_ORDER).or_else(|_| choose(choice, &available(), &AUTO_ORDER))
}

/// The error of `engine` failing with `detail`, its message or console output.
fn failed(engine: Engine, detail: &str) -> Error {
    let detail = detail.trim();
    if detail.is_empty() {
        return Error::Pdf(message::pdf_no_message(engine));
    }
    Error::Pdf(message::pdf_failed(engine, detail))
}

/// The engine to use for `choice`, given the engines found on this computer and the order
/// `auto` tries them in.
fn choose(choice: PdfEngine, available: &[Engine], auto_order: &[Engine]) -> Result<Engine, Error> {
    let named = match choice {
        PdfEngine::Auto => {
            return auto_order
                .iter()
                .copied()
                .find(|engine| available.contains(engine))
                .ok_or_else(|| Error::Pdf(no_engine_help()));
        }
        // A theme PDF is rendered from Markdown, never exported from a DOCX.
        PdfEngine::Theme => return Err(Error::Unsupported(message::unsupported_theme_engine())),
        PdfEngine::Word => Engine::Word,
        PdfEngine::Libreoffice => Engine::LibreOffice,
        PdfEngine::Onlyoffice => Engine::OnlyOffice,
    };
    if available.contains(&named) {
        Ok(named)
    } else {
        Err(Error::Pdf(message::pdf_not_found(named)))
    }
}

/// `path` as XML text.
fn xml_text(path: &Path) -> String {
    path.to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use formwork_core::message::Language;

    use super::*;

    fn key(result: Result<Engine, Error>) -> &'static str {
        match result.unwrap_err() {
            Error::Pdf(text) | Error::Unsupported(text) => text.key(),
            error => panic!("unexpected error {error:?}"),
        }
    }

    #[test]
    fn auto_takes_the_first_engine_of_its_order() {
        let both = [Engine::Word, Engine::LibreOffice];
        let word_first = [Engine::Word, Engine::LibreOffice];
        assert_eq!(
            choose(PdfEngine::Auto, &both, &word_first).unwrap(),
            Engine::Word
        );
        let libreoffice = [Engine::LibreOffice];
        assert_eq!(
            choose(PdfEngine::Auto, &libreoffice, &word_first).unwrap(),
            Engine::LibreOffice
        );
        let word = [Engine::Word];
        assert_eq!(
            choose(PdfEngine::Auto, &word, &word_first).unwrap(),
            Engine::Word
        );
    }

    /// PDF-09: `auto` tries Word first on every OS, Windows included since 4.1.1.
    #[test]
    fn pdf_09_auto_tries_word_first_on_every_os() {
        let both = [Engine::LibreOffice, Engine::Word];
        assert_eq!(
            choose(PdfEngine::Auto, &both, &AUTO_ORDER).unwrap(),
            Engine::Word
        );
    }

    /// ONLYOFFICE comes last: it updates no field itself (PDF-15).
    #[test]
    fn auto_tries_onlyoffice_last_and_it_can_be_named() {
        let all = [Engine::OnlyOffice, Engine::LibreOffice, Engine::Word];
        assert_eq!(
            choose(PdfEngine::Auto, &all[..2], &AUTO_ORDER).unwrap(),
            Engine::LibreOffice
        );
        let onlyoffice = [Engine::OnlyOffice];
        assert_eq!(
            choose(PdfEngine::Auto, &onlyoffice, &AUTO_ORDER).unwrap(),
            Engine::OnlyOffice
        );
        assert_eq!(
            choose(PdfEngine::Onlyoffice, &all, &AUTO_ORDER).unwrap(),
            Engine::OnlyOffice
        );
        assert_eq!(
            key(choose(PdfEngine::Onlyoffice, &all[1..], &AUTO_ORDER)),
            "pdf.not-found"
        );
        assert_eq!(Engine::OnlyOffice.to_string(), "ONLYOFFICE");
        assert_eq!(Engine::OnlyOffice.id(), "onlyoffice");
    }

    #[test]
    fn auto_without_any_engine_says_how_to_install_libreoffice_on_this_os() {
        let Error::Pdf(text) = choose(PdfEngine::Auto, &[], &AUTO_ORDER).unwrap_err() else {
            panic!("not a PDF error");
        };
        let command = libreoffice::install_command();
        for message in [text.render(Language::En), text.render(Language::Fr)] {
            assert!(message.contains("Microsoft Word"), "{message}");
            assert!(
                message.contains("https://www.libreoffice.org/download/"),
                "{message}"
            );
            assert!(message.contains(command), "{message}");
        }
        let expected = if cfg!(target_os = "macos") {
            "brew install --cask libreoffice"
        } else if cfg!(windows) {
            "winget install TheDocumentFoundation.LibreOffice"
        } else {
            "sudo apt install libreoffice-writer"
        };
        assert_eq!(command, expected);
    }

    #[test]
    fn a_named_engine_must_be_available() {
        let both = [Engine::Word, Engine::LibreOffice];
        assert_eq!(
            choose(PdfEngine::Libreoffice, &both, &AUTO_ORDER).unwrap(),
            Engine::LibreOffice
        );
        assert_eq!(
            choose(PdfEngine::Word, &both, &AUTO_ORDER).unwrap(),
            Engine::Word
        );
        let error = choose(PdfEngine::Word, &[Engine::LibreOffice], &AUTO_ORDER);
        assert_eq!(key(error), "pdf.not-found");
        assert_eq!(
            key(choose(PdfEngine::Libreoffice, &[], &AUTO_ORDER)),
            "pdf.not-found"
        );
    }

    #[test]
    fn a_failure_keeps_the_message_or_says_there_was_none() {
        assert_eq!(
            failed(Engine::LibreOffice, " Basic error 1\n").to_string(),
            "LibreOffice could not export the PDF: Basic error 1"
        );
        assert_eq!(
            failed(Engine::Word, "  ").to_string(),
            "Word could not export the PDF and stopped without a message"
        );
        let text = failed(Engine::Word, "").text();
        assert_eq!(
            text.render(Language::Fr),
            "Word n’a pas pu exporter le PDF et s’est arrêté sans message"
        );
    }

    #[test]
    fn a_docx_is_never_exported_with_the_theme() {
        assert_eq!(
            key(choose(
                PdfEngine::Theme,
                &[Engine::LibreOffice],
                &AUTO_ORDER
            )),
            "unsupported.theme-engine"
        );
    }
}
