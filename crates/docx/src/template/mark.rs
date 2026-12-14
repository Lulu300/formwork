//! Marks the fields of a template (STUDY-74, TPL-28, TPL-29): each place a field fills
//! gets an invisible content control tagged `formwork:<key>`, so that the field is found
//! by its tag whatever the language or the version of the template. Marks are run-level
//! and single-level, since LibreOffice flattens the others, and the controls of other
//! tools are never touched. [`remark`] keeps the marks in step with the profile;
//! [`unmark`] takes them off.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use formwork_core::front_matter::{field_date_format, ldml_to_word};
use formwork_core::message::{self, Text};
use formwork_core::profile::{Field, Join, Target};
use formwork_core::{Error, FrontMatter, Output, Profile, Warning};
use quick_xml::escape::unescape;

use super::BODY_TAG;
use super::checkbox::{self, Group, Mark, same_text};
use super::fill::{find_placeholders, holds_no_text, text_parts, warn_once};
use super::inspect::{ScannedPart, kept_paragraphs, scan};
use super::places::text_controls;
use super::props::{full_tag, proofing_tags, related_part, text_part};
use super::xml::{
    ControlKind, Edit, Element, Ids, MARK_PREFIX, Paragraph, control_mark, control_name, fields,
    is_checkbox, marked_key, parse, set_attr, splice, split_index, text_element,
};
use crate::package::{Package, REL_STYLES};
use crate::write::xml::{declare_w15, esc};

/// A template with its fields marked: what [`mark`] and [`remark`] give.
#[derive(Debug, Clone, PartialEq)]
pub struct Marked {
    /// The marked template; the same bytes when nothing changed.
    pub template: Vec<u8>,
    /// The target that finds each field whose places are all marked, by key:
    /// `cc:formwork:<key>` for text, date and list fields, while a checkbox group keeps
    /// its `choice:` target, which finds the group by its mark first (D1). A field left
    /// out keeps its target: its place was not found, or could not be marked (TPL-28).
    pub targets: BTreeMap<String, Target>,
}

/// Marks the places of the enabled fields of `profile` in `template`, the template of
/// its variant in the language `lang` (TPL-28). Each `text:` place gets a run-level
/// control around its text, with the look of its runs, the field's label as title, an
/// invisible frame, and a type: a date picker in the field's date format and `lang`, a
/// drop-down list of the field's options, else plain text. A `choice:` group gets a
/// container around its legacy `[ ]` boxes, and each checkbox control is tagged. The
/// marks a template has already, `cc:formwork:<key>` targets included, are brought in
/// step as [`remark`] does, but none is removed: marking twice changes nothing.
///
/// A place inside another control or a repeating section, or across a field code, a
/// link or a checkbox, is left as it is with a TPL-28 warning, as are legacy boxes made
/// by `AUTOTEXTLIST` fields, which LibreOffice spaces otherwise inside a mark (R7): such
/// a group is still found by its label. `prop:` fields and controls of other tools are
/// never marked.
pub fn mark(template: &[u8], profile: &Profile, lang: &str) -> Result<Output<Marked>, Error> {
    run(template, profile, lang, false)
}

/// Brings the marks of `template` in step with `profile`, its variant in the language
/// `lang`, after its fields changed (TPL-29), touching nothing else:
/// - a field whose target is `cc:formwork:<old>` retags the marks `<old>` to its key,
///   unless another field has the key `<old>`;
/// - every mark of a field takes its label, date format and list items;
/// - a field whose target moved to a `text:` or `choice:` place gets marks there, as
///   [`mark`] gives them: a place that is exactly an existing mark retags it, which
///   splits a field into one field per place;
/// - a mark no field uses any more is taken off, as [`unmark`] does, but those of
///   disabled fields stay.
pub fn remark(template: &[u8], profile: &Profile, lang: &str) -> Result<Output<Marked>, Error> {
    run(template, profile, lang, true)
}

/// `template` without its field marks (TPL-29): each `formwork:` control is replaced by
/// what it holds, and its first and last runs join the runs next to it when they have
/// the same properties, as marking split them, so the text and the run properties are
/// the template's. A tagged checkbox loses its tag, title and appearance.
/// The `formwork:body` marker and the controls of other tools stay.
pub fn unmark(template: &[u8]) -> Result<Vec<u8>, Error> {
    let mut package = Package::open(template)?;
    let mut changed = false;
    for name in text_parts(&package)? {
        let xml = text_part(&package, &name)?;
        let root = parse(&xml)?;
        let marks: Vec<usize> = root
            .descendants()
            .into_iter()
            .filter(|e| e.name == "w:sdt" && is_mark(e, &xml))
            .map(|e| e.span.start)
            .collect();
        if !marks.is_empty() {
            package.set_part(&name, take_off(xml, marks)?.into_bytes());
            changed = true;
        }
    }
    if changed {
        package.save()
    } else {
        Ok(template.to_vec())
    }
}

/// The invisible frame of a mark (Word 2013+; Word 2010 skips it, STUDY-74 §7).
const HIDDEN: &str = r#"<w15:appearance w15:val="hidden"/>"#;
/// The end of a mark.
const MARK_END: &str = "</w:sdtContent></w:sdt>";
/// The `w:sdtPr` children that give a control its type.
const TYPES: [&str; 5] = [
    "w:text",
    "w:date",
    "w:dropDownList",
    "w:comboBox",
    "w:richText",
];

