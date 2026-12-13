//! The places of a template that a field can target, and where the targets of one
//! template are in another (SPEC §10, V3 D10, TPL-20).
//!
//! Places come from the parts `inspect` scans: the cover (the main document outside the
//! replaced body and the version table samples), the headers and the footers.

use std::collections::BTreeMap;
use std::ops::Range;

use formwork_core::profile::Target;
use formwork_core::{Error, Profile};
use serde::Serialize;

use super::checkbox::same_text;
use super::fill::{find_placeholders, holds_no_text};
use super::inspect::{
    PLACEHOLDER, ScannedPart, TextKind, date_format_of, kept_paragraphs, label, label_above, scan,
};
use super::xml::parse;
use super::xml::{
    CONTROL_MARK, ControlKind, Element, MARK_PREFIX, Paragraph, collapse, control_name, fields,
    is_checkbox, split_index,
};
use super::{BODY_TAG, BODY_TEXT, checkbox, props, toc};
use crate::package::Package;

/// Longest plain text offered as a place, in characters: a fixed text such as
/// "Diffusion restreinte", not a paragraph of prose.
const MAX_TEXT: usize = 60;

/// A place of a template that a field can target (D10).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    /// The target a field gives to write there, e.g. `text:Prénom NOM#2`, or
    /// `cc:formwork:signature#2` for the second of several controls with that mark.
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
    /// A content control that is a drop-down list (`w:dropDownList`): it holds one item,
    /// so a field with several values gets only the first there (TPL-41).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drop_down: bool,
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
            // A mark on several controls has a place for each, `formwork:<key>#n`; the
            // target without `#n` reaches them all.
            (Target::ContentControl(mine), Target::ContentControl(name)) => {
                mine == name || (split_index(mine).1.is_some() && split_index(mine).0 == name)
            }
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
    Ok(parsed
        .located(&scan.proposal)
        .into_iter()
        .map(|located| located.place)
        .collect())
}

/// Where a target of an old template is in a new one ([`match_targets`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MatchedTarget {
    /// The target in the new template.
    pub target: Target,
    /// Found at the same position, not by its text: the new template is the same document
    /// with other texts, such as a translation (TPL-22).
    pub by_position: bool,
    /// For a checkbox group or drop-down list found by position: its options, in order.
    pub options: Vec<String>,
    /// For a date found by position: the format its new text shows, as `inspect` gives it.
    pub format: Option<String>,
}

impl MatchedTarget {
    /// A target found by its text.
    fn same(target: Target) -> Self {
        Self {
            target,
            by_position: false,
            options: Vec::new(),
            format: None,
        }
    }
}

