//! Byte-range edits of a text, so that a change leaves the rest of the text byte for
//! byte, as template parts and SVG need.

use std::ops::Range;

/// One edit: replace the bytes of the range with the text.
pub type Edit = (Range<usize>, String);

/// `text` with each edit applied. The ranges must not overlap.
pub fn splice(text: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, replacement) in edits {
        out.push_str(&text[at..range.start]);
        out.push_str(&replacement);
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}
