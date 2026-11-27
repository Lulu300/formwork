//! Modified for Formwork: a public API of two functions and an error type of our own
//! replace easydoc-core and the public modules. See CHANGES.md.
//!
//! LaTeX ↔ OMML (Office Math Markup Language, the format of Word equations).
//!
//! - [`latex_to_omml`] writes a Markdown formula as a Word equation.
//! - [`omml_to_latex`] reads a Word equation back as LaTeX.
//!
//! Both refuse what they cannot convert without loss, and never panic: the caller keeps
//! the source text instead and warns. Vendored from easydoc-math 0.1.2 (Apache-2.0); the
//! code it derives from is credited in NOTICE and in the repository's THIRD_PARTY.md.

mod latex_dict;
mod latex_to_omml;
mod omml_to_latex;

use std::fmt;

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

/// Converts LaTeX math (the text between `$…$` or `$$…$$`) to OMML.
///
/// The result has no namespace declaration: the caller declares the `m` prefix
/// (`http://schemas.openxmlformats.org/officeDocument/2006/math`) on its root.
pub fn latex_to_omml(latex: &str, display: Display) -> Result<String, Refused> {
    let omath = latex_to_omml::convert(latex)?;
    Ok(match display {
        Display::Inline => omath,
        Display::Block => format!("<m:oMathPara>{omath}</m:oMathPara>"),
    })
}

/// Converts one Word equation (an `m:oMath` element, bare or inside a wrapper such as
/// `m:oMathPara`) to LaTeX, without the surrounding `$`.
pub fn omml_to_latex(omml: &str) -> Result<String, Refused> {
    omml_to_latex::convert(omml)
}
