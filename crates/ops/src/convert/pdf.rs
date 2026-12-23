//! The PDF of a Word document, exported by an office engine next to it or alone.

use std::path::Path;

use formwork_core::profile::PdfEngine;
use formwork_core::{Error, Output, Warning};
use formwork_pdf::Engine;

use crate::convert::{Converted, PdfError, add_all_once, add_once};
use crate::files::{Claim, read, write};

/// A DOCX to export to PDF.
#[derive(Clone, Copy)]
pub(super) enum ExportSource<'a> {
    /// A file, read for the copy the engine gets.
    File(&'a Path),
    /// A file just written, with its bytes, which the copy reuses instead of reading it.
    Written(&'a Path, &'a [u8]),
    /// Bytes without a file, exported through a temporary `document.docx`.
    Memory(&'a [u8]),
}

/// Exports the DOCX `source` to the PDF `pdf`, through a copy when it needs one: its
/// SharePoint properties part repaired and its bound fields in sync (SPEC §11, TPL-38,
/// TPL-39), and for LibreOffice the fields it shows wrong made their results, for
/// ONLYOFFICE the result of each field Formwork can work out stored (FLD-04). The copy
/// is opened, changed and saved once. The repair warnings go to `warnings`, those already
/// there left out; the engine's are in the result, with the engine used. The engine writes
/// into a temporary folder, so `pdf` is only written once the export succeeded, through
/// the held file when the name was reserved. The source file is never changed. Once
/// `cancel` is cancelled, the engine is stopped and nothing is written
/// ([`formwork_pdf::export_cancellable`]).
pub(super) fn export_claimed(
    source: ExportSource,
    pdf: &Path,
    choice: PdfEngine,
    warnings: &mut Vec<Warning>,
    claim: &mut Claim,
    cancel: &crate::Cancel,
) -> Result<Output<Engine>, Error> {
    let (file, bytes) = match source {
        ExportSource::File(file) => (Some(file), std::borrow::Cow::Owned(read(file)?)),
        ExportSource::Written(file, bytes) => (Some(file), bytes.into()),
        ExportSource::Memory(bytes) => (None, bytes.into()),
    };
    let opened = formwork_docx::PdfCopy::open(&bytes)?;
    for warning in opened.warnings {
        add_once(warnings, warning);
    }
    let mut copy = opened.value;
    let work = temp_folder()?;
    let engine = formwork_pdf::engine_for(choice)?;
    let mut engine_warnings = match engine {
        Engine::LibreOffice => copy.for_libreoffice()?,
        Engine::OnlyOffice => copy.for_onlyoffice()?,
        Engine::Word => Vec::new(),
    };
    let name = file
        .and_then(Path::file_name)
        .unwrap_or("document.docx".as_ref());
    let exported_from = match (copy.into_copy()?, file) {
        (None, Some(file)) => file.to_path_buf(),
        (copied, _) => {
            let path = work.path().join(name);
            write(&path, copied.as_deref().unwrap_or(&bytes))?;
            path
        }
    };
    drop(bytes);
    let exported = work.path().join("export.pdf");
    let cancelled = || cancel.is_cancelled();
    let engine = formwork_pdf::export_cancellable(&exported_from, &exported, engine, &cancelled)?;
    claim.deliver(pdf, &exported)?;
    engine_warnings.extend(engine.warnings);
    Ok(Output {
        value: engine.value,
        warnings: engine_warnings,
    })
}

/// Exports the DOCX `input` to the PDF `pdf`, as [`export_claimed`] does. The copy's
/// repair warnings go to `warnings`, those the Markdown conversion of the same file gave
/// already left out. The input itself is never changed. `cancel` stops the engine.
pub(crate) fn export_docx(
    input: &Path,
    pdf: &Path,
    choice: PdfEngine,
    warnings: &mut Vec<Warning>,
    cancel: &crate::Cancel,
) -> Result<Output<Engine>, Error> {
    let mut claim = Claim::new(false);
    let source = ExportSource::File(input);
    let mut exported = export_claimed(source, pdf, choice, warnings, &mut claim, cancel)?;
    exported.warnings.extend(claim.take_warnings());
    Ok(exported)
}

/// The outcome of a DOCX export with the id of its engine, as [`record_pdf`] takes it.
pub(super) fn named(export: Result<Output<Engine>, Error>) -> Result<Output<&'static str>, Error> {
    export.map(|engine| Output {
        value: engine.value.id(),
        warnings: engine.warnings,
    })
}

/// Records the outcome of the PDF export asked of `asked` in `converted`. A failure next
/// to a written document or web page becomes `pdf_error`, with `asked` as its
/// `pdf_engine`; without one it is the conversion's error.
pub(super) fn record_pdf(
    export: Result<Output<&'static str>, Error>,
    asked: PdfEngine,
    pdf: &Path,
    document_written: bool,
    converted: &mut Converted,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    match export {
        Ok(engine) => {
            // The conversion that made the DOCX may have given the same warnings.
            add_all_once(warnings, engine.warnings);
            converted.pdf = Some(pdf.to_path_buf());
            converted.pdf_engine = Some(engine.value.to_owned());
        }
        Err(error) if document_written => {
            converted.pdf_error = Some(PdfError::from(&error));
            converted.pdf_engine = Some(engine_id(asked));
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

/// The id of `engine` as the JSON writes it, e.g. `libreoffice`.
pub(super) fn engine_id(engine: PdfEngine) -> String {
    let id = serde_json::to_value(engine).expect("an engine serializes");
    id.as_str().unwrap_or_default().to_owned()
}

/// The engine id a theme PDF records (`pdf_engine: "theme"`).
pub(super) const THEME_ENGINE: &str = "theme";

/// A temporary folder that is removed when dropped.
fn temp_folder() -> Result<tempfile::TempDir, Error> {
    Ok(tempfile::Builder::new().prefix("formwork-").tempdir()?)
}
