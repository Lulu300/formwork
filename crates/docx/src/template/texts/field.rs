//! The field places in the texts of a template, which an edit must leave whole.

use std::collections::HashMap;
use std::ops::Range;

use formwork_core::profile::{Field, Target};
use formwork_core::{Error, Profile, message};

use super::line::gaps_of;
use super::{Group, Part, numbered};
use crate::template::checkbox::{BOX, same_text};
use crate::template::fill::find_placeholders;
use crate::template::props::displayed_property;
use crate::template::xml::{
    CONTROL_MARK, Element, Paragraph, control_mark, control_name, field_kind, paragraphs,
    split_index,
};

/// The field key of each `text:` occurrence of each numbered paragraph, by part and rank,
/// counted as filling counts them: over every paragraph the conversion does not replace,
/// in part order, the longest text first (TPL-32).
pub(super) fn keyed(
    parts: &[Part],
    fields: &Fields,
) -> HashMap<(usize, usize), Vec<Option<String>>> {
    let mut counts = vec![0; fields.texts.len()];
    let mut keyed = HashMap::new();
    for (index, part) in parts.iter().enumerate() {
        let ranks: HashMap<usize, usize> = numbered(&part.root)
            .iter()
            .enumerate()
            .map(|(rank, p)| (p.span.start, rank))
            .collect();
        for paragraph in paragraphs(&part.root, &part.xml) {
            let at = paragraph.element.span.start;
            if part.scope.filled(at) {
                continue;
            }
            let keys = find_placeholders(&paragraph.text, &fields.texts)
                .into_iter()
                .map(|(_, k)| {
                    counts[k] += 1;
                    fields.text(k, counts[k])
                })
                .collect();
            if let Some(rank) = ranks.get(&at) {
                keyed.insert((index, *rank), keys);
            }
        }
    }
    keyed
}

/// Where the `text:` occurrences a field reaches (`keys`, in order) and the legacy boxes
/// of `paragraph` sit in its `w:t` elements, by element start: each a byte range of the
/// element's text, the id of its token (where it starts in the paragraph) and its name.
pub(super) fn splits(paragraph: &Paragraph, texts: &[&str], keys: &[Option<String>]) -> Splits {
    let mut found: Vec<(Range<usize>, String)> = Vec::new();
    for ((at, k), key) in find_placeholders(&paragraph.text, texts)
        .into_iter()
        .zip(keys)
    {
        if let Some(key) = key {
            found.push((at..at + texts[k].len(), key.clone()));
        }
    }
    for m in BOX.find_iter(&paragraph.text) {
        let taken = found
            .iter()
            .any(|(range, _)| range.start < m.end() && m.start() < range.end);
        if !taken && !m.as_str().starts_with(CONTROL_MARK) {
            found.push((m.range(), "checkbox".into()));
        }
    }
    let mut splits: Splits = HashMap::new();
    for (range, name) in found {
        for run in &paragraph.runs {
            let start = range.start.max(run.range.start);
            let end = range.end.min(run.range.end);
            if start < end {
                let cut = start - run.range.start..end - run.range.start;
                let cuts = splits.entry(run.element.span.start).or_default();
                cuts.push((cut, range.start, name.clone()));
            }
        }
    }
    for cuts in splits.values_mut() {
        cuts.sort_by_key(|(cut, ..)| cut.start);
    }
    splits
}

/// The tokens inside the text of `w:t` elements ([`splits`]).
pub(super) type Splits = HashMap<usize, Vec<(Range<usize>, usize, String)>>;

/// The fields of a variant, as the tokens of its fixed texts name them.
pub(super) struct Fields<'p> {
    pub(super) profile: &'p Profile,
    /// The texts of its `text:` targets, each once.
    pub(super) texts: Vec<&'p str>,
}

impl<'p> Fields<'p> {
    pub(super) fn new(profile: &'p Profile) -> Self {
        let mut texts: Vec<&str> = Vec::new();
        for field in profile.fields.values() {
            if let Some(Target::Text { placeholder, .. }) = &field.target
                && !texts.contains(&placeholder.as_str())
            {
                texts.push(placeholder);
            }
        }
        Self { profile, texts }
    }

    /// The key of the first field whose target `reaches` accepts.
    fn key(&self, reaches: impl Fn(&Target) -> bool) -> Option<String> {
        let mut fields = self.profile.fields.iter();
        fields
            .find(|(_, field)| field.target.as_ref().is_some_and(&reaches))
            .map(|(key, _)| key.clone())
    }

    /// The token of a content control: the key it is marked with, else the key of the
    /// field that targets it, else `control`.
    pub(super) fn control(&self, sdt: &Element, xml: &str) -> String {
        if let Some(key) = control_mark(sdt, xml) {
            return key;
        }
        let name = control_name(sdt, xml);
        self.key(|target| match target {
            Target::ContentControl(tag) => Some(split_index(tag).0) == name.as_deref(),
            _ => false,
        })
        .unwrap_or_else(|| "control".into())
    }

    /// The token of a Word field with the code `instr`: the key of the field that targets
    /// the property it shows, else its type (`PAGE`).
    pub(super) fn field(&self, instr: &str) -> String {
        let property = displayed_property(instr);
        let shown = property.and_then(|name| self.key(|t| *t == Target::Property(name.clone())));
        shown.unwrap_or_else(|| match field_kind(instr).0 {
            kind if kind.is_empty() => "field".into(),
            kind => kind,
        })
    }

    /// The key of the field that fills occurrence `n` (1-based) of the text `k`.
    fn text(&self, k: usize, n: usize) -> Option<String> {
        self.key(|target| match target {
            Target::Text {
                placeholder,
                occurrence,
            } => placeholder == self.texts[k] && occurrence.is_none_or(|o| o == n),
            _ => false,
        })
    }

    /// The `choice:` field of a checkbox group: the one marked on it, else the one whose
    /// label it has.
    pub(super) fn group_field(&self, group: &Group) -> Option<(&'p String, &'p Field)> {
        let mut fields = self.profile.fields.iter();
        fields.find(|(key, field)| match &field.target {
            Some(Target::Choice(label)) => match &group.mark {
                Some(mark) => mark == *key,
                None => same_text(label, &group.label),
            },
            _ => false,
        })
    }

    /// Fails when the `new` text of the fixed text `id`, whose text is `current`, holds
    /// the text of a `text:` target more often: it would add a place to that field
    /// (TPL-32).
    pub(super) fn check_targets(&self, id: &str, current: &str, new: &str) -> Result<(), Error> {
        let plain = |text: &str| gaps_of(text).join("\n");
        let (current, new) = (plain(current), plain(new));
        let count = |text: &str, k: usize| {
            let found = find_placeholders(text, &self.texts);
            found.iter().filter(|(_, at)| *at == k).count()
        };
        for (k, text) in self.texts.iter().enumerate() {
            if count(&new, k) > count(&current, k) {
                let key = self.key(
                    |t| matches!(t, Target::Text { placeholder, .. } if placeholder.as_str() == *text),
                );
                return Err(Error::Usage(message::usage_text_target(
                    id,
                    text,
                    key.unwrap_or_default(),
                )));
            }
        }
        Ok(())
    }
}
