//! The hidden `render-diagrams` helper (V4-D9): draws the diagrams of one JSON request on
//! stdin and writes JSON lines on stdout, for the app, which does not link the renderer.
//! See `formwork_ops::diagram` for the protocol.

use std::io;

use formwork_mermaid::MermaidRenderer;

/// Answers the request on stdin. Only an I/O failure is an error: a request the helper
/// cannot read still gets an answer that says why.
pub(crate) fn serve() -> io::Result<()> {
    formwork_ops::diagram::serve(&MermaidRenderer, io::stdin().lock(), io::stdout().lock())
}
