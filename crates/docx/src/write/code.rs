//! Syntax coloring of code blocks with `syntect` (pure-Rust regex engine).

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use syntect::easy::HighlightLines;
use syntect::highlighting::{Color, FontStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

/// Theme used when the profile sets none.
pub(super) const DEFAULT_THEME: &str = "InspiredGitHub";

/// The bundled color themes (a few KB), kept once for every output.
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

/// The bundled syntax definitions (tens of MB once loaded and compiled), shared across
/// outputs while cached and droppable through [`crate::release_caches`] in long-lived
/// hosts such as the desktop app.
static SYNTAXES: Mutex<Option<Arc<SyntaxSet>>> = Mutex::new(None);

// Syntax loads made by the current thread, so a test can count its own loads while other
// tests fill the shared cache.
#[cfg(test)]
thread_local! {
    static LOADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The bundled `syntect` themes, shared by every output without loading the syntax set
/// (COD-01).
pub fn syntect_themes() -> &'static ThemeSet {
    &THEMES
}

/// The bundled `syntect` syntax set, loaded on demand and shared while cached (COD-01).
pub fn syntect_syntaxes() -> Arc<SyntaxSet> {
    let mut guard = SYNTAXES.lock().unwrap_or_else(PoisonError::into_inner);
    guard.get_or_insert_with(load_syntaxes).clone()
}

/// Builds the bundled syntax set; the one place that counts loads in tests.
fn load_syntaxes() -> Arc<SyntaxSet> {
    #[cfg(test)]
    LOADS.with(|loads| loads.set(loads.get() + 1));
    Arc::new(SyntaxSet::load_defaults_newlines())
}

/// Drops the cached `syntect` syntax set so long-lived hosts release its memory when idle;
/// any in-flight conversion keeps its `Arc` until finished.
pub(crate) fn release_syntaxes() {
    *SYNTAXES.lock().unwrap_or_else(PoisonError::into_inner) = None;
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
    let Some(lang) = language else {
        return code.split('\n').map(plain).collect();
    };
    let syntaxes = syntect_syntaxes();
    let Some(syntax) = syntaxes.find_syntax_by_token(lang) else {
        return code.split('\n').map(plain).collect();
    };
    let default_color = theme.settings.foreground;
    let mut highlighter = HighlightLines::new(syntax, theme);
    let mut styled = |line: &str| {
        let Ok(ranges) = highlighter.highlight_line(line, &syntaxes) else {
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
        let first = syntect_syntaxes();
        let second = syntect_syntaxes();
        assert!(Arc::ptr_eq(&first, &second));
        assert!(syntect_themes().themes.contains_key(DEFAULT_THEME));
        // Releasing drops the cached set: the next call builds a new one. Other tests may
        // fill the global cache at any time, so only the pointers are compared.
        release_syntaxes();
        assert!(!Arc::ptr_eq(&first, &syntect_syntaxes()));
    }

    #[test]
    fn highlighting_without_a_language_loads_no_syntaxes() {
        // `LOADS` counts this thread's loads only, so other tests filling the shared cache
        // cannot disturb it. Another thread refilling the cache after the release can only
        // hide a regression, never fake one.
        let loads = LOADS.with(std::cell::Cell::get);
        release_syntaxes();
        let plain = highlight("a\nb", None, theme(DEFAULT_THEME).unwrap());
        assert_eq!(plain.len(), 2);
        assert_eq!(LOADS.with(std::cell::Cell::get), loads);
        // The counter does see a load made on this thread.
        load_syntaxes();
        assert_eq!(LOADS.with(std::cell::Cell::get), loads + 1);
    }
}
