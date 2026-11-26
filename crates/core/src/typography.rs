//! Typography settings of a profile variant and the defaults of each language (SPEC §7.1,
//! V3 D15). The rules themselves run in the output format's crate, which knows what is
//! text and what is code, a URL or a field code.

use serde::{Deserialize, Serialize};

use crate::family::primary_subtag;
use crate::front_matter::is_date_format;

/// The `typography` record of a variant, as in `profile.yaml`. A rule left unset takes the
/// default of the variant's language ([`Typography::rules`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Typography {
    /// `false` skips every rule, hyphenation included: the template keeps its own setting.
    /// Set for one conversion by the CLI `--typography off` and the MCP `typography: false`.
    #[serde(skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// Space before `; : ! ?`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_before: Option<SpaceBefore>,
    /// What straight double quotes `"` become.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quotes: Option<Quotes>,
    /// A straight apostrophe after a letter becomes `’`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apostrophe: Option<bool>,
    /// Three dots `...` become `…`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ellipsis: Option<bool>,
    /// What an em dash used as punctuation becomes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub em_dash: Option<EmDash>,
    /// How unambiguous dates in the text are written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dates: Option<Dates>,
    /// How unambiguous numbers in the text are written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbers: Option<Numbers>,
    /// Word's automatic hyphenation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hyphenation: Option<bool>,
}

/// The rules of one conversion: a [`Typography`] record completed with the language
/// defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypographyRules {
    /// Space before `; : ! ?`.
    pub space_before: SpaceBefore,
    /// What straight double quotes become.
    pub quotes: Quotes,
    /// Straight apostrophe → `’`.
    pub apostrophe: bool,
    /// `...` → `…`.
    pub ellipsis: bool,
    /// What an em dash used as punctuation becomes.
    pub em_dash: EmDash,
    /// How dates are written.
    pub dates: Dates,
    /// How numbers are written.
    pub numbers: Numbers,
    /// Word's automatic hyphenation on or off.
    pub hyphenation: bool,
}

/// Space before `; : ! ?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceBefore {
    /// French use: U+202F before `; ! ?`, U+00A0 before `:`.
    Thin,
    /// U+00A0 before all four.
    Nbsp,
    /// No space before them: spaces there are removed.
    #[serde(rename = "none")]
    NoSpace,
    /// Left as written.
    Keep,
}

/// What straight double quotes become.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quotes {
    /// `« … »` with U+202F inside.
    French,
    /// `“ … ”`, and `‘ … ’` for single quotes.
    English,
    /// `„ … “`.
    German,
    /// Left as written.
    Keep,
}

/// What an em dash `—` used as punctuation, with a space on each side, becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmDash {
    /// Left as written.
    Keep,
    /// `;`.
    Semicolon,
    /// `,`.
    Comma,
    /// `:`.
    Colon,
    /// A spaced en dash `–`.
    EnDash,
    /// A pair of dashes around a remark becomes `( … )`.
    Parentheses,
}

/// How unambiguous dates in the text are written. Written `keep` or as a date format
/// such as `d MMMM yyyy` in `profile.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Dates {
    /// Left as written.
    Keep,
    /// Rewritten with this date format.
    Format(String),
}

/// How unambiguous numbers in the text are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Numbers {
    /// Left as written.
    Keep,
    /// `1 234,56`, with U+202F between thousands.
    French,
    /// `1.234,56`.
    German,
    /// `1,234.56`.
    English,
    /// `1234,56`.
    Plain,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            enabled: true,
            space_before: None,
            quotes: None,
            apostrophe: None,
            ellipsis: None,
            em_dash: None,
            dates: None,
            numbers: None,
            hyphenation: None,
        }
    }
}

impl Typography {
    /// The record that skips every rule, for one conversion.
    pub fn off() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }

    /// Whether the record sets nothing, so a variant without one stays without one.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }

    /// The rules for a variant in the language `lang`: each rule set here, else the
    /// language default ([`TypographyRules::defaults`]). `None` when typography is off.
    pub fn rules(&self, lang: &str) -> Option<TypographyRules> {
        if !self.enabled {
            return None;
        }
        let defaults = TypographyRules::defaults(lang);
        Some(TypographyRules {
            space_before: self.space_before.unwrap_or(defaults.space_before),
            quotes: self.quotes.unwrap_or(defaults.quotes),
            apostrophe: self.apostrophe.unwrap_or(defaults.apostrophe),
            ellipsis: self.ellipsis.unwrap_or(defaults.ellipsis),
            em_dash: self.em_dash.unwrap_or(defaults.em_dash),
            dates: self.dates.clone().unwrap_or(defaults.dates),
            numbers: self.numbers.unwrap_or(defaults.numbers),
            hyphenation: self.hyphenation.unwrap_or(defaults.hyphenation),
        })
    }
}

