//! Fills a template from resolved fields and the front matter: placeholders, content
//! controls, properties, choices, version table and language (SPEC §6.1, §10, TPL-01…TPL-14).

use std::ops::Range;
use std::time::SystemTime;

use formwork_core::front_matter::{ResolvedField, field_date_format, read_date, word_to_ldml};
use formwork_core::message::{self, Text};
use formwork_core::profile::Target;
use formwork_core::{Error, FrontMatter, Output, Profile, Warning};

use super::binding::Stores;
use super::checkbox::{holds_boxes, same_text};
use super::inspect::label_above;
use super::read_back::{self, Occurrence, Placed};
use super::xml::{
    ControlKind, Edit, Element, control_name, is_checkbox, is_container, loosen_row_height,
    paragraphs, parse, set_attr, show_in_control, splice, text_element, text_lines,
};
use super::{checkbox, props, version_table};
use crate::package::{Package, REL_BASE};

/// What filling a template needs.
pub(crate) struct Context<'a> {
    pub profile: &'a Profile,
    /// The front matter, with explicit values applied.
    pub front_matter: &'a FrontMatter,
    /// Authors joined with the profile separator (FMT-06).
    pub authors: &'a str,
    pub fields: &'a [ResolvedField],
    /// The language of month and day names ([`front_matter::date_lang`]).
    pub date_lang: Option<&'a str>,
    /// The variant language, the proofing language of a document without `lang` when
    /// no language was asked for (TPL-14).
    pub lang: &'a str,
    /// The language asked for the conversion (`--lang`, MCP `lang`), the proofing
    /// language of a document without `lang` (TPL-14).
    pub explicit_lang: Option<&'a str>,
    /// The time written into the core properties (TPL-12).
    pub now: SystemTime,
}

/// The main document, then its headers and footers, in relationship order (TPL-04).
/// `text:` occurrences are counted in this order.
pub(crate) fn text_parts(package: &Package) -> Result<Vec<String>, Error> {
    let main = package.main_document()?;
    let header = format!("{REL_BASE}/header");
    let footer = format!("{REL_BASE}/footer");
    let mut parts = vec![main.clone()];
    parts.extend(
        package
            .relationships(&main)?
            .into_iter()
            .filter(|r| !r.external && (r.rel_type == header || r.rel_type == footer))
            .map(|r| r.target),
    );
    Ok(parts)
}

