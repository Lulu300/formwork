//! Field values edited in Word (SPEC §8, WRD-11). MD → DOCX records each filled field in
//! the embedded metadata; DOCX → MD reads the field again from the document and puts a
//! value that differs from the recorded one into the front matter.
//!
//! The same readers run on the generated document, to record what it shows, and on the
//! document back from Word: an unedited document always reads as recorded. A document
//! without the record (plain mode, WRD-09) is read through the places of the profile.

mod document;
mod list;
#[cfg(test)]
mod tests;

use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;

use formwork_core::front_matter::{
    ResolvedField, Value, date_lang, field_date_format, holds_several, is_date_format, read_date,
    resolve_fields,
};
use formwork_core::message::Text;
use formwork_core::metadata::{FieldRecord, ProfileRef, TextOccurrence};
use formwork_core::profile::{Field, Target};
use formwork_core::version::{highest_in_history, is_higher, shown_version};
use formwork_core::{EmbeddedMetadata, Error, FrontMatter, Output, Profile, Warning, message};

use self::document::{Document, Part, control_text, controls, fitting, label_of};
use self::list::{known_values, lenient, split_known, split_list};
use super::convert::typeset_fields;
use super::xml::{ControlKind, collapse, paragraphs, parse};
use super::{checkbox, props, toc, version_table};
use crate::package::{Package, REL_STYLES};
use crate::typography::Typographer;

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
    // Each part is read and parsed once, however many fields it holds.
    let mut parts: HashMap<String, Part> = HashMap::new();
    for placed in placed {
        if !parts.contains_key(&placed.part) {
            let xml = props::text_part(package, &placed.part)?;
            parts.insert(placed.part.clone(), Part::new(placed.part.clone(), xml));
        }
        let part = &parts[&placed.part];
        let xml = part.xml.as_str();
        let root = part.root()?;
        let paragraphs = paragraphs(root, xml);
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
            place.label = label_of(root, xml, &paragraphs, placed.paragraph, placed.above);
            place.above = placed.above;
        } else {
            place.before = before.to_owned();
            place.after = after.to_owned();
        }
        // Filling left no generated body yet, so only the TOC is set aside.
        let fitting = fitting(root, xml, &paragraphs, None, &place);
        let index = fitting.iter().position(|(i, _)| *i == placed.paragraph);
        out.push(Occurrence {
            key,
            shown: paragraph.text_with_breaks(placed.value).trim().to_owned(),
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
/// main document, and `separator` joined list values (FMT-06). The values of a `multiple`
/// field are joined as its `join` says, one per line in a `choice:` group, and come back
/// as a list (TPL-41). A `text:` occurrence that cannot be read again is left out, with a
/// WRD-11 warning.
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
        let source = config.source_or(&field.key);
        let list = source == "author"
            || front_matter
                .custom
                .iter()
                .any(|(key, value)| key == source && matches!(value, Value::List(_)));
        let mine: Vec<&Occurrence> = occurrences.iter().filter(|o| o.key == field.key).collect();
        let placed: Vec<&Occurrence> = mine.iter().copied().filter(|o| o.place.is_some()).collect();
        let mut record = FieldRecord {
            text: placed.first().map(|o| o.shown.clone()).unwrap_or_default(),
            occurrences: placed.iter().filter_map(|o| o.place.clone()).collect(),
            ..blank_record(
                profile,
                front_matter,
                field,
                config,
                list.then_some(separator),
            )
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

/// Reads what a document edited in Word changes in `front_matter` (SPEC §8, WRD-11): the
/// recorded fields, then the version table, then the version they give together. A field value that differs from the recorded
/// text goes to the field's key, with a warning; the first field that differs wins for a
/// key. `body` is the body read from the main document. `profile` joins lists in the
/// warnings and, for a document written before 4.0.4, which has no record of its version
/// table, gives the table to look for.
pub(crate) fn read_back(
    package: &Package,
    metadata: &EmbeddedMetadata,
    body: Range<usize>,
    front_matter: &mut FrontMatter,
    profile: &Profile,
) -> Result<Vec<Warning>, Error> {
    let document = Document::load(package, body)?;
    let had_version = front_matter.version.is_some();
    let main = &document.parts[0].xml;
    let variant = metadata.profile.as_ref().and_then(|p| p.lang.as_deref());
    let lang = date_lang(front_matter.lang.as_deref(), variant.unwrap_or("")).map(str::to_owned);
    let assumed = match (&metadata.history_table, &profile.version_table) {
        (None, Some(table)) => {
            let body = &document.body;
            version_table::record(
                main,
                body,
                profile,
                table,
                front_matter,
                lang.as_deref(),
                version_table::RecordedRows::Assumed,
            )?
        }
        _ => None,
    };
    let history_table = metadata.history_table.as_ref().or(assumed.as_ref());
    let context = Context {
        metadata,
        profile,
        lang,
        typographer: OnceCell::new(),
    };
    let mut warnings = Vec::new();
    // The front matter as the document was written, to compare what each place gives.
    let original = front_matter.clone();
    // The key of each field that was read back, with the value it was given.
    let mut changed: HashMap<&str, Option<String>> = HashMap::new();
    for record in &metadata.fields {
        let readings = document.read(record)?;
        let differing: Vec<&String> = readings
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .filter(|text| text.trim() != record.text.trim())
            .collect();
        if let Some(kept) = changed.get(record.source.as_str()) {
            // The key was read from another field: a different edit here is a conflict.
            let other = differing.iter().find_map(|text| {
                let value = applied(&original, record, text, &context);
                value.filter(|value| value != kept)
            });
            if let Some(other) = other {
                warnings.push(conflict(record, kept.as_deref(), other.as_deref()));
            }
            continue;
        }
        let Some(&text) = differing.first() else {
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
        let note = match set(front_matter, record, &value, &context)? {
            Ok(note) => note,
            Err(reason) => {
                warnings.push(Warning::new(reason));
                continue;
            }
        };
        let new = front_matter.text(&record.source, profile);
        if new == old {
            continue;
        }
        // Without a value of its own, the field showed its recorded text, e.g. a default.
        let shown = Some(record.text.trim().to_owned()).filter(|text| !text.is_empty());
        warnings.push(changed_value(record, old.or(shown), new.as_deref()));
        warnings.extend(note.map(Warning::new));
        // Another place of this field that was edited differently is a conflict too.
        let other = differing[1..].iter().find_map(|text| {
            let value = applied(&original, record, text, &context);
            value.filter(|value| *value != new)
        });
        if let Some(other) = other {
            warnings.push(conflict(record, new.as_deref(), other.as_deref()));
        }
        changed.insert(&record.source, new);
    }
    // A table of contents deleted in Word does not come back with `toc: true`.
    let main_part = &document.parts[0];
    if front_matter.toc == Some(true) && toc::find(main_part.root()?, &main_part.xml).is_none() {
        front_matter.remove("toc");
        warnings.push(Warning::new(message::wrd_11_toc_removed()));
    }
    if let Some(table) = history_table {
        warnings.extend(version_table::read_back(
            main,
            &document.body,
            table,
            front_matter,
        )?);
    }
    warnings.extend(settle_version(front_matter, had_version));
    Ok(warnings)
}

/// Gives `version` the higher of itself, as read back from the cover, and the highest
/// `history` version (FMT-10), with a warning that names both when they differ. A
/// version higher than the history only warns: no entry is made up for it. A document
/// without `version` gets none when the history gives it.
fn settle_version(front_matter: &mut FrontMatter, had_version: bool) -> Option<Warning> {
    let (shown, differs) = shown_version(front_matter);
    let highest = highest_in_history(&front_matter.history).map(str::to_owned);
    if !had_version && shown == highest {
        front_matter.version = None;
    }
    let (version, highest) = differs?;
    if is_higher(&version, &highest) {
        return Some(Warning::new(message::wrd_11_version_ahead(
            format!("{version:?}"),
            format!("{highest:?}"),
        )));
    }
    if had_version {
        front_matter.version = Some(highest.clone());
    }
    Some(Warning::new(message::wrd_11_version_follows(
        format!("{version:?}"),
        format!("{highest:?}"),
    )))
}

/// The title of a document without a field record (plain mode, WRD-09): what the
/// profile's title field shows when it is a content control or a property, else the
/// `Title` document property. `None` when they are empty.
pub(crate) fn plain_title(
    package: &Package,
    profile: &Profile,
    body: Range<usize>,
) -> Result<Option<String>, Error> {
    let document = Document::load(package, body)?;
    let fields = profile
        .fields
        .iter()
        .filter(|(key, field)| !field.disabled && field.source_or(key) == "title");
    let targets = fields
        .filter_map(|(_, field)| field.target.clone())
        .filter(|target| matches!(target, Target::ContentControl(_) | Target::Property(_)))
        .chain([Target::Property("Title".to_owned())]);
    for target in targets {
        let record = FieldRecord {
            key: "title".to_owned(),
            source: "title".to_owned(),
            target,
            text: String::new(),
            format: None,
            separator: None,
            occurrences: Vec::new(),
        };
        let shown = document.read(&record)?.into_iter().flatten();
        if let Some(title) = shown.map(|t| collapse(&t)).find(|t| !t.is_empty()) {
            return Ok(Some(title));
        }
    }
    Ok(None)
}

/// Reads the fields and the version table of a document without a field record (plain
/// mode, SPEC §6.3, WRD-09) through the places of `profile`. Each `cc:`, `prop:` and
/// `choice:` field is read as [`read_back`] reads a recorded one, against what the field
/// shows without a value, so a value equal to its profile default, whatever form the
/// document [shows](shown_default) it in, is not written; the
/// version table is read when the profile has one. Title fields are left to
/// [`plain_title`]. A `text:` field cannot be found without its recorded surroundings:
/// one WRD-09 warning lists them. Dates are read in the proofing language of the
/// document, which conversion sets to the document language (TPL-14). A place the
/// document lacks gives nothing; a value left out or guessed warns with WRD-09.
pub(crate) fn plain_read_back(
    package: &Package,
    profile: &Profile,
    body: Range<usize>,
) -> Result<Output<FrontMatter>, Error> {
    let lang = proofing_lang(package)?;
    let blank = FrontMatter::default();
    let variant = lang.as_deref().unwrap_or("");
    let defaults = resolve_fields(profile, &blank, &[], true, variant)?.value;
    let mut typeset = defaults.clone();
    if let Some(typographer) = typographer(profile, variant, "") {
        typeset_fields(&typographer, profile, &blank, &mut typeset);
    }
    let document = Document::load(package, body.clone())?;
    let separator = profile.options.author_separator.as_deref().unwrap_or(", ");
    let mut fields = Vec::new();
    let mut unread = Vec::new();
    for (field, typeset) in defaults.iter().zip(typeset) {
        let config = &profile.fields[&field.key];
        let source = config.source_or(&field.key);
        if source == "title" {
            continue;
        }
        if let Target::Text { .. } = field.target {
            unread.push(field.key.as_str());
            continue;
        }
        let list = (source == "author").then_some(separator);
        let mut record = FieldRecord {
            // A `choice:` group reads its checked options one per line.
            text: match field.target {
                Target::Choice(_) => field.values.join("\n"),
                _ => field.text.clone(),
            },
            ..blank_record(profile, &blank, field, config, list)
        };
        if let Some(shown) = shown_default(&document, profile, &record, field, &typeset.text)? {
            record.text = shown;
        }
        fields.push(record);
    }
    let metadata = EmbeddedMetadata {
        profile: Some(ProfileRef {
            id: profile.id.clone(),
            hash: String::new(),
            lang,
        }),
        fields,
        ..EmbeddedMetadata::default()
    };
    let mut front_matter = FrontMatter::default();
    let read = read_back(package, &metadata, body, &mut front_matter, profile)?;
    let mut warnings: Vec<Warning> = read.into_iter().filter_map(in_plain_mode).collect();
    if !unread.is_empty() {
        warnings.push(Warning::new(message::wrd_09_text_fields(unread.join(", "))));
    }
    Ok(Output {
        value: front_matter,
        warnings,
    })
}

/// What a place of `record` shows, when that is the default of `field` in another form
/// (plain mode, WRD-09): `typeset`, as nothing says whether the document was made with
/// typography (TYP-04), or the boxes it checks (TPL-06), or the item it stands for in a
/// closed drop-down list, in another case or by an alias (TPL-22). Any other place holds
/// free text, where another case is an edit. In doubt there is none, so the value read is
/// written.
fn shown_default(
    document: &Document,
    profile: &Profile,
    record: &FieldRecord,
    field: &ResolvedField,
    typeset: &str,
) -> Result<Option<String>, Error> {
    if field.values.is_empty() {
        return Ok(None);
    }
    let key = &field.key;
    let options = &profile.fields[key].options;
    let readings: Vec<String> = document.read(record)?.into_iter().flatten().collect();
    if let Target::Choice(label) = &record.target {
        let checked = document.choices(key, label, |group| {
            let value_boxes = field.values.iter().filter_map(|value| {
                checkbox::position(group, profile.option_for(key, value), options)
            });
            value_boxes.collect()
        })?;
        let mut readings = readings.into_iter();
        return Ok(readings.find(|text| !text.is_empty() && checked.contains(text)));
    }
    let shows = |value: &str| readings.iter().any(|text| text.trim() == value.trim());
    if shows(&field.text) {
        return Ok(None);
    }
    if shows(typeset) {
        return Ok(Some(typeset.to_owned()));
    }
    let Target::ContentControl(name) = &record.target else {
        return Ok(None);
    };
    let default = profile.option_for(key, &field.text);
    for part in &document.parts {
        for sdt in controls(part, name)? {
            let ControlKind::DropDown(items) = ControlKind::of(sdt, &part.xml) else {
                continue;
            };
            let text = control_text(sdt, &part.xml);
            let item = item_named(&items, &text);
            if item.is_some() && item == item_named(&items, default) {
                return Ok(Some(text));
            }
        }
    }
    Ok(None)
}

/// The item of a drop-down list that `text` names: the one with this very text, else the
/// only one that differs by its case.
fn item_named<'i>(items: &'i [String], text: &str) -> Option<&'i String> {
    match checkbox::named(items.iter().map(String::as_str), text)[..] {
        [one] => items.get(one),
        _ => None,
    }
}

/// The record of `field` before what the document shows is known: its key, source and
/// target, the date or version format it shows its value with, and the separator its
/// values are joined with: a `multiple` field's `join` (one per line in a `choice:`
/// group, TPL-41), else `list`, the separator of a list value (FMT-06).
fn blank_record(
    profile: &Profile,
    front_matter: &FrontMatter,
    field: &ResolvedField,
    config: &Field,
    list: Option<&str>,
) -> FieldRecord {
    let source = config.source_or(&field.key);
    let format = field_date_format(profile, front_matter, config, source)
        .or(config.format.as_deref())
        .map(str::to_owned);
    FieldRecord {
        key: field.key.clone(),
        source: source.to_owned(),
        target: field.target.clone(),
        text: String::new(),
        format,
        separator: match (config.multiple, &field.target) {
            (true, Target::Choice(_)) => Some("\n".to_owned()),
            (true, _) => Some(config.separator().to_owned()),
            (false, _) => list.map(str::to_owned),
        },
        occurrences: Vec::new(),
    }
}

/// The proofing language of a document's styles, `Normal` first (TPL-14): conversion
/// writes the document `lang` there, else the variant's. `None` when it has none.
fn proofing_lang(package: &Package) -> Result<Option<String>, Error> {
    let Some((_, xml)) = props::related_part(package, REL_STYLES)? else {
        return Ok(None);
    };
    let root = parse(&xml)?;
    let styles = root.child("w:styles");
    Ok(styles.and_then(|styles| props::proofing_tags(styles, &xml).into_iter().next()))
}

/// A warning of [`read_back`] as plain mode gives it (WRD-09), or `None`. Reading a field
/// is what plain mode is for, so a value read (WRD-11 `set`, `changed`), a place the
/// document lacks and the rows the version table gives warn nothing. A value left out or
/// guessed warns with WRD-09, as no embedded value stands in for it. Other warnings stay.
fn in_plain_mode(warning: Warning) -> Option<Warning> {
    let text = &warning.text;
    let arg = |name: &str| text.arg(name).unwrap_or_default().to_owned();
    let plain = match text.key() {
        "WRD-11.set" | "WRD-11.changed" | "WRD-11.not-found" | "WRD-11.history-added" => {
            return None;
        }
        "WRD-11.bad-date" => message::wrd_09_bad_date(arg("field"), arg("value"), arg("format")),
        "WRD-11.no-option" => message::wrd_09_no_option(arg("field"), arg("target")),
        "WRD-11.several-options" => message::wrd_09_several_options(arg("field"), arg("target")),
        "WRD-11.several-values" => message::wrd_09_several_values(arg("field"), arg("key")),
        "WRD-11.conflict" => {
            message::wrd_09_conflict(arg("field"), arg("key"), arg("kept"), arg("other"))
        }
        "WRD-11.split" => {
            message::wrd_09_split(arg("field"), arg("key"), arg("text"), arg("count"))
        }
        "WRD-11.history-row" => message::wrd_09_history_row(arg("row")),
        "WRD-11.history-date" => {
            message::wrd_09_history_date(arg("row"), arg("value"), arg("format"))
        }
        _ => return Some(warning),
    };
    Some(Warning::new(plain))
}

/// What reading a value back needs besides its record.
struct Context<'a> {
    metadata: &'a EmbeddedMetadata,
    profile: &'a Profile,
    /// The language of its dates.
    lang: Option<String>,
    /// The typography the document was written with, made for the first list read.
    typographer: OnceCell<Option<Typographer>>,
}

impl Context<'_> {
    /// The pieces of a value of `record` as MD → DOCX writes them (TYP-04), when the
    /// profile has typography.
    fn shown<'t>(
        &self,
        record: &FieldRecord,
        pieces: impl IntoIterator<Item = &'t str>,
    ) -> Vec<String> {
        let typographer = self.typographer.get_or_init(|| {
            let variant = self
                .metadata
                .profile
                .as_ref()
                .and_then(|p| p.lang.as_deref());
            typographer(self.profile, variant.unwrap_or(""), &self.metadata.source)
        });
        // A value its format shaped, or a version, keeps its dates and numbers.
        let shaped = record.format.is_some() || record.source == "version";
        typographer
            .as_ref()
            .map_or_else(Vec::new, |made| made.texts(pieces, !shaped))
    }
}

