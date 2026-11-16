//! Typography for the profile editor: the rules a language gets by default, and a sample
//! text as a variant's rules write it (SPEC §7.1, V3 D15).

use formwork_core::Output;
use formwork_core::typography::{Typography, TypographyRules};

/// The typography record of a variant in the language `lang` with every rule set to the
/// language default: what a variant without a record gets (SPEC §7.1).
pub fn typography_defaults(lang: &str) -> Typography {
    let rules = TypographyRules::defaults(lang);
    Typography {
        space_before: Some(rules.space_before),
        quotes: Some(rules.quotes),
        apostrophe: Some(rules.apostrophe),
        ellipsis: Some(rules.ellipsis),
        em_dash: Some(rules.em_dash),
        dates: Some(rules.dates),
        numbers: Some(rules.numbers),
        hyphenation: Some(rules.hyphenation),
        ..Typography::default()
    }
}

/// `text`, a paragraph of body text, as the `typography` record of a variant in the
/// language `lang` writes it: what the editor shows while the user changes the rules.
/// With typography off, the text stays as written. A date format that cannot be written in
/// `lang` leaves dates as they are, with its FMT-07 warning.
pub fn typeset_sample(typography: &Typography, lang: &str, text: &str) -> Output<String> {
    match typography.rules(lang) {
        Some(rules) => formwork_docx::typeset(rules, lang, text),
        None => Output {
            value: text.to_owned(),
            warnings: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use formwork_core::typography::{Dates, EmDash, Quotes, SpaceBefore};

    use super::*;

    #[test]
    fn defaults_set_every_rule_of_the_language() {
        let fr = typography_defaults("fr-FR");
        assert_eq!(fr.space_before, Some(SpaceBefore::Thin));
        assert_eq!(fr.quotes, Some(Quotes::French));
        assert_eq!(fr.dates, Some(Dates::Format("d MMMM yyyy".into())));
        assert_eq!(fr.hyphenation, Some(false));
        assert!(fr.enabled);
        assert_eq!(typography_defaults("it").quotes, Some(Quotes::Keep));
        // A full record gives the same rules as no record at all.
        assert_eq!(fr.rules("fr"), Typography::default().rules("fr"));
    }

    #[test]
    fn the_sample_follows_the_rules_of_the_variant() {
        let text = "\"Hello\"! It costs 1234,5 € — on 2026-11-12...";
        let fr = typeset_sample(&Typography::default(), "fr", text);
        assert_eq!(
            fr.value,
            "«\u{202F}Hello\u{202F}»\u{202F}! It costs 1\u{202F}234,5 €\u{202F}; on 12 novembre 2026…"
        );
        assert!(fr.warnings.is_empty());

        let edited = Typography {
            quotes: Some(Quotes::English),
            em_dash: Some(EmDash::Comma),
            ..Typography::default()
        };
        let en = typeset_sample(&edited, "en", text).value;
        assert_eq!(en, "“Hello”! It costs 1234,5 €, on 2026-11-12…");
        assert_eq!(typeset_sample(&Typography::off(), "fr", text).value, text);
    }
}
