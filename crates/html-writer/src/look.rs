//! The CSS of a page from its theme's [`Look`]: the `fw-*` design tokens, the base CSS
//! every theme shares, the theme's own CSS, and their dark colours when the page has
//! them (V4-D11). The tokens come from the theme's manifest, so that the page and the
//! theme PDF agree.

use formwork_core::theme::ColorScheme;
use formwork_docx::theme::look::{self, Look, Role};

use crate::code;

/// The CSS every theme shares: layout, light colours and the rules of every element.
const BASE_CSS: &str = include_str!("look.css");

/// The CSS of each built-in theme, by id. A theme may redefine any rule of the base.
const THEMES: [(&str, &str); 7] = [
    ("paper", include_str!("themes/paper.css")),
    ("article", include_str!("themes/article.css")),
    ("report", include_str!("themes/report.css")),
    ("memo", include_str!("themes/memo.css")),
    ("spec", include_str!("themes/spec.css")),
    ("docs", include_str!("themes/docs.css")),
    ("handout", include_str!("themes/handout.css")),
];

/// The line of a CSS file after which its dark colours come.
const DARK_MARK: &str = "/* @dark */";

/// Pixels of the web page per point of the PDF's body text.
const PIXELS_PER_POINT: f64 = 1.5;

/// The reader's fonts after the sans-serif families.
const SANS: &str = "system-ui, -apple-system, \"Segoe UI\", Roboto, sans-serif";

/// The reader's fonts after the serif families.
const SERIF: &str = "Georgia, \"Times New Roman\", serif";

/// The reader's fonts after the code families.
const MONO: &str = "ui-monospace, \"SF Mono\", Menlo, Consolas, monospace";

/// The shipped families with serifs, which fall back on the reader's serif fonts.
const SERIF_FAMILIES: [&str; 4] = [
    "Source Serif 4",
    "IBM Plex Serif",
    "Libertinus Serif",
    "CMU Serif",
];

/// The value of the `color-scheme` meta element of a page in `look`.
pub(crate) fn schemes(look: &Look) -> &'static str {
    match look.scheme {
        ColorScheme::Auto => "light dark",
        ColorScheme::Light => "light",
        ColorScheme::Dark => "dark",
    }
}

/// The CSS of a page in `look`: its tokens, the base and theme rules, and the colours of
/// its colour scheme; the code colours only when the page has `code`, in the light theme
/// `code_theme` (the profile's), else the default one.
pub(crate) fn css(look: &Look, code: bool, code_theme: Option<&str>) -> String {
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
    let fonts: String = Role::ALL
        .iter()
        .map(|role| {
            let (family, shipped) = look.family(*role);
            let generic = match role {
                Role::Code => MONO,
                Role::Math => "math",
                _ if SERIF_FAMILIES.contains(&shipped) => SERIF,
                _ => SANS,
            };
            format!(
                " --fw-font-{}: {};",
                role.name(),
                stack(family, shipped, generic)
            )
        })
        .collect();
    let size = (look.manifest.size * PIXELS_PER_POINT).round();
    let theme = THEMES
        .iter()
        .find(|(id, _)| *id == look.manifest.id)
        .map_or(THEMES[0].1, |(_, css)| css);
    let (base_light, base_dark) = split_dark(BASE_CSS);
    let (theme_light, theme_dark) = split_dark(theme);
    let code_colours = look.manifest.dark_code.map_or_else(String::new, |colours| {
        format!(
            " --fw-code-bg: {}; --fw-code-fg: {}; --fw-code-label: {};",
            colours.background, colours.text, colours.label
        )
    });
    let mut light = format!(
        ":root {{ --fw-accent: {};{alerts}{fonts}{code_colours} --fw-size: {size}px; }}\n{base_light}\n{theme_light}\n",
        look.accent
    );
    let mut dark = format!("{base_dark}\n{theme_dark}");
    if code {
        let dark_code = code::dark_css();
        match look.manifest.dark_code {
            Some(_) => light.push_str(&dark_code),
            None => light.push_str(&code::light_css(code_theme)),
        }
        dark = format!("{dark}\n{dark_code}");
    }
    match look.scheme {
        ColorScheme::Auto => {
            format!("{light}\n@media (prefers-color-scheme: dark) {{\n{dark}\n}}\n")
        }
        ColorScheme::Light => light,
        ColorScheme::Dark => format!("{light}\n{dark}\n"),
    }
}

/// The rules of a CSS file before its [`DARK_MARK`] and after it.
fn split_dark(css: &str) -> (&str, &str) {
    css.split_once(DARK_MARK).unwrap_or((css, ""))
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
    use formwork_core::theme::{HtmlSettings, Theme, ThemeFonts};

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
                ..HtmlSettings::default()
            }),
            ..Theme::default()
        };
        let look = Look::of(&theme);
        let css = css(&look, true, None);
        assert!(css.contains("--fw-accent: #5E3A8C"), "{css}");
        assert!(css.contains("--fw-caution: #cf222e"), "{css}");
        assert!(
            css.contains("--fw-font-code: \"Liberation Mono\", \"IBM Plex Mono\""),
            "{css}"
        );
        assert!(schemes(&look) == "light" && !css.contains("prefers-color-scheme"));
        let auto = Look::of(&Theme::default());
        assert!(css_of(&auto, false).contains("@media (prefers-color-scheme: dark)"));
        assert!(css_of(&auto, false).contains("--fw-font-text: \"Inter\""));
        // The code colours come only with code.
        assert!(!css_of(&auto, false).contains(".hl-") && css_of(&auto, true).contains(".hl-"));
    }

    fn css_of(look: &Look, code: bool) -> String {
        css(look, code, None)
    }

    #[test]
    fn every_theme_has_its_css_and_light_only_themes_have_no_dark_rules() {
        for manifest in look::MANIFESTS {
            let theme = Theme::from_base(manifest.id.parse().unwrap());
            let look = Look::of(&theme);
            let css = css(&look, false, None);
            assert!(
                css.contains(&format!("/* {}: ", manifest.id)),
                "{}",
                manifest.id
            );
            assert_eq!(
                css.contains("prefers-color-scheme"),
                manifest.dark,
                "{}",
                manifest.id
            );
            assert!(!css.contains(DARK_MARK), "{}", manifest.id);
        }
        let report = Look::of(&Theme::from_base("report".parse().unwrap()));
        assert!(css(&report, false, None).contains("--fw-font-text: \"Source Serif 4\", Georgia"));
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