/// The order of edits at the same byte: a mark that ends, then one that starts or an
/// element added, then a change of the element there.
type Rank = u8;
const CLOSE: Rank = 0;
const INSERT: Rank = 1;
const CHANGE: Rank = 2;

/// What the mark of a field says.
struct Spec<'p> {
    key: &'p str,
    /// The control's title.
    label: &'p str,
    target: &'p Target,
    kind: Kind,
}

/// The type of a mark.
enum Kind {
    /// Plain text (`w:text`), taking several lines (`w:multiLine`) for a field whose
    /// values show one per line (TPL-41).
    Text { multi_line: bool },
    /// A date picker in this Word format and language (`w:date`).
    Date { format: String, lid: Option<String> },
    /// A drop-down list of these items (`w:dropDownList`).
    List(Vec<String>),
    /// A checkbox group: a container around legacy boxes, or each box tagged.
    Boxes,
}

/// Why a place is not marked (TPL-28).
#[derive(Debug)]
enum Skip {
    Inside,
    Repeating,
    Split,
    /// Legacy boxes made by `AUTOTEXTLIST` fields: LibreOffice shows them with other
    /// spacing inside a container (R7).
    FieldBoxes,
}

impl Skip {
    fn text(&self, spec: &Spec) -> Text {
        match self {
            Self::Inside => message::tpl_28_inside_control(spec.target, spec.key),
            Self::Repeating => message::tpl_28_repeating(spec.target, spec.key),
            Self::Split => message::tpl_28_split(spec.target, spec.key),
            Self::FieldBoxes => message::tpl_28_field_boxes(spec.target, spec.key),
        }
    }
}

/// The mark of the field `key`, or `None` for a field marking leaves alone: disabled,
/// without target, a `prop:` target or a control of another tool.
fn spec<'p>(
    profile: &'p Profile,
    key: &'p str,
    field: &'p Field,
    lid: &Option<String>,
) -> Option<Spec<'p>> {
    if field.disabled {
        return None;
    }
    let target = field.target.as_ref()?;
    let kind = match target {
        Target::Choice(_) => Kind::Boxes,
        Target::Property(_) => return None,
        Target::ContentControl(name) if marked_key(name).is_none() => return None,
        _ => {
            let source = field.source_or(key);
            let date = field_date_format(profile, &FrontMatter::default(), field, source)
                .map(ldml_to_word);
            // A date picker holds one date and a drop-down list one item: a field with
            // several values stays text. `multiple` on a source that holds one value
            // (`date`, `version`) has no effect, so its picker stays (TPL-41).
            let several = field.holds_several(key);
            match date {
                Some(format) if !several => Kind::Date {
                    format,
                    lid: lid.clone(),
                },
                _ if !field.options.is_empty() && !several => Kind::List(field.options.clone()),
                _ => Kind::Text {
                    multi_line: several && field.join.unwrap_or_default() == Join::Line,
                },
            }
        }
    };
    Some(Spec {
        key,
        label: field.label.as_deref().unwrap_or(key),
        target,
        kind,
    })
}

/// [`mark`], and with `prune` [`remark`].
fn run(
    template: &[u8],
    profile: &Profile,
    lang: &str,
    prune: bool,
) -> Result<Output<Marked>, Error> {
    let (_, scanned) = scan(template)?;
    let mut package = Package::open(template)?;
    let names = text_parts(&package)?;
    let roots = scanned
        .iter()
        .map(|part| parse(&part.xml))
        .collect::<Result<Vec<_>, _>>()?;
    let views: Vec<View> = kept_paragraphs(&scanned, &roots)
        .into_iter()
        .zip(scanned.iter().zip(&roots))
        .map(|(paragraphs, (part, root))| View::new(&part.xml, root, paragraphs))
        .collect();
    let lid = variant_lid(&package, lang)?;
    let specs: Vec<Spec> = profile
        .fields
        .iter()
        .filter_map(|(key, field)| spec(profile, key, field, &lid))
        .collect();

    let mut writer = Writer::new(&views);
    writer.texts(&views, &specs);
    writer.choices(&views, &specs, profile);
    writer.controls(&views, &scanned, &specs, profile);

    let kept: Option<BTreeSet<&str>> = prune.then(|| {
        profile
            .fields
            .iter()
            .filter(|(_, field)| field.disabled)
            .map(|(key, _)| key.as_str())
            .collect()
    });
    let mut changed = false;
    for (index, (name, view)) in names.iter().zip(&views).enumerate() {
        if let Some(xml) = writer.finish(index, view, kept.as_ref())? {
            package.set_part(name, xml.into_bytes());
            changed = true;
        }
    }
    let targets = writer.targets(&specs);
    Ok(Output {
        value: Marked {
            template: if changed {
                package.save()?
            } else {
                template.to_vec()
            },
            targets,
        },
        warnings: writer.warnings,
    })
}

