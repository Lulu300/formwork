//! Data-bound content controls whose copies and store no longer agree (TPL-38): LibreOffice
//! writes the copies back to the store, the last one winning, and ONLYOFFICE ignores the
//! bindings. When Formwork reads or exports such a file, it picks the edited value and
//! writes it into every copy and into the store of its own copy, never into the user's file.

use std::ops::Range;

use formwork_core::metadata::{EmbeddedMetadata, FieldRecord};
use formwork_core::profile::Target;
use formwork_core::{Error, Output, Warning, message};

use super::binding::{CORE_STORE_ID, Stores, bound_control_name, path_steps};
use super::fill::{holds_no_text, text_parts};
use super::props::text_part;
use super::xml::{
    Element, control_name, is_checkbox, parse, parse_outside, show_in_control, shown_text,
    shows_placeholder, splice,
};
use crate::package::Package;

/// One content control bound to a store node.
struct Copy {
    /// Index of its part in the parts [`sync`] reads.
    part: usize,
    /// Where the control starts in its part, to find it again.
    start: usize,
    /// The text it shows, trimmed; empty while it shows its placeholder.
    text: String,
    /// It shows its placeholder, so it holds no value: Word shows the stored one there.
    placeholder: bool,
    /// Its tag, else its title.
    name: Option<String>,
}

/// The copies of one store node, in document order: the body, then the headers and footers.
struct Node {
    /// The store id, upper case.
    store: String,
    /// The binding path, as the first copy writes it.
    xpath: String,
    /// The path's steps by local name and position, which every copy of the node shares.
    steps: Vec<(String, usize)>,
    /// How warnings name the field: the title, tag or path of the first copy.
    label: String,
    copies: Vec<Copy>,
    /// Every copy holds plain text that Formwork can compare and write.
    plain: bool,
}

/// Brings the bound copies of `package` and their stores into agreement, as SPEC §10 says
/// ("Bound copies out of sync"): each node out of sync gets the edited value in every copy
/// and in its store, with a TPL-38 warning when an edit decided it. Gives whether anything
/// changed.
pub(crate) fn sync(package: &mut Package) -> Result<Output<bool>, Error> {
    sync_outside(package, None)
}

/// [`sync`], leaving out the elements at `body` of the main document, if given: the body a
/// conversion wrote, which holds no bound control.
pub(crate) fn sync_outside(
    package: &mut Package,
    body: Option<Range<usize>>,
) -> Result<Output<bool>, Error> {
    let bound = |xml: &str| xml.contains("w:dataBinding");
    let mut body = body;
    let mut texts = Vec::new();
    for name in text_parts(package)? {
        // The main document comes first.
        let skip = body.take();
        let Some(xml) = package.part_str(&name) else {
            continue;
        };
        let holds = match &skip {
            Some(skip) => bound(&xml[..skip.start]) || bound(&xml[skip.end..]),
            None => bound(xml),
        };
        if holds {
            let xml = text_part(package, &name)?;
            let root = match skip {
                Some(skip) => parse_outside(&xml, skip)?,
                None => parse(&xml)?,
            };
            texts.push(BoundPart { name, xml, root });
        }
    }
    let mut warnings = Vec::new();
    if texts.is_empty() {
        return Ok(Output {
            value: false,
            warnings,
        });
    }
    let metadata = package.metadata()?;
    let mut stores = Stores::load(package)?;
    let mut writes: Vec<(usize, usize, String)> = Vec::new();
    let mut store_changed = false;
    for node in bound_nodes(&texts).iter().filter(|node| node.plain) {
        let Some(stored) = stores.get(&node.store, &node.xpath) else {
            continue;
        };
        let stored = stored.trim();
        let (value, warning) = choose(node, stored, metadata.as_ref());
        warnings.extend(warning);
        if value != stored {
            store_changed |= stores.set(&node.store, &node.xpath, &value);
        }
        let differing = node.copies.iter().filter(|copy| copy.text != value);
        writes.extend(differing.map(|copy| (copy.part, copy.start, value.clone())));
    }
    let changed = !writes.is_empty() || store_changed;
    let placeholder_style = match writes.is_empty() {
        true => None,
        false => package.find_style_id("Placeholder Text")?,
    };
    for (index, BoundPart { name, xml, root }) in texts.iter().enumerate() {
        let mine: Vec<&(usize, usize, String)> = writes.iter().filter(|w| w.0 == index).collect();
        if mine.is_empty() {
            continue;
        }
        let mut edits = Vec::new();
        for sdt in root.descendants().into_iter().filter(|e| e.name == "w:sdt") {
            if let Some((_, _, value)) = mine.iter().find(|w| w.1 == sdt.span.start) {
                edits.extend(show_in_control(
                    sdt,
                    xml,
                    value,
                    None,
                    placeholder_style.as_deref(),
                ));
            }
        }
        package.set_part(name, splice(xml, edits).into_bytes());
    }
    stores.save(package);
    Ok(Output {
        value: changed,
        warnings,
    })
}

/// A text part that holds bound content controls.
struct BoundPart {
    name: String,
    xml: String,
    root: Element,
}

