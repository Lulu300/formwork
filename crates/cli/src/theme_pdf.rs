//! The hidden `render-theme` helper (V4-D10): compiles the Typst job of one JSON request
//! on stdin and writes JSON lines on stdout, for any process that does not link Typst:
//! the app, and this CLI's own conversions, so that the compiler's memory goes with the
//! helper process and a compiler panic, which aborts in release builds, never takes the
//! conversion with it. See `formwork_ops::theme_pdf` for the protocol.

use std::io;
use std::path::PathBuf;

use formwork_typst_engine::TypstEngine;

/// Answers the request on stdin with the fonts shipped beside this executable. Only an
/// I/O failure is an error: a request the helper cannot read still gets an answer.
pub(crate) fn serve() -> io::Result<()> {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("formwork"));
    formwork_ops::theme_pdf::serve(
        &TypstEngine::beside(&exe),
        io::stdin().lock(),
        io::stdout().lock(),
    )
}