/// Where each target of the `old` template is in the `new` one: the same target, a
/// `text:…#n` whose occurrence moved, the place at the same position (TPL-22), or `None`
/// when the new template lacks it (TPL-20).
///
/// A moved occurrence is found by its surrounding text, as WRD-11 reads values back: the
/// paragraph text around it, else the label next to it, in the same kind of part. A
/// property target is also found when the new template defines the property. Texts are
/// counted as filling counts them: where a text overlaps a `text:` target of `filled`
/// (the targets a conversion fills), the longest one takes the text, so a text found only
/// inside a longer filled text is lost.
///
/// A `text:`, `choice:` or drop-down `cc:` target the new template lacks is then looked for at the same
/// position ([`Position`]): a text of the same kind ([`TextKind`]), or a checkbox group
/// or drop-down list with as many options, that no other target reaches. It is found only when there is
/// exactly one such place for each place of the target. A text of no placeholder kind
/// ([`TextKind::Other`]) is looked for only in table cells.
pub(crate) fn match_targets(
    old: &[u8],
    new: &[u8],
    targets: &[Target],
    filled: &[Target],
) -> Result<Vec<Option<MatchedTarget>>, Error> {
    let old_scan = Scan::new(old)?;
    let new_scan = Scan::new(new)?;
    let (old_roots, new_roots) = (old_scan.roots()?, new_scan.roots()?);
    let old_parsed = Parsed::new(&old_scan.parts, &old_roots);
    let new_parsed = Parsed::new(&new_scan.parts, &new_roots);
    let located = new_parsed.located(&new_scan.proposal);
    let places: Vec<&Place> = located.iter().map(|l| &l.place).collect();
    let texts: Vec<&str> = filled
        .iter()
        .filter_map(|target| match target {
            Target::Text { placeholder, .. } => Some(placeholder.as_str()),
            _ => None,
        })
        .collect();
    // Opened for the first property target only: the scans read the parts they need.
    let mut new_package = None;
    let mut found = Vec::new();
    for target in targets {
        let exists = places.iter().any(|place| place.is_target_of(target));
        found.push(match target {
            Target::Text {
                placeholder,
                occurrence: Some(n),
            } => moved(&old_parsed, &new_parsed, placeholder, *n, &texts),
            Target::Text { placeholder, .. } => {
                let any = !new_parsed.occurrences(placeholder, &texts).is_empty();
                any.then(|| target.clone())
            }
            // Formwork writes a standard property into any template: it is never lost.
            Target::Property(name) if props::Standard::of(name).is_some() => Some(target.clone()),
            Target::Property(name) => {
                let package = match &new_package {
                    Some(package) => package,
                    None => new_package.insert(Package::open(new)?),
                };
                let defined = props::property(package, name)?.is_some();
                (exists || defined).then(|| target.clone())
            }
            _ => exists.then(|| target.clone()),
        });
    }
    let old_located = old_parsed.located(&old_scan.proposal);
    let mut used: Vec<Target> = found.iter().flatten().cloned().collect();
    let mut matched = Vec::new();
    for (target, found) in targets.iter().zip(found) {
        let Some(target) = found.map(MatchedTarget::same).or_else(|| {
            let at = Positions {
                old: &old_parsed,
                old_places: &old_located,
                new: &new_parsed,
                new_places: &located,
                texts: &texts,
                used: &used,
            };
            // The same target is no match: it was found, only not at its old occurrence.
            at.matched(target).map(|matched| {
                if matched.target == *target {
                    MatchedTarget::same(matched.target)
                } else {
                    matched
                }
            })
        }) else {
            matched.push(None);
            continue;
        };
        used.push(target.target.clone());
        matched.push(Some(target));
    }
    Ok(matched)
}

/// Where a paragraph is in its template, whatever its text (TPL-22): its part (the kind,
/// then the rank among the parts of that kind), its table cell (the table among those of
/// the part, the row, the cell) and its rank among the paragraphs of that cell, or outside
/// a table its rank among the paragraphs outside tables, with its paragraph style. Only
/// the paragraphs `inspect` scans count.
#[derive(Debug, PartialEq)]
struct Position {
    part: PlacePart,
    rank: usize,
    cell: Option<[usize; 3]>,
    paragraph: usize,
    style: Option<String>,
}

/// What finding a target at the same position compares: the old and new templates with
/// their places, the texts a conversion fills, and the targets already found.
struct Positions<'a> {
    old: &'a Parsed<'a>,
    old_places: &'a [Located],
    new: &'a Parsed<'a>,
    new_places: &'a [Located],
    texts: &'a [&'a str],
    used: &'a [Target],
}

