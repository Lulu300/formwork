//! Code blocks highlighted with CSS classes, and the CSS of those classes, from the
//! `syntect` syntaxes and themes the DOCX uses (COD-01, COD-06).

use std::sync::LazyLock;

use syntect::highlighting::{Theme, ThemeSet};
use syntect::html::{ClassStyle, ClassedHTMLGenerator, css_for_theme_with_class_style};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::writer::escape;

/// The prefix of the highlighting classes, so that they never meet the page's own.
const CLASSES: ClassStyle = ClassStyle::SpacedPrefixed { prefix: "hl-" };

/// The theme of the light colours when the profile sets no `code_theme`.
const LIGHT_THEME: &str = "InspiredGitHub";

/// The theme of the dark colours.
const DARK_THEME: &str = "base16-ocean.dark";

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

/// The HTML of `code`: spans with highlighting classes when the language is known, else
/// the escaped text (COD-06).
pub(crate) fn highlight(code: &str, language: Option<&str>) -> String {
    let Some(syntax) = language.and_then(|name| SYNTAXES.find_syntax_by_token(name)) else {
        return escape(code);
    };
    let mut generator = ClassedHTMLGenerator::new_with_class_style(syntax, &SYNTAXES, CLASSES);
    for line in LinesWithEndings::from(code) {
        if generator
            .parse_html_for_line_which_includes_newline(line)
            .is_err()
        {
            return escape(code);
        }
    }
    generator.finalize()
}

/// The CSS of the highlighting classes in the light theme `name`, else the default one.
pub(crate) fn light_css(name: Option<&str>) -> String {
    let theme = name
        .and_then(|name| THEMES.themes.get(name))
        .unwrap_or_else(|| &THEMES.themes[LIGHT_THEME]);
    css(theme)
}

/// The CSS of the highlighting classes in dark colours.
pub(crate) fn dark_css() -> String {
    css(&THEMES.themes[DARK_THEME])
}

/// The colour rules of `theme`, without the block colours: the page's tokens give those.
fn css(theme: &Theme) -> String {
    let css = css_for_theme_with_class_style(theme, CLASSES).unwrap_or_default();
    // The first rule is the block's own foreground and background.
    match css.split_once("}\n") {
        Some((_, rules)) if css.contains(".hl-code") => rules.trim().to_owned(),
        _ => css,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cod_01_known_languages_get_classes_and_others_stay_text() {
        let html = highlight("fn main() { \"<x>\" }", Some("rust"));
        assert!(html.contains("class=\"hl-"), "{html}");
        assert!(
            html.contains("&lt;x&gt;") && !html.contains("<x>"),
            "{html}"
        );
        assert_eq!(highlight("<b> & c", Some("nolang")), "&lt;b&gt; &amp; c");
        assert_eq!(highlight("a", None), "a");
    }

    #[test]
    fn the_css_holds_the_class_rules_only() {
        let css = light_css(None);
        assert!(css.contains(".hl-") && !css.contains(".hl-code"), "{css}");
        assert!(dark_css().contains(".hl-"));
        assert_eq!(light_css(Some("unknown")), light_css(None));
    }
}
