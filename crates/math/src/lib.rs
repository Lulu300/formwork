//! Modified for Formwork: a public API of two functions and an error type of our own
//! replace easydoc-core and the public modules; `fingerprint` is added; the LaTeX read
//! from OMML is trimmed. See CHANGES.md.
//!
//! LaTeX ↔ OMML (Office Math Markup Language, the format of Word equations).
//!
//! - [`latex_to_omml`] writes a Markdown formula as a Word equation.
//! - [`omml_to_latex`] reads a Word equation back as LaTeX.
//! - [`fingerprint`] gives the canonical form of a Word equation, which a Word save keeps.
//!
//! Both refuse what they cannot convert without loss, and never panic: the caller keeps
//! the source text instead and warns. Vendored from easydoc-math 0.1.2 (Apache-2.0); the
//! code it derives from is credited in NOTICE and in the repository's THIRD_PARTY.md.

mod fingerprint;
mod latex_dict;
mod latex_to_omml;
mod omml_to_latex;

use std::fmt;

pub use fingerprint::fingerprint;

/// Where an equation sits: inside a line of text, or alone as a display block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    /// An `m:oMath` element, for a run of text (`$…$`).
    Inline,
    /// An `m:oMathPara` holding one `m:oMath`, for a paragraph of its own (`$$…$$`).
    Block,
}

/// A conversion that could not be done without loss. The reason is a short English
/// sentence for logs and tests; users only need to know that the formula was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(String);

impl Refused {
    pub(crate) fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }

    /// Why the conversion was refused.
    pub fn reason(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// The longest LaTeX formula converted, in bytes. Real formulas are under 1 KiB; the
/// limit bounds the time and memory a crafted one can take.
pub const MAX_LATEX_BYTES: usize = 16 * 1024;

/// The longest OMML equation converted, in bytes. Word's markup is verbose (fonts on
/// every run), so a large matrix can reach a few hundred KiB.
pub const MAX_OMML_BYTES: usize = 1024 * 1024;

/// Converts LaTeX math (the text between `$…$` or `$$…$$`) to OMML.
///
/// The result has no namespace declaration: the caller declares the `m` prefix
/// (`http://schemas.openxmlformats.org/officeDocument/2006/math`) on its root.
pub fn latex_to_omml(latex: &str, display: Display) -> Result<String, Refused> {
    if latex.len() > MAX_LATEX_BYTES {
        return Err(Refused::new(format!(
            "formula longer than {MAX_LATEX_BYTES} bytes"
        )));
    }
    let omath = latex_to_omml::convert(latex)?;
    Ok(match display {
        Display::Inline => omath,
        Display::Block => format!("<m:oMathPara>{omath}</m:oMathPara>"),
    })
}

/// Converts one Word equation (an `m:oMath` element, bare or inside a wrapper such as
/// `m:oMathPara`) to LaTeX, without the surrounding `$`. The LaTeX is safe to put
/// between `$` signs: text `$`, `\`, `{` and `}` are escaped, it has no line break, and
/// it neither starts nor ends with a space, which would stop `$…$` from being math.
pub fn omml_to_latex(omml: &str) -> Result<String, Refused> {
    if omml.len() > MAX_OMML_BYTES {
        return Err(Refused::new(format!(
            "equation longer than {MAX_OMML_BYTES} bytes"
        )));
    }
    let mut latex = omml_to_latex::convert(omml)?.trim_start().to_owned();
    while latex.ends_with(' ') && !omml_to_latex::ends_with_control_space(&latex) {
        latex.pop();
    }
    // A control space (`\ `) at the end stays content, closed by an empty group.
    if latex.ends_with(' ') {
        latex.push_str("{}");
    }
    Ok(latex)
}

/// Whether XML 1.0 allows the character in text: not a control character other than
/// tab, line feed and carriage return, not a surrogate, not U+FFFE or U+FFFF.
pub(crate) fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}
