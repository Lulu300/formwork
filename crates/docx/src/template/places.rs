//! The places of a template that a field can target, and where the targets of one
//! template are in another (SPEC §10, V3 D10, TPL-20).
//!
//! Places come from the parts `inspect` scans: the cover (the main document outside the
//! replaced body and the version table samples), the headers and the footers.

use std::ops::Range;

use formwork_core::profile::Target;
use formwork_core::{Error, Profile};
use serde::Serialize;

use super::fill::{find_placeholders, same_text, text_parts};
use super::inspect::{PLACEHOLDER, detect_version_table, inspect, label, label_above};
use super::xml::{CONTROL_MARK, Element, Paragraph, collapse, control_name, fields, is_checkbox};
use super::xml::{paragraphs, parse};
use super::{BODY_TAG, BODY_TEXT, body_range, checkbox, heading_1_ids, props, toc};
use crate::package::Package;

/// Longest plain text offered as a place, in characters: a fixed text such as
/// "Diffusion restreinte", not a paragraph of prose.
const MAX_TEXT: usize = 60;

/// A place of a template that a field can target (D10).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    /// The target a field gives to write there, e.g. `text:Prénom NOM#2`.
    pub target: Target,
    /// What kind of place it is.
    pub kind: PlaceKind,
    /// The part of the template that holds it.
    pub part: PlacePart,
    /// What the template shows there: the text, the content of a control, the value a
    /// property field displays, or the options of a checkbox group joined with ` · `.
    pub text: String,
    /// 1-based position among the identical texts of the template, as `text:…#n` counts
    /// them; 1 for the other kinds.
    pub occurrence: usize,
    /// The label next to it, as `inspect` finds labels; empty when there is none.
    pub label: String,
    /// `inspect` proposes a field for it.
    pub proposed: bool,
}

/// The kind of a [`Place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    /// A content control with a tag or title (`cc:`).
    Control,
    /// A document property shown by a field (`prop:`).
    Property,
    /// A checkbox group next to its label (`choice:`).
    Choice,
    /// Placeholder text that `inspect` detects (`text:`).
    Placeholder,
    /// Any other short text (`text:`).
    Text,
}

/// The part of the template that holds a [`Place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacePart {
    /// The main document, before the body start.
    Cover,
    /// A header.
    Header,
    /// A footer.
    Footer,
}

impl Place {
    /// Whether a field with `target` writes to this place: the same target, or a `text:`
    /// target without `#n`, which fills every occurrence of its text.
    pub fn is_target_of(&self, target: &Target) -> bool {
        match (&self.target, target) {
            (
                Target::Text {
                    placeholder: mine, ..
                },
                Target::Text {
                    placeholder,
                    occurrence,
                },
            ) => mine == placeholder && occurrence.is_none_or(|n| n == self.occurrence),
            (Target::Choice(mine), Target::Choice(label)) => same_text(mine, label),
            (mine, target) => mine == target,
        }
    }
}

/// Every place of a template that a field can target, with the label next to it and
/// whether `inspect` proposes it. Controls, properties and checkbox groups come first,
/// then the texts in document order.
pub(crate) fn template_places(template: &[u8]) -> Result<Vec<Place>, Error> {
    let scan = Scan::new(template)?;
    let roots = scan.roots()?;
    let parsed = Parsed::new(&scan.parts, &roots);
    Ok(parsed.places(&scan.proposal))
}

/// Where each target of the `old` template is in the `new` one: the same target, a
/// `text:…#n` whose occurrence moved, or `None` when the new template lacks it (TPL-20).
///
/// A moved occurrence is found by its surrounding text, as WRD-11 reads values back: the
/// paragraph text around it, else the label next to it, in the same kind of part. A
/// property target is also found when the new template defines the property.
pub(crate) fn match_targets(
    old: &[u8],
    new: &[u8],
    targets: &[Target],
) -> Result<Vec<Option<Target>>, Error> {
    let old_scan = Scan::new(old)?;
    let new_scan = Scan::new(new)?;
    let (old_roots, new_roots) = (old_scan.roots()?, new_scan.roots()?);
    let old_parsed = Parsed::new(&old_scan.parts, &old_roots);
    let new_parsed = Parsed::new(&new_scan.parts, &new_roots);
    let places = new_parsed.places(&new_scan.proposal);
    let mut found = Vec::new();
    for target in targets {
        let exists = places.iter().any(|place| place.is_target_of(target));
        found.push(match target {
            Target::Text {
                placeholder,
                occurrence: Some(n),
            } => moved(&old_parsed, &new_parsed, placeholder, *n),
            Target::Text { placeholder, .. } => {
                let any = !new_parsed.occurrences(placeholder).is_empty();
                any.then(|| target.clone())
            }
            Target::Property(name) => {
                let defined = props::property(&new_scan.package, name)?.is_some();
                (exists || defined).then(|| target.clone())
            }
            _ => exists.then(|| target.clone()),
        });
    }
    Ok(found)
}

