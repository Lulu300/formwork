//! What the places of a field show in the document read back.

use std::cell::OnceCell;
use std::ops::Range;

use formwork_core::metadata::{FieldRecord, TextOccurrence};
use formwork_core::profile::Target;
use formwork_core::{Error, message};

use super::Reading;
use crate::package::Package;
use crate::template::fill::{holds_no_text, text_parts};
use crate::template::inspect::{cell_above, label};
use crate::template::xml::{
    Element, Paragraph, control_name, is_checkbox, paragraphs, parse, shows_placeholder,
};
use crate::template::{checkbox, props, toc};

/// The parts fields are read from (main document, headers, footers), with the generated
/// body of the main document, which is never searched.
pub(super) struct Document<'a> {
    package: &'a Package,
    /// The main document first, then the headers and footers.
    pub(super) parts: Vec<Part>,
    pub(super) body: Range<usize>,
}

/// The text of a part and its tree, parsed the first time a field needs it: all the
/// fields read from a part share one parse.
pub(super) struct Part {
    name: String,
    pub(super) xml: String,
    root: OnceCell<Element>,
}

impl Part {
    pub(super) fn new(name: String, xml: String) -> Self {
        Self {
            name,
            xml,
            root: OnceCell::new(),
        }
    }

    pub(super) fn root(&self) -> Result<&Element, Error> {
        if self.root.get().is_none() {
            let _ = self.root.set(parse(&self.xml)?);
        }
        Ok(self.root.get().expect("the tree was just set"))
    }
}

impl<'a> Document<'a> {
    pub(super) fn load(package: &'a Package, body: Range<usize>) -> Result<Self, Error> {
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
    pub(super) fn read(&self, record: &FieldRecord) -> Result<Vec<Reading>, Error> {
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
    pub(super) fn choices(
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
pub(super) fn controls<'p>(part: &'p Part, name: &str) -> Result<Vec<&'p Element>, Error> {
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
pub(super) fn control_text(sdt: &Element, xml: &str) -> String {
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
pub(super) fn fitting(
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
pub(super) fn label_of(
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
