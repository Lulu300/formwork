//! Readable ids and keys derived from free text: profile ids and front matter field keys (SPEC §10).

use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// French elided articles (`d'`, `qu'`…), with a straight or curly apostrophe.
static ELISION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:qu|[dlnscjmt])['\x{2019}]").expect("valid regex"));

/// A parenthesised plural ending right after its word: `approbateur(s)`, `invité(es)`.
static PLURAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\w)\((e?s)\)").expect("valid regex"));

/// Words trimmed from both ends of a key, in French and English.
const STOP_WORDS: [&str; 20] = [
    "le", "la", "les", "l", "de", "du", "des", "d", "un", "une", "et", "est", "sont", "the", "a",
    "an", "of", "and", "is", "are",
];

/// A readable key or id for a label: lower-case ASCII words joined with `-`, without
/// accents, elided articles, or stop words at either end (SPEC §10). A parenthesised
/// plural joins its word. A label made only of stop words keeps all its words.
pub fn slug(text: &str) -> String {
    let lower: String = without_accents(text)
        .chars()
        .flat_map(char::to_lowercase)
        .collect();
    let lower = ELISION.replace_all(&lower, " ");
    let lower = PLURAL.replace_all(&lower, "$1$2");
    let plain: String = lower
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let content = |word: &&str| !STOP_WORDS.contains(word);
    let kept = match (
        words.iter().position(content),
        words.iter().rposition(content),
    ) {
        (Some(first), Some(last)) => &words[first..=last],
        _ => &words[..],
    };
    kept.join("-")
}

/// `text` with its accents removed: `Spécifications` → `Specifications` (slugs, clean
/// file names).
pub fn without_accents(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_drops_elisions_plurals_and_edge_stop_words() {
        for (label, expected) in [
            ("Date d'applicabilité", "date-applicabilite"),
            ("Date d\u{2019}applicabilité", "date-applicabilite"),
            ("Propriétaire du document", "proprietaire-du-document"),
            ("Approbateur(s)", "approbateurs"),
            ("Contributeur(es) :", "contributeures"),
            ("est la propriété d'", "propriete"),
            ("est la propriété d\u{2019}", "propriete"),
            ("Qu'il s'agit de l\u{2019}objet", "il-agit-de-objet"),
            ("The owner of the document", "owner-of-the-document"),
            ("Name and role", "name-and-role"),
            ("Aujourd'hui", "aujourd-hui"),
            ("de la", "de-la"),
            ("The", "the"),
            ("", ""),
        ] {
            assert_eq!(slug(label), expected, "{label}");
        }
    }
}
