//! The hidden `render-diagrams` helper (V4-D9): draws the diagrams of one JSON request on
//! stdin and writes the JSON answer on stdout, for the app, which does not link the
//! renderer. See `formwork_ops::diagram` for the protocol.

use std::io::{self, Read, Write};

use formwork_mermaid::MermaidRenderer;

/// Answers the request on stdin. Only an I/O failure is an error: a request the helper
/// cannot read still gets an answer that says why.
pub(crate) fn serve() -> io::Result<()> {
    let mut request = Vec::new();
    io::stdin().read_to_end(&mut request)?;
    let answer = formwork_ops::diagram::answer(&MermaidRenderer, &request);
    let mut stdout = io::stdout().lock();
    stdout.write_all(&answer)?;
    stdout.flush()
}
