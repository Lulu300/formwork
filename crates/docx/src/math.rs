//! The seam between Formwork and its LaTeX converters (MTH-02): Word equations, and Typst
//! math and MathML for the theme outputs. The only module that calls `formwork_math`, so
//! that the converter can be replaced behind it.

use formwork_core::profile::Options;
pub(crate) use formwork_math::Display;
use formwork_math::Refused;

/// The OMML namespace, declared as `m` on the root of each part that holds equations.
pub(crate) const NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// How many characters of a formula a warning shows.
const SHOWN_CHARS: usize = 40;

/// Whether `$…$`, `$$…$$` and ```` ```math ```` are read as formulas: unless the
/// variant or the document sets `math: false` (MTH-01).
pub(crate) fn enabled(options: &Options) -> bool {
    options.math != Some(false)
}

/// The Word equation of a LaTeX formula: an `m:oMath`, or for a display block an
/// `m:oMathPara`, without namespace declaration. The converter first drops
/// `\displaystyle` and `\textstyle` and wraps a display block with a top-level `\\` in
/// `gathered`, as agents often write them. `Refused` when it cannot be converted
/// without loss.
pub(crate) fn to_omml(latex: &str, display: Display) -> Result<String, Refused> {
    formwork_math::latex_to_omml(latex, display)
}

/// The Typst equation of a LaTeX formula, `$` signs included, for the theme PDF, with
/// the same preparation and refusals as [`to_omml`]; `None` when it is refused (MTH-02).
/// No character of the formula can become Typst code.
pub(crate) fn to_typst(latex: &str, display: Display) -> Option<String> {
    formwork_math::latex_to_typst(latex, display).ok()
}

/// The MathML Core of a LaTeX formula, a `<math>` element, for the web page, with the
/// same preparation and refusals as [`to_omml`]; `None` when it is refused (MTH-02). All
/// text is escaped.
pub(crate) fn to_mathml(latex: &str, display: Display) -> Option<String> {
    formwork_math::latex_to_mathml(latex, display).ok()
}

/// The fingerprint of an equation written by [`to_omml`], or read from Word, which a
/// Word save keeps.
pub(crate) fn fingerprint(omml: &str) -> String {
    formwork_math::fingerprint(omml)
}

/// The LaTeX of a Word equation (an `m:oMath`), safe between `$` signs. `Refused` when
/// it cannot be read without loss (MTH-03).
pub(crate) fn to_latex(omml: &str) -> Result<String, Refused> {
    formwork_math::omml_to_latex(omml)
}

/// A formula as warnings name it: its first characters, white space runs as one space.
pub(crate) fn shown(latex: &str) -> String {
    let flat = latex.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(SHOWN_CHARS) {
        Some((at, _)) => format!("{}…", &flat[..at]),
        None => flat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mth_02_warnings_show_the_start_of_a_formula() {
        assert_eq!(shown("a +\n  b"), "a + b");
        let long = "x".repeat(50);
        assert_eq!(shown(&long), format!("{}…", "x".repeat(40)));
    }
}
