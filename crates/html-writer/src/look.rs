//! The look of a page from the theme's settings: the `fw-*` design tokens, light and dark
//! colours and the font family of each role (V4-D11). The defaults are the theme
//! outputs' shared ones ([`look`]), so that the page and the theme PDF agree.

use formwork_core::theme::{ColorScheme, MAX_THEME_TOC_DEPTH, Theme, TocShow};
use formwork_docx::theme::look;

use crate::code;
use crate::writer::Role;

/// The built-in look: layout, light colours and the rules every theme shares.
const LOOK_CSS: &str = include_str!("look.css");

/// The dark colours of the built-in look, and diagrams on a light card.
const DARK_TOKENS: &str = ":root { --fw-ink: #E6F9F7; --fw-muted: #9198a1; --fw-rule: #3d444d; --fw-canvas: #151b23; --fw-bg: #0D151F; --fw-accent: #3CABE0; --fw-note: #3CABE0; --fw-tip: #3fb950; --fw-important: #ab7df8; --fw-warning: #d29922; --fw-caution: #f85149; }\nfigure.diagram svg { background: #ffffff; border-radius: 6px; padding: 8px; }";

/// The reader's fonts after the sans-serif families.
const SANS: &str = "system-ui, -apple-system, \"Segoe UI\", Roboto, sans-serif";

/// The reader's fonts after the code families.
const MONO: &str = "ui-monospace, \"SF Mono\", Menlo, Consolas, monospace";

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
        let text_font = fonts.text.unwrap_or_else(|| look::TEXT_FONT.to_owned());
        let toc = theme.toc.clone().unwrap_or_default();
        Self {
            toc_show: toc.show.unwrap_or(TocShow::Auto),
            toc_depth: toc
                .depth
                .map_or(look::TOC_DEPTH, |depth| depth.get())
                .min(MAX_THEME_TOC_DEPTH),
            numbering: theme.numbering == Some(true),
            accent: theme
                .accent
                .as_ref()
                .map(|accent| accent.as_str().to_owned()),
            headings_font: fonts.headings.unwrap_or_else(|| text_font.clone()),
            text_font,
            code_font: fonts.code.unwrap_or_else(|| look::CODE_FONT.to_owned()),
            scheme: theme
                .html
                .as_ref()
                .and_then(|html| html.color_scheme)
                .unwrap_or(ColorScheme::Auto),
            code_theme: code_theme.map(str::to_owned),
        }
    }

    /// The family of a role, and the shipped family that stands in for it when Formwork
    /// does not ship it (SMP-03).
    pub(crate) fn family(&self, role: Role) -> (&str, &'static str) {
        match role {
            Role::Text => (&self.text_font, look::TEXT_FONT),
            Role::Headings => (&self.headings_font, look::TEXT_FONT),
            Role::Code => (&self.code_font, look::CODE_FONT),
            Role::Math => (look::MATH_FONT, look::MATH_FONT),
        }
    }

    /// The value of the `color-scheme` meta element.
    pub(crate) fn schemes(&self) -> &'static str {
        match self.scheme {
            ColorScheme::Auto => "light dark",
            ColorScheme::Light => "light",
            ColorScheme::Dark => "dark",
        }
    }

    /// The tokens of the theme's settings, the built-in CSS, and the colours of the
    /// colour scheme; the code colours only when the page has `code`.
    pub(crate) fn css(&self, code: bool) -> String {
        let accent = self.accent.as_deref().unwrap_or(look::ACCENT);
        let alerts: String = look::ALERTS
            .iter()
            .map(|kind| {
                format!(
                    " --fw-{}: {};",
                    look::alert_name(*kind),
                    look::alert_colour(*kind)
                )
            })
            .collect();
        let stack = |role| {
            let (family, shipped) = self.family(role);
            let generic = match role {
                Role::Code => MONO,
                Role::Math => "math",
                _ => SANS,
            };
            stack(family, shipped, generic)
        };
        let mut css = format!(
            ":root {{ --fw-accent: {accent};{alerts} --fw-font-text: {}; --fw-font-headings: {}; \
             --fw-font-code: {}; --fw-font-math: {}; }}\n{LOOK_CSS}",
            stack(Role::Text),
            stack(Role::Headings),
            stack(Role::Code),
            stack(Role::Math),
        );
        let mut dark = DARK_TOKENS.to_owned();
        if let Some(accent) = &self.accent {
            dark.push_str(&format!(
                "\n:root {{ --fw-accent: color-mix(in srgb, {accent} 60%, white); }}"
            ));
        }
        let mut light = String::new();
        if code {
            light = code::light_css(self.code_theme.as_deref());
            dark = format!("{dark}\n{}", code::dark_css());
        }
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

/// A family name as a quoted CSS string, without the characters that could end it or
/// the rule around it.
pub fn css_family(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| !matches!(c, '"' | '\\' | '<' | '>' | ';' | '{' | '}'))
        .collect();
    format!("\"{name}\"")
}

/// A CSS font stack: `family`, then the shipped family `shipped` that stands in for it
/// when Formwork does not ship it (SMP-03), then the reader's `generic` fonts.
fn stack(family: &str, shipped: &str, generic: &str) -> String {
    if family.eq_ignore_ascii_case(shipped) {
        format!("{}, {generic}", css_family(family))
    } else {
        format!("{}, {}, {generic}", css_family(family), css_family(shipped))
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
        let css = look.css(true);
        assert!(css.contains("--fw-accent: #5E3A8C"), "{css}");
        assert!(css.contains("--fw-caution: #cf222e"), "{css}");
        assert!(
            css.contains("--fw-font-code: \"Liberation Mono\", \"IBM Plex Mono\""),
            "{css}"
        );
        assert!(look.schemes() == "light" && !css.contains("prefers-color-scheme"));
        let auto = Look::of(&Theme::default(), None);
        assert!(
            auto.css(false)
                .contains("@media (prefers-color-scheme: dark)")
        );
        assert!(auto.css(false).contains("--fw-font-text: \"Inter\""));
        // The code colours come only with code.
        assert!(!auto.css(false).contains(".hl-") && auto.css(true).contains(".hl-"));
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