/// The typography MD → DOCX applies to the fields of a document of the variant `lang` with
/// the body `source`; `None` when the profile has none.
fn typographer(profile: &Profile, lang: &str, source: &str) -> Option<Typographer> {
    let rules = profile.typography.rules(lang)?;
    Some(Typographer::new(rules, lang).value.keep_code_tags(source))
}

/// The value a differing reading gives: for a `choice:` target, its only checked option,
/// or every checked option, one per line, when its values are a list (TPL-41) and its key
/// [holds several](holds_several).
fn chosen(record: &FieldRecord, text: &str) -> Reading {
    let list = record.separator.as_deref() == Some("\n") && holds_several(&record.source);
    if list || !matches!(record.target, Target::Choice(_)) {
        return Ok(text.trim().to_owned());
    }
    match text.lines().collect::<Vec<_>>().as_slice() {
        [one] => Ok((*one).to_owned()),
        [] => Err(message::wrd_11_no_option(&record.key, &record.target)),
        _ => Err(message::wrd_11_several_options(&record.key, &record.target)),
    }
}

/// Puts a value read back into the front matter: empty removes the key; a list is split
/// with its separator (FMT-06, TPL-41); a date, or each date of a list, is read like any
/// date (FMT-07), in the field format or a form usual in `lang` (the document language,
/// else the variant's), and written ISO; anything else, a version included, is kept as
/// written. The inner error is a date that cannot be read, or extra values on a
/// single-value key (WRD-11): either leaves the front matter as it was. The note is the
/// doubt [`read_list`] has about a list.
fn set(
    front_matter: &mut FrontMatter,
    record: &FieldRecord,
    value: &str,
    context: &Context,
) -> Result<Result<Option<Text>, Text>, Error> {
    let key = &record.source;
    if value.is_empty() {
        front_matter.remove(key);
        return Ok(Ok(None));
    }
    let mut note = None;
    let lang = context.lang.as_deref();
    let separator = record.separator.as_deref();
    let date_format = record.format.as_deref().filter(|f| is_date_format(f));
    let items = if let Some(format) = date_format {
        let dates = match separator.filter(|_| holds_several(key)) {
            Some(separator) => read_dates(value, separator, format, lang),
            None => read_date(value, format, lang).map(|date| vec![date]),
        };
        let Some(dates) = dates else {
            return Ok(Err(message::wrd_11_bad_date(
                &record.key,
                format!("{value:?}"),
                format,
            )));
        };
        dates
    } else if let Some(separator) = separator
        && !holds_several(key)
    {
        // A scalar can already contain the recorded comma, e.g. "1.0, draft".
        // Only additional items count as a list edit, which a key holding one value
        // cannot take: it keeps its value. Keep lone punctuation verbatim.
        let parts = split_list(value, separator);
        if parts.len() <= 1
            || (separator == ", " && parts.len() <= split_list(&record.text, separator).len())
        {
            vec![value.to_owned()]
        } else {
            return Ok(Err(message::wrd_11_several_values(&record.key, key)));
        }
    } else if let Some(separator) = separator {
        let (items, doubt) = read_list(front_matter, record, value, separator, context);
        note = doubt;
        items
    } else {
        vec![value.to_owned()]
    };
    match (separator, items.as_slice()) {
        (None, [item]) => front_matter.set(key, item)?,
        _ => front_matter.set_list(key, items)?,
    }
    Ok(Ok(note))
}