/// The language tag date pickers take for `lang`: with its region, as the template's
/// proofing language or Word's usual one gives it (TPL-14). `None` when undetermined.
fn variant_lid(package: &Package, lang: &str) -> Result<Option<String>, Error> {
    if matches!(lang.trim(), "" | "und") {
        return Ok(None);
    }
    let template = match related_part(package, REL_STYLES)? {
        Some((_, xml)) => {
            let root = parse(&xml)?;
            root.child("w:styles")
                .map(|styles| proofing_tags(styles, &xml))
                .unwrap_or_default()
        }
        None => Vec::new(),
    };
    Ok(Some(
        full_tag(lang, &template).unwrap_or_else(|| lang.to_owned()),
    ))
}

/// A text part as marking reads it: the paragraphs `text:` occurrences count in, as
/// inspection keeps them, and its complex fields.
struct View<'a> {
    xml: &'a str,
    root: &'a Element,
    paragraphs: Vec<Paragraph<'a>>,
    /// The span of each complex field, from its `begin` run to its `end` run.
    fields: Vec<Range<usize>>,
}

impl<'a> View<'a> {
    fn new(xml: &'a str, root: &'a Element, paragraphs: Vec<Paragraph<'a>>) -> Self {
        let fields = fields(root, xml)
            .into_iter()
            .map(|f| f.begin.span.start..f.end.span.end)
            .collect();
        Self {
            xml,
            root,
            paragraphs,
            fields,
        }
    }
}

/// The edits found in one part.
#[derive(Default)]
struct PartEdits {
    edits: Vec<(Edit, Rank)>,
    /// The start of each control that is now the mark of a field.
    claimed: BTreeSet<usize>,
    /// A new mark uses `w15`.
    hidden: bool,
}

/// What marking found and changed.
struct Writer {
    parts: Vec<PartEdits>,
    ids: Ids,
    /// Whether every place of a field is marked, by key.
    status: BTreeMap<String, bool>,
    /// Fields that share the marks of another field, which keep their target.
    shared: BTreeSet<String>,
    /// The controls (part, start) that a `cc:formwork:<key>#n` target took.
    taken: BTreeSet<(usize, usize)>,
    warnings: Vec<Warning>,
}

impl Writer {
    fn new(views: &[View]) -> Self {
        Self {
            parts: views.iter().map(|_| PartEdits::default()).collect(),
            ids: Ids::new(views.iter().map(|view| (view.root, view.xml))),
            status: BTreeMap::new(),
            shared: BTreeSet::new(),
            taken: BTreeSet::new(),
            warnings: Vec::new(),
        }
    }

    /// Notes whether a place of `spec` is marked, with the warning of one that is not.
    fn record(&mut self, spec: &Spec, result: Result<(), Skip>) {
        let ok = result.is_ok();
        *self.status.entry(spec.key.to_owned()).or_insert(true) &= ok;
        if let Err(skip) = result {
            warn_once(&mut self.warnings, Warning::new(skip.text(spec)));
        }
    }

    /// The target of each field whose places are all marked ([`Marked::targets`]).
    fn targets(&self, specs: &[Spec]) -> BTreeMap<String, Target> {
        specs
            .iter()
            .filter(|spec| self.status.get(spec.key) == Some(&true))
            .map(|spec| {
                let target = match spec.kind {
                    Kind::Boxes => spec.target.clone(),
                    _ if self.shared.contains(spec.key) => spec.target.clone(),
                    _ => Target::ContentControl(format!("{MARK_PREFIX}{}", spec.key)),
                };
                (spec.key.to_owned(), target)
            })
            .collect()
    }

    /// Marks the `text:` places, numbered as filling numbers them (TPL-02).
    fn texts(&mut self, views: &[View], specs: &[Spec]) {
        let texts: Vec<(usize, &str, Option<usize>)> = specs
            .iter()
            .enumerate()
            .filter_map(|(i, spec)| match spec.target {
                Target::Text {
                    placeholder,
                    occurrence,
                } => Some((i, placeholder.as_str(), *occurrence)),
                _ => None,
            })
            .collect();
        let mut placeholders: Vec<&str> = Vec::new();
        for (_, text, _) in &texts {
            if !placeholders.contains(text) {
                placeholders.push(text);
            }
        }
        let mut seen = vec![0; placeholders.len()];
        for (part, view) in views.iter().enumerate() {
            for (index, paragraph) in view.paragraphs.iter().enumerate() {
                for (at, k) in find_placeholders(&paragraph.text, &placeholders) {
                    seen[k] += 1;
                    let mine = || texts.iter().filter(|t| t.1 == placeholders[k]);
                    let owner = mine()
                        .find(|t| t.2 == Some(seen[k]))
                        .or_else(|| mine().find(|t| t.2.is_none()));
                    if let Some(&(i, ..)) = owner {
                        let range = at..at + placeholders[k].len();
                        let result = self.place(part, view, index, range, &specs[i]);
                        self.record(&specs[i], result);
                    }
                }
            }
        }
    }