/// Fills the template held by `package`. Returns the `text:` occurrences it filled, for
/// the field record (WRD-11).
///
/// An optional field without a value clears its `cc:` or `text:` placeholder (a `text:`
/// label stays) and leaves `prop:` and `choice:` targets as they are, silently. A required
/// field without a value (`allow_missing`) keeps its template text, with a warning.
pub(crate) fn fill(package: &mut Package, cx: &Context) -> Result<Output<Vec<Occurrence>>, Error> {
    let mut warnings = Vec::new();
    let parts = text_parts(package)?;
    let main = &parts[0];
    // The version table goes first, so its sample rows never count as `text:` occurrences.
    if let Some(table) = &cx.profile.version_table {
        let style = package.find_style_id("Placeholder Text")?;
        edit_part(package, main, |xml| {
            version_table::fill(
                xml,
                cx.profile,
                table,
                cx.front_matter,
                cx.date_lang,
                style.as_deref(),
                &mut warnings,
            )
        })?;
    }
    props::reset_core(package, cx.front_matter, cx.authors, cx.date_lang, cx.now)?;
    // After the reset, so that each linked property has its node (TPL-40).
    warnings.extend(super::link::bind(package, cx.profile)?);
    // `text:` fields go first: occurrences are counted on the template text (TPL-02).
    // An empty field is cleared when optional; a required one keeps its template text.
    let kept = |f: &ResolvedField| {
        f.text.is_empty() && cx.profile.fields.get(&f.key).is_some_and(|f| f.required)
    };
    // A content control checks its values itself: a drop-down list warns TPL-25 instead.
    for field in cx
        .fields
        .iter()
        .filter(|f| matches!(f.target, Target::Text { .. } | Target::Property(_)) && !kept(f))
    {
        warnings.extend(outside_options(cx.profile, &field.key, &field.values));
    }
    let (text, others): (Vec<&ResolvedField>, Vec<&ResolvedField>) = cx
        .fields
        .iter()
        .partition(|f| matches!(f.target, Target::Text { .. }));
    let (found, placed) = fill_text(package, &parts, &text, |f| !kept(f))?;
    // Recorded now: filling content controls next may change their paragraphs.
    let occurrences = read_back::occurrences(package, &text, placed)?;
    let mut missing: Vec<&ResolvedField> = text
        .iter()
        .zip(found)
        .filter(|(f, found)| !found && !f.text.is_empty())
        .map(|(f, _)| *f)
        .collect();
    let clears = |f: &ResolvedField| !kept(f) && matches!(f.target, Target::ContentControl(_));
    let others: Vec<&ResolvedField> = others
        .into_iter()
        .filter(|f| !f.text.is_empty() || clears(f))
        .collect();
    missing.extend(fill_others(package, cx, &parts, &others, &mut warnings)?);
    for field in missing {
        warnings.push(Warning::new(not_found(field)));
    }
    for field in cx.fields.iter().filter(|f| kept(f)) {
        warnings.push(Warning::new(required_empty(field)));
    }
    props::set_language(
        package,
        cx.profile,
        cx.front_matter.lang.as_deref().or(cx.explicit_lang),
        cx.lang,
        &mut warnings,
    )?;
    Ok(Output {
        value: occurrences,
        warnings,
    })
}

/// Fills `fields`, none of them a `text:` one, into the text parts `parts`, the document
/// properties and the data stores. The fields edit the parts together (TPL-17 rows
/// included), each part read and written once. Returns the fields whose target is missing.
fn fill_others<'f>(
    package: &mut Package,
    cx: &Context,
    parts: &[String],
    fields: &[&'f ResolvedField],
    warnings: &mut Vec<Warning>,
) -> Result<Vec<&'f ResolvedField>, Error> {
    let mut missing = Vec::new();
    if fields.is_empty() {
        return Ok(missing);
    }
    let mut filling = Filling {
        cx,
        batch: Batch::load(package, parts)?,
        stores: None,
        placeholder_style: None,
    };
    for &field in fields {
        let found = match &field.target {
            // Filled by `fill_text`.
            Target::Text { .. } => continue,
            Target::ContentControl(name) => filling.control(package, field, name, warnings)?,
            Target::Property(name) => filling.property(package, field, name)?,
            Target::Choice(label) => filling.choice(field, label, warnings)?,
        };
        if !found && !field.text.is_empty() {
            missing.push(field);
        }
    }
    filling.batch.save(package);
    if let Some(stores) = filling.stores {
        stores.save(package);
    }
    Ok(missing)
}

/// What [`fill_others`] keeps from one field to the next. Each method fills one kind of
/// target and returns whether it found it.
struct Filling<'a> {
    cx: &'a Context<'a>,
    batch: Batch,
    /// Loaded at the first control, written back before a property changes the core
    /// properties they hold, and at the end.
    stores: Option<Stores>,
    /// The id of the placeholder style, looked up at the first control.
    placeholder_style: Option<Option<String>>,
}

