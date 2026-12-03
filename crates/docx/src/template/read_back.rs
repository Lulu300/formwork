//! Field values edited in Word (SPEC §8, WRD-11). MD → DOCX records each filled field in
//! the embedded metadata; DOCX → MD reads the field again from the document and puts a
//! value that differs from the recorded one into the front matter.
//!
//! The same readers run on the generated document, to record what it shows, and on the
//! document back from Word: an unedited document always reads as recorded.

use std::ops::Range;

use formwork_core::front_matter::{
    ResolvedField, Value, field_date_format, is_date_format, parse_date,
};
use formwork_core::message::{self, Text};
use formwork_core::metadata::{FieldRecord, TextOccurrence};
use formwork_core::profile::Target;
use formwork_core::{Error, FrontMatter, Output, Profile, Warning};

use super::fill::{same_text, text_parts};
use super::inspect::{cell_above, label};
use super::xml::{Element, Paragraph, control_name, is_checkbox, paragraphs, parse};
use super::{checkbox, props, toc};
use crate::package::Package;

/// A `text:` occurrence as filling leaves it, before its surroundings are recorded.
pub(super) struct Placed {
    /// Index of the field among the `text:` fields filled.
    pub field: usize,
    /// Part that holds it.
    pub part: String,
    /// Index of its paragraph in the [`paragraphs`] of the part.
    pub paragraph: usize,
    /// Byte range of the value in the filled paragraph text.
    pub value: Range<usize>,
    /// Its label comes from the cell above, as `inspect` decides on the template.
    pub above: bool,
}

/// A filled `text:` occurrence with its surroundings.
pub(crate) struct Occurrence {
    /// Field key in the profile.
    key: String,
    /// The text the occurrence shows: the value, or the placeholder a required field kept.
    shown: String,
    /// Where it sits; `None` when its paragraph cannot be found again by its surroundings,
    /// e.g. a placeholder in the table of contents.
    place: Option<TextOccurrence>,
}

/// What a document shows for a field at one place, or why it cannot be read.
type Reading = Result<String, Text>;

/// The surroundings of each placed `text:` value in the filled parts (WRD-11): the
/// paragraph text before and after it, else the label next to it, and its position among
/// the paragraphs of its part with the same surroundings.
pub(super) fn occurrences(
    package: &Package,
    fields: &[&ResolvedField],
    placed: Vec<Placed>,
) -> Result<Vec<Occurrence>, Error> {
    let mut out = Vec::new();
    for placed in placed {
        let xml = &props::text_part(package, &placed.part)?;
        let root = parse(xml)?;
        let paragraphs = paragraphs(&root, xml);
        let key = fields[placed.field].key.clone();
        let Some(paragraph) = paragraphs.get(placed.paragraph) else {
            out.push(Occurrence {
                key,
                shown: String::new(),
                place: None,
            });
            continue;
        };
        let text = &paragraph.text;
        let (before, after) = (&text[..placed.value.start], &text[placed.value.end..]);
        let mut place = TextOccurrence {
            part: placed.part.clone(),
            ..TextOccurrence::default()
        };
        if before.trim().is_empty() && after.trim().is_empty() {
            place.label = label_of(&root, xml, &paragraphs, placed.paragraph, placed.above);
            place.above = placed.above;
        } else {
            place.before = before.to_owned();
            place.after = after.to_owned();
        }
        // Filling left no generated body yet, so only the TOC is set aside.
        let fitting = fitting(&root, xml, &paragraphs, None, &place);
        let index = fitting.iter().position(|(i, _)| *i == placed.paragraph);
        out.push(Occurrence {
            key,
            shown: text[placed.value].trim().to_owned(),
            place: index.map(|index| TextOccurrence {
                index: index + 1,
                count: fitting.len(),
                ..place
            }),
        });
    }
    Ok(out)
}

