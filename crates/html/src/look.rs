//! The look of a page from the theme's settings: the `fw-*` design tokens, light and dark
//! colours, the fonts each role asks for, and the page around the body (V4-D11).

use formwork_core::theme::{ColorScheme, MAX_THEME_TOC_DEPTH, Theme, TocShow};

use crate::code;
use crate::fonts::{Family, Role};
use crate::writer::escape;

/// The built-in look: layout, light colours and the rules every theme shares.
const LOOK_CSS: &str = include_str!("look.css");

/// The dark colours of the built-in look, and diagrams on a light card.
const DARK_TOKENS: &str = ":root { --fw-ink: #E6F9F7; --fw-muted: #9198a1; --fw-rule: #3d444d; --fw-canvas: #151b23; --fw-bg: #0D151F; --fw-accent: #3CABE0; --fw-note: #3CABE0; --fw-tip: #3fb950; --fw-important: #ab7df8; --fw-warning: #d29922; --fw-caution: #f85149; }\nfigure.diagram svg { background: #ffffff; border-radius: 6px; padding: 8px; }";

/// The accent colour when the theme sets none.
const ACCENT: &str = "#115DF2";

/// The font families when the theme names none (WP-55 Q5).
const TEXT_FONT: &str = "Inter";
const CODE_FONT: &str = "IBM Plex Mono";
const MATH_FONT: &str = "Libertinus Math";

/// The heading levels a table of contents lists when the theme does not say.
const TOC_DEPTH: u8 = 3;

/// The faces a page uses in each role: (weight, italic).
const TEXT_FACES: &[(u16, bool)] = &[(400, false), (400, true), (700, false), (700, true)];
const HEADING_FACES: &[(u16, bool)] = &[(600, false)];
const CODE_FACES: &[(u16, bool)] = &[(400, false)];
const MATH_FACES: &[(u16, bool)] = &[(400, false)];

/// The theme settings a page follows.
pub(crate) struct Look {
    /// When the table of contents shows.
    pub toc_show: TocShow,
    /// How many heading levels it lists.
    pub toc_depth: u8,
    /// Whether headings are numbered.
    pub numbering: bool,
    accent: Option<String>,
    text_font: String,
    headings_font: String,
    code_font: String,
    scheme: ColorScheme,
    /// The `syntect` theme of the light code colours (`code_theme`).
    code_theme: Option<String>,
}

impl Look {
    /// The look of `theme`, its code coloured with the profile's `code_theme`.
    pub(crate) fn of(theme: &Theme, code_theme: Option<&str>) -> Self {
        let fonts = theme.fonts.clone().unwrap_or_default();
        let text_font = fonts.text.unwrap_or_else(|| TEXT_FONT.to_owned());
        let toc = theme.toc.clone().unwrap_or_default();
        Self {
            toc_show: toc.show.unwrap_or(TocShow::Auto),
            toc_depth: toc
                .depth
                .map_or(TOC_DEPTH, |depth| depth.get())
                .min(MAX_THEME_TOC_DEPTH),
            numbering: theme.numbering == Some(true),
            accent: theme
                .accent
                .as_ref()
                .map(|accent| accent.as_str().to_owned()),
            headings_font: fonts.headings.unwrap_or_else(|| text_font.clone()),
            text_font,
            code_font: fonts.code.unwrap_or_else(|| CODE_FONT.to_owned()),
            scheme: theme
                .html
                .as_ref()
                .and_then(|html| html.color_scheme)
                .unwrap_or(ColorScheme::Auto),
            code_theme: code_theme.map(str::to_owned),
        }
    }

    /// The font families of each role, with the shipped family that stands in for each
    /// and the faces the page uses.
    pub(crate) fn families(&self) -> Vec<Family> {
        vec![
            Family::new(&self.text_font, TEXT_FONT, Role::Text, TEXT_FACES),
            Family::new(&self.headings_font, TEXT_FONT, Role::Text, HEADING_FACES),
            Family::new(&self.code_font, CODE_FONT, Role::Code, CODE_FACES),
            Family::new(MATH_FONT, MATH_FONT, Role::Math, MATH_FACES),
        ]
    }

