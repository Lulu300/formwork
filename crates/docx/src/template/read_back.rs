//! Field values edited in Word (SPEC §8, WRD-11). MD → DOCX records each filled field in
//! the embedded metadata; DOCX → MD reads the field again from the document and puts a
//! value that differs from the recorded one into the front matter.
//!
//! The same readers run on the generated document, to record what it shows, and on the
//! document back from Word: an unedited document always reads as recorded. A document
//! without the record (plain mode, WRD-09) is read through the places of the profile.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;

use formwork_core::EmbeddedMetadata;
use formwork_core::front_matter::{
    ResolvedField, Value, date_lang, field_date_format, holds_several, is_date_format, read_date,
    resolve_fields, value_lines,
};
use formwork_core::message::{self, Text};
use formwork_core::metadata::{FieldRecord, ProfileRef, TextOccurrence};
use formwork_core::profile::{Field, Target};
use formwork_core::version::{highest_in_history, is_higher, shown_version};
use formwork_core::{Error, FrontMatter, Output, Profile, Warning};

use super::checkbox::same_text;
use super::convert::typeset_fields;
use super::fill::{holds_no_text, text_parts};
use super::inspect::{cell_above, label};
use super::xml::{
    ControlKind, Element, Paragraph, collapse, control_name, is_checkbox, paragraphs, parse,
    shows_placeholder,
};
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
    let exact = items.iter().find(|item| item.trim() == text.trim());
    exact.or_else(|| {
        let mut close = items.iter().filter(|item| same_text(item, text));
        close.next().filter(|_| close.next().is_none())
    })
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

/// The pattern that also splits a list typed by hand: a `separator` made of punctuation
/// only matches without its spaces (`, ` matches `,`); one with letters (` and `) must
/// match as written, so that names holding those letters stay whole.
fn lenient(separator: &str) -> &str {
    let trimmed = separator.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_alphabetic) {
        separator
    } else {
        trimmed
    }
}