impl Positions<'_> {
    /// The target of the new template at the position of `target` in the old one.
    fn matched(&self, target: &Target) -> Option<MatchedTarget> {
        match target {
            Target::Text {
                placeholder,
                occurrence,
            } => self.text(placeholder, *occurrence),
            Target::Choice(_) | Target::ContentControl(_) => self.choice(target),
            _ => None,
        }
    }

    /// A `text:` target: each of its occurrences has one place at its position, all of
    /// them one target.
    fn text(&self, text: &str, occurrence: Option<usize>) -> Option<MatchedTarget> {
        let all = self.old.occurrences(text, self.texts);
        let olds = match occurrence {
            Some(n) => vec![*all.get(n - 1)?],
            None => all,
        };
        let kind = TextKind::of(text);
        let mut places = Vec::new();
        for (part, index, _) in olds {
            let at = self.old.position(part, index)?;
            // A fixed text outside a table is too easily another one: one paragraph more
            // before it shifts its rank onto a neighbour.
            if kind == TextKind::Other && at.cell.is_none() {
                return None;
            }
            let fitting = |place: &Place| {
                matches!(place.kind, PlaceKind::Placeholder | PlaceKind::Text)
                    && TextKind::of(&place.text) == kind
            };
            places.push(self.only(&at, fitting)?);
        }
        let first = places.first()?;
        let target = match places.as_slice() {
            [only] => only.place.target.clone(),
            // Every occurrence of one text: the target without `#n`.
            _ if places.iter().all(|p| p.place.text == first.place.text)
                && self.new.occurrences(&first.place.text, &[]).len() == places.len() =>
            {
                Target::Text {
                    placeholder: first.place.text.clone(),
                    occurrence: None,
                }
            }
            _ => return None,
        };
        let format = (kind == TextKind::Date)
            .then(|| date_format_of(&first.place.text))
            .flatten();
        Some(MatchedTarget {
            target,
            by_position: true,
            options: Vec::new(),
            format,
        })
    }

    /// A `choice:` or drop-down `cc:` target: the checkbox group or drop-down list at its
    /// position, with as many options. A checkbox group and a drop-down list can take each
    /// other's place.
    fn choice(&self, target: &Target) -> Option<MatchedTarget> {
        let [old] = self
            .old_places
            .iter()
            .filter(|l| !l.options.is_empty() && l.place.is_target_of(target))
            .collect::<Vec<_>>()[..]
        else {
            return None;
        };
        let (part, index) = old.at?;
        let at = self.old.position(part, index)?;
        let fitting = |place: &Place| matches!(place.kind, PlaceKind::Choice | PlaceKind::Control);
        let new = self.only(&at, fitting)?;
        (new.options.len() == old.options.len()).then(|| MatchedTarget {
            target: new.place.target.clone(),
            by_position: true,
            options: new.options.clone(),
            format: None,
        })
    }

    /// The only place of the new template at position `at` that `fitting` accepts and no
    /// target found already reaches.
    fn only(&self, at: &Position, fitting: impl Fn(&Place) -> bool) -> Option<&Located> {
        let mut candidates = self.new_places.iter().filter(|l| {
            fitting(&l.place)
                && !self.used.iter().any(|t| l.place.is_target_of(t))
                && l.at
                    .and_then(|(part, index)| self.new.position(part, index))
                    .is_some_and(|position| position == *at)
        });
        match (candidates.next(), candidates.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        }
    }
}

/// Occurrence `n` of `text` in the `old` template, found again in the `new` one: among
/// the occurrences with the same surroundings, the one at the same rank when both
/// templates have as many, else the only one. Occurrences are counted among `texts`
/// ([`Parsed::occurrences`]).
fn moved(old: &Parsed, new: &Parsed, text: &str, n: usize, texts: &[&str]) -> Option<Target> {
    let target = |n: usize| Target::Text {
        placeholder: text.to_owned(),
        occurrence: Some(n),
    };
    let old_all = old.occurrences(text, texts);
    let new_all = new.occurrences(text, texts);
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

/// A [`Place`] with where it is: the part and the kept paragraph of its text or of the
/// first box of its group or of its drop-down list (none for other controls and properties), and the options of a group or list.
struct Located {
    place: Place,
    at: Option<(usize, usize)>,
    options: Vec<String>,
}

impl Located {
    /// A place whose position does not count: a control or a property.
    fn unplaced(place: Place) -> Self {
        Self {
            place,
            at: None,
            options: Vec::new(),
        }
    }
}

/// A template read as `inspect` reads it.
struct Scan {
    parts: Vec<ScannedPart>,
    /// What `inspect` proposes, body start included.
    proposal: Profile,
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
        let (inspected, parts) = scan(template)?;
        Ok(Self {
            parts,
            proposal: inspected.value,
        })
    }

    fn roots(&self) -> Result<Vec<Element>, Error> {
        self.parts.iter().map(|part| parse(&part.xml)).collect()
    }
}