    /// The whole page: `body` with its title, `fonts` (the `@font-face` rules) and the CSS.
    /// Its policy forbids scripts and anything from outside the page.
    pub(crate) fn page(&self, lang: &str, title: &str, fonts: &str, body: &str) -> String {
        let schemes = match self.scheme {
            ColorScheme::Auto => "light dark",
            ColorScheme::Light => "light",
            ColorScheme::Dark => "dark",
        };
        format!(
            "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; font-src data:; style-src 'unsafe-inline'; style-src-attr 'unsafe-inline'\">\n\
             <meta name=\"color-scheme\" content=\"{schemes}\">\n\
             <meta name=\"generator\" content=\"Formwork {version}\">\n\
             <title>{title}</title>\n<style>\n{fonts}{css}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
            lang = escape(lang),
            version = env!("CARGO_PKG_VERSION"),
            title = escape(title),
            css = self.css(),
        )
    }

    /// The tokens of the theme's settings, the built-in CSS, and the colours of the
    /// colour scheme, code included.
    fn css(&self) -> String {
        let accent = self.accent.as_deref().unwrap_or(ACCENT);
        let mut css = format!(
            ":root {{ --fw-accent: {accent}; --fw-font-text: {}; --fw-font-headings: {}; \
             --fw-font-code: {}; --fw-font-math: {}; }}\n{LOOK_CSS}",
            stack(&self.text_font, TEXT_FONT, SANS),
            stack(&self.headings_font, TEXT_FONT, SANS),
            stack(&self.code_font, CODE_FONT, MONO),
            stack(MATH_FONT, MATH_FONT, "math"),
        );
        let mut dark = DARK_TOKENS.to_owned();
        if let Some(accent) = &self.accent {
            dark.push_str(&format!(
                "\n:root {{ --fw-accent: color-mix(in srgb, {accent} 60%, white); }}"
            ));
        }
        let dark = format!("{dark}\n{}", code::dark_css());
        let light = code::light_css(self.code_theme.as_deref());
        match self.scheme {
            ColorScheme::Auto => {
                css.push_str(&format!(
                    "{light}\n@media (prefers-color-scheme: dark) {{\n{dark}\n}}\n"
                ));
            }
            ColorScheme::Light => css.push_str(&format!("{light}\n")),
            ColorScheme::Dark => css.push_str(&format!("{dark}\n")),
        }
        css
    }
}

/// The reader's fonts after the sans-serif families.
const SANS: &str = "system-ui, -apple-system, \"Segoe UI\", Roboto, sans-serif";

/// The reader's fonts after the code families.
const MONO: &str = "ui-monospace, \"SF Mono\", Menlo, Consolas, monospace";

/// A CSS font stack: `family` quoted, then the shipped family `shipped` that stands in
/// for it when Formwork does not ship it (SMP-03), then the reader's `generic` fonts.
fn stack(family: &str, shipped: &str, generic: &str) -> String {
    let quote = |name: &str| -> String {
        let name: String = name
            .chars()
            .filter(|c| !matches!(c, '"' | '\\' | '<' | '>' | ';' | '{' | '}'))
            .collect();
        format!("\"{name}\"")
    };
    if family.eq_ignore_ascii_case(shipped) {
        format!("{}, {generic}", quote(family))
    } else {
        format!("{}, {}, {generic}", quote(family), quote(shipped))
    }
}

#[cfg(test)]
mod tests {
    use formwork_core::theme::{HtmlSettings, ThemeFonts};

    use super::*;

    #[test]
    fn theme_settings_become_tokens() {
        let theme = Theme {
            accent: Some("#5E3A8C".to_owned().try_into().unwrap()),
            fonts: Some(ThemeFonts {
                code: Some("Liberation Mono".into()),
                ..ThemeFonts::default()
            }),
            html: Some(HtmlSettings {
                color_scheme: Some(ColorScheme::Light),
                fonts: None,
            }),
            ..Theme::default()
        };
        let look = Look::of(&theme, None);
        let page = look.page("en", "T", "", "");
        assert!(page.contains("--fw-accent: #5E3A8C"), "{page}");
        assert!(
            page.contains("--fw-font-code: \"Liberation Mono\""),
            "{page}"
        );
        assert!(page.contains("content=\"light\"") && !page.contains("prefers-color-scheme"));
        let auto = Look::of(&Theme::default(), None).page("en", "T", "", "");
        assert!(auto.contains("@media (prefers-color-scheme: dark)"));
        assert!(auto.contains("--fw-font-text: \"Inter\""));
    }

    #[test]
    fn a_font_name_cannot_leave_its_css_string() {
        assert_eq!(
            stack("A\"; } body{x", "Inter", "serif"),
            "\"A  bodyx\", \"Inter\", serif"
        );
        assert_eq!(stack("Inter", "Inter", "serif"), "\"Inter\", serif");
    }
}