/// The store nodes the content controls of `texts` are bound to, each with its copies. A
/// control whose binding names no store or a path Formwork cannot follow is left out:
/// there is nothing to compare it with.
fn bound_nodes(texts: &[BoundPart]) -> Vec<Node> {
    let mut nodes: Vec<Node> = Vec::new();
    for (part, BoundPart { xml, root, .. }) in texts.iter().enumerate() {
        for sdt in root.descendants().into_iter().filter(|e| e.name == "w:sdt") {
            let Some(binding) = sdt
                .child("w:sdtPr")
                .and_then(|pr| pr.child("w:dataBinding"))
            else {
                continue;
            };
            let (Some(store), Some(xpath)) = (
                binding.attr(xml, "w:storeItemID"),
                binding.attr(xml, "w:xpath"),
            ) else {
                continue;
            };
            let Some(steps) = path_steps(&xpath) else {
                continue;
            };
            let steps: Vec<(String, usize)> = (steps.into_iter())
                .map(|(local, position)| (local.to_owned(), position))
                .collect();
            let store = store.to_uppercase();
            let copy = Copy {
                part,
                start: sdt.span.start,
                text: shown_text(sdt, xml).trim().to_owned(),
                placeholder: shows_placeholder(sdt),
                name: control_name(sdt, xml),
            };
            let plain = holds_plain_text(sdt, xml);
            match (nodes.iter_mut()).find(|n| n.store == store && n.steps == steps) {
                Some(node) => {
                    node.plain &= plain;
                    node.copies.push(copy);
                }
                None => nodes.push(Node {
                    label: bound_control_name(sdt, xml, xpath.clone()),
                    store,
                    xpath,
                    steps,
                    copies: vec![copy],
                    plain,
                }),
            }
        }
    }
    nodes
}

/// Whether the bound control `sdt` holds plain text in one paragraph, cell or run, which
/// Formwork can compare with its store and write. A checkbox, a picture, a date picker
/// (Word stores the date in its own form, not as shown), a gallery, a control holding
/// other controls or several paragraphs is not.
pub(super) fn holds_plain_text(sdt: &Element, xml: &str) -> bool {
    let (Some(pr), Some(content)) = (sdt.child("w:sdtPr"), sdt.child("w:sdtContent")) else {
        return false;
    };
    let special = [
        "w:date",
        "w:picture",
        "w:docPartObj",
        "w:docPartList",
        "w:group",
    ];
    !is_checkbox(sdt)
        && !holds_no_text(sdt, xml)
        && special.iter().all(|name| pr.child(name).is_none())
        && content.find("w:sdt").is_none()
        && content.find("w:tbl").is_none()
        && content.child("w:tr").is_none()
        && content.children_named("w:p").count() <= 1
        && content.children_named("w:tc").count() <= 1
}

/// The value the copies and the store of `node` take, and the TPL-38 warning that goes
/// with it. The witnesses are the store and the copies that do not show their placeholder
/// (Word shows the stored value there), except in a file Formwork wrote:
/// for a field it recorded, only the copies it filled (others may still show the
/// template's text), and for a core property it did not record, only the store, which
/// it resets (TPL-12). When the witnesses agree, they win, silently. Otherwise the edited
/// values are those that differ from the value last written: the recorded one, else the
/// stored one. The first edited value wins, the copies in document order before the store,
/// and two of them give a warning naming each.
fn choose(
    node: &Node,
    stored: &str,
    metadata: Option<&EmbeddedMetadata>,
) -> (String, Option<Warning>) {
    let record = metadata.and_then(|metadata| recorded(node, &metadata.fields));
    let copies = node.copies.iter().filter(|copy| !copy.placeholder);
    let (old, mut witnesses): (&str, Vec<&str>) = match record {
        Some((record, name)) => (
            record.text.trim(),
            (copies.filter(|copy| copy.name.as_deref() == Some(name)))
                .map(|copy| copy.text.as_str())
                .collect(),
        ),
        None if metadata.is_some() && node.store == CORE_STORE_ID => (stored, Vec::new()),
        None => (stored, copies.map(|copy| copy.text.as_str()).collect()),
    };
    witnesses.push(stored);
    if witnesses.iter().all(|witness| *witness == stored) {
        return (stored.to_owned(), None);
    }
    let mut edited: Vec<&str> = Vec::new();
    for witness in witnesses {
        if witness != old && !edited.contains(&witness) {
            edited.push(witness);
        }
    }
    let quoted = |value: &str| format!("{value:?}");
    match edited.as_slice() {
        [] => (stored.to_owned(), None),
        [one] => (
            (*one).to_owned(),
            Some(Warning::new(message::tpl_38_synced(
                &node.label,
                quoted(old),
                quoted(one),
            ))),
        ),
        [first, ..] => {
            let values: Vec<String> = edited.iter().map(|value| quoted(value)).collect();
            let text = message::tpl_38_conflict(&node.label, values.join(", "), quoted(first));
            ((*first).to_owned(), Some(Warning::new(text)))
        }
    }
}

/// The record of the `cc:` field whose controls are copies of `node`, with their name.
fn recorded<'r>(node: &Node, fields: &'r [FieldRecord]) -> Option<(&'r FieldRecord, &'r str)> {
    fields.iter().find_map(|record| match &record.target {
        Target::ContentControl(name)
            if (node.copies.iter()).any(|copy| copy.name.as_deref() == Some(name)) =>
        {
            Some((record, name.as_str()))
        }
        _ => None,
    })
}