    /// Marks the checkbox groups of the `choice:` fields: those marked with the field's
    /// key, and those next to its label that no field marks.
    fn choices(&mut self, views: &[View], specs: &[Spec], profile: &Profile) {
        for spec in specs {
            let Target::Choice(label) = spec.target else {
                continue;
            };
            for (part, view) in views.iter().enumerate() {
                for group in checkbox::groups(&view.paragraphs, view.xml) {
                    let wanted = match &group.mark {
                        Some((key, _)) if key == spec.key => true,
                        Some((key, _)) => {
                            !profile.fields.contains_key(key) && same_text(&group.label, label)
                        }
                        None => same_text(&group.label, label),
                    };
                    if wanted {
                        let result = self.group(part, view, &group, spec);
                        self.record(spec, result);
                    }
                }
            }
        }
    }

    /// Marks a checkbox group: each checkbox control tagged, and the legacy boxes of each
    /// paragraph with their option texts in one container (D5).
    fn group(&mut self, part: usize, view: &View, group: &Group, spec: &Spec) -> Result<(), Skip> {
        let foreign = group.options.iter().any(|option| match option.mark {
            Mark::Control(sdt) => {
                control_name(sdt, view.xml).is_some() && control_mark(sdt, view.xml).is_none()
            }
            Mark::Text { .. } => false,
        });
        if foreign {
            return Err(Skip::Inside);
        }
        let mut texts: Vec<(usize, usize)> = Vec::new();
        for option in &group.options {
            match &option.mark {
                Mark::Control(sdt) => self.claim(part, sdt, view.xml, spec, false, true),
                Mark::Text { paragraph, range } => {
                    if !texts.iter().any(|(p, _)| p == paragraph) {
                        texts.push((*paragraph, range.start));
                    }
                }
            }
        }
        for (index, start) in texts {
            let end = view.paragraphs[index].text.len();
            self.place(part, view, index, start..end, spec)?;
        }
        Ok(())
    }

    /// Brings the marks of `cc:formwork:<key>` targets in step: retagged to the field's
    /// key, unless another field has the key they carry, with its label and type. A
    /// target `cc:formwork:<key>#n` addresses the n-th text control with that mark, as the
    /// places listing numbers them, and always retags it, which splits a field into one
    /// field per control (TPL-29); those targets go first, numbered as the template is,
    /// and a control taken is no other field's.
    fn controls(
        &mut self,
        views: &[View],
        scanned: &[ScannedPart],
        specs: &[Spec],
        profile: &Profile,
    ) {
        // The controls the places listing numbers `#n` over.
        let numbered: Vec<BTreeSet<usize>> = scanned
            .iter()
            .zip(views)
            .map(|(part, view)| {
                text_controls(part, view.root)
                    .into_iter()
                    .map(|(sdt, _)| sdt.span.start)
                    .collect()
            })
            .collect();
        let indexed = |spec: &&Spec| matches!(spec.target, Target::ContentControl(name) if split_index(name).1.is_some());
        let (first, last): (Vec<&Spec>, Vec<&Spec>) = specs.iter().partition(indexed);
        for spec in first.into_iter().chain(last) {
            let Target::ContentControl(full) = spec.target else {
                continue;
            };
            let (name, nth) = split_index(full);
            let carried = marked_key(name).unwrap_or_default();
            let shared =
                nth.is_none() && carried != spec.key && profile.fields.contains_key(&carried);
            if shared {
                self.shared.insert(spec.key.to_owned());
            }
            let mut found = false;
            let mut count = 0;
            for (part, view) in views.iter().enumerate() {
                for sdt in view.root.descendants() {
                    if sdt.name != "w:sdt" || control_name(sdt, view.xml).as_deref() != Some(name) {
                        continue;
                    }
                    if let Some(n) = nth {
                        if !numbered[part].contains(&sdt.span.start) {
                            continue;
                        }
                        count += 1;
                        if n != count {
                            continue;
                        }
                    }
                    if nth.is_none() && self.taken.contains(&(part, sdt.span.start)) {
                        continue;
                    }
                    found = true;
                    if nth.is_some() {
                        self.taken.insert((part, sdt.span.start));
                    }
                    if shared {
                        self.parts[part].claimed.insert(sdt.span.start);
                    } else {
                        let typed = holds_runs(sdt) && !holds_no_text(sdt, view.xml);
                        self.claim(part, sdt, view.xml, spec, typed, false);
                    }
                }
            }
            if found {
                self.record(spec, Ok(()));
            }
        }
    }

    /// Makes the existing control `sdt` the mark of `spec`, once ([`refresh`]).
    fn claim(
        &mut self,
        part: usize,
        sdt: &Element,
        xml: &str,
        spec: &Spec,
        typed: bool,
        hidden: bool,
    ) {
        let edits = &mut self.parts[part];
        if edits.claimed.insert(sdt.span.start) {
            edits.edits.extend(refresh(sdt, xml, spec, typed, hidden));
        }
    }