impl TypographyRules {
    /// The defaults of a language, by primary subtag (SPEC §7.1). French, English and German
    /// have their own; any other language, and `und`, change nothing.
    pub fn defaults(lang: &str) -> Self {
        let keep = Self {
            space_before: SpaceBefore::Keep,
            quotes: Quotes::Keep,
            apostrophe: false,
            ellipsis: false,
            em_dash: EmDash::Keep,
            dates: Dates::Keep,
            numbers: Numbers::Keep,
            hyphenation: false,
        };
        // Hyphenation stays off in every language: Word hyphenates the whole document, the
        // template's cover included, and breaks its labels in narrow cells.
        let common = Self {
            apostrophe: true,
            ellipsis: true,
            ..keep.clone()
        };
        match primary_subtag(lang).as_str() {
            "fr" => Self {
                space_before: SpaceBefore::Thin,
                quotes: Quotes::French,
                em_dash: EmDash::Semicolon,
                dates: Dates::Format("d MMMM yyyy".into()),
                numbers: Numbers::French,
                ..common
            },
            "en" => Self {
                space_before: SpaceBefore::NoSpace,
                quotes: Quotes::English,
                ..common
            },
            "de" => Self {
                space_before: SpaceBefore::NoSpace,
                quotes: Quotes::German,
                ..common
            },
            _ => keep,
        }
    }
}

impl TryFrom<String> for Dates {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value == "keep" {
            Ok(Self::Keep)
        } else if is_date_format(&value) {
            Ok(Self::Format(value))
        } else {
            Err(format!(
                "dates: {value:?} is neither keep nor a date format"
            ))
        }
    }
}

impl From<Dates> for String {
    fn from(dates: Dates) -> Self {
        match dates {
            Dates::Keep => "keep".into(),
            Dates::Format(format) => format,
        }
    }
}

/// Whether `flag` is set, to leave an `enabled: true` out of `profile.yaml`.
pub(crate) fn is_true(flag: &bool) -> bool {
    *flag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_language() {
        let fr = TypographyRules::defaults("fr-FR");
        assert_eq!(fr.space_before, SpaceBefore::Thin);
        assert_eq!(fr.quotes, Quotes::French);
        assert_eq!(fr.em_dash, EmDash::Semicolon);
        assert_eq!(fr.dates, Dates::Format("d MMMM yyyy".into()));
        assert_eq!(fr.numbers, Numbers::French);
        assert!(fr.apostrophe && fr.ellipsis && !fr.hyphenation);

        let en = TypographyRules::defaults("en");
        assert_eq!(en.space_before, SpaceBefore::NoSpace);
        assert_eq!(en.quotes, Quotes::English);
        assert_eq!(
            (en.em_dash, en.dates.clone(), en.numbers),
            (EmDash::Keep, Dates::Keep, Numbers::Keep)
        );
        assert!(en.apostrophe && en.ellipsis && !en.hyphenation);

        let de = TypographyRules::defaults("de");
        assert_eq!(de.quotes, Quotes::German);
        assert_eq!(de.space_before, SpaceBefore::NoSpace);
        assert_eq!(de.numbers, Numbers::Keep);
        assert!(!de.hyphenation);

        for lang in ["it", "und", ""] {
            let other = TypographyRules::defaults(lang);
            assert_eq!(other.space_before, SpaceBefore::Keep);
            assert_eq!(other.quotes, Quotes::Keep);
            assert!(!other.apostrophe && !other.ellipsis && !other.hyphenation);
        }
    }

    #[test]
    fn a_record_overrides_the_defaults_rule_by_rule() {
        let record: Typography =
            serde_saphyr::from_str("em_dash: parentheses\nnumbers: keep\nhyphenation: false\n")
                .unwrap();
        let rules = record.rules("fr").unwrap();
        assert_eq!(rules.em_dash, EmDash::Parentheses);
        assert_eq!(rules.numbers, Numbers::Keep);
        assert!(!rules.hyphenation);
        // Unset rules keep the French defaults.
        assert_eq!(rules.quotes, Quotes::French);
        assert_eq!(rules.space_before, SpaceBefore::Thin);
        assert_eq!(Typography::off().rules("fr"), None);
    }

    #[test]
    fn the_record_reads_and_writes_every_choice() {
        let yaml = "space_before: none\nquotes: german\napostrophe: false\nellipsis: true\n\
                    em_dash: en_dash\ndates: dd/MM/yyyy\nnumbers: plain\nhyphenation: true\n";
        let record: Typography = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(record.space_before, Some(SpaceBefore::NoSpace));
        assert_eq!(record.em_dash, Some(EmDash::EnDash));
        assert_eq!(record.dates, Some(Dates::Format("dd/MM/yyyy".into())));
        assert_eq!(serde_saphyr::to_string(&record).unwrap(), yaml);
        let keep: Typography = serde_saphyr::from_str("dates: keep\n").unwrap();
        assert_eq!(keep.dates, Some(Dates::Keep));
        assert!(serde_saphyr::from_str::<Typography>("dates: soon\n").is_err());
        assert!(Typography::default().is_unset());
        assert_eq!(
            serde_saphyr::to_string(&Typography::off()).unwrap(),
            "enabled: false\n"
        );
    }
}
