//! The hidden `render-theme` helper (V4-D10): compiles the Typst job of one JSON request
//! on stdin and writes JSON lines on stdout, for any process that does not link Typst:
//! the app, and this CLI's own conversions, so that the compiler's memory goes with the
//! helper process and a compiler panic, which aborts in release builds, never takes the
//! conversion with it. See `formwork_ops::theme_pdf` for the protocol.

use std::io;

use formwork_typst_engine::TypstEngine;

/// The helper's stack: Typst recurses deeply on nested documents, which overflows the
/// 1 MiB main-thread stack on Windows and kills the helper before it can report Typst's
/// own error (SMP-10).
const STACK_SIZE: usize = 64 * 1024 * 1024;

/// Answers the request on stdin, on a thread with a [`STACK_SIZE`] stack. Only an I/O
/// failure is an error: a request the helper cannot read still gets an answer.
pub(crate) fn serve() -> io::Result<()> {
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(|| {
            formwork_ops::theme_pdf::serve(&TypstEngine, io::stdin().lock(), io::stdout().lock())
        })?
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}
