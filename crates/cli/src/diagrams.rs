//! The hidden `render-diagrams` helper (V4-D9): draws the diagrams of one JSON request on
//! stdin and writes JSON lines on stdout, for the app, which does not link the renderer.
//! See `formwork_ops::diagram` for the protocol.

use std::io;
use std::path::PathBuf;

use formwork_mermaid::MermaidRenderer;

/// The CLI that draws the diagrams of this process's conversions and checks: this very
/// executable, through its helper, so that a renderer panic, which aborts in release
/// builds, never takes the conversion with it (V4-D9). `None` when the OS cannot say
/// where it is: the diagrams then stay code, with a warning.
pub(crate) fn helper() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

/// Answers the request on stdin. Only an I/O failure is an error: a request the helper
/// cannot read still gets an answer that says why.
pub(crate) fn serve() -> io::Result<()> {
    formwork_ops::diagram::serve(&MermaidRenderer, io::stdin().lock(), io::stdout().lock())
}
