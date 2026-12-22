//! The sample document of a variant: every enabled field filled, in the words of its language.

use std::collections::HashSet;

use formwork_core::family::UNDETERMINED;
use formwork_core::front_matter::field_date_format;
use formwork_core::profile::{Field, FieldDefault};
use formwork_core::version::{Bump, bump};
use formwork_core::{Error, FrontMatter, Profile};

/// The Markdown of the sample document of `profile`, the variant `lang`, on the ISO date
/// `today`.
///
/// Every enabled field has a value (with a place, unless the language has no Word
/// template): today for a date, the default or first option for a
/// choice, the first version of the field's format for the version (with one history
/// entry, so the version table shows), else the field label, else a readable form of
/// its key in the variant's language. Fields that read one source key share its value,
/// which the first of them gives. The body is short, with two heading levels, so the
/// table of contents shows.
pub(crate) fn sample_markdown(profile: &Profile, lang: &str, today: &str) -> Result<String, Error> {
    let words = Words::of(lang);
    let mut front_matter = FrontMatter {
        profile: Some(profile.id.clone()),
        lang: (lang != UNDETERMINED).then(|| lang.to_owned()),
        ..FrontMatter::default()
    };
    let mut version_format = None;
    let mut sources = HashSet::new();
    for (key, field) in &profile.fields {
        // A language without a Word template shows its fields in the theme only.
        if field.disabled || field.target.is_none() && profile.template.is_some() {
            continue;
        }
        let source = field.source_or(key);
        if !sources.insert(source) {
            continue;
        }
        if source == "version" {
            version_format = field.format.clone();
            continue;
        }
        let value = sample_value(profile, key, field, today, words);
        // `toc`, `history` and `formwork` hold no text: such a field shows nothing.
        let _ = front_matter.set(source, &value);
    }
    let author = front_matter.author.first().cloned();
    record_first_version(
        &mut front_matter,
        version_format.as_deref(),
        author,
        today,
        words,
    )?;

    let [first, purpose, scope, details, next] = words.headings;
    let text = words.text;
    Ok(format!(
        "{}\n# {first}\n\n{text}\n\n## {purpose}\n\n{text}\n\n## {scope}\n\n{text}\n\n# {details}\n\n## {next}\n\n{text}\n",
        front_matter.render()
    ))
}

/// The sample value of the field `key` of `profile`, the version aside
/// ([`record_first_version`]): `today` (ISO) for a date, the default or first option for
/// a choice, else the field label, else a readable form of its key in the language of
/// `words` (free-text date fields included).
pub(crate) fn sample_value(
    profile: &Profile,
    key: &str,
    field: &Field,
    today: &str,
    words: &Words,
) -> String {
    let source = field.source_or(key);
    let no_front_matter = FrontMatter::default();
    let date = field_date_format(profile, &no_front_matter, field, source);
    if date.is_some() {
        today.to_owned()
    } else if let Some(first) = field.options.first() {
        match &field.default {
            Some(FieldDefault::Fixed(text)) => text.clone(),
            _ => first.clone(),
        }
    } else {
        field.label.clone().unwrap_or_else(|| words.readable(key))
    }
}

/// Gives `front_matter` the first version of the version `format` (`x.y` when it has
/// none or a malformed one), dated `today`, with one history entry by `author`, else a
/// readable "Author" in the language of `words`.
pub(crate) fn record_first_version(
    front_matter: &mut FrontMatter,
    format: Option<&str>,
    author: Option<String>,
    today: &str,
    words: &Words,
) -> Result<(), Error> {
    let author = author.unwrap_or_else(|| words.readable("author"));
    let first_version = |format: &str| Bump {
        format: format.to_owned(),
        major: false,
        changes: words.first_version.to_owned(),
        author: Some(author.clone()),
        date: today.to_owned(),
    };
    bump(front_matter, &first_version(format.unwrap_or("x.y")))
        .or_else(|_| bump(front_matter, &first_version("x.y")))
}

/// The words of a sample document in one language.
pub(crate) struct Words {
    /// Readable names of the reserved front matter keys.
    names: [(&'static str, &'static str); 7],
    /// Headings: two of level 1, each followed by level 2 ones, in body order.
    headings: [&'static str; 5],
    /// The text of each paragraph.
    text: &'static str,
    /// The changes of the first version, in the version table.
    first_version: &'static str,
}

impl Words {
    /// The words of the language `lang` (a variant key); English for a language without
    /// its own.
    pub(crate) fn of(lang: &str) -> &'static Words {
        match lang {
            "fr" => &FRENCH,
            "de" => &GERMAN,
            _ => &ENGLISH,
        }
    }

    /// The readable name of a front matter key: its name for a reserved key, else the key
    /// with spaces for `_` and `-` and a capital first letter.
    pub(crate) fn readable(&self, key: &str) -> String {
        if let Some((_, name)) = self.names.iter().find(|(reserved, _)| *reserved == key) {
            return (*name).to_owned();
        }
        let spaced = key.replace(['_', '-'], " ");
        let mut chars = spaced.trim().chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    }
}

const ENGLISH: Words = Words {
    names: [
        ("title", "Title"),
        ("subtitle", "Subtitle"),
        ("author", "Author"),
        ("date", "Date"),
        ("version", "Version"),
        ("status", "Status"),
        ("lang", "Language"),
    ],
    headings: ["Introduction", "Purpose", "Scope", "Details", "Next steps"],
    text: "This sample document shows the look of the template: cover page, version table, \
           table of contents, headings and body text.",
    first_version: "First version",
};

const FRENCH: Words = Words {
    names: [
        ("title", "Titre"),
        ("subtitle", "Sous-titre"),
        ("author", "Auteur"),
        ("date", "Date"),
        ("version", "Version"),
        ("status", "Statut"),
        ("lang", "Langue"),
    ],
    headings: [
        "Introduction",
        "Objet",
        "Périmètre",
        "Détails",
        "Prochaines étapes",
    ],
    text: "Ce document d’exemple montre l’aspect du modèle\u{a0}: page de garde, tableau des \
           versions, table des matières, titres et texte courant.",
    first_version: "Première version",
};

const GERMAN: Words = Words {
    names: [
        ("title", "Titel"),
        ("subtitle", "Untertitel"),
        ("author", "Autor"),
        ("date", "Datum"),
        ("version", "Version"),
        ("status", "Status"),
        ("lang", "Sprache"),
    ],
    headings: [
        "Einleitung",
        "Zweck",
        "Umfang",
        "Details",
        "Nächste Schritte",
    ],
    text: "Dieses Beispieldokument zeigt das Aussehen der Vorlage: Deckblatt, \
           Versionstabelle, Inhaltsverzeichnis, Überschriften und Fließtext.",
    first_version: "Erste Version",
};

#[cfg(test)]
mod tests;
