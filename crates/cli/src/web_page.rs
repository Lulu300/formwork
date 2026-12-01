//! The hidden `render-page` helper (V4-D11): embeds the shipped fonts a web page shows
//! and writes the page, for one JSON request on stdin, for any process that does not link
//! the fonts: the app, and this CLI's own conversions. See `formwork_ops::web_page` for
//! the protocol.

use std::io;

use formwork_html_fonts::ShippedFonts;

/// Answers the request on stdin. Only an I/O failure is an error: a request the helper
/// cannot read still gets an answer.
pub(crate) fn serve() -> io::Result<()> {
    formwork_ops::web_page::serve(&ShippedFonts, io::stdin().lock(), io::stdout().lock())
}