/// The parts of a [`Scan`], parsed, with what places need to know of each.
struct Parsed<'a> {
    parts: &'a [ScannedPart],
    roots: &'a [Element],
    /// The paragraphs of each part outside its skipped ranges.
    kept: Vec<Vec<Paragraph<'a>>>,
    /// What each part is: the main document is the cover.
    kinds: Vec<PlacePart>,
    /// The table of contents of each part, whose entries change at every conversion.
    tocs: Vec<Option<Range<usize>>>,
}

impl<'a> Parsed<'a> {
    fn new(parts: &'a [ScannedPart], roots: &'a [Element]) -> Self {
        let kinds = roots
            .iter()
            .enumerate()
            .map(|(index, root)| {
                let footer = root.children.iter().any(|e| e.name == "w:ftr");
                match (index, footer) {
                    (0, _) => PlacePart::Cover,
                    (_, true) => PlacePart::Footer,
                    (_, false) => PlacePart::Header,
                }
            })
            .collect();
        let tocs = parts
            .iter()
            .zip(roots)
            .map(|(part, root)| {
                toc::locate(root, &part.xml).map(|(_, first, last)| first.span.start..last.span.end)
            })
            .collect();
        Self {
            parts,
            roots,
            kept: kept_paragraphs(parts, roots),
            kinds,
            tocs,
        }
    }

    /// Every place, each target once, with where it is; `proposal` tells which ones
    /// `inspect` proposes.
    fn located(&self, proposal: &Profile) -> Vec<Located> {
        let mut places = Vec::new();
        let tags = self.mark_counts();
        let mut seen = BTreeMap::new();
        for part in 0..self.parts.len() {
            self.add_controls(part, &mut places, &tags, &mut seen);
            self.add_properties(part, &mut places);
            self.add_choices(part, &mut places);
        }
        self.add_texts(&mut places);
        for Located { place, .. } in &mut places {
            place.proposed = proposal
                .fields
                .values()
                .filter_map(|field| field.target.as_ref())
                .any(|target| place.is_target_of(target));
        }
        places
    }

    /// The content controls of a part that are places for text ([`text_controls`]).
    fn text_controls(&self, part: usize) -> Vec<(&Element, String)> {
        text_controls(&self.parts[part], &self.roots[part])
    }

    /// How many controls each mark `formwork:<key>` is on, over all the parts.
    fn mark_counts(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for part in 0..self.parts.len() {
            for (_, name) in self.text_controls(part) {
                if name.starts_with(MARK_PREFIX) {
                    *counts.entry(name).or_insert(0) += 1;
                }
            }
        }
        counts
    }

    /// The content controls that are places ([`Self::text_controls`]). A mark on several
    /// controls has one place for each, addressed `formwork:<key>#n` in document order
    /// (`tags` counts them, `seen` numbers them).
    fn add_controls(
        &self,
        part: usize,
        places: &mut Vec<Located>,
        tags: &BTreeMap<String, usize>,
        seen: &mut BTreeMap<String, usize>,
    ) {
        let xml = &self.parts[part].xml;
        for (sdt, name) in self.text_controls(part) {
            let text = sdt
                .child("w:sdtContent")
                .map(|content| collapse(&content.plain_text(xml)))
                .unwrap_or_default();
            let (name, occurrence) = if tags.get(&name).is_some_and(|&count| count > 1) {
                let n = seen.entry(name.clone()).or_insert(0);
                *n += 1;
                (format!("{name}#{n}"), *n)
            } else {
                (name, 1)
            };
            // A drop-down list is placed like a checkbox group: its options by position.
            let items = match ControlKind::of(sdt, xml) {
                ControlKind::DropDown(items) => Some(items),
                _ => None,
            };
            let place = self.place(part, Target::ContentControl(name), PlaceKind::Control);
            let place = Place {
                text,
                occurrence,
                label: self.label_left(part, sdt.span.start),
                drop_down: items.is_some(),
                ..place
            };
            let options = items.unwrap_or_default();
            let at = (!options.is_empty())
                .then(|| self.paragraph_at(part, sdt.span.start).map(|i| (part, i)))
                .flatten();
            push_new(places, Located { place, at, options });
        }
    }

