//! A Markdown starter for a profile variant (SPEC §6.2): a document ready to write, its
//! front matter holding every field of the variant with a sample value and a comment that
//! says how to fill it, for a person or an AI agent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use formwork_core::family::UNDETERMINED;
use formwork_core::front_matter::{self, date_forms, field_date_format, is_free_text};
use formwork_core::message;
use formwork_core::profile::{
    DateDefault, DefaultDates, Field, FieldDefault, HistoryColumn, HistoryOrder, ProfilePackage,
    ProfileStore, Target, VersionTable,
};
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
/// choice, the version of the newest sample history entry for the version, the label for text)
/// and a comment above it in the variant's language (French, else English): the field's
/// name, whether it is required, and the accepted date forms, the options, or "free
/// text". A field with a date default (`{date: conversion}`, `{date: file}`) gets its line
/// commented out, so that the default applies, and so does an optional document property
/// (`prop:`) without a default, which then keeps the template's value. A variant with a version table gets a
/// `history` list of two entries with the keys of its columns, and a comment on each key;
/// without one, the version is the first one. A `multiple` field is a list (TPL-41), and
/// comments explain `lang` and `profile`, the author list (FMT-06), the title taken from
/// the first heading (HDG-05) and the properties a shared line also fills (TPL-40). The
/// commented-out `toc` and `formwork:` lines show every option of the document. A variant with a theme also lists the fields
/// only its theme outputs show, and one without a Word template has at least `title`,
/// `date` and `version`. A short body says where to write.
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
        value: starter_markdown(&variant, &today())?,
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
    starter_path(output)?;
    let Output {
        value: markdown,
        warnings,
    } = document_starter(store, id, lang)?;
    Ok(Output {
        value: write_starter(output, &markdown, force)?,
        warnings,
    })
}

/// Writes the `markdown` of a [`document_starter`] to `output`, a `.md` file, and returns
/// its path. An existing file is replaced only with `force`.
pub fn write_starter(output: &Path, markdown: &str, force: bool) -> Result<PathBuf, Error> {
    starter_path(output)?;
    if force {
        write(output, markdown.as_bytes())?;
    } else {
        write_new(output, markdown.as_bytes())?;
    }
    Ok(output.to_path_buf())
}

/// Refuses an `output` that is not a `.md` file: a starter is Markdown.
fn starter_path(output: &Path) -> Result<(), Error> {
    match format_of(output) {
        Ok(Format::Md) => Ok(()),
        _ => Err(Error::Unsupported(message::starter_not_markdown(
            output.display(),
        ))),
    }
}

/// The Markdown starter of the resolved `variant`, on the ISO date `today`.
fn starter_markdown(variant: &ProfilePackage, today: &str) -> Result<String, Error> {
    let lang = variant.lang.as_str();
    let profile = &starter_profile(variant);
    let words = Words::of(lang);
    let help = Help::of(lang);
    let date_lang = front_matter::date_lang(None, lang);
    let mut yaml = format!("# {}\n", help.profile_lang);
    yaml.push_str(&lines(&FrontMatter {
        profile: Some(profile.id.clone()),
        lang: (lang != UNDETERMINED).then(|| lang.to_owned()),
        ..FrontMatter::default()
    }));

    let dates = DefaultDates {
        conversion: today.to_owned(),
        file: Some(today.to_owned()),
    };
    let fields = form_fields(
        profile,
        &FrontMatter::default(),
        &dates,
        variant.theme.is_some(),
    );
    let version_format = fields
        .iter()
        .find(|item| profile.source_of(&item.key) == "version")
        .and_then(|item| item.format.clone());
    let author = fields
        .iter()
        .find(|item| profile.source_of(&item.key) == "author")
        .map(|item| field_value(profile, item, today, words));
    let table = profile.version_table.as_ref();
    let history = sample_history(
        version_format.as_deref(),
        author,
        today,
        words,
        help,
        table.is_some(),
    )?;

    let mut sources = HashSet::new();
    let writer = FieldWriter {
        profile,
        fields: &fields,
        version: history.version.as_deref().unwrap_or_default(),
        today,
        words,
        help,
        date_lang,
    };
    for item in &fields {
        // Fields that read one key share its line, written for the first of them.
        if sources.insert(profile.source_of(&item.key))
            && let Some(line) = writer.line(item)
        {
            yaml.push_str(&line);
        }
    }

    if let Some(table) = table {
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

    if !sources.contains("toc") {
        yaml.push_str(&format!("# {}\n# toc: true\n", help.toc));
    }
    yaml.push_str(&switches_comment(help));

    Ok(format!(
        "---\n{yaml}---\n\n# {}\n\n{}\n",
        help.heading, help.body
    ))
}

/// Writes the front matter line of each field of a starter.
struct FieldWriter<'a> {
    profile: &'a Profile,
    /// Every field of the form, in order.
    fields: &'a [crate::FormField],
    /// The version of the newest sample history entry.
    version: &'a str,
    /// The ISO date of the day.
    today: &'a str,
    words: &'a Words,
    help: &'a Help,
    /// The language of month and day names.
    date_lang: Option<&'a str>,
}

