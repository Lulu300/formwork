//! The seam between Formwork and its LaTeX → OMML converter (MTH-02): the only module
//! that calls `formwork_math`, so that the converter can be replaced behind it.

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
/// `m:oMathPara`, without namespace declaration, from the formula [`prepared`].
/// `Refused` when it cannot be converted without loss.
pub(crate) fn to_omml(latex: &str, display: Display) -> Result<String, Refused> {
    formwork_math::latex_to_omml(&prepared(latex, display), display)
}

/// The Typst math markup of a LaTeX formula, for the theme PDF, prepared as for
/// [`to_omml`]; `None` when it cannot be converted without loss (MTH-02).
///
/// Until `formwork_math::latex_to_typst` comes (WP-61), every formula is refused and
/// stays code: this is the one function to switch over to it.
pub(crate) fn to_typst(latex: &str, display: Display) -> Option<String> {
    // With WP-61: `formwork_math::latex_to_typst(&prepared(latex, display), display).ok()`.
    let _ = (latex, display);
    None
}

/// The formula as the converters take it: without `\displaystyle` and `\textstyle`, and a
/// display block with a top-level `\\` wrapped in `gathered`, as agents often write them.
fn prepared(latex: &str, display: Display) -> String {
    let latex = without_style_commands(latex);
    if display == Display::Block && has_top_level_row_break(&latex) {
        return format!(r"\begin{{gathered}}{latex}\end{{gathered}}");
    }
    latex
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

/// The formula without `\displaystyle` and `\textstyle`, which only change the size in
/// LaTeX and which the converter refuses.
fn without_style_commands(latex: &str) -> String {
    let mut out = String::with_capacity(latex.len());
    let mut rest = latex;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let command = &rest[at..];
        let name_len = command[1..]
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(command.len() - 1);
        let name = &command[1..1 + name_len];
        if matches!(name, "displaystyle" | "textstyle") {
            rest = &command[1 + name_len..];
            continue;
        }
        // A command, or an escaped character such as `\\` or `\{`, kept whole.
        let len = 1 + if name_len > 0 {
            name_len
        } else {
            command[1..].chars().next().map_or(0, char::len_utf8)
        };
        out.push_str(&command[..len]);
        rest = &command[len..];
    }
    out.push_str(rest);
    out
}

/// Whether the formula breaks a row (`\\`) outside any group or environment.
fn has_top_level_row_break(latex: &str) -> bool {
    let bytes = latex.as_bytes();
    let (mut groups, mut environments) = (0_usize, 0_usize);
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                let name_len = bytes[i + 1..]
                    .iter()
                    .take_while(|b| b.is_ascii_alphabetic())
                    .count();
                match &latex[i + 1..i + 1 + name_len] {
                    "" if bytes.get(i + 1) == Some(&b'\\') && groups + environments == 0 => {
                        return true;
                    }
                    "begin" => environments += 1,
                    "end" => environments = environments.saturating_sub(1),
                    _ => {}
                }
                // An escaped character (`\{`, `\\`) is skipped with its backslash.
                i += 1 + name_len.max(1);
                continue;
            }
            b'{' => groups += 1,
            b'}' => groups = groups.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mth_02_style_commands_are_dropped() {
        assert_eq!(
            without_style_commands(r"\displaystyle\frac{a}{b} + \textstyle x"),
            r"\frac{a}{b} +  x"
        );
        assert_eq!(
            without_style_commands(r"\displaystyles \\ \{ é"),
            r"\displaystyles \\ \{ é"
        );
        assert!(to_omml(r"\displaystyle \sum_i x_i", Display::Inline).is_ok());
    }

    #[test]
    fn mth_02_a_display_block_with_rows_is_gathered() {
        assert!(has_top_level_row_break(r"a = b \\ c = d"));
        assert!(!has_top_level_row_break(
            r"\begin{pmatrix} a \\ b \end{pmatrix}"
        ));
        assert!(!has_top_level_row_break(r"{a \\ b}"));
        assert!(!has_top_level_row_break(r"a \{ b"));
        let omml = to_omml(r"a = b \\ c = d", Display::Block).unwrap();
        assert!(omml.contains("<m:eqArr>"), "{omml}");
        // Inline math keeps its rows to the converter, which refuses them.
        assert!(to_omml(r"a \\ b", Display::Inline).is_err());
    }

    #[test]
    fn mth_02_warnings_show_the_start_of_a_formula() {
        assert_eq!(shown("a +\n  b"), "a + b");
        let long = "x".repeat(50);
        assert_eq!(shown(&long), format!("{}…", "x".repeat(40)));
    }
}
