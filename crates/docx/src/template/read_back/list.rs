//! Values of a list field, cut at its separator, known values that hold it kept whole (TPL-41).

use std::collections::HashMap;

use formwork_core::front_matter::value_lines;
use formwork_core::metadata::FieldRecord;

use super::Context;
use crate::template::xml::collapse;

/// The pattern that also splits a list typed by hand: a `separator` made of punctuation
/// only matches without its spaces (`, ` matches `,`); one with letters (` and `) must
/// match as written, so that names holding those letters stay whole.
pub(super) fn lenient(separator: &str) -> &str {
    let trimmed = separator.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_alphabetic) {
        separator
    } else {
        trimmed
    }
}

/// The items of a list read back, split at `pattern` (FMT-06) and trimmed.
pub(super) fn split_list(value: &str, pattern: &str) -> Vec<String> {
    value
        .split(pattern)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Where a known value of a list comes from.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Origin {
    /// The document held it when it was made.
    Held,
    /// The profile offers it.
    Offered,
}

/// The values Formwork knows for the front matter key of `record`, [folded](fold): those
/// the document `held`, and those the `multiple` fields reading the key offer (options,
/// their aliases, default). A document without a value showed the default, so it held
/// that. Each is known as written and as the typography shows it: the values held, in the
/// list joined with `separator`.
pub(super) fn known_values(
    context: &Context,
    record: &FieldRecord,
    separator: &str,
    held: &[String],
) -> HashMap<String, Origin> {
    let mut offered = Vec::new();
    let mut held = held.to_vec();
    let nothing_held = held.is_empty();
    for (name, field) in &context.profile.fields {
        if !field.multiple || field.source_or(name) != record.source {
            continue;
        }
        let aliases = context
            .profile
            .option_aliases
            .get(name)
            .into_iter()
            .flatten();
        offered.extend(field.options.iter().cloned());
        offered.extend(aliases.map(|(alias, _)| alias.clone()));
        let default = field.default.as_ref().and_then(|default| default.fixed());
        let default = value_lines(default.unwrap_or_default());
        if nothing_held {
            held.extend(default);
        } else {
            offered.extend(default);
        }
    }
    let shown_alone = (offered.iter()).flat_map(|value| context.shown(record, [value.as_str()]));
    let offered: Vec<String> = shown_alone.chain(offered.iter().cloned()).collect();
    // The rules saw the whole list: a quote or a dash may pair across its values.
    let joined = held.iter().flat_map(|value| [value.as_str(), separator]);
    let shown_joined = context.shown(record, joined.take(2 * held.len().max(1) - 1));
    held.extend(shown_joined.into_iter().step_by(2));
    let all = [(offered, Origin::Offered), (held, Origin::Held)];
    all.into_iter()
        .flat_map(|(values, origin)| values.into_iter().map(move |v| (fold(&v), origin)))
        .collect()
}

/// `text` as two values are compared: without case or extra spaces, and with the straight
/// apostrophe that Word replaces while typing. Line breaks count, as they separate values.
pub(super) fn fold(text: &str) -> String {
    let lines: Vec<String> = text.trim().split('\n').map(collapse).collect();
    lines.join("\n").replace('’', "'").to_lowercase()
}

/// An item of a list read back.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    /// The value, as the document shows it.
    pub(super) text: String,
    /// It is one of the [known values](known_values).
    pub(super) known: bool,
}

/// The most parts a `known` value can span once the list is split at `pattern`: runs
/// longer than that need no look, so the time to read a list follows its length.
pub(super) fn most_parts(known: &HashMap<String, Origin>, pattern: &str) -> usize {
    // Folding trims the pattern, but a line break is one.
    let folded = fold(pattern);
    let inside = if folded.is_empty() { pattern } else { &folded };
    let parts = known.keys().map(|value| value.matches(inside).count() + 1);
    parts.max().unwrap_or(1)
}

/// The best way to cut the end of a list, from one of its parts on.
#[derive(Clone, Default)]
struct Cut {
    /// How many items are unknown, are only offered by the profile, and there are in all:
    /// the lowest is the best.
    cost: (usize, usize, usize),
    /// The first item; `None` for an empty part.
    item: Option<Item>,
    /// The part after the first item.
    next: usize,
}

/// Splits a list read back at `pattern`, keeping whole a `known` value that holds it
/// ("Paris, France", FMT-06, TPL-41). Of all the ways to cut the list, it takes the one
/// with the fewest unknown items, then the fewest items the document did not hold, then
/// the fewest items, so the longest known values; then the one whose first items are the
/// longest. A value typed new with the pattern inside cannot be told from two values and
/// is split.
pub(super) fn split_known(
    value: &str,
    pattern: &str,
    known: &HashMap<String, Origin>,
) -> Vec<Item> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, separator) in value.match_indices(pattern) {
        parts.push(start..at);
        start = at + separator.len();
    }
    parts.push(start..value.len());
    let longest = most_parts(known, pattern);
    let mut best = vec![Cut::default(); parts.len() + 1];
    for first in (0..parts.len()).rev() {
        let last = parts.len().min(first + longest);
        let cuts = (first + 1..=last).rev().filter_map(|next| {
            let text = value[parts[first].start..parts[next - 1].end].trim();
            let rest = best[next].cost;
            if text.is_empty() {
                return Some(Cut {
                    cost: rest,
                    item: None,
                    next,
                });
            }
            let origin = known.get(&fold(text)).copied();
            if origin.is_none() && next > first + 1 {
                return None;
            }
            let cost = (
                rest.0 + usize::from(origin.is_none()),
                rest.1 + usize::from(origin == Some(Origin::Offered)),
                rest.2 + 1,
            );
            let item = Item {
                text: text.to_owned(),
                known: origin.is_some(),
            };
            Some(Cut {
                cost,
                item: Some(item),
                next,
            })
        });
        // The first of equal costs: the longest item.
        if let Some(cut) = cuts.min_by_key(|cut| cut.cost) {
            best[first] = cut;
        }
    }
    let mut items = Vec::new();
    let mut at = 0;
    while at < parts.len() {
        items.extend(best[at].item.take());
        at = best[at].next;
    }
    items
}