impl FieldWriter<'_> {
    /// The line of `item`, with its sample value and its comment above. `None` for a field
    /// whose key holds no text.
    fn line(&self, item: &crate::FormField) -> Option<String> {
        let profile = self.profile;
        let field = &profile.fields[&item.key];
        let source = profile.source_of(&item.key);
        let value = match source {
            "version" => self.version.to_owned(),
            _ => field_value(profile, item, self.today, self.words),
        };
        let group: Vec<&crate::FormField> = (self.fields)
            .iter()
            .filter(|other| profile.source_of(&other.key) == source)
            .collect();
        // A `multiple` field is a list, one item per value (TPL-41).
        let multiple = group.iter().any(|other| other.multiple);
        let mut line = FrontMatter::default();
        let set = if multiple {
            line.set_list(source, listed_values(item, value))
        } else {
            line.set(source, &value)
        };
        // `toc`, `history` and `formwork` hold no text: such a field gets no line.
        if set.is_err() {
            return None;
        }
        let date_default = match &field.default {
            Some(FieldDefault::Date { date }) => Some(*date),
            _ => None,
        };
        let mut comment = self.comment(item, &group, &line);
        // Commented out, so that the date of the conversion or of the file applies, or the
        // property keeps the template's value rather than the sample's.
        let unset_property = matches!(field.target, Some(Target::Property(_)))
            && item.default.is_none()
            && !item.required;
        let commented = match date_default {
            Some(DateDefault::Conversion) => Some(self.help.default_conversion),
            Some(DateDefault::File) => Some(self.help.default_file),
            None => unset_property.then_some(self.help.unset_property),
        };
        let line = match commented {
            Some(default) => {
                comment.push_str(&format!(". {default}"));
                format!("# {}", lines(&line))
            }
            None => lines(&line),
        };
        Some(format!("# {comment}\n{line}"))
    }

    /// The comment above the `line` of `item`, which the fields of `group` share: its name,
    /// whether it is required and what it accepts.
    fn comment(
        &self,
        item: &crate::FormField,
        group: &[&crate::FormField],
        line: &FrontMatter,
    ) -> String {
        let (profile, help) = (self.profile, self.help);
        let field = &profile.fields[&item.key];
        let source = profile.source_of(&item.key);
        let multiple = group.iter().any(|other| other.multiple);
        let name = field
            .label
            .clone()
            .unwrap_or_else(|| self.words.readable(&item.key));
        let need = if item.required {
            help.required
        } else {
            help.optional
        };
        let mut comment = format!("{name} ({need})");
        if is_free_text(field) {
            comment.push_str(&format!(". {}", help.free_text));
        } else if let Some(format) = field_date_format(profile, line, field, source) {
            let forms = date_forms(format, self.date_lang).join(", ");
            comment.push_str(&format!(". {} {forms}", help.dates));
        } else if !item.options.is_empty() {
            comment.push_str(&format!(". {} {}", help.options, item.options.join(", ")));
        } else if source == "version" {
            comment.push_str(&format!(". {}", help.version));
        }
        if source == "author" {
            comment.push_str(&format!(". {}", help.author_list));
        } else if multiple {
            comment.push_str(&format!(". {}", help.multiple));
        }
        if source == "title" {
            // On a line of its own: the first line stays the name of the field.
            comment.push_str(&format!("\n# {}", help.title_heading));
        }
        // The other fields of the line that fill a document property (TPL-40).
        for other in &group[1..] {
            if let Some(Target::Property(name)) = &profile.fields[&other.key].target {
                comment.push_str(&format!(". {} {name}", help.also_property));
            }
        }
        comment
    }
}

/// The profile of `variant` whose fields a starter lists: a language without a Word
/// template gets `title`, `date` and `version` fields for the keys no field reads, so that
/// its starter holds them (V4-D12).
fn starter_profile(variant: &ProfilePackage) -> Profile {
    let mut profile = variant.profile.clone();
    if variant.template.is_none() {
        for key in THEME_STARTER_KEYS {
            let read = (profile.fields.iter())
                .any(|(k, field)| !field.disabled && field.source_or(k) == key);
            if !read {
                profile.fields.insert(key.to_owned(), Field::default());
            }
        }
    }
    profile
}