/// The items of a list read back, and the WRD-11 note of a list that may have cut a value
/// holding its separator (TPL-41). The [known values](known_values) stay whole; the others
/// are split, and doubtful when there are more items than the front matter held, or when
/// two of them follow each other in a `multiple` field.
fn read_list(
    front_matter: &FrontMatter,
    record: &FieldRecord,
    value: &str,
    separator: &str,
    context: &Context,
) -> (Vec<String>, Option<Text>) {
    let key = &record.source;
    let several = (context.profile.fields.get(&record.key)).is_some_and(|field| field.multiple);
    let held = front_matter.items(key);
    // A value may hold the punctuation of its separator (`1,5` in a list joined with
    // `, `): then only the separator as written splits.
    let punctuation = separator.trim();
    let as_written = several || held.iter().any(|item| item.contains(punctuation));
    let pattern = if as_written {
        separator
    } else {
        lenient(separator)
    };
    let items = split_known(
        value,
        pattern,
        &known_values(context, record, separator, &held),
    );
    let more = items.len() > held.len().max(1) && items.iter().any(|item| !item.known);
    let side_by_side = several && items.windows(2).any(|two| !two[0].known && !two[1].known);
    // Only a separator made of punctuation can sit inside a value ("Paris, France").
    let doubtful = lenient(separator) != separator && (more || side_by_side);
    let note = doubtful
        .then(|| message::wrd_11_split(&record.key, key, format!("{value:?}"), items.len()));
    (items.into_iter().map(|item| item.text).collect(), note)
}