/// The field record of a generated document (SPEC §6.3): what it shows for each field
/// `fields` filled, read as DOCX → MD will read it. `body` is the generated body in the
/// main document, and `separator` joined list values (FMT-06). A `text:` occurrence that
/// cannot be read again is left out, with a WRD-11 warning.
pub(crate) fn record(
    package: &Package,
    profile: &Profile,
    front_matter: &FrontMatter,
    fields: &[ResolvedField],
    occurrences: Vec<Occurrence>,
    separator: &str,
    body: Range<usize>,
) -> Result<Output<Vec<FieldRecord>>, Error> {
    let document = Document::load(package, body)?;
    let mut records = Vec::new();
    let mut warnings = Vec::new();
    for field in fields {
        let Some(config) = profile.fields.get(&field.key) else {
            continue;
        };
        let source = config.source.clone().unwrap_or_else(|| field.key.clone());
        let list = source == "author"
            || front_matter
                .custom
                .iter()
                .any(|(key, value)| *key == source && matches!(value, Value::List(_)));
        let format = field_date_format(profile, front_matter, config, &source)
            .or(config.format.as_deref())
            .map(str::to_owned);
        let mine: Vec<&Occurrence> = occurrences.iter().filter(|o| o.key == field.key).collect();
        let placed: Vec<&Occurrence> = mine.iter().copied().filter(|o| o.place.is_some()).collect();
        let mut record = FieldRecord {
            key: field.key.clone(),
            source,
            target: field.target.clone(),
            text: placed.first().map(|o| o.shown.clone()).unwrap_or_default(),
            format,
            separator: list.then(|| separator.to_owned()),
            occurrences: placed.iter().filter_map(|o| o.place.clone()).collect(),
        };
        let readings = document.read(&record)?;
        if let Target::Text { .. } = record.target {
            let read_again = |(_, reading): &(&TextOccurrence, Reading)| {
                reading.as_deref() == Ok(record.text.as_str())
            };
            let (kept, lost): (Vec<_>, Vec<_>) = record
                .occurrences
                .iter()
                .zip(readings)
                .partition(read_again);
            // Placed but not found again, at filling or in the finished document.
            if !lost.is_empty() || placed.len() < mine.len() {
                warnings.push(Warning::new(message::wrd_11_untraceable(
                    &record.key,
                    &record.target,
                )));
            }
            record.occurrences = kept.into_iter().map(|(place, _)| place.clone()).collect();
            if record.occurrences.is_empty() {
                continue;
            }
        } else {
            // A target the template does not have was not filled: nothing to read back.
            let Some(Ok(text)) = readings.into_iter().find(Result::is_ok) else {
                continue;
            };
            record.text = text;
        }
        records.push(record);
    }
    Ok(Output {
        value: records,
        warnings,
    })
}

/// Reads the recorded fields back from a document edited in Word into `front_matter`
/// (SPEC §8, WRD-11). A value that differs from the recorded text goes to the field's
/// key, with a warning; the first field that differs wins for a key. `body` is the body
/// read from the main document, and `profile` only joins lists in the warnings.
pub(crate) fn read_back(
    package: &Package,
    records: &[FieldRecord],
    body: Range<usize>,
    front_matter: &mut FrontMatter,
    profile: &Profile,
) -> Result<Vec<Warning>, Error> {
    let document = Document::load(package, body)?;
    let mut warnings = Vec::new();
    let mut changed: Vec<&str> = Vec::new();
    for record in records {
        if changed.contains(&record.source.as_str()) {
            continue;
        }
        let readings = document.read(record)?;
        let differs = readings.iter().find_map(|r| {
            r.as_ref()
                .ok()
                .filter(|text| text.trim() != record.text.trim())
        });
        let Some(text) = differs else {
            if let Some(Err(reason)) = readings.into_iter().find(Result::is_err) {
                warnings.push(Warning::new(reason));
            }
            continue;
        };
        let value = match chosen(record, text) {
            Ok(value) => value,
            Err(reason) => {
                warnings.push(Warning::new(reason));
                continue;
            }
        };
        let old = front_matter.text(&record.source, profile);
        if let Err(reason) = set(front_matter, record, &value)? {
            warnings.push(Warning::new(reason));
            continue;
        }
        let new = front_matter.text(&record.source, profile);
        if new == old {
            continue;
        }
        let old = format!("{:?}", old.unwrap_or_default());
        warnings.push(Warning::new(match new {
            Some(new) => {
                message::wrd_11_changed(&record.key, &record.source, old, format!("{new:?}"))
            }
            None => message::wrd_11_emptied(&record.key, &record.source, old),
        }));
        changed.push(&record.source);
    }
    Ok(warnings)
}

