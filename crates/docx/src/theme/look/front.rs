//! The front page of a theme: the document information and its dates.

use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::front_matter::{FrontMatter, Value, format_date};
use formwork_core::{ProfilePackage, Warning, message};

use super::{Manifest, Word};
use crate::theme::ThemeInput;
use crate::theme::words::Words;

/// The language a theme output is written in: the document's tag, else the variant's,
/// and its primary subtag (`en` when undetermined), which picks the words.
pub fn language(input: &ThemeInput, package: &ProfilePackage) -> (String, String) {
    let tag = input
        .front_matter
        .lang
        .clone()
        .unwrap_or_else(|| package.lang.clone());
    let primary = match primary_subtag(&tag) {
        lang if lang == UNDETERMINED => "en".to_owned(),
        lang => lang,
    };
    (tag, primary)
}

/// What a theme shows around the body: the title block, the abstract and the revision
/// history, from the document's fields and the front matter keys its manifest reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Front {
    /// The title.
    pub title: Option<String>,
    /// The subtitle.
    pub subtitle: Option<String>,
    /// The organization above the title (`organization`).
    pub organization: Option<String>,
    /// The kind of document above the title, in the document's language.
    pub kind: Option<String>,
    /// The rows of the title block. A memo has To, From, Date and Subject; any other
    /// theme the fields but the title and subtitle.
    pub info: Vec<InfoRow>,
    /// The authors.
    pub authors: Vec<String>,
    /// The date, as shown.
    pub date: Option<String>,
    /// The version.
    pub version: Option<String>,
    /// The status.
    pub status: Option<String>,
    /// The paragraphs of the abstract (`abstract`: a text, or a list of paragraphs).
    pub summary: Vec<String>,
    /// The revision history (`history`): version, date, author and changes of each row.
    pub history: Vec<[String; 4]>,
    /// Whether the document is a draft and the theme marks drafts with a watermark.
    pub draft: bool,
    /// The keys the theme reads that hold what it cannot show (SMP-14).
    pub warnings: Vec<Warning>,
}

/// One row of the title block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoRow {
    /// The field key, e.g. `version`; `None` for a row of a memo header.
    pub key: Option<String>,
    /// The label, in the document's language or the profile's.
    pub label: String,
    /// The value, as shown.
    pub value: String,
}

impl Front {
    /// The front of `input` for the theme `manifest`, its words and dates in the language
    /// of `words`.
    pub fn of(input: &ThemeInput, manifest: &Manifest, words: &Words) -> Self {
        let lang = words.lang();
        let fm = &input.front_matter;
        let reads = |key: &str| manifest.keys.contains(&key);
        let mut warnings = Vec::new();
        // The texts of a key the theme reads, a list giving one text per item.
        let mut texts = |key: &str| match reads(key) {
            true => custom_texts(fm, key, &mut warnings),
            false => Vec::new(),
        };
        let names = |items: Vec<String>| (!items.is_empty()).then(|| items.join(", "));
        let to = names(texts("to"));
        let from = names(texts("from"));
        let summary = texts("abstract");
        // A profile whose fields leave out the title still shows the front matter's.
        let title = input
            .field("title")
            .or(fm.title.as_deref())
            .map(str::to_owned);
        let subtitle = input
            .field("subtitle")
            .or(fm.subtitle.as_deref())
            .map(str::to_owned);
        let date = input.field("date").map(|date| long_date(date, lang));
        let version = input.field("version").map(str::to_owned);
        let info = if manifest.memo {
            let from = from.or_else(|| input.field("author").map(str::to_owned));
            let dated = match (&date, &version) {
                (Some(date), Some(version)) => {
                    Some(format!("{date} · {} {version}", words.text(Word::Version)))
                }
                (date, _) => date.clone(),
            };
            let subject = match (&title, &subtitle) {
                (Some(title), Some(subtitle)) => Some(format!("{title} — {subtitle}")),
                (title, _) => title.clone(),
            };
            [
                (Word::To, to),
                (Word::From, from),
                (Word::Date, dated),
                (Word::Subject, subject),
            ]
            .into_iter()
            .filter_map(|(word, value)| {
                Some(InfoRow {
                    key: None,
                    label: words.text(word),
                    value: value?,
                })
            })
            .collect()
        } else {
            field_rows(input, words)
        };
        let history = match reads("history") {
            true => fm
                .history
                .iter()
                .map(|entry| {
                    [
                        entry.version.clone(),
                        short_date(&entry.date, lang),
                        entry.author.clone().unwrap_or_default(),
                        entry.changes.clone().unwrap_or_default(),
                    ]
                })
                .collect(),
            false => Vec::new(),
        };
        Self {
            organization: input.organization.clone().filter(|_| reads("organization")),
            kind: manifest.kind.map(|word| words.text(word)),
            authors: fm.author.clone(),
            summary,
            status: input.field("status").map(str::to_owned),
            draft: manifest.watermark && input.field("status").is_some_and(is_draft),
            warnings,
            title,
            subtitle,
            info,
            date,
            version,
            history,
        }
    }
}