impl Filling<'_> {
    /// Fills the content controls named `name` and the store nodes they are bound to.
    fn control(
        &mut self,
        package: &Package,
        field: &ResolvedField,
        name: &str,
        warnings: &mut Vec<Warning>,
    ) -> Result<bool, Error> {
        let cx = self.cx;
        let style = match &self.placeholder_style {
            Some(style) => style.clone(),
            None => self
                .placeholder_style
                .insert(package.find_style_id("Placeholder Text")?)
                .clone(),
        };
        let date_format = cx.profile.fields.get(&field.key).and_then(|config| {
            let source = config.source_or(&field.key);
            field_date_format(cx.profile, cx.front_matter, config, source)
        });
        let config = cx.profile.fields.get(&field.key);
        let multiple = config.is_some_and(|f| f.holds_several(&field.key));
        // A label of another language names the option at its position (TPL-22).
        let option = |value| cx.profile.option_for(&field.key, value);
        let control = ControlValue {
            key: &field.key,
            name,
            value: if multiple {
                &field.text
            } else {
                option(&field.text)
            },
            values: field.values.iter().map(|v| option(v)).collect(),
            multiple,
            profile: cx.profile,
            date_format,
            date_lang: cx.date_lang,
            lang: cx.lang,
        };
        let filled = self
            .batch
            .add(|root, xml| Ok(fill_control(root, xml, &control, style.as_deref())))?;
        let stores = match &mut self.stores {
            Some(stores) => stores,
            None => self.stores.insert(Stores::load(package)?),
        };
        let mut held = false;
        for added in &filled {
            held |= added.value.held;
            for effect in &added.value.effects {
                match effect {
                    Effect::Warn(warning) => warn_once(warnings, warning.clone()),
                    Effect::Bind { node, span, value } => {
                        let written = node
                            .as_ref()
                            .is_some_and(|(store, xpath)| stores.set(store, xpath, value));
                        if !written {
                            warnings.push(Warning::new(message::tpl_19_binding_dropped(name)));
                            self.batch.push(added.part, (span.clone(), String::new()));
                        }
                    }
                }
            }
        }
        Ok(filled.iter().any(|added| added.edited) || held)
    }

    /// Sets the document property `name` and refreshes the Word fields showing it.
    fn property(
        &mut self,
        package: &mut Package,
        field: &ResolvedField,
        name: &str,
    ) -> Result<bool, Error> {
        if let Some(stores) = self.stores.take() {
            stores.save(package);
        }
        props::set_property(package, name, &field.text)?;
        self.batch
            .add(|_, xml| Ok((props::refresh_fields(xml, name, &field.text)?, ())))?;
        Ok(true)
    }

    /// Ticks the boxes of the group `label` that match the values (TPL-06, TPL-41).
    fn choice(
        &mut self,
        field: &ResolvedField,
        label: &str,
        warnings: &mut Vec<Warning>,
    ) -> Result<bool, Error> {
        let cx = self.cx;
        let options = cx
            .profile
            .fields
            .get(&field.key)
            .map_or(&[][..], |f| f.options.as_slice());
        // A label of another language names the option at its position (TPL-22).
        let values: Vec<&str> = field
            .values
            .iter()
            .map(|value| cx.profile.option_for(&field.key, value))
            .collect();
        let group = (field.key.as_str(), label);
        let filled = self
            .batch
            .add(|root, xml| Ok(fill_choice(root, xml, group, &values, options)))?;
        let mut unknown: Vec<usize> = Vec::new();
        for i in filled.iter().flat_map(|added| &added.value) {
            if !unknown.contains(i) {
                unknown.push(*i);
            }
        }
        if unknown.len() == field.values.len() && !unknown.is_empty() {
            // No box matches: the boxes stay as they are.
            warnings.push(Warning::new(message::tpl_06_not_an_option(
                format!("{:?}", field.text),
                &field.target,
            )));
        } else {
            for &i in &unknown {
                warnings.push(Warning::new(message::tpl_41_no_box(
                    format!("{:?}", field.values[i]),
                    &field.target,
                )));
            }
        }
        Ok(filled.iter().any(|added| added.edited) || !unknown.is_empty())
    }
}