/// Occurrence `n` of `text` in the `old` template, found again in the `new` one: among
/// the occurrences with the same surroundings, the one at the same rank when both
/// templates have as many, else the only one.
fn moved(old: &Parsed, new: &Parsed, text: &str, n: usize) -> Option<Target> {
    let target = |n: usize| Target::Text {
        placeholder: text.to_owned(),
        occurrence: Some(n),
    };
    let old_all = old.occurrences(text);
    let new_all = new.occurrences(text);
    let Some(&mine) = old_all.get(n - 1) else {
        // Not in the old template either: only the count can tell.
        return (new_all.len() >= n).then(|| target(n));
    };
    let around = old.surroundings(mine, text);
    let old_fitting: Vec<_> = old_all
        .iter()
        .filter(|at| old.surroundings(**at, text) == around)
        .collect();
    let new_fitting: Vec<usize> = (0..new_all.len())
        .filter(|&k| new.surroundings(new_all[k], text) == around)
        .collect();
    let rank = old_fitting.iter().position(|at| **at == mine)?;
    let k = match new_fitting.as_slice() {
        fitting if fitting.len() == old_fitting.len() => fitting[rank],
        [only] => *only,
        _ => return None,
    };
    Some(target(k + 1))
}

/// A template read as `inspect` reads it.
struct Scan {
    package: Package,
    parts: Vec<Part>,
    /// What `inspect` proposes, body start included.
    proposal: Profile,
}

/// A part that fields can target, with what is never searched in it.
struct Part {
    kind: PlacePart,
    xml: String,
    /// The replaced body and the version table samples (main document only).
    skipped: Vec<Range<usize>>,
    /// The table of contents, whose entries change at every conversion.
    toc: Option<Range<usize>>,
}

/// Where a text occurs: part, paragraph among the kept ones, byte offset in its text.
type At = (usize, usize, usize);

/// What surrounds an occurrence of a text (WRD-11), trimmed.
#[derive(Debug, PartialEq)]
struct Surroundings {
    part: PlacePart,
    before: String,
    after: String,
    /// The label next to it, when the text fills its paragraph.
    label: String,
}

impl Scan {
    fn new(template: &[u8]) -> Result<Self, Error> {
        let proposal = inspect(template)?.value;
        let package = Package::open(template)?;
        let mut parts = Vec::new();
        for (index, name) in text_parts(&package)?.iter().enumerate() {
            let xml = props::text_part(&package, name)?;
            let root = parse(&xml)?;
            let footer = root.children.iter().any(|e| e.name == "w:ftr");
            let kind = match (index, footer) {
                (0, _) => PlacePart::Cover,
                (_, true) => PlacePart::Footer,
                (_, false) => PlacePart::Header,
            };
            let mut skipped = Vec::new();
            if index == 0 {
                let h1 = heading_1_ids(&package, &proposal)?;
                let body = body_range(&xml, proposal.body.start, &h1)?;
                skipped.extend(detect_version_table(&root, &xml, &body).map(|(_, rows)| rows));
                skipped.push(body);
            }
            let toc =
                toc::locate(&root, &xml).map(|(_, first, last)| first.span.start..last.span.end);
            parts.push(Part {
                kind,
                xml,
                skipped,
                toc,
            });
        }
        Ok(Self {
            package,
            parts,
            proposal,
        })
    }

    fn roots(&self) -> Result<Vec<Element>, Error> {
        self.parts.iter().map(|part| parse(&part.xml)).collect()
    }
}

impl Part {
    /// Whether byte `at` is outside the skipped ranges.
    fn keeps(&self, at: usize) -> bool {
        !self.skipped.iter().any(|range| range.contains(&at))
    }
}

/// The parts of a [`Scan`], parsed, with their paragraphs outside the skipped ranges.
struct Parsed<'a> {
    parts: &'a [Part],
    roots: &'a [Element],
    kept: Vec<Vec<Paragraph<'a>>>,
}