/// The rows of the title block for the fields of `input`, but the title and the subtitle.
fn field_rows(input: &ThemeInput, words: &Words) -> Vec<InfoRow> {
    input
        .fields
        .iter()
        .filter(|field| field.key != "title" && field.key != "subtitle")
        .map(|field| {
            let label = match (&field.label, field.key.as_str()) {
                (None, "author") if input.front_matter.author.len() > 1 => {
                    words.text(Word::Authors)
                }
                _ => field.shown_label(words),
            };
            let value = match field.key.as_str() {
                "date" => long_date(&field.text, words.lang()),
                _ => field.text.clone(),
            };
            InfoRow {
                key: Some(field.key.clone()),
                label,
                value,
            }
        })
        .collect()
}

/// The texts of the custom front matter key `key`: its text, or one per item of its list,
/// blank ones left out. A mapping, or a list inside the list, is left out with a warning
/// (SMP-14): a theme shows texts only.
fn custom_texts(fm: &FrontMatter, key: &str, warnings: &mut Vec<Warning>) -> Vec<String> {
    let Some((_, value)) = fm.custom.iter().find(|(name, _)| name == key) else {
        return Vec::new();
    };
    let items = match value {
        Value::List(items) => items.iter().collect(),
        value => vec![value],
    };
    let mut texts = Vec::new();
    for item in items {
        match item {
            Value::Scalar(text) if !text.trim().is_empty() => texts.push(text.trim().to_owned()),
            Value::Scalar(_) => {}
            _ => {
                warnings.push(Warning::new(message::smp_14_not_text(key)));
                return Vec::new();
            }
        }
    }
    texts
}

/// Whether a `status` says the document is a draft: it starts with the word "draft" or
/// "brouillon", in any case.
pub fn is_draft(status: &str) -> bool {
    let status = status.trim().to_lowercase();
    ["draft", "brouillon"].iter().any(|word| {
        status
            .strip_prefix(word)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    })
}

/// An ISO `YYYY-MM-DD` date as a theme shows it, `20 November 2026` or `20 novembre
/// 2026`; any other text, or a language without month names, stays as written.
pub fn long_date(text: &str, lang: &str) -> String {
    named_date(text, "d MMMM yyyy", lang)
}

/// An ISO date in a table, `2 Oct 2026`; others as [`long_date`].
pub(super) fn short_date(text: &str, lang: &str) -> String {
    named_date(text, "d MMM yyyy", lang)
}

/// `text` in `format` when it is an ISO date and `lang` has month names; else as written.
fn named_date(text: &str, format: &str, lang: &str) -> String {
    let iso = text.len() == 10
        && text.char_indices().all(|(i, c)| {
            matches!(i, 4 | 7) && c == '-' || !matches!(i, 4 | 7) && c.is_ascii_digit()
        });
    if !iso {
        return text.to_owned();
    }
    let date = format_date(text, format, Some(lang));
    match date.warnings.is_empty() {
        true => date.value,
        false => text.to_owned(),
    }
}