/// TPL-41 for each of `values` of the field `key` that is none of its `options` and no
/// alias of one (TPL-22): a place other than a `choice:` group or a drop-down list
/// writes it anyway. A field without options takes any value.
fn outside_options(profile: &Profile, key: &str, values: &[impl AsRef<str>]) -> Vec<Warning> {
    let Some(options) = profile.fields.get(key).map(|f| &f.options) else {
        return Vec::new();
    };
    values
        .iter()
        .map(AsRef::as_ref)
        .filter(|value| {
            let option = profile.option_for(key, value);
            !options.is_empty() && !options.iter().any(|o| same_text(o, option))
        })
        .map(|value| Warning::new(message::tpl_41_not_an_option(format!("{value:?}"), key)))
        .collect()
}

/// The warning for a field whose target is missing: TPL-06 for a check box choice, else TPL-01.
fn not_found(field: &ResolvedField) -> Text {
    match field.target {
        Target::Choice(_) => message::tpl_06_not_found(&field.target, &field.key),
        _ => message::tpl_01_not_found(&field.target, &field.key),
    }
}

/// The warning for a required field left empty: TPL-06 for a check box choice, else TPL-01.
fn required_empty(field: &ResolvedField) -> Text {
    match field.target {
        Target::Choice(_) => message::tpl_06_required_empty(&field.key, &field.target),
        _ => message::tpl_01_required_empty(&field.key, &field.target),
    }
}

/// Replaces a part with the result of `edit`, when it gives one.
fn edit_part(
    package: &mut Package,
    name: &str,
    edit: impl FnOnce(&str) -> Result<Option<String>, Error>,
) -> Result<(), Error> {
    let xml = props::text_part(package, name)?;
    if let Some(new) = edit(&xml)? {
        package.set_part(name, new.into_bytes());
    }
    Ok(())
}

/// Applies the edits `edit` finds in each part, given its name and text, and loosens the
/// height of the table rows they touch (TPL-17). Returns whether any part had edits.
fn each_part(
    package: &mut Package,
    parts: &[String],
    mut edit: impl FnMut(&str, &str) -> Result<Vec<Edit>, Error>,
) -> Result<bool, Error> {
    let mut found = false;
    for part in parts {
        let xml = props::text_part(package, part)?;
        let mut edits = edit(part, &xml)?;
        if !edits.is_empty() {
            found = true;
            edits.extend(loosened_rows(&parse(&xml)?, &xml, &edits));
            package.set_part(part, splice(&xml, edits).into_bytes());
        }
    }
    Ok(found)
}

/// Edits that turn the `exact` height of each table row holding one of `edits` into
/// `atLeast`, so a longer value stays readable (TPL-17). `root` is the tree of `xml`.
fn loosened_rows(root: &Element, xml: &str, edits: &[Edit]) -> Vec<Edit> {
    let inside = |at: usize| edits.iter().any(|(range, _)| range.contains(&at));
    root.descendants()
        .into_iter()
        .filter(|row| row.name == "w:tr" && edits.iter().any(|(r, _)| row.span.contains(&r.start)))
        .filter_map(|row| loosen_row_height(row, xml))
        .filter(|(range, _)| !inside(range.start))
        .collect()
}

/// The text parts as fields fill them one after the other, each part read and parsed once
/// and written once with the edits of every field. The edits a field finds are kept with
/// those of the fields before when they touch other paragraphs and table rows: a field
/// sees only its own paragraphs or rows, so it finds the same edits in the part as it
/// would after the others. When they touch the same ones, the edits so far are made first
/// and the field looks again.
struct Batch {
    parts: Vec<BatchPart>,
}

/// One text part of a [`Batch`].
struct BatchPart {
    name: String,
    xml: String,
    root: Element,
    /// The edits not made yet, each with the paragraph or table row it touches.
    edits: Vec<(Edit, Range<usize>)>,
    /// Whether `xml` was edited already.
    changed: bool,
}

/// What a field found in one part of a [`Batch`].
struct Added<T> {
    /// Index of the part.
    part: usize,
    /// Whether the field had edits there.
    edited: bool,
    /// What else the field found there.
    value: T,
}

