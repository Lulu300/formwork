//! Tests of the theme look.

use formwork_core::theme::{Accent, HtmlSettings, ThemeFonts, ThemeToc};

use super::front::short_date;
use super::*;

#[test]
fn every_theme_has_a_manifest_in_order() {
    let ids: Vec<_> = formwork_core::theme::BUILT_IN_THEMES
        .iter()
        .map(|theme| theme.id)
        .collect();
    let manifests: Vec<_> = MANIFESTS.iter().map(|manifest| manifest.id).collect();
    assert_eq!(ids, manifests);
    for manifest in MANIFESTS {
        assert!((1..=6).contains(&manifest.toc_depth), "{}", manifest.id);
        assert!(Accent::try_from(manifest.accent.to_owned()).is_ok());
    }
}

#[test]
fn unset_settings_take_the_base_theme_tokens() {
    let report = Look::of(&Theme::from_base("report".parse().unwrap()));
    assert_eq!(report.accent, "#5e3a8c");
    assert!(report.cover && report.numbering && report.toc_depth == 2);
    assert_eq!(report.family(Role::Headings), ("Inter", "Inter"));
    assert_eq!(report.scheme, ColorScheme::Light);
    let theme = Theme {
        accent: Some(Accent::try_from("#06344e".to_owned()).unwrap()),
        fonts: Some(ThemeFonts {
            text: Some("Acme Sans".into()),
            ..ThemeFonts::default()
        }),
        cover: Some(false),
        toc: Some(ThemeToc {
            show: Some(TocShow::Never),
            depth: None,
            ..ThemeToc::default()
        }),
        ..Theme::from_base("paper".parse().unwrap())
    };
    let paper = Look::of(&theme);
    assert_eq!(paper.accent, "#06344e");
    assert_eq!(paper.family(Role::Text), ("Acme Sans", "Inter"));
    // Paper sets its headings in its text font, so they follow it.
    assert_eq!(paper.family(Role::Headings), ("Acme Sans", "Inter"));
    assert!(!paper.cover && paper.toc_show == TocShow::Never);
    let article = Look::of(&Theme::from_base("article".parse().unwrap()));
    assert_eq!(
        article.family(Role::Code),
        ("CMU Typewriter Text", "CMU Typewriter Text")
    );
}

#[test]
fn smp_12_settings_a_theme_cannot_use_warn() {
    let theme = Theme {
        html: Some(HtmlSettings {
            color_scheme: Some(ColorScheme::Dark),
            fonts: None,
            ..HtmlSettings::default()
        }),
        logo: Some("theme/logo.svg".to_owned().try_into().unwrap()),
        ..Theme::from_base("report".parse().unwrap())
    };
    let look = Look::of(&theme);
    let keys = |web| -> Vec<&str> {
        look.warnings(web)
            .iter()
            .map(|warning| warning.text.key())
            .collect::<Vec<_>>()
    };
    // The logo and the custom files are used: they give no warning.
    assert!(keys(false).is_empty());
    assert_eq!(keys(true), ["SMP-12.light-only"]);
    let paper = Theme {
        html: theme.html.clone(),
        ..Theme::from_base("paper".parse().unwrap())
    };
    assert!(Look::of(&paper).warnings(true).is_empty());
}

#[test]
fn every_word_has_its_own_key() {
    let keys: std::collections::BTreeSet<_> = Word::ALL.iter().map(|w| w.key()).collect();
    assert_eq!(keys.len(), Word::ALL.len());
}

#[test]
fn dates_show_with_month_names_and_drafts_are_found() {
    assert_eq!(long_date("2026-11-20", "en"), "20 November 2026");
    assert_eq!(long_date("2026-11-20", "fr"), "20 novembre 2026");
    assert_eq!(short_date("2026-10-02", "en"), "2 Oct 2026");
    assert_eq!(long_date("Q4 2026", "en"), "Q4 2026");
    assert_eq!(long_date("2026-13-40", "en"), "2026-13-40");
    assert!(is_draft("Draft") && is_draft("Brouillon v2") && is_draft(" DRAFT: review"));
    for status in ["Final", "Final (no longer a draft)", "Drafted", "Projet"] {
        assert!(!is_draft(status), "{status}");
    }
}