/// The value a differing reading gives: for a `choice:` target, its only checked option.
fn chosen(record: &FieldRecord, text: &str) -> Reading {
    if !matches!(record.target, Target::Choice(_)) {
        return Ok(text.trim().to_owned());
    }
    match text.lines().collect::<Vec<_>>().as_slice() {
        [one] => Ok((*one).to_owned()),
        [] => Err(message::wrd_11_no_option(&record.key, &record.target)),
        _ => Err(message::wrd_11_several_options(&record.key, &record.target)),
    }
}

/// Puts a value read back into the front matter: empty removes the key, a date is parsed
/// with the field format and the document `lang`, a list is split with its separator
/// (FMT-06), and anything else, a version included, is kept as written. The inner error
/// is a date that does not parse, which leaves the front matter as it was.
fn set(
    front_matter: &mut FrontMatter,
    record: &FieldRecord,
    value: &str,
) -> Result<Result<(), Text>, Error> {
    let key = &record.source;
    let date_format = record.format.as_deref().filter(|f| is_date_format(f));
    if value.is_empty() {
        front_matter.remove(key);
    } else if let Some(format) = date_format {
        let Some(date) = parse_date(value, format, front_matter.lang.as_deref()) else {
            return Ok(Err(message::wrd_11_bad_date(
                &record.key,
                format!("{value:?}"),
                format,
            )));
        };
        front_matter.set(key, &date)?;
    } else if let Some(separator) = &record.separator {
        front_matter.set_list(key, split_list(value, separator))?;
    } else {
        front_matter.set(key, value)?;
    }
    Ok(Ok(()))
}

/// The items of a list read back, split with the `separator` it was joined with (FMT-06)
/// and trimmed. A separator made of punctuation only also matches without its spaces
/// (`, ` matches `,`); one with letters (` and `) must match as written, so that names
/// holding those letters stay whole.
fn split_list(value: &str, separator: &str) -> Vec<String> {
    let trimmed = separator.trim();
    let pattern = if trimmed.is_empty() || trimmed.chars().any(char::is_alphabetic) {
        separator
    } else {
        trimmed
    };
    value
        .split(pattern)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The parts fields are read from (main document, headers, footers), with the generated
/// body of the main document, which is never searched.
struct Document<'a> {
    package: &'a Package,
    /// Name and text of each part; the main document comes first.
    parts: Vec<(String, String)>,
    body: Range<usize>,
}

impl<'a> Document<'a> {
    fn load(package: &'a Package, body: Range<usize>) -> Result<Self, Error> {
        let mut parts = Vec::new();
        for name in text_parts(package)? {
            let xml = props::text_part(package, &name)?;
            parts.push((name, xml));
        }
        Ok(Self {
            package,
            parts,
            body,
        })
    }

    /// What the document shows for the field, at each place that holds it.
    fn read(&self, record: &FieldRecord) -> Result<Vec<Reading>, Error> {
        let not_found = || vec![Err(message::wrd_11_not_found(&record.key, &record.target))];
        let mut readings = Vec::new();
        match &record.target {
            Target::Text { .. } => {
                for place in &record.occurrences {
                    readings.push(self.read_text(record, place)?);
                }
            }
            Target::Property(name) => {
                readings.push(Ok(props::property(self.package, name)?.unwrap_or_default()));
            }
            Target::ContentControl(name) => {
                for (_, xml) in &self.parts {
                    readings.extend(control_texts(xml, name)?.into_iter().map(Ok));
                }
                if readings.is_empty() {
                    readings = not_found();
                }
            }
            Target::Choice(label) => {
                for (_, xml) in &self.parts {
                    let root = parse(xml)?;
                    let paragraphs = paragraphs(&root, xml);
                    readings.extend(
                        checkbox::groups(&paragraphs, xml)
                            .into_iter()
                            .filter(|group| same_text(&group.label, label))
                            .map(|group| {
                                let checked: Vec<String> = group
                                    .options
                                    .into_iter()
                                    .filter(|o| o.checked)
                                    .map(|o| o.label)
                                    .collect();
                                Ok(checked.join("\n"))
                            }),
                    );
                }
                if readings.is_empty() {
                    readings = not_found();
                }
            }
        }
        Ok(readings)
    }