    /// Marks the bytes `range` of the text of paragraph `index`: a `text:` place, or the
    /// legacy boxes and option texts of a group. A mark exactly there already becomes
    /// the field's.
    fn place(
        &mut self,
        part: usize,
        view: &View,
        index: usize,
        range: Range<usize>,
        spec: &Spec,
    ) -> Result<(), Skip> {
        let paragraph = &view.paragraphs[index];
        let boxes = matches!(spec.kind, Kind::Boxes);
        let start = cut(paragraph, view.xml, range.start, true).ok_or(Skip::Split)?;
        let end = cut(paragraph, view.xml, range.end, false).ok_or(Skip::Split)?;
        let around = controls_around(view.root, start.text_at);
        if around
            .iter()
            .any(|sdt| ControlKind::of(sdt, view.xml) == ControlKind::Repeating)
        {
            return Err(Skip::Repeating);
        }
        let around_end = controls_around(view.root, end.text_at);
        if around
            .iter()
            .map(|e| &e.span)
            .ne(around_end.iter().map(|e| &e.span))
        {
            return Err(Skip::Split);
        }
        if let Some(sdt) = around.last() {
            let exact = paragraph
                .marks
                .iter()
                .any(|(marked, mark)| *marked == range && mark.span == sdt.span);
            let ours = control_mark(sdt, view.xml).is_some_and(|key| key == spec.key);
            if control_mark(sdt, view.xml).is_none() || !(exact || ours) {
                return Err(Skip::Inside);
            }
            let typed = exact && holds_runs(sdt) && !holds_no_text(sdt, view.xml);
            self.claim(part, sdt, view.xml, spec, typed, false);
            return Ok(());
        }
        let region = start.run.span.start..end.run.span.end;
        if view.fields.iter().any(|field| overlaps(field, &region)) {
            return Err(if boxes { Skip::FieldBoxes } else { Skip::Split });
        }
        let in_paragraph = |run: &Element| {
            paragraph
                .element
                .children
                .iter()
                .any(|c| c.span == run.span)
        };
        let crossed = paragraph
            .element
            .children
            .iter()
            .any(|c| c.name == "w:sdt" && contains(&region, &c.span))
            || paragraph.controls.iter().any(|(at, _)| range.contains(at));
        if !in_paragraph(start.run) || !in_paragraph(end.run) || crossed {
            return Err(Skip::Split);
        }
        let xml = view.xml;
        let rpr = start.run.child("w:rPr").map_or("", |r| r.raw(xml));
        let open = format!(
            r#"<w:sdt><w:sdtPr>{rpr}<w:alias w:val="{}"/><w:tag w:val="{MARK_PREFIX}{}"/><w:id w:val="{}"/>{HIDDEN}{}</w:sdtPr><w:sdtContent>"#,
            esc(spec.label),
            esc(spec.key),
            self.ids.take(),
            type_element(&spec.kind),
        );
        let edits = &mut self.parts[part];
        edits.hidden = true;
        start.insert(xml, &open, INSERT, &mut edits.edits);
        end.insert(xml, MARK_END, CLOSE, &mut edits.edits);
        Ok(())
    }

    /// The XML of part `index` with its edits applied, then, when `kept` is given
    /// ([`remark`]), the marks no field claimed taken off but those of the `kept` keys;
    /// `None` when nothing changes.
    fn finish(
        &mut self,
        index: usize,
        view: &View,
        kept: Option<&BTreeSet<&str>>,
    ) -> Result<Option<String>, Error> {
        let part = std::mem::take(&mut self.parts[index]);
        let mut ranked = part.edits;
        ranked.sort_by_key(|((range, _), rank)| (range.start, *rank));
        let edits: Vec<Edit> = ranked.into_iter().map(|(edit, _)| edit).collect();
        let stale: Vec<usize> = match kept {
            Some(kept) => view
                .root
                .descendants()
                .into_iter()
                .filter(|sdt| {
                    sdt.name == "w:sdt"
                        && !part.claimed.contains(&sdt.span.start)
                        && is_mark(sdt, view.xml)
                        && control_mark(sdt, view.xml)
                            .is_some_and(|key| !kept.contains(key.as_str()))
                })
                .map(|sdt| shifted(sdt.span.start, &edits))
                .collect(),
            None => Vec::new(),
        };
        if edits.is_empty() && stale.is_empty() {
            return Ok(None);
        }
        let mut xml = splice(view.xml, edits);
        if !stale.is_empty() {
            xml = take_off(xml, stale)?;
        }
        if part.hidden {
            xml = declare_w15(&xml);
        }
        Ok(Some(xml))
    }
}

/// Where a mark starts or ends: at the edge of a run, or inside it, which splits the run
/// in two with the same properties.
struct Cut<'a> {
    run: &'a Element,
    /// The byte where the mark's tags go.
    at: usize,
    /// The start of the text where the cut is, to compare the controls around it.
    text_at: usize,
    split: Split<'a>,
}

enum Split<'a> {
    /// At the edge of the run.
    None,
    /// Between two children of the run.
    Children,
    /// Inside the text of this `w:t`.
    Text(&'a Element),
}

impl<'a> Cut<'a> {
    /// Adds the edits that put `tags` at the cut, splitting its run as needed.
    fn insert(&self, xml: &str, tags: &str, rank: Rank, edits: &mut Vec<(Edit, Rank)>) {
        let reopen = || {
            let start = &xml[self.run.span.start..self.run.inner.start];
            let rpr = self.run.child("w:rPr").map_or("", |r| r.raw(xml));
            format!("{start}{rpr}")
        };
        let text = match self.split {
            Split::None => tags.to_owned(),
            Split::Children => format!("</w:r>{tags}{}", reopen()),
            Split::Text(t) => {
                // Both halves keep their spaces.
                if let Some(edit) = set_attr(t, xml, "xml:space", Some("preserve"))
                    && !edits.iter().any(|((range, _), _)| *range == edit.0)
                {
                    edits.push((edit, CHANGE));
                }
                format!(
                    r#"</w:t></w:r>{tags}{}<w:t xml:space="preserve">"#,
                    reopen()
                )
            }
        };
        edits.push(((self.at..self.at, text), rank));
    }
}

