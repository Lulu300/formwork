//! The hidden `render-theme` helper: compiles the Typst job of one JSON request
//! on stdin and writes JSON lines on stdout, for any process that does not link Typst:
//! the app, and this CLI's own conversions, so that the compiler's memory goes with the
//! helper process and a compiler panic, which aborts in release builds, never takes the
//! conversion with it. See `formwork_ops::theme_pdf` for the protocol.

use std::io;

use formwork_typst_engine::TypstEngine;

/// Answers the request on stdin. Only an I/O failure is an error: a request the helper
/// cannot read still gets an answer.
pub(crate) fn serve() -> io::Result<()> {
    crate::on_large_stack(|| {
        formwork_ops::theme_pdf::serve(&TypstEngine, io::stdin().lock(), io::stdout().lock())
    })
}
