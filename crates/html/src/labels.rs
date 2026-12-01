//! The few words a page writes itself, in English or French (SPEC §14).

use formwork_core::family::primary_subtag;
use formwork_core::message::Language;
use formwork_docx::model::AlertKind;

/// The interface language of a page in the document language `lang`: French for `fr`,
/// else English.
pub(crate) fn language(lang: &str) -> Language {
    if primary_subtag(lang) == "fr" {
        Language::Fr
    } else {
        Language::En
    }
}

/// The primary language subtag of `language`, as the profile fields' labels take it.
pub(crate) fn code(language: Language) -> &'static str {
    match language {
        Language::En => "en",
        Language::Fr => "fr",
    }
}

/// The title of the table of contents.
pub(crate) fn contents(language: Language) -> &'static str {
    match language {
        Language::En => "Contents",
        Language::Fr => "Sommaire",
    }
}

/// The label of the footnotes section.
pub(crate) fn footnotes(language: Language) -> &'static str {
    match language {
        Language::En => "Footnotes",
        Language::Fr => "Notes",
    }
}

/// The label of a link from a footnote back to its reference.
pub(crate) fn back_to_text(language: Language) -> &'static str {
    match language {
        Language::En => "Back to the text",
        Language::Fr => "Retour au texte",
    }
}

/// The title of a GitHub alert.
pub(crate) fn alert(kind: AlertKind, language: Language) -> &'static str {
    match (kind, language) {
        (AlertKind::Note, Language::En) => "Note",
        (AlertKind::Note, Language::Fr) => "Remarque",
        (AlertKind::Tip, Language::En) => "Tip",
        (AlertKind::Tip, Language::Fr) => "Conseil",
        (AlertKind::Important, _) => "Important",
        (AlertKind::Warning, Language::En) => "Warning",
        (AlertKind::Warning, Language::Fr) => "Avertissement",
        (AlertKind::Caution, Language::En) => "Caution",
        (AlertKind::Caution, Language::Fr) => "Attention",
    }
}