impl Batch {
    /// Reads and parses the text parts `names` of `package`.
    fn load(package: &Package, names: &[String]) -> Result<Self, Error> {
        let mut parts = Vec::new();
        for name in names {
            let xml = props::text_part(package, name)?;
            parts.push(BatchPart {
                name: name.clone(),
                root: parse(&xml)?,
                xml,
                edits: Vec::new(),
                changed: false,
            });
        }
        Ok(Self { parts })
    }

    /// Adds the edits `find` gives for one field in each part, given the tree and text of
    /// the part, with what else it found there.
    fn add<T>(
        &mut self,
        mut find: impl FnMut(&Element, &str) -> Result<(Vec<Edit>, T), Error>,
    ) -> Result<Vec<Added<T>>, Error> {
        let mut added = Vec::new();
        for (index, part) in self.parts.iter_mut().enumerate() {
            let (mut edits, mut value) = find(&part.root, &part.xml)?;
            let zones: Vec<Range<usize>> = edits.iter().map(|(r, _)| part.zone(r)).collect();
            let touched = zones
                .iter()
                .any(|zone| part.edits.iter().any(|(_, kept)| overlap(zone, kept)));
            if touched {
                part.apply();
                part.root = parse(&part.xml)?;
                (edits, value) = find(&part.root, &part.xml)?;
            }
            added.push(Added {
                part: index,
                edited: !edits.is_empty(),
                value,
            });
            for edit in edits {
                part.keep(edit);
            }
        }
        Ok(added)
    }

    /// Adds one more edit to part `index`, next to edits of the same field.
    fn push(&mut self, index: usize, edit: Edit) {
        self.parts[index].keep(edit);
    }

    /// Writes the edited parts into `package`.
    fn save(self, package: &mut Package) {
        for mut part in self.parts {
            part.apply();
            if part.changed {
                package.set_part(&part.name, part.xml.into_bytes());
            }
        }
    }
}

impl BatchPart {
    /// Keeps `edit` for later, with the paragraph or table row it touches.
    fn keep(&mut self, edit: Edit) {
        let zone = self.zone(&edit.0);
        self.edits.push((edit, zone));
    }

    /// The bytes an edit of `range` touches: the table row or paragraph it starts in, and
    /// itself.
    fn zone(&self, range: &Range<usize>) -> Range<usize> {
        let around = self
            .root
            .enclosing("w:tr", range.start)
            .or_else(|| self.root.enclosing("w:p", range.start));
        match around {
            Some(element) => element.span.start.min(range.start)..element.span.end.max(range.end),
            None => range.clone(),
        }
    }

    /// Makes the edits kept so far, loosening the table rows they touch (TPL-17). The
    /// tree is that of the text before.
    fn apply(&mut self) {
        if self.edits.is_empty() {
            return;
        }
        let mut edits: Vec<Edit> = std::mem::take(&mut self.edits)
            .into_iter()
            .map(|(edit, _)| edit)
            .collect();
        edits.extend(loosened_rows(&self.root, &self.xml, &edits));
        self.xml = splice(&self.xml, edits);
        self.changed = true;
    }
}

/// Whether two byte ranges share a byte, or an empty one sits inside or at the edge of
/// the other.
fn overlap(a: &Range<usize>, b: &Range<usize>) -> bool {
    if a.is_empty() || b.is_empty() {
        a.start <= b.end && b.start <= a.end
    } else {
        a.start < b.end && b.start < a.end
    }
}

