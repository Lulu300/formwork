//! PDF export through the engine chain: Microsoft Word, then LibreOffice (the other way
//! round on Windows, PDF-09). The PDF of a
//! theme is made from Markdown by the theme engine, not exported from a DOCX. Also draws
//! the pages of a PDF as images, for profile previews.
//! See SPEC §11 (`docs/spec/pdf.md`) and docs/pitfalls/PDF.md.

use std::fmt;
use std::path::Path;

use formwork_core::message::{self, Text};
use formwork_core::profile::PdfEngine;
use formwork_core::{Error, Output};

mod libreoffice;
mod process;
mod raster;
mod version;
mod word;
#[cfg(any(target_os = "macos", test))]
mod word_macos;
#[cfg(any(windows, test))]
mod word_windows;
mod workspace;

pub use raster::{PageImages, page_images};

/// A PDF engine Formwork can drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// Microsoft Word: COM on Windows, JXA on macOS.
    Word,
    /// LibreOffice, run headless.
    LibreOffice,
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Engine::Word => "Word",
            Engine::LibreOffice => "LibreOffice",
        })
    }
}

impl Engine {
    /// The engine in file names and results: `word` or `libreoffice`.
    pub fn id(self) -> &'static str {
        match self {
            Engine::Word => "word",
            Engine::LibreOffice => "libreoffice",
        }
    }
}

/// The order `auto` tries the engines in. Windows PowerShell 5.1 hangs while Word exports
/// (PDF-09), so on Windows LibreOffice goes first; an explicit `word` still runs Word.
const AUTO_ORDER: [Engine; 2] = if cfg!(windows) {
    [Engine::LibreOffice, Engine::Word]
} else {
    [Engine::Word, Engine::LibreOffice]
};

/// The engines found on this computer.
pub fn available() -> Vec<Engine> {
    let mut engines = Vec::new();
    if word::is_installed() {
        engines.push(Engine::Word);
    }
    if libreoffice::find().is_some() {
        engines.push(Engine::LibreOffice);
    }
    engines
}

/// What to do when no engine is found (`pdf.no-engine`): install LibreOffice from its
/// download page or with the install command of this OS.
pub fn no_engine_help() -> Text {
    message::pdf_no_engine(libreoffice::install_command())
}

/// The version of `engine` on this computer, e.g. `16.89`, where it can be read from its
/// files without starting it: on macOS for both engines, and on Linux for the
/// libreoffice.org packages. `None` otherwise.
pub fn version(engine: Engine) -> Option<String> {
    version::of(engine)
}

/// Exports `docx` to `pdf` with the engine `choice` names, replacing `pdf` if it exists.
///
/// Returns the engine used. Only one export runs at a time per engine, across processes,
/// and each run stops after 120 s. Nothing is left behind in the temp folder.
pub fn export(docx: &Path, pdf: &Path, choice: PdfEngine) -> Result<Output<Engine>, Error> {
    let engine = choose(choice, &available(), &AUTO_ORDER)?;
    let _lock = process::lock(engine)?;
    match engine {
        Engine::Word => word::export(docx, pdf)?,
        Engine::LibreOffice => libreoffice::export(docx, pdf)?,
    }
    Ok(Output {
        value: engine,
        warnings: Vec::new(),
    })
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
    };
    if available.contains(&named) {
        Ok(named)
    } else {
        Err(Error::Pdf(message::pdf_not_found(named)))
    }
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

    /// PDF-09: on Windows `auto` tries LibreOffice before Word, which hangs there.
    #[test]
    fn pdf_09_auto_tries_libreoffice_first_on_windows_only() {
        let both = [Engine::Word, Engine::LibreOffice];
        let first = choose(PdfEngine::Auto, &both, &AUTO_ORDER).unwrap();
        assert_eq!(
            first,
            if cfg!(windows) {
                Engine::LibreOffice
            } else {
                Engine::Word
            }
        );
        // Asking for Word by name still runs it.
        assert_eq!(
            choose(PdfEngine::Word, &both, &AUTO_ORDER).unwrap(),
            Engine::Word
        );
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
