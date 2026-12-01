//! Formwork's own code, moved from Formwork's DOCX writer (WP-61); under the crate's
//! Apache-2.0 licence. See CHANGES.md.
//!
//! The preparation every LaTeX writer applies before parsing (MTH-02), for formulas as
//! agents often write them: `\displaystyle` and `\textstyle` are dropped, and a display
//! block with a top-level `\\` is wrapped in `gathered`.

use crate::Display;

/// The formula as the parser reads it.
pub(crate) fn prepare(latex: &str, display: Display) -> String {
    let latex = without_style_commands(latex);
    if display == Display::Block && has_top_level_row_break(&latex) {
        format!(r"\begin{{gathered}}{latex}\end{{gathered}}")
    } else {
        latex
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
    use crate::latex_to_omml;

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
        assert!(latex_to_omml(r"\displaystyle \sum_i x_i", Display::Inline).is_ok());
    }

    #[test]
    fn mth_02_a_display_block_with_rows_is_gathered() {
        assert!(has_top_level_row_break(r"a = b \\ c = d"));
        assert!(!has_top_level_row_break(
            r"\begin{pmatrix} a \\ b \end{pmatrix}"
        ));
        assert!(!has_top_level_row_break(r"{a \\ b}"));
        assert!(!has_top_level_row_break(r"a \{ b"));
        let omml = latex_to_omml(r"a = b \\ c = d", Display::Block).unwrap();
        assert!(omml.contains("<m:eqArr>"), "{omml}");
        // Inline math keeps its rows to the converter, which refuses them.
        assert!(latex_to_omml(r"a \\ b", Display::Inline).is_err());
    }
}