    /// Document properties shown by a field (`DOCPROPERTY`, `TITLE`…).
    fn add_properties(&self, part: usize, places: &mut Vec<Located>) {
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
            let place = Place {
                text: collapse(&shown),
                label: self.label_left(part, at.span.start),
                ..place
            };
            push_new(places, Located::unplaced(place));
        }
    }

    /// Checkbox groups next to their label (TPL-06).
    fn add_choices(&self, part: usize, places: &mut Vec<Located>) {
        let paragraphs = &self.kept[part];
        for group in checkbox::groups(paragraphs, &self.parts[part].xml) {
            let options: Vec<String> = group.options.iter().map(|o| o.label.clone()).collect();
            let at = group.first_paragraph(paragraphs).map(|index| (part, index));
            let place = self.place(part, Target::Choice(group.label.clone()), PlaceKind::Choice);
            let place = Place {
                text: options.join(" · "),
                label: group.label,
                ..place
            };
            push_new(places, Located { place, at, options });
        }
    }

    /// The placeholders `inspect` detects, outside tagged controls (TPL-27), and the other
    /// short fixed texts: each occurrence is a place, numbered as `text:…#n` counts them.
    fn add_texts(&self, places: &mut Vec<Located>) {
        let mut found: Vec<(At, &str, PlaceKind)> = Vec::new();
        for (part, paragraphs) in self.kept.iter().enumerate() {
            for (index, paragraph) in paragraphs.iter().enumerate() {
                if paragraph.control.is_some() {
                    continue;
                }
                let text = paragraph.text.as_str();
                let placeholders: Vec<_> = PLACEHOLDER
                    .find_iter(text)
                    .filter(|m| {
                        m.as_str() != BODY_TEXT && paragraph.control_at(m.start()).is_none()
                    })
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
            let all = self.occurrences(text, &[]);
            let Some(n) = all.iter().position(|o| *o == at) else {
                continue;
            };
            let target = Target::Text {
                placeholder: text.to_owned(),
                occurrence: (all.len() > 1).then_some(n + 1),
            };
            let (part, index, offset) = at;
            places.push(Located {
                place: Place {
                    text: text.to_owned(),
                    occurrence: n + 1,
                    label: self.label_at(part, index, offset, text),
                    ..self.place(part, target, kind)
                },
                at: Some((part, index)),
                options: Vec::new(),
            });
        }
    }

    /// Whether a paragraph without placeholder offers its text as a place: short, not in
    /// the TOC, with no checkbox, no field (its text is computed) and no content control
    /// (its text is the control's place).
    fn is_fixed_text(&self, part: usize, paragraph: &Paragraph, text: &str) -> bool {
        let in_toc = self.tocs[part]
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
    /// Scanned with the `others` texts, as filling scans the texts of all its fields, an
    /// occurrence inside a longer one of them does not count.
    fn occurrences(&self, text: &str, others: &[&str]) -> Vec<At> {
        let scanned: Vec<&str> = std::iter::once(text)
            .chain(others.iter().copied())
            .collect();
        let mut all = Vec::new();
        for (part, paragraphs) in self.kept.iter().enumerate() {
            for (index, paragraph) in paragraphs.iter().enumerate() {
                for (at, k) in find_placeholders(&paragraph.text, &scanned) {
                    if scanned[k] == text {
                        all.push((part, index, at));
                    }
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
            part: self.kinds[part],
            before: before.to_owned(),
            after: after.to_owned(),
            label,
        }
    }

    /// The label `inspect` gives `text` at byte `at` of a kept paragraph: the cell above
    /// when the text fills its cell, else the line before it or the cell on its left. In
    /// the header row of the version table, its own cell ([`Parsed::header_label`]).
    fn label_at(&self, part: usize, index: usize, at: usize, text: &str) -> String {
        let (xml, root) = (&self.parts[part].xml, &self.roots[part]);
        let paragraphs = &self.kept[part];
        self.header_label(part, paragraphs[index].element.span.start)
            .or_else(|| label_above(root, xml, &paragraphs[index], text))
            .unwrap_or_else(|| label(paragraphs, index, at))
    }

    /// The text of the cell holding byte `at` when it is in the header row of the version
    /// table: each header cell names its own column, not the next one.
    fn header_label(&self, part: usize, at: usize) -> Option<String> {
        let header = self.parts[part].version_header.as_ref()?;
        if !header.contains(&at) {
            return None;
        }
        let cell = self.roots[part].enclosing("w:tc", at)?;
        Some(collapse(&cell.plain_text(&self.parts[part].xml)))
    }

    /// The kept paragraph of `part` holding byte `at`, else the next one.
    fn paragraph_at(&self, part: usize, at: usize) -> Option<usize> {
        let paragraphs = &self.kept[part];
        paragraphs
            .iter()
            .position(|p| p.element.span.contains(&at))
            .or_else(|| paragraphs.iter().position(|p| p.element.span.start >= at))
    }

    /// The label on the line before the element at byte `at`, or in the cell on its left;
    /// in the header row of the version table, its own cell.
    fn label_left(&self, part: usize, at: usize) -> String {
        if let Some(own) = self.header_label(part, at) {
            return own;
        }
        let paragraphs = &self.kept[part];
        let Some(index) = self.paragraph_at(part, at) else {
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

    /// The [`Position`] of the kept paragraph `index` of `part`.
    fn position(&self, part: usize, index: usize) -> Option<Position> {
        let (xml, root) = (&self.parts[part].xml, &self.roots[part]);
        let paragraphs = &self.kept[part];
        let paragraph = &paragraphs[index];
        let at = paragraph.element.span.start;
        let cell = match paragraph.scope.cell {
            Some(start) => {
                let table = root.enclosing("w:tbl", at)?;
                let row = root.enclosing("w:tr", at)?;
                let tables = root.descendants().into_iter().filter(|e| e.name == "w:tbl");
                Some([
                    tables.into_iter().position(|t| t.span == table.span)?,
                    table
                        .children_named("w:tr")
                        .position(|r| r.span == row.span)?,
                    row.children_named("w:tc")
                        .position(|c| c.span.start == start)?,
                ])
            }
            None => None,
        };
        let same_block = |p: &&Paragraph| p.scope.cell == paragraph.scope.cell;
        Some(Position {
            part: self.kinds[part],
            rank: self.kinds[..part]
                .iter()
                .filter(|kind| **kind == self.kinds[part])
                .count(),
            cell,
            paragraph: paragraphs[..index].iter().filter(same_block).count(),
            style: paragraph
                .element
                .child("w:pPr")
                .and_then(|pr| pr.child_val(xml, "w:pStyle")),
        })
    }

    /// A place of `part` with its target and kind; the caller fills the rest.
    fn place(&self, part: usize, target: Target, kind: PlaceKind) -> Place {
        Place {
            target,
            kind,
            part: self.kinds[part],
            text: String::new(),
            occurrence: 1,
            label: String::new(),
            proposed: false,
            drop_down: false,
        }
    }
}

/// The content controls of a part that are places for text: with a tag or title, but not
/// checkboxes, the body marker, nor those that are no place for text: around checkboxes (a
/// group's mark), around other controls, or a repeating section (TPL-24). With their
/// names. Marking numbers `cc:formwork:<key>#n` over the same controls.
pub(super) fn text_controls<'a>(
    part: &ScannedPart,
    root: &'a Element,
) -> Vec<(&'a Element, String)> {
    root.descendants()
        .into_iter()
        .filter(|e| e.name == "w:sdt" && part.keeps(e.span.start))
        .filter(|sdt| !is_checkbox(sdt) && !holds_no_text(sdt, &part.xml))
        .filter_map(|sdt| {
            Some((
                sdt,
                control_name(sdt, &part.xml).filter(|name| name != BODY_TAG)?,
            ))
        })
        .collect()
}

/// Adds `located` unless a place with its target is listed: a control, property or group
/// found in several parts is one target.
fn push_new(places: &mut Vec<Located>, located: Located) {
    if !places
        .iter()
        .any(|l| l.place.target == located.place.target)
    {
        places.push(located);
    }
}