/// Replaces the placeholders of `text:` fields across runs in body, headers and footers
/// (TPL-01…TPL-04), in one pass so occurrences keep their template numbers (TPL-02).
/// Each field takes its `#n` occurrence, or every other match without one; only the
/// fields `fills` accepts replace their text, the others keep it. Returns whether each
/// field found its text, and where each matched occurrence now sits, for read-back.
fn fill_text(
    package: &mut Package,
    parts: &[String],
    fields: &[&ResolvedField],
    fills: impl Fn(&ResolvedField) -> bool,
) -> Result<(Vec<bool>, Vec<Placed>), Error> {
    let target = |field: &ResolvedField| match &field.target {
        Target::Text {
            placeholder,
            occurrence,
        } => (placeholder.clone(), *occurrence),
        _ => (String::new(), None),
    };
    let targets: Vec<(String, Option<usize>)> = fields.iter().map(|f| target(f)).collect();
    let mut placeholders: Vec<&str> = Vec::new();
    for (placeholder, _) in &targets {
        if !placeholders.contains(&placeholder.as_str()) {
            placeholders.push(placeholder);
        }
    }
    let mut seen = vec![0; placeholders.len()];
    let mut found = vec![false; fields.len()];
    let mut placed = Vec::new();
    each_part(package, parts, |part, xml| {
        let root = parse(xml)?;
        let mut edits = Vec::new();
        for (index, paragraph) in paragraphs(&root, xml).iter().enumerate() {
            let mut replacements = Vec::new();
            // Bytes added to the paragraph text by the replacements before the current one.
            let (mut grown, mut shrunk) = (0, 0);
            for (at, k) in find_placeholders(&paragraph.text, &placeholders) {
                seen[k] += 1;
                let placeholder = placeholders[k];
                let mine = |i: &usize| targets[*i].0 == placeholder;
                let field = (0..fields.len())
                    .filter(mine)
                    .find(|&i| targets[i].1 == Some(seen[k]))
                    .or_else(|| {
                        (0..fields.len())
                            .filter(mine)
                            .find(|&i| targets[i].1.is_none())
                    });
                let Some(i) = field else {
                    continue;
                };
                let shown = if fills(fields[i]) {
                    found[i] = true;
                    replacements.push((at..at + placeholder.len(), fields[i].text.clone()));
                    fields[i].text.as_str()
                } else {
                    placeholder
                };
                let start = at + grown - shrunk;
                // A line break of the value is a `w:br`, outside the paragraph text.
                let shown = shown.len() - shown.matches('\n').count();
                placed.push(Placed {
                    field: i,
                    part: part.to_owned(),
                    paragraph: index,
                    value: start..start + shown,
                    above: label_above(&root, xml, paragraph, placeholder).is_some(),
                });
                grown += shown;
                shrunk += placeholder.len();
            }
            edits.extend(paragraph.replace(&replacements));
        }
        Ok(edits)
    })?;
    Ok((found, placed))
}

