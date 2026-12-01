//! Formwork's own code, not derived from easydoc-math; under the crate's Apache-2.0
//! licence. See CHANGES.md.
//!
//! What the Typst and MathML writers share: how a character of a math run is shown, and
//! the characters `\not` makes.

use crate::latex_to_omml::Node;

/// The character a math run shows for `c`: in LaTeX math, `-` is a minus sign, `*` an
/// asterisk operator and `'` a prime.
pub(crate) fn math_char(c: char) -> char {
    match c {
        '-' => '\u{2212}',
        '*' => '\u{2217}',
        '\'' => '\u{2032}',
        c => c,
    }
}

/// The character `\not` gives on `base` when Unicode has one (`\not=` is `≠`, `\not\in`
/// is `∉`), `None` for any other base.
pub(crate) fn negated(base: &Node) -> Option<char> {
    let Node::Run(text) = base else {
        return None;
    };
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    Some(match c {
        '=' => '≠',
        '<' => '≮',
        '>' => '≯',
        '≤' => '≰',
        '≥' => '≱',
        '≡' => '≢',
        '∼' => '≁',
        '≃' => '≄',
        '≅' => '≇',
        '≈' => '≉',
        '∈' => '∉',
        '∋' => '∌',
        '⊂' => '⊄',
        '⊃' => '⊅',
        '⊆' => '⊈',
        '⊇' => '⊉',
        '∣' => '∤',
        '∥' => '∦',
        '⊢' => '⊬',
        '⊨' => '⊭',
        '≺' => '⊀',
        '≻' => '⊁',
        '∃' => '∄',
        _ => return None,
    })
}