/// The cut at byte `at` of the text of `paragraph`: where a mark `start`s, else where it
/// ends. `None` when the text there is not straight in a run.
fn cut<'a>(paragraph: &Paragraph<'a>, xml: &str, at: usize, start: bool) -> Option<Cut<'a>> {
    let text = paragraph.runs.iter().find(|r| {
        if start {
            r.range.start <= at && at < r.range.end
        } else {
            r.range.start < at && at <= r.range.end
        }
    })?;
    let t = text.element;
    let run = paragraph.element.enclosing("w:r", t.span.start)?;
    if !run.children.iter().any(|c| c.span == t.span) {
        return None;
    }
    let k = at - text.range.start;
    let length = text.range.len();
    let content = || run.children.iter().filter(|c| c.name != "w:rPr");
    let before = k > 0 || content().any(|c| c.span.end <= t.span.start);
    let after = k < length || content().any(|c| c.span.start >= t.span.end);
    let (at, split) = if !before {
        (run.span.start, Split::None)
    } else if !after {
        (run.span.end, Split::None)
    } else if k == 0 {
        (t.span.start, Split::Children)
    } else if k == length {
        (t.span.end, Split::Children)
    } else {
        let raw = &xml[t.inner.clone()];
        (t.inner.start + raw_offset(raw, k), Split::Text(t))
    };
    Some(Cut {
        run,
        at,
        text_at: t.span.start,
        split,
    })
}

/// The byte of the escaped text `raw` where byte `k` of its unescaped text is.
fn raw_offset(raw: &str, k: usize) -> usize {
    let (mut plain, mut at) = (0, 0);
    while plain < k && at < raw.len() {
        let length = match raw[at..].strip_prefix('&') {
            Some(entity) => entity.find(';').map_or(1, |end| end + 2),
            None => raw[at..].chars().next().map_or(1, char::len_utf8),
        };
        let piece = &raw[at..at + length];
        plain += unescape(piece).map_or(piece.len(), |text| text.len());
        at += length;
    }
    at
}

