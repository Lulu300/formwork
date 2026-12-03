//! A Markdown starter for a profile variant (SPEC §6.2): a document ready to write, its
//! front matter holding every field of the variant with a sample value and a comment that
//! says how to fill it, for a person or an AI agent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use formwork_core::family::UNDETERMINED;
use formwork_core::front_matter::{self, date_forms, field_date_format, is_free_text};
use formwork_core::message;
use formwork_core::profile::{DefaultDates, HistoryColumn, ProfileStore, VersionTable};
use formwork_core::version::{Bump, bump};
use formwork_core::{Error, FrontMatter, Output, Profile};

use crate::Format;
use crate::document::{form_fields, today};
use crate::files::{format_of, write, write_new};
use crate::previews::{Words, record_first_version, sample_value};

/// The Markdown starter of the variant `lang` of the profile `id`: the variant is `lang`,
/// else the default one; a language the family lacks gives the default variant with a
/// PRF-03 warning. Dates are today's, written ISO, as Formwork writes them back from Word.
///
/// The front matter names the profile and the variant language, then lists every enabled
/// field of the variant in form order ([`form`](crate::form)). Each has a value that
/// converts without a warning (its default; else today for a date, the first option for a
/// choice, the version of the newest history entry for the version, the label for text)
/// and a comment above it in the variant's language (French, else English): the field's
/// name, whether it is required, and the accepted date forms, the options, or "free
/// text". A variant with a version table gets a `history` list of two entries with the
/// keys of its columns, and a comment on each key. A short body says where to write.
pub fn document_starter(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<Output<String>, Error> {
    let Output {
        value: variant,
        warnings,
    } = store.load(id)?.resolve(lang)?;
    Ok(Output {
        value: starter_markdown(&variant.profile, &variant.lang, &today())?,
        warnings,
    })
}

/// Writes the [`document_starter`] of the variant `lang` of the profile `id` to `output`,
/// a `.md` file, and returns its path. An existing file is replaced only with `force`.
pub fn new_document(
    store: &ProfileStore,
    output: &Path,
    id: &str,
    lang: Option<&str>,
    force: bool,
) -> Result<Output<PathBuf>, Error> {
    if format_of(output)? != Format::Md {
        return Err(Error::Unsupported(message::unsupported_extension(
            output.display(),
        )));
    }
    let Output {
        value: markdown,
        warnings,
    } = document_starter(store, id, lang)?;
    if force {
        write(output, markdown.as_bytes())?;
    } else {
        write_new(output, markdown.as_bytes())?;
    }
    Ok(Output {
        value: output.to_path_buf(),
        warnings,
    })
}

/// The Markdown starter of `profile`, the variant `lang`, on the ISO date `today`.
fn starter_markdown(profile: &Profile, lang: &str, today: &str) -> Result<String, Error> {
    let words = Words::of(lang);
    let help = Help::of(lang);
    let date_lang = front_matter::date_lang(None, lang);
    let mut yaml = lines(&FrontMatter {
        profile: Some(profile.id.clone()),
        lang: (lang != UNDETERMINED).then(|| lang.to_owned()),
        ..FrontMatter::default()
    });

    let dates = DefaultDates {
        conversion: today.to_owned(),
        file: Some(today.to_owned()),
    };
    let fields = form_fields(profile, &FrontMatter::default(), &dates);
    let version_format = fields
        .iter()
        .find(|item| source_of(profile, &item.key) == "version")
        .and_then(|item| item.format.clone());
    let author = fields
        .iter()
        .find(|item| source_of(profile, &item.key) == "author")
        .map(|item| field_value(profile, item, today, words));
    let history = sample_history(version_format.as_deref(), author, today, words, help)?;

    let mut sources = HashSet::new();
    for item in &fields {
        let field = &profile.fields[&item.key];
        let source = source_of(profile, &item.key);
        // Fields that read one key share its line, written for the first of them.
        if !sources.insert(source) {
            continue;
        }
        let value = match source {
            "version" => history.version.clone().unwrap_or_default(),
            _ => field_value(profile, item, today, words),
        };
        let mut line = FrontMatter::default();
        // `toc`, `history` and `formwork` hold no text: such a field gets no line.
        if line.set(source, &value).is_err() {
            continue;
        }
        let name = field
            .label
            .clone()
            .unwrap_or_else(|| words.readable(&item.key));
        let need = if item.required {
            help.required
        } else {
            help.optional
        };
        let mut comment = format!("{name} ({need})");
        if is_free_text(field) {
            comment.push_str(&format!(". {}", help.free_text));
        } else if let Some(format) = field_date_format(profile, &line, field, source) {
            let forms = date_forms(format, date_lang).join(", ");
            comment.push_str(&format!(". {} {forms}", help.dates));
        } else if !item.options.is_empty() {
            comment.push_str(&format!(". {} {}", help.options, item.options.join(", ")));
        } else if source == "version" {
            comment.push_str(&format!(". {}", help.version));
        }
        yaml.push_str(&format!("# {comment}\n{}", lines(&line)));
    }

    if let Some(table) = &profile.version_table {
        let date_format = table
            .date_format
            .as_deref()
            .or(profile.options.date_format.as_deref());
        let forms = date_format.map(|format| date_forms(format, date_lang).join(", "));
        yaml.push_str(&history_comment(table, forms, help));
        yaml.push_str(&lines(&FrontMatter {
            history: history_rows(history.history, table),
            ..FrontMatter::default()
        }));
    }

    Ok(format!(
        "---\n{yaml}---\n\n# {}\n\n{}\n",
        help.heading, help.body
    ))
}

/// The front matter key a field of `profile` reads.
fn source_of<'a>(profile: &'a Profile, key: &'a str) -> &'a str {
    profile.fields[key].source.as_deref().unwrap_or(key)
}

/// The sample value of a field of the form, the version aside: its default, else
/// [`sample_value`].
fn field_value(profile: &Profile, item: &crate::FormField, today: &str, words: &Words) -> String {
    item.default.clone().unwrap_or_else(|| {
        sample_value(profile, &item.key, &profile.fields[&item.key], today, words)
    })
}

/// Two versions, both of `today`: the first of the version `format` and the next one. Its
/// `version` is the newest.
fn sample_history(
    format: Option<&str>,
    author: Option<String>,
    today: &str,
    words: &Words,
    help: &Help,
) -> Result<FrontMatter, Error> {
    let mut history = FrontMatter::default();
    record_first_version(&mut history, format, author.clone(), today, words)?;
    let second = Bump {
        format: String::new(),
        major: false,
        changes: help.second_version.to_owned(),
        author: history.history[0].author.clone(),
        date: today.to_owned(),
    };
    bump(&mut history, &second)?;
    Ok(history)
}

/// The history entries with only the keys of the columns of `table`; `version` and `date`
/// always stay, since a history entry needs them.
fn history_rows(
    mut entries: Vec<front_matter::HistoryEntry>,
    table: &VersionTable,
) -> Vec<front_matter::HistoryEntry> {
    for entry in &mut entries {
        if !table.columns.contains(&HistoryColumn::Author) {
            entry.author = None;
        }
        if !table.columns.contains(&HistoryColumn::Changes) {
            entry.changes = None;
        }
    }
    entries
}

/// The comment lines above `history`: what the list is, which entry is the newest, and
/// what each key of the columns of `table` holds, the date with its accepted `forms`.
fn history_comment(table: &VersionTable, forms: Option<String>, help: &Help) -> String {
    let mut comment = format!("# {}\n", help.history);
    let date = match forms {
        Some(forms) => format!("{} {} {forms}", help.date_key, help.dates),
        None => help.date_key.to_owned(),
    };
    comment.push_str(&format!(
        "#   version: {}\n#   date: {date}\n",
        help.version_key
    ));
    if table.columns.contains(&HistoryColumn::Author) {
        comment.push_str(&format!("#   author: {}\n", help.author_key));
    }
    if table.columns.contains(&HistoryColumn::Changes) {
        comment.push_str(&format!("#   changes: {}\n", help.changes_key));
    }
    comment
}

/// The YAML lines of `front_matter`, without the `---` delimiters.
fn lines(front_matter: &FrontMatter) -> String {
    let rendered = front_matter.render();
    rendered
        .strip_prefix("---\n")
        .and_then(|yaml| yaml.strip_suffix("---\n"))
        .unwrap_or(&rendered)
        .to_owned()
}

/// The comments and body of a starter in one language.
struct Help {
    required: &'static str,
    optional: &'static str,
    /// Before the accepted date forms.
    dates: &'static str,
    /// Before the options of a choice.
    options: &'static str,
    /// After the name of a free-text field.
    free_text: &'static str,
    /// After the name of the version field.
    version: &'static str,
    /// The changes of the second sample version.
    second_version: &'static str,
    /// The first comment line above `history`.
    history: &'static str,
    /// What each key of a history entry holds.
    version_key: &'static str,
    date_key: &'static str,
    author_key: &'static str,
    changes_key: &'static str,
    /// The first heading of the body.
    heading: &'static str,
    /// The paragraph of the body.
    body: &'static str,
}

const ENGLISH_HELP: Help = Help {
    required: "required",
    optional: "optional",
    dates: "Dates:",
    options: "One of:",
    free_text: "Free text: written as typed",
    version: "The version of the newest history entry",
    second_version: "Updates",
    history: "Version table: one entry per version, oldest first. The last entry is the \
              newest: its version is the document's version, the `version` key.",
    version_key: "version number, in quotes",
    date_key: "day of the version.",
    author_key: "who made the version",
    changes_key: "what changed",
    heading: "Introduction",
    body: "Write your document here, below the front matter. Markdown headings become \
           the template's headings, and the values above fill its fields.",
};

const FRENCH_HELP: Help = Help {
    required: "obligatoire",
    optional: "facultatif",
    dates: "Dates :",
    options: "Au choix :",
    free_text: "Texte libre : écrit tel quel",
    version: "La version de l’entrée la plus récente de l’historique",
    second_version: "Mises à jour",
    history: "Tableau des versions : une entrée par version, de la plus ancienne à la plus \
              récente. La dernière entrée est la plus récente : sa version est celle du \
              document, la clé `version`.",
    version_key: "numéro de la version, entre guillemets",
    date_key: "jour de la version.",
    author_key: "auteur de la version",
    changes_key: "ce qui a changé",
    heading: "Introduction",
    body: "Écrivez votre document ici, sous l’en-tête YAML. Les titres Markdown deviennent \
           les titres du modèle, et les valeurs ci-dessus remplissent ses champs.",
};

impl Help {
    /// The help of the variant language `lang`: French, else English.
    fn of(lang: &str) -> &'static Help {
        match lang {
            "fr" => &FRENCH_HELP,
            _ => &ENGLISH_HELP,
        }
    }
}
