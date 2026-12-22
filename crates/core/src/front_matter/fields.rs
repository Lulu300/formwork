//! The values of a document's keys: setting and listing them, and resolving the fields of a
//! profile from explicit values, front matter and defaults.

use super::date::format_date_value;
use super::read::{bad, boolean};
use super::{FrontMatter, ResolvedField, Value, date_lang, field_date_format};
use crate::message;
use crate::profile::{DefaultDates, FieldDefault, Options, Profile};
use crate::{Error, Output};

impl FrontMatter {
    /// Sets a key to a single value, as an explicit value entered by the user (SPEC §6.2).
    ///
    /// Reserved keys get their typed field (`author` becomes a one-item list, `toc`
    /// must be `true` or `false`). Other keys replace a custom key in place or are
    /// appended. `history` and `formwork` hold structures, so they cannot be set.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), Error> {
        let text = Some(value.to_string());
        match key {
            "title" => self.title = text,
            "subtitle" => self.subtitle = text,
            "author" => self.author = vec![value.to_string()],
            "date" => self.date = text,
            "version" => self.version = text,
            "status" => self.status = text,
            "lang" => self.lang = text,
            "profile" => self.profile = text,
            "toc" => self.toc = Some(boolean(key, Value::Scalar(value.to_string()))?),
            "history" | "formwork" => return Err(bad(format!("`{key}` cannot be set to a value"))),
            _ => match self.custom.iter_mut().find(|(name, _)| name == key) {
                Some((_, existing)) => *existing = Value::Scalar(value.to_string()),
                None => self
                    .custom
                    .push((key.to_string(), Value::Scalar(value.to_string()))),
            },
        }
        Ok(())
    }

    /// Sets a key to a list, e.g. authors read back from Word (FMT-06). `author` takes the
    /// list and a custom key becomes a YAML list. `title`, `subtitle` and `status` hold one
    /// text, which takes the items one per line, so they stay apart (TPL-41). Several items
    /// for a key that [cannot hold them](holds_several) are an error.
    pub fn set_list(&mut self, key: &str, items: Vec<String>) -> Result<(), Error> {
        check_value_count(key, items.len())?;
        match key {
            "author" => {
                self.author = items;
                return Ok(());
            }
            "title" | "subtitle" | "status" => return self.set(key, &items.join("\n")),
            _ => {}
        }
        self.set(key, &items.join(", "))?;
        if let Some((_, value)) = self.custom.iter_mut().find(|(name, _)| name == key) {
            *value = Value::List(items.into_iter().map(Value::Scalar).collect());
        }
        Ok(())
    }

    /// Removes a key, e.g. a field emptied in Word. A missing key is fine.
    pub fn remove(&mut self, key: &str) {
        match key {
            "title" => self.title = None,
            "subtitle" => self.subtitle = None,
            "author" => self.author.clear(),
            "date" => self.date = None,
            "version" => self.version = None,
            "status" => self.status = None,
            "lang" => self.lang = None,
            "profile" => self.profile = None,
            "toc" => self.toc = None,
            "history" => self.history.clear(),
            "formwork" => {
                self.formwork = Options::default();
                self.theme = None;
                self.pdf = None;
            }
            _ => self.custom.retain(|(name, _)| name != key),
        }
    }

    /// Applies explicit values (`--set`, app form, MCP argument), which win over the front
    /// matter (SPEC §6.2). A value keyed by a profile field sets the key the field reads
    /// (its `source`); any other key is set as written, e.g. a custom key. The value of a
    /// `multiple` field holds one value per line and sets them as
    /// [`set_list`](Self::set_list) does, which fails for a key that holds one value (TPL-41).
    /// So does a value of several lines for `author`, with or without a field: one author
    /// per line becomes a list (FMT-06).
    ///
    /// An empty value of a profile field is skipped: the field falls back to its default.
    /// An empty value of any other key removes the key (an author cleared in the app), as
    /// nothing else would stand in for it; `history` and `formwork` take no value. Values
    /// equal to the current text are skipped, so an unchanged author list stays a list.
    /// Returns whether anything changed.
    pub fn apply_values(
        &mut self,
        profile: &Profile,
        values: &[(String, String)],
    ) -> Result<bool, Error> {
        let mut changed = false;
        for (field, value) in values {
            let key = profile.source_of(field);
            if value.trim().is_empty() {
                if profile.fields.contains_key(field) {
                    continue;
                }
                if matches!(key, "history" | "formwork") {
                    return Err(bad(format!("`{key}` cannot be set to a value")));
                }
                let before = self.clone();
                self.remove(key);
                changed |= *self != before;
                continue;
            }
            let authors = key == "author" && value_lines(value).len() > 1;
            if authors || profile.fields.get(field).is_some_and(|f| f.multiple) {
                let items = value_lines(value);
                if self.items(key) == items {
                    continue;
                }
                self.set_list(key, items)?;
            } else if self.text(key, profile).as_deref() == Some(value) {
                continue;
            } else {
                self.set(key, value)?;
            }
            changed = true;
        }
        Ok(changed)
    }

    /// The values `key` holds: the items of a list without the empty ones, the lines of
    /// `title`, `subtitle` or `status`, else its text as one value; none when it is empty.
    /// A field with several values reads them (TPL-41).
    pub fn items(&self, key: &str) -> Vec<String> {
        let one = || text_of(self, key, "").into_iter().collect();
        let list: Vec<String> = match key {
            "author" => self.author.clone(),
            "title" | "subtitle" | "status" => {
                return value_lines(&text_of(self, key, "").unwrap_or_default());
            }
            _ => match self.custom.iter().find(|(name, _)| name == key) {
                Some((_, Value::List(items))) => items
                    .iter()
                    .filter_map(|item| match item {
                        Value::Scalar(text) => Some(text.clone()),
                        _ => None,
                    })
                    .collect(),
                _ => return one(),
            },
        };
        list.into_iter()
            .filter(|item| !item.trim().is_empty())
            .collect()
    }

    /// The text a profile field reads from `key`, or `None` when it is empty.
    ///
    /// Lists are joined with the author separator of the document, else of the profile (FMT-06).
    pub fn text(&self, key: &str, profile: &Profile) -> Option<String> {
        text_of(self, key, author_separator(profile, self))
    }

    /// Every key that holds a text, with that text, as a document summary lists them:
    /// the reserved text keys first, then the custom keys in source order. Lists are
    /// joined with the document's author separator, else `, `; `toc`, `history`,
    /// `formwork` and mappings are left out.
    pub fn values(&self) -> Vec<(String, String)> {
        const TEXT_KEYS: [&str; 8] = [
            "title", "subtitle", "author", "date", "version", "status", "lang", "profile",
        ];
        let separator = self.formwork.author_separator.as_deref().unwrap_or(", ");
        let custom = self.custom.iter().map(|(key, _)| key.as_str());
        TEXT_KEYS
            .into_iter()
            .chain(custom)
            .filter_map(|key| Some((key.to_owned(), text_of(self, key, separator)?)))
            .collect()
    }
}