/// Where the placeholders occur in `text`, as (offset, placeholder index), scanning left
/// to right and taking the longest placeholder at each offset. Inspection numbers `#n`
/// occurrences with the same scan, so a placeholder inside a longer one never counts.
pub(super) fn find_placeholders(text: &str, placeholders: &[&str]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let longest = (0..placeholders.len())
            .filter(|&k| !placeholders[k].is_empty() && text[at..].starts_with(placeholders[k]))
            .max_by_key(|&k| placeholders[k].len());
        match longest {
            Some(k) => {
                found.push((at, k));
                at += placeholders[k].len();
            }
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

/// Whether filling leaves a content control as it is (TPL-24): a repeating section, a
/// control holding other controls, or one around checkboxes, which marks their group.
pub(super) fn holds_no_text(sdt: &Element, xml: &str) -> bool {
    is_container(sdt, xml) || holds_boxes(sdt, xml)
}

/// A `cc:` field value, as [`fill_control`] writes it.
struct ControlValue<'a> {
    /// The field's key, which warnings name.
    key: &'a str,
    /// The tag or title of the controls.
    name: &'a str,
    /// The text to show: the values of a `multiple` field joined as its `join` says.
    value: &'a str,
    /// The values, each as the option it names (TPL-22).
    values: Vec<&'a str>,
    /// The field holds several values: a drop-down list holds the first.
    multiple: bool,
    /// The profile: the field's options, which a control other than a drop-down list
    /// warns about, and their aliases (TPL-22).
    profile: &'a Profile,
    /// The field's date format, which the value of a date control is written in.
    date_format: Option<&'a str>,
    /// The language of month and day names.
    date_lang: Option<&'a str>,
    /// The variant language, which a date control should pick dates in (TPL-26).
    lang: &'a str,
}

/// Adds `warning` unless it was given already, e.g. for the same control in another part.
pub(super) fn warn_once(warnings: &mut Vec<Warning>, warning: Warning) {
    if !warnings.contains(&warning) {
        warnings.push(warning);
    }
}

/// What filling a content control does besides its edits, made in order once its edits
/// are kept.
enum Effect {
    /// A warning, given once.
    Warn(Warning),
    /// `value` goes into the node the data binding at `span` points to: the store and
    /// path it names, if it names both (TPL-19). A binding that cannot be written would
    /// show the old value again in Word, so it is dropped with a warning.
    Bind {
        node: Option<(String, String)>,
        span: Range<usize>,
        value: String,
    },
}

/// What [`fill_control`] found in a part besides its edits.
struct Filled {
    /// What filling does besides the edits, in order.
    effects: Vec<Effect>,
    /// Whether a control was left as it is because it holds no text (TPL-24).
    held: bool,
}

/// Edits that set the text of every content control tagged or titled `control.name` in
/// `xml`, whose tree is `root`. The placeholder look is dropped, so Word shows the value.
/// A data binding stays, and the value goes into its node too (TPL-19). A date control
/// gets the date as `w:fullDate`, as Word sets it when a date is picked; it is removed
/// when the value reads as no date. A value outside a drop-down list is written with a
/// warning (TPL-25), and a date control set to another language than the variant's warns
/// (TPL-26). A control that holds other controls or checkboxes, or a repeating section, is
/// left as it is with a warning (TPL-24), and sets `held`. A drop-down list holds one
/// value: a field with several gets the first + warning; another control shows them all,
/// and a plain or rich text control warns for those outside the field's options and,
/// holding plain text, takes several lines (TPL-41).
fn fill_control(
    root: &Element,
    xml: &str,
    control: &ControlValue,
    placeholder_style: Option<&str>,
) -> (Vec<Edit>, Filled) {
    let name = control.name;
    let mut edits: Vec<Edit> = Vec::new();
    let mut filled = Filled {
        effects: Vec::new(),
        held: false,
    };
    let warn = |filled: &mut Filled, text| filled.effects.push(Effect::Warn(Warning::new(text)));
    for sdt in root.descendants() {
        let inside_edited = edits.iter().any(|(r, _)| r.contains(&sdt.span.start));
        if sdt.name != "w:sdt"
            || inside_edited
            || is_checkbox(sdt)
            || control_name(sdt, xml).as_deref() != Some(name)
        {
            continue;
        }
        let Some(pr) = sdt.child("w:sdtPr") else {
            continue;
        };
        if holds_no_text(sdt, xml) {
            filled.held = true;
            warn(&mut filled, message::tpl_24_not_filled(control.key));
            continue;
        }
        let mut full = None;
        let mut value = control.value;
        match ControlKind::of(sdt, xml) {
            ControlKind::Date { format, lid } => {
                let control_format = format.map(|format| {
                    let ldml = word_to_ldml(&format);
                    filled
                        .effects
                        .extend(ldml.warnings.into_iter().map(Effect::Warn));
                    ldml.value
                });
                let iso = [control.date_format, control_format.as_deref()]
                    .into_iter()
                    .flatten()
                    .find_map(|format| read_date(value, format, control.date_lang));
                full = iso.map(|iso| format!("{iso}T00:00:00Z"));
                let primary = |tag: &str| tag.split(['-', '_']).next().unwrap_or("").to_lowercase();
                if let Some(lid) = lid.filter(|lid| {
                    !matches!(control.lang, "" | "und") && primary(lid) != primary(control.lang)
                }) {
                    let text = message::tpl_26_date_language(control.key, lid, control.lang);
                    warn(&mut filled, text);
                }
            }
            ControlKind::DropDown(items) => {
                if let (true, [first, rest @ ..]) = (control.multiple, control.values.as_slice()) {
                    value = first;
                    if !rest.is_empty() {
                        let text = message::tpl_41_first_item(control.key, format!("{value:?}"));
                        warn(&mut filled, text);
                    }
                }
                if !value.is_empty() && !items.iter().any(|item| same_text(item, value)) {
                    warn(
                        &mut filled,
                        message::tpl_25_not_in_list(format!("{value:?}"), control.key),
                    );
                }
            }
            // A combo box takes any text: its items are suggestions.
            ControlKind::Text => {
                let outside = outside_options(control.profile, control.key, &control.values);
                filled.effects.extend(outside.into_iter().map(Effect::Warn));
            }
            _ => {}
        }
        if let Some(binding) = pr.child("w:dataBinding") {
            let node = binding
                .attr(xml, "w:storeItemID")
                .zip(binding.attr(xml, "w:xpath"));
            filled.effects.push(Effect::Bind {
                node,
                span: binding.span.clone(),
                value: value.to_owned(),
            });
        }
        edits.extend(show_value(
            sdt,
            xml,
            value,
            full.as_deref(),
            placeholder_style,
        ));
    }
    (edits, filled)
}

/// Edits that make the content control `sdt` show a field value ([`show_in_control`]),
/// each line break of `value` a `w:br`. A plain text control then takes several lines
/// (`w:multiLine`), as Word asks before it keeps a line break there (TPL-41).
fn show_value(
    sdt: &Element,
    xml: &str,
    value: &str,
    full: Option<&str>,
    placeholder_style: Option<&str>,
) -> Vec<Edit> {
    let mut edits = show_in_control(sdt, xml, value, full, placeholder_style);
    if !value.contains('\n') {
        return edits;
    }
    let (single, lines) = (text_element(value), text_lines(value));
    for (_, new) in &mut edits {
        *new = new.replacen(&single, &lines, 1);
    }
    if let Some(text) = sdt.child("w:sdtPr").and_then(|pr| pr.child("w:text")) {
        edits.extend(set_attr(text, xml, "w:multiLine", Some("1")));
    }
    edits
}

/// Edits that check the options matching `values` of the groups of a `choice:` field in
/// `xml`, whose tree is `root`, by its key and label (`group`, [`checkbox::find`]), and
/// uncheck the others: TPL-06, TPL-27, one box per value of a `multiple` field (TPL-41).
/// The template option text matches first, then the position of a value in `options`.
/// A group none of the values matches stays as it is. Also gives the indices of the
/// values that match no option of a group found.
fn fill_choice(
    root: &Element,
    xml: &str,
    (key, label): (&str, &str),
    values: &[&str],
    options: &[String],
) -> (Vec<Edit>, Vec<usize>) {
    let paragraphs = paragraphs(root, xml);
    let mut edits = Vec::new();
    let mut unknown = Vec::new();
    for group in checkbox::find(checkbox::groups(&paragraphs, xml), key, label) {
        let mut chosen = Vec::new();
        for (i, value) in values.iter().enumerate() {
            let at = group
                .options
                .iter()
                .position(|o| same_text(&o.label, value))
                .or_else(|| options.iter().position(|o| same_text(o, value)))
                .filter(|&at| at < group.options.len());
            match at {
                Some(at) => chosen.push(at),
                None if !unknown.contains(&i) => unknown.push(i),
                None => {}
            }
        }
        if !chosen.is_empty() {
            edits.extend(checkbox::check(&group, &chosen, &paragraphs, xml));
        }
    }
    (edits, unknown)
}
