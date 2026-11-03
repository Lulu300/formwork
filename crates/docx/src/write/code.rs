//! Syntax coloring of code blocks with `syntect` (pure-Rust regex engine).

use std::sync::LazyLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{Color, FontStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;

/// Theme used when the profile sets none.
pub(super) const DEFAULT_THEME: &str = "InspiredGitHub";

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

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
    THEMES.themes.get(name)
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
    let Some(syntax) = language.and_then(|l| SYNTAXES.find_syntax_by_token(l)) else {
        return code.split('\n').map(plain).collect();
    };
    let default_color = theme.settings.foreground;
    let mut highlighter = HighlightLines::new(syntax, theme);
    code.split('\n')
        .map(|line| {
            let with_end = format!("{line}\n");
            let Ok(ranges) = highlighter.highlight_line(&with_end, &SYNTAXES) else {
                return plain(line);
            };
            let mut tokens: Vec<Token> = Vec::new();
            for (style, text) in ranges {
                let token = Token {
                    text: text.trim_end_matches('\n').to_owned(),
                    color: Some(style.foreground)
                        .filter(|c| Some(*c) != default_color)
                        .map(hex),
                    bold: style.font_style.contains(FontStyle::BOLD),
                    italic: style.font_style.contains(FontStyle::ITALIC),
                };
                // Neighbors with the same look share one run.
                match tokens.last_mut() {
                    _ if token.text.is_empty() => {}
                    Some(last)
                        if (&last.color, last.bold, last.italic)
                            == (&token.color, token.bold, token.italic) =>
                    {
                        last.text += &token.text;
                    }
                    _ => tokens.push(token),
                }
            }
            tokens
        })
        .collect()
}

fn hex(c: Color) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}