/// The keys the starter of a language without a Word template always holds.
const THEME_STARTER_KEYS: [&str; 3] = ["title", "date", "version"];

/// The sample value of a field of the form, the version aside: its default, else
/// [`sample_value`].
fn field_value(profile: &Profile, item: &crate::FormField, today: &str, words: &Words) -> String {
    item.default.clone().unwrap_or_else(|| {
        sample_value(profile, &item.key, &profile.fields[&item.key], today, words)
    })
}

/// The first version of the version `format`, dated `today`, and with `two` the next one.
/// Its `version` is the newest.
fn sample_history(
    format: Option<&str>,
    author: Option<String>,
    today: &str,
    words: &Words,
    help: &Help,
    two: bool,
) -> Result<FrontMatter, Error> {
    let mut history = FrontMatter::default();
    record_first_version(&mut history, format, author.clone(), today, words)?;
    if !two {
        return Ok(history);
    }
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

/// The values of a `multiple` field: the lines of its default, else its `sample`.
fn listed_values(item: &crate::FormField, sample: String) -> Vec<String> {
    let defaults = item.default.as_deref().unwrap_or_default();
    let defaults: Vec<String> = (defaults.lines())
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    if defaults.is_empty() {
        vec![sample]
    } else {
        defaults
    }
}

/// The `formwork:` options and document choices with a sample value, valid as written;
/// [`Help::switches`] comments them in this order.
const SWITCHES: [(&str, &str); 15] = [
    ("first_h1", "title"),
    ("strip_heading_numbers", "true"),
    ("date_format", "dd/MM/yyyy"),
    ("code_theme", "InspiredGitHub"),
    ("pdf_engine", "auto"),
    ("author_separator", "\", \""),
    ("styles_from_samples", "true"),
    ("thematic_break", "rule"),
    ("page_break_after_toc", "true"),
    ("toc_update_on_open", "false"),
    ("clean_file_names", "true"),
    ("math", "true"),
    ("mermaid", "true"),
    ("theme", "paper"),
    ("pdf", "word"),
];

/// The commented-out `formwork:` block: every option of the document, each line with a
/// short comment, so that removing the `#` turns it on.
fn switches_comment(help: &Help) -> String {
    let mut block = format!("# {}\n# formwork:\n", help.formwork);
    for ((key, value), note) in SWITCHES.iter().zip(help.switches) {
        block.push_str(&format!("#   {key}: {value}  # {note}\n"));
    }
    block
}

/// The comment lines above `history`: what the list is, which version is the document's, and
/// what each key of the columns of `table` holds, the date with its accepted `forms`.
fn history_comment(table: &VersionTable, forms: Option<String>, help: &Help) -> String {
    let mut comment = format!("# {}\n", help.history);
    if table.order == HistoryOrder::NewestFirst {
        comment.push_str(&format!("# {}\n", help.newest_first));
    }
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
    /// After the name of a field with a date default, whose line is commented out.
    default_conversion: &'static str,
    default_file: &'static str,
    /// After the name of a document property field without a default, whose line is
    /// commented out.
    unset_property: &'static str,
    /// The changes of the second sample version.
    second_version: &'static str,
    /// The first comment line above `history`.
    history: &'static str,
    /// The line after it, for a table that shows the newest version first.
    newest_first: &'static str,
    /// What each key of a history entry holds.
    version_key: &'static str,
    date_key: &'static str,
    author_key: &'static str,
    changes_key: &'static str,
    /// Above `lang` and `profile`.
    profile_lang: &'static str,
    /// After the name of a `multiple` field.
    multiple: &'static str,
    /// After the name of the author field (FMT-06).
    author_list: &'static str,
    /// After the name of the title field (HDG-05).
    title_heading: &'static str,
    /// Before the name of a document property the same line also fills (TPL-40).
    also_property: &'static str,
    /// Above the commented-out `toc`.
    toc: &'static str,
    /// Above the commented-out `formwork:` block.
    formwork: &'static str,
    /// The comment of each line of that block, in the order of [`SWITCHES`].
    switches: [&'static str; 15],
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
    free_text: "Free text: no date formatting",
    version: "The document's current version, in quotes, shown on the cover. When `history` holds a higher version, that one is used",
    default_conversion: "Without this line, the date of the conversion. Remove the `#` to \
                         give a date",
    default_file: "Without this line, the date the Markdown file was last changed. Remove \
                   the `#` to give a date",
    unset_property: "Without this line, the document property stays as the template sets \
                     it. Remove the `#` to set it",
    second_version: "Updates",
    history: "Version table: one entry per version, oldest first. The highest version, \
              here or in the `version` key, is the document's version.",
    newest_first: "The document's table shows them newest first.",
    version_key: "version number, in quotes",
    date_key: "day of the version.",
    author_key: "who made the version",
    changes_key: "what changed",
    profile_lang: "The profile and its language that convert this document: keep them, or \
                   change them to use another variant",
    multiple: "Several values: a list, one value per item",
    author_list: "One name, or a list with one name per item; the names are joined with the \
                  author separator",
    title_heading: "Without this line, the first `# Heading` of the text is the title",
    also_property: "Also fills the document property",
    toc: "Table of contents: remove the `#` to ask for one (`true`) or leave it out (`false`)",
    formwork: "Options of this document, each overriding the profile's: remove the `#` of \
               `formwork:` and of the lines you keep",
    switches: [
        "a leading `# Heading`: `title` (default), `heading` or `keep`",
        "remove manual numbers such as `1.2` from headings",
        "date format used when a field has none",
        "syntax highlighting theme of the code blocks",
        "engine making the PDF: `auto`, `word` or `libreoffice`",
        "text between several authors",
        "learn the styles from the template's sample paragraphs",
        "how `---` shows in Word: `rule` or `hidden`",
        "start the text on a new page after the table of contents",
        "Word asks to fill the table of contents page numbers when it opens the file",
        "clean the names of the output files",
        "read `$…$` and `$$…$$` as formulas",
        "draw `mermaid` code blocks as pictures",
        "convert with a built-in theme (paper, article, report, memo, spec, docs, handout) \
         instead of the template",
        "what makes the PDF: `word` or `theme`",
    ],
    heading: "Introduction",
    body: "Write your document here, below the front matter. Markdown headings become \
           the template's headings, and the values above fill its fields.",
};

const FRENCH_HELP: Help = Help {
    required: "obligatoire",
    optional: "facultatif",
    dates: "Dates :",
    options: "Au choix :",
    free_text: "Texte libre : aucune mise en forme de date",
    version: "La version actuelle du document, entre guillemets, affichée en couverture. Si `history` contient une version plus élevée, c’est elle qui est utilisée",
    default_conversion: "Sans cette ligne, la date de la conversion. Retirez le `#` pour \
                         donner une date",
    default_file: "Sans cette ligne, la date de dernière modification du fichier Markdown. \
                   Retirez le `#` pour donner une date",
    unset_property: "Sans cette ligne, la propriété du document reste celle du modèle. \
                     Retirez le `#` pour la définir",
    second_version: "Mises à jour",
    history: "Tableau des versions : une entrée par version, de la plus ancienne à la plus \
              récente. La version la plus élevée, ici ou dans la clé `version`, est celle du \
              document.",
    newest_first: "Le tableau du document les montre de la plus récente à la plus ancienne.",
    version_key: "numéro de la version, entre guillemets",
    date_key: "jour de la version.",
    author_key: "auteur de la version",
    changes_key: "ce qui a changé",
    profile_lang: "Le profil et sa langue qui convertissent ce document : gardez-les, ou \
                   changez-les pour utiliser une autre variante",
    multiple: "Plusieurs valeurs : une liste, une valeur par élément",
    author_list: "Un nom, ou une liste avec un nom par élément ; les noms sont joints par le \
                  séparateur d’auteurs",
    title_heading: "Sans cette ligne, le premier `# Titre` du texte est le titre",
    also_property: "Remplit aussi la propriété du document",
    toc: "Table des matières : retirez le `#` pour en demander une (`true`) ou la retirer \
          (`false`)",
    formwork: "Options de ce document, qui remplacent celles du profil : retirez le `#` de \
               `formwork:` et des lignes à garder",
    switches: [
        "un `# Titre` en tête : `title` (par défaut), `heading` ou `keep`",
        "retirer les numéros manuels comme `1.2` des titres",
        "format de date quand un champ n’en a pas",
        "thème de coloration des blocs de code",
        "moteur du PDF : `auto`, `word` ou `libreoffice`",
        "texte entre plusieurs auteurs",
        "apprendre les styles des paragraphes d’exemple du modèle",
        "aspect de `---` dans Word : `rule` ou `hidden`",
        "commencer le texte sur une nouvelle page après la table des matières",
        "Word propose de remplir les numéros de page de la table des matières à l’ouverture",
        "nettoyer les noms des fichiers produits",
        "lire `$…$` et `$$…$$` comme des formules",
        "dessiner les blocs de code `mermaid` en images",
        "convertir avec un thème intégré (paper, article, report, memo, spec, docs, handout) \
         au lieu du modèle",
        "ce qui fait le PDF : `word` ou `theme`",
    ],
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