    /// Reads one `text:` occurrence: the paragraph at its recorded position among those
    /// with its surroundings. When the part has more or fewer of them, the only one is
    /// read, else one that still shows the recorded text means no change.
    fn read_text(&self, record: &FieldRecord, place: &TextOccurrence) -> Result<Reading, Error> {
        let not_found = message::wrd_11_text_not_found(&record.key, &record.target);
        let Some(index) = self.parts.iter().position(|(name, _)| *name == place.part) else {
            return Ok(Err(not_found));
        };
        let xml = &self.parts[index].1;
        let root = parse(xml)?;
        let paragraphs = paragraphs(&root, xml);
        let body = (index == 0).then_some(&self.body);
        let values: Vec<String> = fitting(&root, xml, &paragraphs, body, place)
            .into_iter()
            .map(|(_, value)| value)
            .collect();
        let at_index = place.index.checked_sub(1).and_then(|i| values.get(i));
        Ok(
            match (values.len() == place.count, at_index, values.as_slice()) {
                (true, Some(value), _) => Ok(value.clone()),
                (_, _, [one]) => Ok(one.clone()),
                (_, _, []) => Err(not_found),
                _ if values.iter().any(|v| *v == record.text.trim()) => Ok(record.text.clone()),
                _ => Err(message::wrd_11_ambiguous(&record.key, &record.target)),
            },
        )
    }
}

/// The text of every content control tagged or titled `name` in a part. A control that
/// shows its placeholder is empty; paragraphs are joined with line breaks.
fn control_texts(xml: &str, name: &str) -> Result<Vec<String>, Error> {
    let root = parse(xml)?;
    let controls = root.descendants().into_iter().filter(|sdt| {
        sdt.name == "w:sdt" && !is_checkbox(sdt) && control_name(sdt, xml).as_deref() == Some(name)
    });
    Ok(controls
        .map(|sdt| {
            let placeholder = sdt
                .child("w:sdtPr")
                .is_some_and(|pr| pr.child("w:showingPlcHdr").is_some());
            match sdt.child("w:sdtContent") {
                Some(content) if !placeholder => {
                    let lines: Vec<String> = paragraphs(content, xml)
                        .into_iter()
                        .map(|p| p.text)
                        .collect();
                    if lines.is_empty() {
                        content.plain_text(xml)
                    } else {
                        lines.join("\n")
                    }
                }
                _ => String::new(),
            }
        })
        .collect())
}

/// The paragraphs of a part with the surroundings of `place`, in order, with the value
/// each one holds, trimmed. The generated `body` and the table of contents, which change
/// on every conversion, are never searched.
fn fitting(
    root: &Element,
    xml: &str,
    paragraphs: &[Paragraph],
    body: Option<&Range<usize>>,
    place: &TextOccurrence,
) -> Vec<(usize, String)> {
    let toc = toc::locate(root, xml).map(|(_, first, last)| first.span.start..last.span.end);
    let skipped = |at: usize| {
        body.is_some_and(|b| b.contains(&at)) || toc.as_ref().is_some_and(|t| t.contains(&at))
    };
    (0..paragraphs.len())
        .filter(|&i| !skipped(paragraphs[i].element.span.start))
        .filter_map(|i| {
            let text = &paragraphs[i].text;
            let value = if place.before.is_empty() && place.after.is_empty() {
                (label_of(root, xml, paragraphs, i, place.above) == place.label)
                    .then_some(text.as_str())
            } else {
                text.strip_prefix(&place.before)
                    .and_then(|rest| rest.strip_suffix(&place.after))
            }?;
            Some((i, value.trim().to_owned()))
        })
        .collect()
}

/// The label `inspect` gives the paragraph at `index` (SPEC §10): from the cell above
/// when `above`, else from the nearest non-empty cell on its left.
fn label_of(
    root: &Element,
    xml: &str,
    paragraphs: &[Paragraph],
    index: usize,
    above: bool,
) -> String {
    if above {
        cell_above(root, xml, paragraphs[index].element.span.start)
            .map(|(label, ..)| label)
            .unwrap_or_default()
    } else {
        label(paragraphs, index, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::split_list;

    #[test]
    fn fmt_06_lists_split_with_their_separator() {
        let and = split_list("Alexandre Martin and Paul Durand", " and ");
        assert_eq!(and, ["Alexandre Martin", "Paul Durand"]);
        let comma = split_list("Jean Dupont,Marie Martin ,  Paul Durand", ", ");
        assert_eq!(comma, ["Jean Dupont", "Marie Martin", "Paul Durand"]);
        let slash = split_list("Jean Dupont / Marie Martin", " / ");
        assert_eq!(slash, ["Jean Dupont", "Marie Martin"]);
    }
}