impl<'a> Parsed<'a> {
    fn new(parts: &'a [Part], roots: &'a [Element]) -> Self {
        let kept = parts
            .iter()
            .zip(roots)
            .map(|(part, root)| {
                paragraphs(root, &part.xml)
                    .into_iter()
                    .filter(|p| part.keeps(p.element.span.start))
                    .collect()
            })
            .collect();
        Self { parts, roots, kept }
    }

    /// Every place, each target once; `proposal` tells which ones `inspect` proposes.
    fn places(&self, proposal: &Profile) -> Vec<Place> {
        let mut places = Vec::new();
        for part in 0..self.parts.len() {
            self.add_controls(part, &mut places);
            self.add_properties(part, &mut places);
            self.add_choices(part, &mut places);
        }
        self.add_texts(&mut places);
        for place in &mut places {
            place.proposed = proposal
                .fields
                .values()
                .filter_map(|field| field.target.as_ref())
                .any(|target| place.is_target_of(target));
        }
        places
    }

    /// Content controls with a tag or title, but checkboxes and the body marker.
    fn add_controls(&self, part: usize, places: &mut Vec<Place>) {
        let xml = &self.parts[part].xml;
        let controls = self.roots[part]
            .descendants()
            .into_iter()
            .filter(|e| e.name == "w:sdt" && self.parts[part].keeps(e.span.start))
            .filter(|sdt| !is_checkbox(sdt));
        for sdt in controls {
            let Some(name) = control_name(sdt, xml).filter(|name| name != BODY_TAG) else {
                continue;
            };
            let text = sdt
                .child("w:sdtContent")
                .map(|content| collapse(&content.plain_text(xml)))
                .unwrap_or_default();
            let place = self.place(part, Target::ContentControl(name), PlaceKind::Control);
            push_new(
                places,
                Place {
                    text,
                    label: self.label_left(part, sdt.span.start),
                    ..place
                },
            );
        }
    }

    /// Document properties shown by a field (`DOCPROPERTY`, `TITLE`…).
    fn add_properties(&self, part: usize, places: &mut Vec<Place>) {
        let (xml, root) = (&self.parts[part].xml, &self.roots[part]);
        let complex = fields(root, xml).into_iter().map(|field| {
            let shown: String = field.result.iter().map(|run| run.plain_text(xml)).collect();
            (field.instr, field.begin, shown)
        });
        let simple = root
            .descendants()
            .into_iter()
            .filter(|e| e.name == "w:fldSimple")
            .filter_map(|e| Some((e.attr(xml, "w:instr")?, e, e.plain_text(xml))));
        for (instr, at, shown) in complex.chain(simple) {
            let Some(name) = props::displayed_property(&instr) else {
                continue;
            };
            if !self.parts[part].keeps(at.span.start) {
                continue;
            }
            let place = self.place(part, Target::Property(name), PlaceKind::Property);
            push_new(
                places,
                Place {
                    text: collapse(&shown),
                    label: self.label_left(part, at.span.start),
                    ..place
                },
            );
        }
    }

    /// Checkbox groups next to their label (TPL-06).
    fn add_choices(&self, part: usize, places: &mut Vec<Place>) {
        for group in checkbox::groups(&self.kept[part], &self.parts[part].xml) {
            let options: Vec<&str> = group.options.iter().map(|o| o.label.as_str()).collect();
            let place = self.place(part, Target::Choice(group.label.clone()), PlaceKind::Choice);
            push_new(
                places,
                Place {
                    text: options.join(" · "),
                    label: group.label,
                    ..place
                },
            );
        }
    }

    /// The placeholders `inspect` detects, outside tagged controls, and the other short
    /// fixed texts: each occurrence is a place, numbered as `text:…#n` counts them.
    fn add_texts(&self, places: &mut Vec<Place>) {
        let mut found: Vec<(At, &str, PlaceKind)> = Vec::new();
        for (part, paragraphs) in self.kept.iter().enumerate() {
            for (index, paragraph) in paragraphs.iter().enumerate() {
                if paragraph.scope.control {
                    continue;
                }
                let text = paragraph.text.as_str();
                let placeholders: Vec<_> = PLACEHOLDER
                    .find_iter(text)
                    .filter(|m| m.as_str() != BODY_TEXT)
                    .collect();
                for m in &placeholders {
                    found.push(((part, index, m.start()), m.as_str(), PlaceKind::Placeholder));
                }
                let fixed = text.trim();
                if placeholders.is_empty() && self.is_fixed_text(part, paragraph, fixed) {
                    let at = text.len() - text.trim_start().len();
                    found.push(((part, index, at), fixed, PlaceKind::Text));
                }
            }
        }
        for (at, text, kind) in found {
            let all = self.occurrences(text);
            let Some(n) = all.iter().position(|o| *o == at) else {
                continue;
            };
            let target = Target::Text {
                placeholder: text.to_owned(),
                occurrence: (all.len() > 1).then_some(n + 1),
            };
            let (part, index, offset) = at;
            places.push(Place {
                text: text.to_owned(),
                occurrence: n + 1,
                label: self.label_at(part, index, offset, text),
                ..self.place(part, target, kind)
            });
        }
    }

