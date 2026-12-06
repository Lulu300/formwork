//! Syntax coloring of code blocks with `syntect` (pure-Rust regex engine).

use std::sync::LazyLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{Color, FontStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

/// Theme used when the profile sets none.
pub(super) const DEFAULT_THEME: &str = "InspiredGitHub";

/// The bundled syntaxes and themes, loaded once for every output that colors code (the
/// DOCX and the web page share them, so that their tables sit once in memory).
static SETS: LazyLock<(SyntaxSet, ThemeSet)> = LazyLock::new(|| {
    (
        SyntaxSet::load_defaults_newlines(),
        ThemeSet::load_defaults(),
    )
});

/// The bundled `syntect` syntaxes and themes, shared by every output (COD-01).
pub fn syntect_sets() -> (&'static SyntaxSet, &'static ThemeSet) {
    (&SETS.0, &SETS.1)
}

/// A piece of a code line with one color and font style.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Token {
    /// Token text, without the line end.
    pub text: String,
    /// Color as `RRGGBB`; `None` for the theme's default text color.
    pub color: Option<String>,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
}

/// The bundled theme with this name, or `None` when unknown.
pub(super) fn theme(name: &str) -> Option<&'static Theme> {
    SETS.1.themes.get(name)
}

/// Splits `code` into lines of tokens, colored when the language is known.
/// An unknown or missing language gives one plain token per line (COD-06).
pub(super) fn highlight(code: &str, language: Option<&str>, theme: &Theme) -> Vec<Vec<Token>> {
    let plain = |line: &str| {
        vec![Token {
            text: line.to_owned(),
            color: None,
            bold: false,
            italic: false,
        }]
    };
    let Some(syntax) = language.and_then(|l| SETS.0.find_syntax_by_token(l)) else {
        return code.split('\n').map(plain).collect();
    };
    let default_color = theme.settings.foreground;
    let mut highlighter = HighlightLines::new(syntax, theme);
    let mut styled = |line: &str| {
        let Ok(ranges) = highlighter.highlight_line(line, &SETS.0) else {
            return plain(line.trim_end_matches('\n'));
        };
        let mut tokens: Vec<Token> = Vec::new();
        // The look of the last token: neighbors with the same look share one run.
        let mut last = None;
        for (style, text) in ranges {
            let text = text.trim_end_matches('\n');
            let bold = style.font_style.contains(FontStyle::BOLD);
            let italic = style.font_style.contains(FontStyle::ITALIC);
            if text.is_empty() {
                continue;
            }
            match tokens.last_mut() {
                Some(token) if last == Some((style.foreground, bold, italic)) => {
                    token.text.push_str(text);
                }
                _ => {
                    last = Some((style.foreground, bold, italic));
                    tokens.push(Token {
                        text: text.to_owned(),
                        color: Some(style.foreground)
                            .filter(|c| Some(*c) != default_color)
                            .map(hex),
                        bold,
                        italic,
                    });
                }
            }
        }
        tokens
    };
    let mut lines: Vec<Vec<Token>> = LinesWithEndings::from(code)
        .map(|line| match line.ends_with('\n') {
            true => styled(line),
            // The syntaxes expect every line to end with a newline.
            false => styled(&format!("{line}\n")),
        })
        .collect();
    // The text after a final newline is one more, empty line.
    if code.is_empty() || code.ends_with('\n') {
        lines.push(styled("\n"));
    }
    lines
}

fn hex(c: Color) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cod_01_lines_keep_their_count_and_neighbors_share_a_run() {
        let theme = theme(DEFAULT_THEME).unwrap();
        let lines = highlight("let a = 1;\n\nb\n", Some("rust"), theme);
        // Three lines and the empty one after the final newline.
        assert_eq!(lines.len(), 4);
        assert!(lines[1].is_empty() && lines[3].is_empty());
        let text: String = lines[0].iter().map(|t| t.text.as_str()).collect();
        assert_eq!(text, "let a = 1;");
        assert!(lines[0].iter().any(|t| t.color.is_some()));
        assert!(lines[0].windows(2).all(|pair| {
            (&pair[0].color, pair[0].bold, pair[0].italic)
                != (&pair[1].color, pair[1].bold, pair[1].italic)
        }));
        // An unknown language gives plain lines (COD-06).
        let plain = highlight("x\ny", Some("nolang"), theme);
        assert_eq!(plain.len(), 2);
        assert_eq!(plain[1][0].text, "y");
    }

    #[test]
    fn the_web_page_and_the_docx_share_one_set_of_syntaxes_and_themes() {
        assert!(std::ptr::eq(syntect_sets().0, syntect_sets().0));
        assert!(syntect_sets().1.themes.contains_key(DEFAULT_THEME));
    }
}