/// Whether the front matter key `key` can hold the several values of a field (TPL-41):
/// `author` and the custom keys as a list, `title`, `subtitle` and `status` as lines of
/// their text. The other reserved keys hold one value: a date, a version, a switch or a
/// name Formwork reads.
pub fn holds_several(key: &str) -> bool {
    !matches!(
        key,
        "date" | "version" | "lang" | "profile" | "toc" | "history" | "formwork"
    )
}

/// Reject extra values before either storing them or joining them for display (TPL-41).
fn check_value_count(key: &str, count: usize) -> Result<(), Error> {
    if count > 1 && !holds_several(key) {
        return Err(Error::Usage(message::usage_single_value(key)));
    }
    Ok(())
}

/// The values an explicit value or a default gives a field with several values: one per
/// line, trimmed, without the empty lines (TPL-41).
pub fn value_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Resolves every enabled profile field to its display text.
///
/// Order: `explicit` value (`--set`, app form, MCP argument), then front matter,
/// then profile default, then empty (SPEC §6.2): the document's value always wins (D8).
/// A `multiple` field takes the lines of an explicit value or default and the items of a
/// front matter list, each formatted, joined as its `join` says (TPL-41). Several values
/// for a source that holds one fail with [`Error::Usage`].
/// A date default counts only once [`settle_date_defaults`] has replaced it with its day.
/// Dates are formatted with the field format, month and day names following the
/// document `lang`, else `variant_lang`, the language of the profile variant ([`date_lang`],
/// FMT-07, TPL-05); versions are shown as written. Fails with [`Error::MissingFields`]
/// when a required field is empty, unless `allow_missing`.
pub fn resolve_fields(
    profile: &Profile,
    front_matter: &FrontMatter,
    explicit: &[(String, String)],
    allow_missing: bool,
    variant_lang: &str,
) -> Result<Output<Vec<ResolvedField>>, Error> {
    let separator = author_separator(profile, front_matter);
    let lang = date_lang(front_matter.lang.as_deref(), variant_lang);
    let mut resolved = Vec::new();
    let mut warnings = Vec::new();
    let mut missing = Vec::new();
    for (key, field) in &profile.fields {
        let (false, Some(target)) = (field.disabled, &field.target) else {
            continue;
        };
        let source = field.source_or(key);
        let explicit = explicit
            .iter()
            .find(|(explicit_key, _)| explicit_key == key)
            .map(|(_, value)| value.clone())
            .filter(|value| !value.trim().is_empty());
        let default = || field.default.as_ref()?.fixed().map(str::to_owned);
        let date_format = field_date_format(profile, front_matter, field, source);
        let mut format = |value: String| match date_format {
            Some(format) => format_date_value(&value, format, lang, &mut warnings),
            None => value,
        };
        let (text, values) = if field.multiple {
            let mut values = explicit.as_deref().map(value_lines).unwrap_or_default();
            if values.is_empty() {
                values = front_matter.items(source);
            }
            if values.is_empty() {
                values = default().as_deref().map(value_lines).unwrap_or_default();
            }
            check_value_count(source, values.len())?;
            let values: Vec<String> = values.into_iter().map(&mut format).collect();
            (values.join(field.separator()), values)
        } else {
            // Several authors, one per line, show joined as a list of them is (FMT-06).
            let explicit = match explicit {
                Some(value) if source == "author" => Some(value_lines(&value).join(separator)),
                other => other,
            };
            let value = explicit
                .or_else(|| text_of(front_matter, source, separator))
                .or_else(default)
                .unwrap_or_default();
            let text = format(value);
            let values = (!text.trim().is_empty()).then(|| text.clone());
            (text, values.into_iter().collect())
        };
        if text.trim().is_empty() && field.required {
            missing.push(key.clone());
        }
        resolved.push(ResolvedField {
            key: key.clone(),
            target: target.clone(),
            text,
            values,
        });
    }

    if !missing.is_empty() && !allow_missing {
        return Err(Error::MissingFields(missing));
    }
    Ok(Output {
        value: resolved,
        warnings,
    })
}