/// The items of a list read back, split at `pattern` (FMT-06) and trimmed.
fn split_list(value: &str, pattern: &str) -> Vec<String> {
    value
        .split(pattern)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Where a known value of a list comes from.
#[derive(Clone, Copy, PartialEq)]
enum Origin {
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
fn known_values(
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
fn fold(text: &str) -> String {
    let lines: Vec<String> = text.trim().split('\n').map(collapse).collect();
    lines.join("\n").replace('’', "'").to_lowercase()
}

/// An item of a list read back.
#[derive(Clone, Debug, PartialEq)]
struct Item {
    /// The value, as the document shows it.
    text: String,
    /// It is one of the [known values](known_values).
    known: bool,
}

/// The most parts a `known` value can span once the list is split at `pattern`: runs
/// longer than that need no look, so the time to read a list follows its length.
fn most_parts(known: &HashMap<String, Origin>, pattern: &str) -> usize {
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
fn split_known(value: &str, pattern: &str, known: &HashMap<String, Origin>) -> Vec<Item> {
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

/// The parts fields are read from (main document, headers, footers), with the generated
/// body of the main document, which is never searched.
struct Document<'a> {
    package: &'a Package,
    /// The main document first, then the headers and footers.
    parts: Vec<Part>,
    body: Range<usize>,
}

/// The text of a part and its tree, parsed the first time a field needs it: all the
/// fields read from a part share one parse.
struct Part {
    name: String,
    xml: String,
    root: OnceCell<Element>,
}

impl Part {
    fn new(name: String, xml: String) -> Self {
        Self {
            name,
            xml,
            root: OnceCell::new(),
        }
    }

    fn root(&self) -> Result<&Element, Error> {
        if self.root.get().is_none() {
            let _ = self.root.set(parse(&self.xml)?);
        }
        Ok(self.root.get().expect("the tree was just set"))
    }
}

impl<'a> Document<'a> {
    fn load(package: &'a Package, body: Range<usize>) -> Result<Self, Error> {
        let mut parts = Vec::new();
        for name in text_parts(package)? {
            let xml = props::text_part(package, &name)?;
            parts.push(Part::new(name, xml));
        }
        Ok(Self {
            package,
            parts,
            body,
        })
    }

    /// What the document shows for the field, at each place that holds it, its line
    /// breaks as `\n` (TPL-41).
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
                for part in &self.parts {
                    let controls = controls(part, name)?.into_iter();
                    readings.extend(controls.map(|sdt| Ok(control_text(sdt, &part.xml))));
                }
                if readings.is_empty() {
                    readings = not_found();
                }
            }
            Target::Choice(label) => {
                let checked = self.choices(&record.key, label, |group| {
                    let boxes = group.options.iter().enumerate();
                    boxes.filter(|(_, o)| o.checked).map(|(at, _)| at).collect()
                })?;
                readings.extend(checked.into_iter().map(Ok));
                if readings.is_empty() {
                    readings = not_found();
                }
            }
        }
        Ok(readings
            .into_iter()
            .map(|reading| reading.map(|text| lf_breaks(&text)))
            .collect())
    }

    /// For each checkbox group of the field `key` next to `label`, the options at the
    /// positions `chosen` gives, one per line in the order of the group.
    fn choices(
        &self,
        key: &str,
        label: &str,
        chosen: impl Fn(&checkbox::Group) -> Vec<usize>,
    ) -> Result<Vec<String>, Error> {
        let mut texts = Vec::new();
        for part in &self.parts {
            let paragraphs = paragraphs(part.root()?, &part.xml);
            let groups = checkbox::groups(&paragraphs, &part.xml);
            for group in checkbox::find(groups, key, label) {
                let chosen = chosen(&group);
                let boxes = group.options.iter().enumerate();
                let labels = boxes.filter(|(at, _)| chosen.contains(at));
                let labels: Vec<&str> = labels.map(|(_, o)| o.label.as_str()).collect();
                texts.push(labels.join("\n"));
            }
        }
        Ok(texts)
    }

    /// Reads one `text:` occurrence: the paragraph at its recorded position among those
    /// with its surroundings. When the part has more or fewer of them, the only one is
    /// read, else one that still shows the recorded text means no change.
    fn read_text(&self, record: &FieldRecord, place: &TextOccurrence) -> Result<Reading, Error> {
        let not_found = message::wrd_11_text_not_found(&record.key, &record.target);
        let Some(index) = self.parts.iter().position(|part| part.name == place.part) else {
            return Ok(Err(not_found));
        };
        let xml = self.parts[index].xml.as_str();
        let root = self.parts[index].root()?;
        let paragraphs = paragraphs(root, xml);
        let body = (index == 0).then_some(&self.body);
        let values: Vec<String> = fitting(root, xml, &paragraphs, body, place)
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

/// Every content control tagged or titled `name` in a part, but those that filling leaves
/// as they are (TPL-24).
fn controls<'p>(part: &'p Part, name: &str) -> Result<Vec<&'p Element>, Error> {
    let xml = part.xml.as_str();
    let controls = part.root()?.descendants().into_iter().filter(|sdt| {
        sdt.name == "w:sdt"
            && !is_checkbox(sdt)
            && control_name(sdt, xml).as_deref() == Some(name)
            && !holds_no_text(sdt, xml)
    });
    Ok(controls.collect())
}

/// The text of a content control. One that shows its placeholder is empty; paragraphs are
/// joined with line breaks, and a `w:br` is one too (TPL-41).
fn control_text(sdt: &Element, xml: &str) -> String {
    match sdt.child("w:sdtContent") {
        Some(content) if !shows_placeholder(sdt) => {
            let lines: Vec<String> = paragraphs(content, xml)
                .into_iter()
                .map(|p| p.text_with_breaks(0..p.text.len()))
                .collect();
            if lines.is_empty() {
                content.text_with_breaks(xml)
            } else {
                lines.join("\n")
            }
        }
        _ => String::new(),
    }
}

/// `text` with each line ending Word saves (`\r\n` in a property, or a lone `\r`) as
/// `\n`, the line break Formwork writes, so that an untouched value reads as recorded.
fn lf_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The paragraphs of a part with the surroundings of `place`, in order, with the value
/// each one holds, trimmed, its line breaks as `\n` (TPL-41). The generated `body` and
/// the table of contents, which change on every conversion, are never searched.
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
                    .then_some(0..text.len())
            } else {
                let rest = text
                    .strip_prefix(&place.before)?
                    .strip_suffix(&place.after)?;
                Some(place.before.len()..place.before.len() + rest.len())
            }?;
            Some((i, paragraphs[i].text_with_breaks(value).trim().to_owned()))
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
    use formwork_core::Warning;
    use formwork_core::message;

    use super::{
        Item, Origin, fold, in_plain_mode, lenient, most_parts, read_dates, split_known, split_list,
    };

    #[test]
    fn wrd_09_plain_mode_warns_what_it_leaves_out_or_guesses() {
        let cases = [
            message::wrd_11_bad_date("date", "\"soon\"", "dd/MM/yyyy"),
            message::wrd_11_no_option("access", "choice:Access"),
            message::wrd_11_several_options("access", "choice:Access"),
            message::wrd_11_several_values("release", "version"),
            message::wrd_11_conflict("client", "client", "\"A\"", "\"B\""),
            message::wrd_11_split("tags", "tags", "\"Paris, France\"", 2),
            message::wrd_11_history_row(2),
            message::wrd_11_history_date(2, "\"soon\"", "MM/yyyy"),
        ];
        for text in cases {
            let plain = in_plain_mode(Warning::new(text.clone())).expect("a warning");
            assert_eq!(plain.id, "WRD-09", "{}", text.key());
            // The same arguments, so none is lost on the way.
            let names = [
                "field", "key", "target", "value", "format", "kept", "other", "text", "count",
                "row",
            ];
            for name in names {
                assert_eq!(plain.text.arg(name), text.arg(name), "{}", text.key());
            }
        }
        // A value read is what plain mode is for, so it warns nothing.
        let read = message::wrd_11_set("status", "status", "\"Final\"");
        assert_eq!(in_plain_mode(Warning::new(read)), None);
        let added = message::wrd_11_history_added("\"1.1\"");
        assert_eq!(in_plain_mode(Warning::new(added)), None);
    }

    #[test]
    fn fmt_06_lists_split_with_their_separator() {
        let split = |value, separator| split_list(value, lenient(separator));
        let and = split("Alexandre Martin and Paul Durand", " and ");
        assert_eq!(and, ["Alexandre Martin", "Paul Durand"]);
        let comma = split("Jean Dupont,Marie Martin ,  Paul Durand", ", ");
        assert_eq!(comma, ["Jean Dupont", "Marie Martin", "Paul Durand"]);
        let slash = split("Jean Dupont / Marie Martin", " / ");
        assert_eq!(slash, ["Jean Dupont", "Marie Martin"]);
    }

    #[test]
    fn tpl_41_a_date_holding_the_separator_stays_whole() {
        let dates = |value| read_dates(value, ", ", "MMMM d, yyyy", Some("en"));
        let two = dates("December 3, 2026, January 4, 2027");
        assert_eq!(two.unwrap(), ["2026-12-03", "2027-01-04"]);
        assert_eq!(dates("December 3, 2026, soon"), None);
    }

    /// The items of `value` split at `, `, those not in `held` or `offered` marked `?`.
    fn cut(value: &str, held: &[&str], offered: &[&str]) -> Vec<String> {
        let origins = [(offered, Origin::Offered), (held, Origin::Held)];
        let known = origins
            .into_iter()
            .flat_map(|(values, origin)| values.iter().map(move |v| (fold(v), origin)))
            .collect();
        let shown = |item: Item| item.text + if item.known { "" } else { "?" };
        let items = split_known(value, ", ", &known);
        items.into_iter().map(shown).collect()
    }

    #[test]
    fn tpl_41_the_longest_known_values_win_in_any_order() {
        // Every order of the options gives the same items.
        for options in [
            ["A", "B, C", "A, B, C"],
            ["A, B, C", "A", "B, C"],
            ["B, C", "A, B, C", "A"],
        ] {
            assert_eq!(cut("A, B, C, D", &[], &options), ["A, B, C", "D?"]);
            assert_eq!(cut("B, C, A", &[], &options), ["B, C", "A"]);
        }
        // Known values that overlap: the cut that leaves nothing unknown.
        assert_eq!(cut("A, B, C", &[], &["A, B", "A", "B, C"]), ["A", "B, C"]);
        // Two values the document held apart are not the option that joins them.
        assert_eq!(cut("A, B, C", &["A", "B"], &["A, B"]), ["A", "B", "C?"]);
        // Case and spaces do not count, and the text stays as typed.
        assert_eq!(cut("a,  b, C", &["A, B"], &[]), ["a,  b", "C?"]);
        assert_eq!(cut("A, , B, ", &["A, B"], &[]), ["A?", "B?"]);
    }

    #[test]
    fn tpl_41_only_runs_as_long_as_a_known_value_are_tried() {
        let long = "Paris, a long value of many letters, France";
        let known = [long, "Lyon"].map(|value| (fold(value), Origin::Offered));
        let known = known.into_iter().collect();
        assert_eq!(most_parts(&known, ", "), 3);
        // One per line: the letters and commas of a value do not count.
        assert_eq!(most_parts(&known, "\n"), 1);
        assert_eq!(most_parts(&[].into(), "\n"), 1);
    }

    #[test]
    fn tpl_41_lists_of_values_without_commas_split_as_before() {
        const WORDS: [&str; 7] = ["Lyon", "1,5", "a b", "", " Nice ", "Lyon", "É,"];
        const KNOWN: [&str; 4] = ["Lyon", "1,5", "Paris, France", "Nice, Lyon, Oslo"];
        for list in 0..7_usize.pow(4) {
            let values = [1, 7, 49, 343].map(|power| WORDS[list / power % 7]);
            let text = values.join(", ");
            let items = cut(&text, &KNOWN[..2], &KNOWN[2..]);
            let items: Vec<&str> = items.iter().map(|i| i.trim_end_matches('?')).collect();
            assert_eq!(items, split_list(&text, ", "), "{text:?}");
        }
    }
}
