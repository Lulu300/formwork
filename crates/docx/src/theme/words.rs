//! The words a theme output writes on its own ("Contents", "Page", an alert title…), in
//! the document's language (SPEC §6.1, V4-D13): the profile's word, else the built-in word
//! of the language, else English with SMP-19.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use formwork_core::family::primary_subtag;
use formwork_core::theme::{Theme, ThemeWords};
use formwork_core::{ProfilePackage, Warning, message};
use serde::Serialize;

use super::look::Word;

/// The languages with built-in words, in the order of the columns of [`TABLE`].
pub const LANGUAGES: [&str; 7] = ["en", "fr", "de", "es", "it", "nl", "pt"];

/// The built-in words: one row per word key, one column per language of [`LANGUAGES`].
/// The translations other than English and French are synthetic and wait for a native
/// speaker's review.
#[rustfmt::skip]
pub const TABLE: [(&str, [&str; 7]); 26] = [
    ("note", ["Note", "Remarque", "Hinweis", "Nota", "Nota", "Opmerking", "Nota"]), // review: de es it nl pt
    ("tip", ["Tip", "Astuce", "Tipp", "Consejo", "Suggerimento", "Tip", "Dica"]), // review: de es it nl pt
    ("important", ["Important", "Important", "Wichtig", "Importante", "Importante", "Belangrijk", "Importante"]), // review: de es it nl pt
    ("warning", ["Warning", "Avertissement", "Warnung", "Advertencia", "Avvertenza", "Waarschuwing", "Aviso"]), // review: de es it nl pt
    ("caution", ["Caution", "Attention", "Vorsicht", "Precaución", "Attenzione", "Let op", "Atenção"]), // review: de es it nl pt
    ("contents", ["Contents", "Table des matières", "Inhaltsverzeichnis", "Índice", "Indice", "Inhoudsopgave", "Índice"]), // review: de es it nl pt
    ("on-this-page", ["On this page", "Sur cette page", "Auf dieser Seite", "En esta página", "In questa pagina", "Op deze pagina", "Nesta página"]), // review: de es it nl pt
    ("footnotes", ["Footnotes", "Notes", "Fußnoten", "Notas", "Note", "Voetnoten", "Notas"]), // review: de es it nl pt
    ("back-to-text", ["Back to the text", "Retour au texte", "Zurück zum Text", "Volver al texto", "Torna al testo", "Terug naar de tekst", "Voltar ao texto"]), // review: de es it nl pt
    ("abstract", ["Abstract", "Résumé", "Zusammenfassung", "Resumen", "Riassunto", "Samenvatting", "Resumo"]), // review: de es it nl pt
    ("history", ["Revision history", "Historique des versions", "Versionsverlauf", "Historial de versiones", "Cronologia delle versioni", "Versiegeschiedenis", "Histórico de versões"]), // review: de es it nl pt
    ("version", ["Version", "Version", "Version", "Versión", "Versione", "Versie", "Versão"]), // review: de es it nl pt
    ("date", ["Date", "Date", "Datum", "Fecha", "Data", "Datum", "Data"]), // review: de es it nl pt
    ("author", ["Author", "Auteur", "Autor", "Autor", "Autore", "Auteur", "Autor"]), // review: de es it nl pt
    ("authors", ["Authors", "Auteurs", "Autoren", "Autores", "Autori", "Auteurs", "Autores"]), // review: de es it nl pt
    ("status", ["Status", "Statut", "Status", "Estado", "Stato", "Status", "Estado"]), // review: de es it nl pt
    ("changes", ["Changes", "Modifications", "Änderungen", "Cambios", "Modifiche", "Wijzigingen", "Alterações"]), // review: de es it nl pt
    ("memo", ["Memo", "Note", "Mitteilung", "Memorando", "Promemoria", "Memo", "Memorando"]), // review: de es it nl pt
    ("to", ["To", "À", "An", "Para", "A", "Aan", "Para"]), // review: de es it nl pt
    ("from", ["From", "De", "Von", "De", "Da", "Van", "De"]), // review: de es it nl pt
    ("subject", ["Subject", "Objet", "Betreff", "Asunto", "Oggetto", "Onderwerp", "Assunto"]), // review: de es it nl pt
    ("specification", ["Specification", "Spécification", "Spezifikation", "Especificación", "Specifica", "Specificatie", "Especificação"]), // review: de es it nl pt
    ("draft", ["Draft", "Brouillon", "Entwurf", "Borrador", "Bozza", "Concept", "Rascunho"]), // review: de es it nl pt
    ("figure", ["Figure", "Figure", "Abbildung", "Figura", "Figura", "Figuur", "Figura"]), // review: de es it nl pt
    ("page", ["Page", "Page", "Seite", "Página", "Pagina", "Pagina", "Página"]), // review: de es it nl pt
    ("of", ["of", "sur", "von", "de", "di", "van", "de"]), // review: de es it nl pt
];

/// Where a word comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    /// The profile's theme words for the language.
    Profile,
    /// The built-in word of the language.
    BuiltIn,
    /// English, the language having no built-in word (SMP-19).
    English,
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Source::Profile => "profile",
            Source::BuiltIn => "built-in",
            Source::English => "english",
        })
    }
}