    /// Whether a paragraph without placeholder offers its text as a place: short, not in
    /// the TOC, with no checkbox, no field (its text is computed) and no content control
    /// (its text is the control's place).
    fn is_fixed_text(&self, part: usize, paragraph: &Paragraph, text: &str) -> bool {
        let in_toc = self.parts[part]
            .toc
            .as_ref()
            .is_some_and(|toc| toc.contains(&paragraph.element.span.start));
        let computed = paragraph.element.descendants().iter().any(|e| {
            matches!(
                e.name.as_str(),
                "w:fldChar" | "w:fldSimple" | "w:instrText" | "w:sdt"
            )
        });
        !text.is_empty()
            && text != BODY_TEXT
            && text.chars().count() <= MAX_TEXT
            && !text.contains(CONTROL_MARK)
            && !checkbox::has_box(text)
            && !in_toc
            && !computed
    }

    /// Where `text` occurs in the kept paragraphs, in the order `text:…#n` counts them.
    fn occurrences(&self, text: &str) -> Vec<At> {
        let mut all = Vec::new();
        for (part, paragraphs) in self.kept.iter().enumerate() {
            for (index, paragraph) in paragraphs.iter().enumerate() {
                for (at, _) in find_placeholders(&paragraph.text, &[text]) {
                    all.push((part, index, at));
                }
            }
        }
        all
    }

    /// The surroundings of the occurrence of `text` at `at`.
    fn surroundings(&self, (part, index, at): At, text: &str) -> Surroundings {
        let paragraph = &self.kept[part][index].text;
        let before = paragraph[..at].trim();
        let after = paragraph[at + text.len()..].trim();
        let label = if before.is_empty() && after.is_empty() {
            self.label_at(part, index, at, text)
        } else {
            String::new()
        };
        Surroundings {
            part: self.parts[part].kind,
            before: before.to_owned(),
            after: after.to_owned(),
            label,
        }
    }

    /// The label `inspect` gives `text` at byte `at` of a kept paragraph: the cell above
    /// when the text fills its cell, else the line before it or the cell on its left.
    fn label_at(&self, part: usize, index: usize, at: usize, text: &str) -> String {
        let (xml, root) = (&self.parts[part].xml, &self.roots[part]);
        let paragraphs = &self.kept[part];
        label_above(root, xml, &paragraphs[index], text)
            .unwrap_or_else(|| label(paragraphs, index, at))
    }

    /// The label on the line before the element at byte `at`, or in the cell on its left.
    fn label_left(&self, part: usize, at: usize) -> String {
        let paragraphs = &self.kept[part];
        let index = paragraphs
            .iter()
            .position(|p| p.element.span.contains(&at))
            .or_else(|| paragraphs.iter().position(|p| p.element.span.start >= at));
        let Some(index) = index else {
            return String::new();
        };
        let offset = paragraphs[index]
            .runs
            .iter()
            .filter(|run| run.element.span.start < at)
            .map(|run| run.range.end)
            .max()
            .unwrap_or(0);
        label(paragraphs, index, offset)
    }

    /// A place of `part` with its target and kind; the caller fills the rest.
    fn place(&self, part: usize, target: Target, kind: PlaceKind) -> Place {
        Place {
            target,
            kind,
            part: self.parts[part].kind,
            text: String::new(),
            occurrence: 1,
            label: String::new(),
            proposed: false,
        }
    }
}

/// Adds `place` unless a place with its target is listed: a control, property or group
/// found in several parts is one target.
fn push_new(places: &mut Vec<Place>, place: Place) {
    if !places.iter().any(|p| p.target == place.target) {
        places.push(place);
    }
}
