//! The themes that ship with Formwork and the id that names one.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::message::Language;
use crate::{Error, message};

/// The built-in theme a theme part starts from when its `base` is unset, and the one
/// `--theme` stands for in the app's default choice.
pub const DEFAULT_THEME: &str = "paper";

/// A look that ships with Formwork (V4-D11). Built-in themes are not profiles: a profile
/// starts its theme part from one (`base`), and `--theme` converts with one directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltInTheme {
    /// Id, as `base`, `--theme` and the front matter `formwork: theme` name it.
    pub id: &'static str,
    /// Display name in English.
    pub name_en: &'static str,
    /// Display name in French.
    pub name_fr: &'static str,
    /// What it is for, in English.
    pub purpose_en: &'static str,
    /// What it is for, in French.
    pub purpose_fr: &'static str,
}

/// The built-in themes, the default first (V4-D11).
pub const BUILT_IN_THEMES: &[BuiltInTheme] = &[
    BuiltInTheme {
        id: "paper",
        name_en: "Paper",
        name_fr: "Papier",
        purpose_en: "READMEs, notes, release notes; the safe default",
        purpose_fr: "README, notes, notes de version ; le choix sûr par défaut",
    },
    BuiltInTheme {
        id: "article",
        name_en: "Article",
        name_fr: "Article",
        purpose_en: "Papers, essays, course work",
        purpose_fr: "Articles, essais, travaux de cours",
    },
    BuiltInTheme {
        id: "report",
        name_en: "Report",
        name_fr: "Rapport",
        purpose_en: "Business and technical reports",
        purpose_fr: "Rapports d’activité et rapports techniques",
    },
    BuiltInTheme {
        id: "memo",
        name_en: "Memo",
        name_fr: "Note",
        purpose_en: "Short internal notes and decisions",
        purpose_fr: "Notes internes courtes et décisions",
    },
    BuiltInTheme {
        id: "spec",
        name_en: "Spec",
        name_fr: "Spécification",
        purpose_en: "Specifications, procedures, standards",
        purpose_fr: "Spécifications, procédures, normes",
    },
    BuiltInTheme {
        id: "docs",
        name_en: "Docs",
        name_fr: "Documentation",
        purpose_en: "Manuals and how-tos; online docs",
        purpose_fr: "Manuels et guides pratiques ; documentation en ligne",
    },
    BuiltInTheme {
        id: "handout",
        name_en: "Handout",
        name_fr: "Polycopié",
        purpose_en: "Handouts, briefs, essays with notes",
        purpose_fr: "Polycopiés, synthèses, essais avec notes",
    },
];

impl BuiltInTheme {
    /// The display name in `language`.
    pub fn name(&self, language: Language) -> &'static str {
        match language {
            Language::En => self.name_en,
            Language::Fr => self.name_fr,
        }
    }

    /// What the theme is for, in `language`.
    pub fn purpose(&self, language: Language) -> &'static str {
        match language {
            Language::En => self.purpose_en,
            Language::Fr => self.purpose_fr,
        }
    }
}

/// The built-in theme `id`; `None` when Formwork ships none of that id.
pub fn built_in_theme(id: &str) -> Option<&'static BuiltInTheme> {
    BUILT_IN_THEMES.iter().find(|theme| theme.id == id)
}

/// The id of a built-in theme, checked against [`BUILT_IN_THEMES`]: what `base`,
/// `--theme`, MCP `theme` and the front matter `formwork: theme` hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ThemeId(String);

impl ThemeId {
    /// The id, e.g. `paper`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The built-in theme this id names.
    pub fn theme(&self) -> &'static BuiltInTheme {
        built_in_theme(&self.0).expect("a ThemeId names a built-in theme")
    }
}

impl FromStr for ThemeId {
    type Err = Error;

    /// Accepts the id of a built-in theme; any other is [`Error::Usage`] listing them.
    fn from_str(id: &str) -> Result<Self, Error> {
        match built_in_theme(id) {
            Some(theme) => Ok(Self(theme.id.to_owned())),
            None => Err(Error::Usage(message::usage_unknown_theme(id, theme_ids()))),
        }
    }
}

impl TryFrom<String> for ThemeId {
    type Error = Error;

    fn try_from(id: String) -> Result<Self, Error> {
        id.parse()
    }
}

impl From<ThemeId> for String {
    fn from(id: ThemeId) -> String {
        id.0
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The ids of the built-in themes, comma separated, for messages.
fn theme_ids() -> String {
    BUILT_IN_THEMES
        .iter()
        .map(|theme| theme.id)
        .collect::<Vec<_>>()
        .join(", ")
}
