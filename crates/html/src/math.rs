//! The seam between the web page and its LaTeX → MathML converter (MTH-02): the only
//! module that converts formulas, so that the converter can be switched behind it.

use formwork_math::Display;

/// The MathML Core of a LaTeX formula, a `<math>` element; `None` when it is refused, and
/// the formula then stays as code with an MTH-02 warning.
///
/// Until `formwork_math::latex_to_mathml` comes (WP-61), every formula is refused.
pub(crate) fn to_mathml(_latex: &str, _display: Display) -> Option<String> {
    None
}