/// What `text`, read for `record`, makes the text of its key in `front_matter`: the value
/// the field would give if it were the one read back. `None` when it would not be read
/// back (a date that does not parse, extra values for one value) or the key ends up empty.
fn applied(
    front_matter: &FrontMatter,
    record: &FieldRecord,
    text: &str,
    context: &Context,
) -> Option<Option<String>> {
    let value = chosen(record, text).ok()?;
    let mut copy = front_matter.clone();
    set(&mut copy, record, &value, context).ok()?.ok()?;
    Some(copy.text(&record.source, context.profile))
}

/// The warning of a field whose value changed from `old` to `new`.
fn changed_value(record: &FieldRecord, old: Option<String>, new: Option<&str>) -> Warning {
    let (key, source) = (&record.key, &record.source);
    Warning::new(match (old, new) {
        (Some(old), Some(new)) => {
            message::wrd_11_changed(key, source, format!("{old:?}"), format!("{new:?}"))
        }
        (None, Some(new)) => message::wrd_11_set(key, source, format!("{new:?}")),
        (old, None) => {
            message::wrd_11_emptied(key, source, format!("{:?}", old.unwrap_or_default()))
        }
    })
}

/// The warning of a place whose edit differs from the one the field kept.
fn conflict(record: &FieldRecord, kept: Option<&str>, other: Option<&str>) -> Warning {
    let quoted = |value: Option<&str>| format!("{:?}", value.unwrap_or_default());
    Warning::new(message::wrd_11_conflict(
        &record.key,
        &record.source,
        quoted(kept),
        quoted(other),
    ))
}

/// The dates of a list read back, ISO. At least one date must be present and each date
/// must parse. A date holding the separator (`MMMM d, yyyy` joined with `, `) stays whole.
fn read_dates(
    value: &str,
    separator: &str,
    format: &str,
    lang: Option<&str>,
) -> Option<Vec<String>> {
    let pattern = lenient(separator);
    let mut dates = Vec::new();
    // The start of a date that the pattern cut in two.
    let mut pending: Option<String> = None;
    for part in value.split(pattern) {
        let text = match pending.take() {
            Some(start) => start + pattern + part,
            None if part.trim().is_empty() => continue,
            None => part.to_owned(),
        };
        match read_date(text.trim(), format, lang) {
            Some(date) => dates.push(date),
            None => pending = Some(text),
        }
    }
    (pending.is_none() && !dates.is_empty()).then_some(dates)
}
