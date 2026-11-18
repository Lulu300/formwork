//! PDF export through the engine chain: Microsoft Word, then LibreOffice. Typst comes in
//! V3. Also draws the pages of a PDF as images, for profile previews. See SPEC.md §11 and
//! the `PDF` pitfalls in docs/PITFALLS.md.

use std::fmt;
use std::path::Path;

use formwork_core::message;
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

/// The engines found on this computer, in the order `auto` tries them.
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
    let engine = choose(choice, &available())?;
    let _lock = process::lock(engine).map_err(explained)?;
    match engine {
        Engine::Word => word::export(docx, pdf),
        Engine::LibreOffice => libreoffice::export(docx, pdf),
    }
    .map_err(explained)?;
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

/// `error` with a file or folder failure said by its kind, the OS text as its detail.
fn explained(error: Error) -> Error {
    match error {
        Error::Io(error) => Error::Pdf(message::io(&error)),
        error => error,
    }
}

/// The engine to use for `choice`, given the engines found on this computer.
fn choose(choice: PdfEngine, available: &[Engine]) -> Result<Engine, Error> {
    let named = match choice {
        PdfEngine::Auto => {
            return available
                .first()
                .copied()
                .ok_or_else(|| Error::Pdf(message::pdf_no_engine()));
        }
        PdfEngine::Typst => return Err(Error::Unsupported(message::unsupported_typst())),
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
    fn auto_takes_word_first_then_libreoffice() {
        let both = [Engine::Word, Engine::LibreOffice];
        assert_eq!(choose(PdfEngine::Auto, &both).unwrap(), Engine::Word);
        let libreoffice = [Engine::LibreOffice];
        assert_eq!(
            choose(PdfEngine::Auto, &libreoffice).unwrap(),
            Engine::LibreOffice
        );
    }

    #[test]
    fn auto_without_any_engine_names_the_engines_and_libreoffice() {
        let error = choose(PdfEngine::Auto, &[]).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("Microsoft Word and LibreOffice"), "{text}");
        assert!(text.contains("install LibreOffice"), "{text}");
    }

    #[test]
    fn a_named_engine_must_be_available() {
        let both = [Engine::Word, Engine::LibreOffice];
        assert_eq!(
            choose(PdfEngine::Libreoffice, &both).unwrap(),
            Engine::LibreOffice
        );
        assert_eq!(choose(PdfEngine::Word, &both).unwrap(), Engine::Word);
        let error = choose(PdfEngine::Word, &[Engine::LibreOffice]);
        assert_eq!(key(error), "pdf.not-found");
        assert_eq!(key(choose(PdfEngine::Libreoffice, &[])), "pdf.not-found");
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
    fn a_file_failure_is_said_by_its_kind_with_the_os_text_apart() {
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let Error::Pdf(text) = explained(Error::Io(denied)) else {
            panic!("not a PDF error");
        };
        assert_eq!(text.key(), "error.io-permission-denied");
        let (sentence, detail) = text.render_apart(Language::Fr);
        assert_eq!(sentence, "Accès refusé à un fichier ou à un dossier");
        assert_eq!(detail.as_deref(), Some("permission denied"));
        // Other errors stay as they are.
        let other = explained(Error::Pdf(message::pdf_no_engine()));
        assert!(matches!(other, Error::Pdf(text) if text.key() == "pdf.no-engine"));
    }

    #[test]
    fn typst_comes_later() {
        assert_eq!(
            key(choose(PdfEngine::Typst, &[Engine::LibreOffice])),
            "unsupported.typst"
        );
    }
}