/// Replaces each date default of `profile` (`{date: conversion}`, `{date: file}`) with
/// its day, ISO `YYYY-MM-DD`, so that [`resolve_fields`] can use it. A file date that is
/// unknown leaves the field without a default.
pub fn settle_date_defaults(profile: &mut Profile, dates: &DefaultDates) {
    for field in profile.fields.values_mut() {
        if let Some(default @ FieldDefault::Date { .. }) = &field.default {
            field.default = default.value(dates).map(FieldDefault::Fixed);
        }
    }
}

/// Joins list values: the document `formwork.author_separator`, else the profile one, else `, `.
fn author_separator<'a>(profile: &'a Profile, fm: &'a FrontMatter) -> &'a str {
    fm.formwork
        .author_separator
        .as_deref()
        .or(profile.options.author_separator.as_deref())
        .unwrap_or(", ")
}

/// The non-empty text of a front matter key, lists joined with `separator` without their
/// empty items (FMT-06).
fn text_of(fm: &FrontMatter, key: &str, separator: &str) -> Option<String> {
    let text = match key {
        "title" => fm.title.clone(),
        "subtitle" => fm.subtitle.clone(),
        "author" => Some(fm.author.join(separator)),
        "date" => fm.date.clone(),
        "version" => fm.version.clone(),
        "status" => fm.status.clone(),
        "lang" => fm.lang.clone(),
        "profile" => fm.profile.clone(),
        "toc" => fm.toc.map(|toc| toc.to_string()),
        _ => match &fm.custom.iter().find(|(name, _)| name == key)?.1 {
            Value::Scalar(text) => Some(text.clone()),
            Value::List(items) => Some(
                items
                    .iter()
                    .filter_map(|item| match item {
                        Value::Scalar(text) if !text.trim().is_empty() => Some(text.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(separator),
            ),
            Value::Map(_) => None,
        },
    };
    text.filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests;