/// A word with its text and source, as `formwork theme words` and `get_profile` list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WordRow {
    /// The word key, e.g. `contents`.
    pub key: &'static str,
    /// The text shown.
    pub text: String,
    /// Where the text comes from.
    pub source: Source,
}

/// The built-in word `key` in the language `lang` (a primary subtag), if it has one.
fn built_in(key: &str, lang: &str) -> Option<&'static str> {
    let column = LANGUAGES.iter().position(|code| *code == lang)?;
    TABLE
        .iter()
        .find(|(known, _)| *known == key)
        .map(|(_, words)| words[column])
}

/// The words of one conversion: the language, the profile's words for it, and the words
/// shown in English so far. Clones share the record of shown words.
#[derive(Debug, Clone)]
pub struct Words {
    lang: String,
    overrides: ThemeWords,
    english: Rc<RefCell<BTreeSet<&'static str>>>,
}

impl Words {
    /// The words of the document's primary language subtag `lang`, with the profile's
    /// own `overrides` (those of the language the profile's variant is written in).
    pub fn new(lang: &str, overrides: &ThemeWords) -> Self {
        Self {
            lang: lang.to_owned(),
            overrides: overrides.clone(),
            english: Rc::default(),
        }
    }

    /// The words of a conversion of the document in `lang`, a primary subtag: the profile's
    /// own words apply when the profile variant in use is in that language.
    pub fn of(theme: &Theme, package: &ProfilePackage, lang: &str) -> Self {
        let own = primary_subtag(&package.lang) == lang;
        let none = ThemeWords::new();
        Self::new(lang, if own { &theme.words } else { &none })
    }

    /// The document's primary language subtag.
    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// The word and where it comes from, without recording a use.
    pub fn resolve(&self, word: Word) -> (String, Source) {
        let key = word.key();
        if let Some(text) = self.overrides.get(key).filter(|text| !text.is_empty()) {
            return (text.clone(), Source::Profile);
        }
        match built_in(key, &self.lang) {
            Some(text) => (text.to_owned(), Source::BuiltIn),
            None => (
                built_in(key, "en").unwrap_or(key).to_owned(),
                Source::English,
            ),
        }
    }

    /// The 26 words with their text and source, in the table's order.
    pub fn rows(&self) -> Vec<WordRow> {
        Word::ALL
            .into_iter()
            .map(|word| {
                let (text, source) = self.resolve(word);
                WordRow {
                    key: word.key(),
                    text,
                    source,
                }
            })
            .collect()
    }

    /// The word as an output shows it; one in English by lack of a word counts for SMP-19.
    pub fn text(&self, word: Word) -> String {
        let (text, source) = self.resolve(word);
        if source == Source::English {
            self.english.borrow_mut().insert(word.key());
        }
        text
    }

    /// SMP-19, once for the conversion: the language and the words shown in English.
    pub fn warning(&self) -> Option<Warning> {
        let shown = self.english.borrow();
        if shown.is_empty() {
            return None;
        }
        // Names of the words, in the table's order.
        let names: Vec<_> = Word::ALL
            .into_iter()
            .filter(|word| shown.contains(word.key()))
            .map(|word| self.resolve(word).0)
            .collect();
        Some(Warning::new(message::smp_19_english_words(
            &self.lang,
            names.join(", "),
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_word() {
        let keys: Vec<_> = Word::ALL.iter().map(|word| word.key()).collect();
        let table: Vec<_> = TABLE.iter().map(|(key, _)| *key).collect();
        assert_eq!(keys, table);
        for (key, words) in TABLE {
            assert!(words.iter().all(|text| !text.is_empty()), "{key}");
        }
        assert_eq!(TABLE[0].1.len(), LANGUAGES.len());
        assert_eq!(formwork_core::theme::WORD_KEYS.as_slice(), table.as_slice());
    }

    #[test]
    fn a_word_is_the_profiles_then_the_languages_then_english() {
        let own = ThemeWords::from([
            ("contents".into(), "Index".into()),
            ("page".into(), String::new()),
        ]);
        let fr = Words::new("fr", &own);
        assert_eq!(
            fr.resolve(Word::Contents),
            ("Index".into(), Source::Profile)
        );
        // An empty word is no word.
        assert_eq!(fr.resolve(Word::Page), ("Page".into(), Source::BuiltIn));
        assert_eq!(fr.resolve(Word::Of), ("sur".into(), Source::BuiltIn));
        let pl = Words::new("pl", &own);
        assert_eq!(pl.resolve(Word::Of), ("of".into(), Source::English));
        assert_eq!(pl.resolve(Word::Contents).1, Source::Profile);
        assert_eq!(Words::new("de", &own).text(Word::Of), "von");
    }

    #[test]
    fn smp_19_names_the_language_and_the_words_shown_in_english() {
        let own = ThemeWords::from([("contents".into(), "Spis treści".into())]);
        let words = Words::new("pl", &own);
        assert!(words.warning().is_none());
        words.text(Word::Page);
        words.text(Word::Contents);
        let copy = words.clone();
        copy.text(Word::Of);
        copy.text(Word::Page);
        let expected = message::smp_19_english_words("pl", "Page, of");
        assert_eq!(words.warning(), Some(Warning::new(expected)));
        assert!(Words::new("fr", &ThemeWords::new()).warning().is_none());
    }
}
