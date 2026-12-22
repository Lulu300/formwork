//! Modified for Formwork: comments and errors in English; a first pass refuses input
//! nested too deep, unclosed or with unknown entities, and more than one equation;
//! entity and character references and CDATA are read; the LaTeX written is safe to
//! embed (text `\`, `$`, `{`, `}` escaped, no stray attribute text, attribute values
//! mapped, never a newline); elements that hold content but are not understood or not
//! expected, repeated children, unknown accents and group characters, and content
//! outside the equation are refused rather than dropped or swapped; `m:sPre` is read; the
//! OMML defaults are applied (integral sign, separator of `m:d`, position of `m:bar`);
//! Word's upright function names are read; script bases are braced, found by a scan back
//! that copies nothing; templates are filled in one pass; an `m:mcs` outside `m:mPr` is
//! not a row; text out of place is refused; upright runs, n-ary limits and bases,
//! equation arrays, binomials and lower limits read in the forms Formwork writes them
//! from; a `w:sym` reads as its character. See CHANGES.md.
//!
//! OMML (Office Math Markup Language) to LaTeX converter.
//!
//! Recursive descent over `<m:oMath>` XML, producing a LaTeX string suitable
//! for inclusion in Markdown `$...$` or `$$...$$`.
//!
//! Ported from the Python `markitdown` project (`omml.py`), which itself was
//! adapted from [dwml](https://github.com/xiilei/dwml). The handling of phantoms,
//! border boxes and run styles follows [litchi](https://crates.io/crates/litchi)
//! (Apache-2.0). Sources and licences: NOTICE and the repository's THIRD_PARTY.md.

use std::collections::HashSet;

use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use text::text_to_latex;
use tree::{element, local_name, resolve_ref, skip};

use crate::Refused;
use crate::latex_dict::BRK;

mod structures;
mod text;
mod tree;

pub(crate) use structures::ends_with_control_space;

/// The deepest element nesting read. Real equations stay far below; the limit keeps the
/// recursive descent well within a 2 MiB thread stack.
pub(crate) const MAX_DEPTH: usize = 256;

/// The default character of `m:nary` when `m:chr` is absent.
const NARY_DEFAULT_CHR: &str = "\u{222b}";

/// The reader over an in-memory OMML string.
type Xml<'a> = Reader<&'a [u8]>;

/// Converts an OMML XML string to a LaTeX string.
///
/// The input is one `<m:oMath>` element, bare or inside wrappers (`m:oMathPara`, a root
/// with namespace declarations), or a fragment of OMML elements. Content outside the
/// `m:oMath` (text, or an element after it) is refused, not ignored.
pub(crate) fn convert(omml: &str) -> Result<String, Refused> {
    if check(omml)? == 0 {
        return math_content(&mut Reader::from_str(omml));
    }
    let mut reader = Reader::from_str(omml);
    let mut latex = None;
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) if local_name(&e) == "oMath" => {
                latex = Some(math_content(&mut reader)?)
            }
            Event::Empty(e) if local_name(&e) == "oMath" => latex = Some(String::new()),
            // Properties of a wrapper (`m:oMathParaPr`) hold no content.
            Event::Start(e) if local_name(&e).ends_with("Pr") => {
                skip(&mut reader)?;
            }
            // A wrapper opens before the equation; an element after it is content.
            Event::Start(_) if latex.is_some() => {
                return Err(Refused::new("content after the m:oMath"));
            }
            Event::Text(t) if !t.trim().is_empty() => {
                return Err(Refused::new("text outside the m:oMath"));
            }
            Event::GeneralRef(_) | Event::CData(_) => {
                return Err(Refused::new("text outside the m:oMath"));
            }
            Event::Eof => return Ok(latex.unwrap_or_default()),
            _ => {}
        }
    }
}

/// Refuses, in one pass without recursion, what the converter must not see: elements
/// nested deeper than [`MAX_DEPTH`] (the descent would overflow the stack), an element
/// left open, an unknown entity, a malformed or repeated attribute and more than one
/// `m:oMath`. Returns the number of `m:oMath` elements, 0 or 1.
fn check(omml: &str) -> Result<usize, Refused> {
    let mut reader = Reader::from_str(omml);
    let mut depth = 0_usize;
    let mut equations = 0_usize;
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(Refused::new(format!(
                        "OMML nested deeper than {MAX_DEPTH} elements"
                    )));
                }
                equations += usize::from(local_name(&e) == "oMath");
                check_attributes(&e)?;
            }
            Event::Empty(e) => {
                equations += usize::from(local_name(&e) == "oMath");
                check_attributes(&e)?;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::GeneralRef(e) => {
                resolve_ref(&e)?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if depth > 0 {
        return Err(Refused::new("OMML element left open"));
    }
    if equations > 1 {
        return Err(Refused::new("more than one m:oMath"));
    }
    Ok(equations)
}

/// Refuses an element whose attributes cannot be read, or name one twice.
///
/// Here and below, attributes are read without quick-xml's duplicate check, which took
/// quadratic time on a tag with many attributes before quick-xml 0.41 (RUSTSEC-2026-0194);
/// this pass checks duplicates in linear time instead.
fn check_attributes(e: &BytesStart) -> Result<(), Refused> {
    let mut keys = HashSet::new();
    for attr in e.attributes().with_checks(false) {
        let attr = attr.map_err(|err| Refused::new(format!("OMML attribute error: {err}")))?;
        unescape(&attr.value).map_err(xml_error)?;
        if !keys.insert(attr.key.as_ref().to_owned()) {
            return Err(Refused::new("repeated OMML attribute"));
        }
    }
    Ok(())
}

/// A malformed XML input.
fn xml_error(e: impl std::fmt::Display) -> Refused {
    Refused::new(format!("OMML XML parse error: {e}"))
}

// ---------------------------------------------------------------------------
// Recursive child processing
// ---------------------------------------------------------------------------

/// Converts the content of the current element, up to its end tag: math elements,
/// and any text outside runs.
fn math_content(reader: &mut Xml) -> Result<String, Refused> {
    let mut out = String::new();
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) => out.push_str(&element(reader, &local_name(&e))?),
            Event::Empty(e) => {
                if local_name(&e) == "brk" {
                    out.push_str(BRK);
                }
            }
            // Text outside `m:t` is kept, except the whitespace that indents the XML.
            Event::Text(t) => {
                let text: &str = &t;
                if !text.trim().is_empty() {
                    out.push_str(&text_to_latex(text)?);
                }
            }
            Event::GeneralRef(e) => out.push_str(&text_to_latex(&resolve_ref(&e)?)?),
            Event::CData(c) => out.push_str(&text_to_latex(&c)?),
            Event::End(_) | Event::Eof => return Ok(out),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
