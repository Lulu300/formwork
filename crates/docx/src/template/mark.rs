//! Marks the fields of a template (STUDY-74, TPL-28, TPL-29): each place a field fills
//! gets an invisible content control tagged `formwork:<key>`, so that the field is found
//! by its tag whatever the language or the version of the template. Marks are run-level
//! and single-level, since LibreOffice flattens the others, and the controls of other
//! tools are never touched. [`remark`] keeps the marks in step with the profile;
//! [`unmark`] takes them off.

mod control;
mod cut;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use formwork_core::front_matter::{field_date_format, ldml_to_word};
use formwork_core::message::Text;
use formwork_core::profile::{Field, Join, Target};
use formwork_core::{Error, FrontMatter, Output, Profile, Warning, message};

use self::control::{refresh, take_off, type_element};
use self::cut::cut;
use super::checkbox::{Group, Mark, same_text};
use super::fill::{find_placeholders, holds_no_text, text_parts, warn_once};
use super::inspect::{ScannedPart, kept_paragraphs, scan};
use super::places::text_controls;
use super::props::{full_tag, proofing_tags, related_part, text_part};
use super::xml::{
    ControlKind, Edit, Element, Ids, MARK_PREFIX, Paragraph, control_mark, control_name, fields,
    marked_key, parse, splice, split_index,
};
use super::{BODY_TAG, checkbox};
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