/// The content controls around byte `at`, outermost first.
fn controls_around(root: &Element, at: usize) -> Vec<&Element> {
    let mut found = Vec::new();
    let mut element = root;
    while let Some(child) = element.children.iter().find(|c| c.span.contains(&at)) {
        if child.name == "w:sdt" {
            found.push(child);
        }
        element = child;
    }
    found
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

fn contains(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// Whether a content control holds runs, not paragraphs or cells: a run-level control.
fn holds_runs(sdt: &Element) -> bool {
    sdt.child("w:sdtContent").is_some_and(|content| {
        !content
            .children
            .iter()
            .any(|c| matches!(c.name.as_str(), "w:p" | "w:tbl" | "w:tr" | "w:tc"))
    })
}

/// Whether a content control is a field's mark: tagged `formwork:<key>`, but not the
/// body marker.
fn is_mark(sdt: &Element, xml: &str) -> bool {
    control_name(sdt, xml).as_deref() != Some(BODY_TAG) && control_mark(sdt, xml).is_some()
}

/// `pos` of a part once `edits` (sorted, not overlapping it) are applied.
fn shifted(pos: usize, edits: &[Edit]) -> usize {
    let (grown, shrunk) = edits
        .iter()
        .filter(|(range, _)| range.end <= pos)
        .fold((0, 0), |(grown, shrunk), (range, text)| {
            (grown + text.len(), shrunk + range.len())
        });
    pos + grown - shrunk
}

/// The edits that make the existing control `sdt` the mark of `spec`: its title and
/// tag, the invisible frame when `hidden` and it has no appearance of its own, and the
/// type of the field when `typed`. Only what differs changes, so a second pass changes
/// nothing.
fn refresh(sdt: &Element, xml: &str, spec: &Spec, typed: bool, hidden: bool) -> Vec<(Edit, Rank)> {
    let Some(pr) = sdt.child("w:sdtPr") else {
        return Vec::new();
    };
    let mut edits = Vec::new();
    let tag = format!("{MARK_PREFIX}{}", spec.key);
    let alias_at = pr.child("w:rPr").map_or(pr.inner.start, |r| r.span.end);
    let tag_at = pr.child("w:alias").map_or(alias_at, |a| a.span.end);
    for (name, at, value) in [
        ("w:alias", alias_at, spec.label),
        ("w:tag", tag_at, tag.as_str()),
    ] {
        match pr.child(name) {
            Some(element) => {
                edits.extend(set_attr(element, xml, "w:val", Some(value)).map(|e| (e, CHANGE)));
            }
            None => edits.push((
                (at..at, format!(r#"<{name} w:val="{}"/>"#, esc(value))),
                INSERT,
            )),
        }
    }
    if hidden && pr.child("w15:appearance").is_none() {
        let at = pr
            .child("w:id")
            .or_else(|| pr.child("w:tag"))
            .map_or(tag_at, |e| e.span.end);
        edits.push(((at..at, HIDDEN.to_owned()), INSERT));
    }
    if typed {
        edits.extend(
            retype(sdt, pr, xml, &spec.kind)
                .into_iter()
                .map(|e| (e, CHANGE)),
        );
    }
    edits
}

/// The edits that give the mark `sdt` the type of `kind`: the field's date format and
/// language, or its options as list items. Plain text replaces a date or a list only:
/// the field's format and options are authoritative (STUDY-74 §1.5). A plain text mark
/// of a field with values one per line also takes several lines (TPL-41).
fn retype(sdt: &Element, pr: &Element, xml: &str, kind: &Kind) -> Vec<Edit> {
    let current = pr
        .children
        .iter()
        .find(|c| TYPES.contains(&c.name.as_str()));
    let name = current.map(|c| c.name.as_str());
    let new = match kind {
        Kind::Boxes => return Vec::new(),
        Kind::Text { multi_line } => match current {
            Some(text) if text.name == "w:text" => {
                let several = matches!(
                    text.attr(xml, "w:multiLine").as_deref(),
                    Some("1" | "true" | "on")
                );
                if !multi_line || several {
                    return Vec::new();
                }
                return set_attr(text, xml, "w:multiLine", Some("1"))
                    .into_iter()
                    .collect();
            }
            Some(other)
                if ["w:date", "w:dropDownList", "w:comboBox"].contains(&other.name.as_str()) =>
            {
                plain_text_type(*multi_line)
            }
            _ => return Vec::new(),
        },
        Kind::Date { format, lid } => match current.filter(|c| c.name == "w:date") {
            Some(date) => return date_edits(date, xml, format, lid.as_deref()),
            None => date_element(format, lid.as_deref()),
        },
        Kind::List(items) => match name {
            Some(list @ ("w:dropDownList" | "w:comboBox")) => {
                if ControlKind::of(sdt, xml).items() == items.as_slice() {
                    return Vec::new();
                }
                list_element(list, items)
            }
            _ => list_element("w:dropDownList", items),
        },
    };
    match current {
        Some(current) => vec![(current.span.clone(), new)],
        None => vec![(pr.inner.end..pr.inner.end, new)],
    }
}

/// The edits that set the format and language of an existing date picker, keeping its
/// date and other settings.
fn date_edits(date: &Element, xml: &str, format: &str, lid: Option<&str>) -> Vec<Edit> {
    let Some(date_format) = date.child("w:dateFormat") else {
        return vec![(date.span.clone(), date_element(format, lid))];
    };
    let mut edits: Vec<Edit> = set_attr(date_format, xml, "w:val", Some(format))
        .into_iter()
        .collect();
    if let Some(lid) = lid {
        match date.child("w:lid") {
            Some(element) => edits.extend(set_attr(element, xml, "w:val", Some(lid))),
            None => {
                let at = date_format.span.end;
                edits.push((at..at, format!(r#"<w:lid w:val="{}"/>"#, esc(lid))));
            }
        }
    }
    edits
}

/// The type element of a new mark.
fn type_element(kind: &Kind) -> String {
    match kind {
        Kind::Text { multi_line } => plain_text_type(*multi_line),
        Kind::Date { format, lid } => date_element(format, lid.as_deref()),
        Kind::List(items) => list_element("w:dropDownList", items),
        Kind::Boxes => String::new(),
    }
}

/// A plain text type, taking several lines when `multi_line`.
fn plain_text_type(multi_line: bool) -> String {
    if multi_line {
        r#"<w:text w:multiLine="1"/>"#.to_owned()
    } else {
        "<w:text/>".to_owned()
    }
}

/// A date picker in the Word format `format` and the language `lid`, as Word writes it.
fn date_element(format: &str, lid: Option<&str>) -> String {
    let lid = lid.map_or(String::new(), |lid| {
        format!(r#"<w:lid w:val="{}"/>"#, esc(lid))
    });
    format!(
        r#"<w:date><w:dateFormat w:val="{}"/>{lid}<w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date>"#,
        esc(format)
    )
}

/// A list `name` (`w:dropDownList` or `w:comboBox`) of these items.
fn list_element(name: &str, items: &[String]) -> String {
    let items: String = items
        .iter()
        .map(|item| {
            let item = esc(item);
            format!(r#"<w:listItem w:displayText="{item}" w:value="{item}"/>"#)
        })
        .collect();
    format!("<{name}>{items}</{name}>")
}

/// The `xml` of a part with the marks that start at `starts` taken off: a tagged
/// checkbox loses its mark, any other control is replaced by what it holds. The last
/// mark goes first, so the starts of the others stay right.
fn take_off(mut xml: String, mut starts: Vec<usize>) -> Result<String, Error> {
    starts.sort_unstable();
    starts.dedup();
    for start in starts.into_iter().rev() {
        let root = parse(&xml)?;
        let Some(sdt) = root
            .descendants()
            .into_iter()
            .find(|e| e.name == "w:sdt" && e.span.start == start)
        else {
            continue;
        };
        let edits = if is_checkbox(sdt) {
            unmark_box(sdt)
        } else {
            unwrap(&root, sdt, &xml)
        };
        xml = splice(&xml, edits);
    }
    Ok(xml)
}

/// The edits that take the tag, title and appearance off a tagged checkbox.
fn unmark_box(sdt: &Element) -> Vec<Edit> {
    let Some(pr) = sdt.child("w:sdtPr") else {
        return Vec::new();
    };
    ["w:tag", "w:alias", "w15:appearance"]
        .into_iter()
        .filter_map(|name| pr.child(name))
        .map(|element| (element.span.clone(), String::new()))
        .collect()
}

/// The edit that replaces the control `sdt` with what it holds, joining its first and
/// last runs with the runs next to it when marking split them: same tag and properties,
/// text only.
fn unwrap(root: &Element, sdt: &Element, xml: &str) -> Vec<Edit> {
    let Some(content) = sdt.child("w:sdtContent") else {
        return Vec::new();
    };
    let Some(parent) = parent_of(root, sdt) else {
        return Vec::new();
    };
    let index = parent.children.iter().position(|c| c.span == sdt.span);
    let previous = index
        .and_then(|i| i.checked_sub(1))
        .map(|i| &parent.children[i])
        .filter(|p| p.span.end == sdt.span.start);
    let next = index
        .and_then(|i| parent.children.get(i + 1))
        .filter(|n| n.span.start == sdt.span.end);
    let first = content.children.first();
    let last = content.children.last();
    let left = previous.zip(first).and_then(|(a, b)| joined(&[a, b], xml));
    let right = last.zip(next).and_then(|(a, b)| joined(&[a, b], xml));
    if let (Some(_), Some(_), [only]) = (&left, &right, content.children.as_slice())
        && let Some(run) = joined(&[previous.expect("left"), only, next.expect("right")], xml)
    {
        return vec![(
            previous.expect("left").span.start..next.expect("right").span.end,
            run,
        )];
    }
    let (mut from, mut to) = (sdt.span.clone(), content.inner.clone());
    let mut out = String::new();
    if let (Some(run), Some(previous), Some(first)) = (&left, previous, first) {
        from.start = previous.span.start;
        to.start = first.span.end;
        out.push_str(run);
    }
    let mut tail = String::new();
    if let (Some(run), Some(next), Some(last)) = (&right, next, last)
        && last.span.start >= to.start
    {
        from.end = next.span.end;
        to.end = last.span.start;
        tail.push_str(run);
    }
    out.push_str(&xml[to.start..to.end.max(to.start)]);
    out.push_str(&tail);
    vec![(from, out)]
}

/// The runs `runs` as one run, when each holds only text, with the same tag and
/// properties.
fn joined(runs: &[&Element], xml: &str) -> Option<String> {
    let mut head = None;
    let mut text = String::new();
    for run in runs {
        if run.name != "w:r" {
            return None;
        }
        let content: Vec<&Element> = run.children.iter().filter(|c| c.name != "w:rPr").collect();
        let [t] = content.as_slice() else {
            return None;
        };
        if t.name != "w:t" {
            return None;
        }
        let rpr = run.child("w:rPr").map_or("", |r| r.raw(xml));
        let this = format!("{}{rpr}", &xml[run.span.start..run.inner.start]);
        if head.get_or_insert_with(|| this.clone()) != &this {
            return None;
        }
        text.push_str(&t.text(xml));
    }
    Some(format!("{}{}</w:r>", head?, text_element(&text)))
}

/// The element whose child is `child`.
fn parent_of<'e>(root: &'e Element, child: &Element) -> Option<&'e Element> {
    let mut element = root;
    loop {
        if element.children.iter().any(|c| c.span == child.span) {
            return Some(element);
        }
        element = element
            .children
            .iter()
            .find(|c| contains(&c.span, &child.span))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_offsets_skip_entities() {
        assert_eq!(raw_offset("a&amp;b", 1), 1);
        assert_eq!(raw_offset("a&amp;b", 2), 6);
        assert_eq!(raw_offset("é&lt;", 2), 2);
        assert_eq!(raw_offset("é&lt;", 3), 6);
    }

    #[test]
    fn tpl_29_unwrapping_joins_the_runs_marking_split() {
        let xml = r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : </w:t></w:r><w:sdt><w:sdtPr><w:tag w:val="formwork:version"/></w:sdtPr><w:sdtContent><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">x.</w:t></w:r><w:r><w:t>yz</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t xml:space="preserve"> end</w:t></w:r></w:p>"#;
        let out = take_off(xml.to_owned(), vec![xml.find("<w:sdt>").unwrap()]).unwrap();
        assert_eq!(
            out,
            r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Version : x.</w:t></w:r><w:r><w:t xml:space="preserve">yz end</w:t></w:r></w:p>"#
        );
        // A whole run inside: one run again.
        let xml = r#"<w:p><w:r><w:t>a</w:t></w:r><w:sdt><w:sdtPr><w:tag w:val="formwork:x"/></w:sdtPr><w:sdtContent><w:r><w:t>b</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t>c</w:t></w:r></w:p>"#;
        let out = take_off(xml.to_owned(), vec![xml.find("<w:sdt>").unwrap()]).unwrap();
        assert_eq!(
            out,
            r#"<w:p><w:r><w:t xml:space="preserve">abc</w:t></w:r></w:p>"#
        );
    }
}
