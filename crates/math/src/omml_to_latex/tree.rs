//! Walking the OMML tree: the children of an element, their names and attributes, and the
//! property elements.
//! Part of the converter described by the module above it, which lists its sources.

use std::borrow::Cow;
use std::collections::HashSet;

use quick_xml::escape::unescape;
use quick_xml::events::{BytesRef, BytesStart, Event};

use super::structures::{
    accent, bar, boxed_expression, delimited, eq_arr, fill, fraction, func, group_chr, lim,
    lim_low, lim_upp, matrix, nary, pre_scripts, radical, scripts,
};
use super::text::run;
use super::{Xml, math_content, xml_error};
use crate::Refused;
use crate::latex_dict::{SUB_TEMPLATE, SUP_TEMPLATE};

/// Converts the element just opened, `name` being its local name, up to its end tag.
pub(super) fn element(reader: &mut Xml, name: &str) -> Result<String, Refused> {
    match name {
        // Containers, and the revision marks Word puts around inserted runs.
        "oMath" | "e" | "num" | "den" | "deg" | "mr" | "ins" => math_content(reader),
        "sSub" | "sSup" | "sSubSup" => scripts(reader),
        "sub" => Ok(fill(SUB_TEMPLATE, &[("{0}", &math_content(reader)?)])),
        "sup" => Ok(fill(SUP_TEMPLATE, &[("{0}", &math_content(reader)?)])),
        "r" => run(reader),
        "f" => fraction(reader),
        "rad" => radical(reader),
        "d" => delimited(reader),
        "acc" => accent(reader),
        "bar" => bar(reader),
        "nary" => nary(reader),
        "func" => func(reader),
        "groupChr" => group_chr(reader),
        "limLow" => lim_low(reader),
        "limUpp" => lim_upp(reader),
        "lim" => lim(reader),
        "m" => matrix(reader),
        "eqArr" => eq_arr(reader),
        "sPre" => pre_scripts(reader),
        "box" => boxed_expression(reader),
        // A phantom: invisible content that takes space (litchi's `MathNode::Phantom`).
        "phant" => Ok(format!("\\phantom{{{}}}", math_content(reader)?)),
        // A box drawn around the content (litchi's `MathNode::BorderBox`).
        "borderBox" => Ok(format!("\\boxed{{{}}}", math_content(reader)?)),
        // Deleted revisions are not part of the equation.
        "del" | "moveFrom" => skip(reader),
        name if name.ends_with("Pr") => skip(reader),
        name => {
            if math_content(reader)?.is_empty() {
                Ok(String::new())
            } else {
                Err(Refused::new(format!("unsupported OMML element {name}")))
            }
        }
    }
}

/// Skips the rest of the element just opened.
pub(super) fn skip(reader: &mut Xml) -> Result<String, Refused> {
    let mut depth = 1_usize;
    while depth > 0 {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(String::new())
}

/// A child element of a math structure (`m:f`, `m:nary`…).
pub(super) struct Child<'a> {
    /// The local name, without prefix.
    pub(super) name: String,
    /// The start tag, for its attributes.
    pub(super) start: BytesStart<'a>,
    /// Whether it is an empty element (`<m:e/>`), with nothing more to read.
    pub(super) empty: bool,
}

impl Child<'_> {
    /// Converts the child's content.
    pub(super) fn content(&self, reader: &mut Xml) -> Result<String, Refused> {
        if self.empty {
            Ok(String::new())
        } else {
            math_content(reader)
        }
    }

    /// Reads the child as a property element (`m:fPr`…) into `pr`.
    pub(super) fn props(&self, reader: &mut Xml, pr: &mut PrProps) -> Result<(), Refused> {
        apply_pr_attrs(&self.start, pr);
        if !self.empty {
            fill_pr(reader, pr)?;
        }
        Ok(())
    }

    /// Reads a child the structure does not expect: skipped when it is empty or a property
    /// element, refused when it holds content.
    pub(super) fn other(&self, reader: &mut Xml) -> Result<(), Refused> {
        if self.empty || element(reader, &self.name)?.is_empty() {
            Ok(())
        } else {
            Err(Refused::new(format!(
                "unexpected OMML element {}",
                self.name
            )))
        }
    }
}

/// Calls `f` on each child element of a math structure, as [`each_child`] does, and
/// refuses a child that comes twice (two `m:num`) unless its name is in `repeats`.
pub(super) fn each_part<'a>(
    reader: &mut Xml<'a>,
    repeats: &[&str],
    mut f: impl FnMut(&mut Xml<'a>, Child<'a>) -> Result<(), Refused>,
) -> Result<(), Refused> {
    let mut seen = HashSet::new();
    each_child(reader, |reader, child| {
        if !repeats.contains(&child.name.as_str()) && !seen.insert(child.name.clone()) {
            return Err(Refused::new(format!(
                "repeated OMML element {}",
                child.name
            )));
        }
        f(reader, child)
    })
}

/// Calls `f` on each child element of the element just opened, up to its end tag. `f`
/// reads the child through [`Child::content`], [`Child::props`] or [`Child::other`].
/// Text between the children of a structure has no place in OMML: it is refused, not
/// dropped; the white space that indents the XML is skipped.
pub(super) fn each_child<'a>(
    reader: &mut Xml<'a>,
    mut f: impl FnMut(&mut Xml<'a>, Child<'a>) -> Result<(), Refused>,
) -> Result<(), Refused> {
    loop {
        let (start, empty) = match reader.read_event().map_err(xml_error)? {
            Event::Start(start) => (start, false),
            Event::Empty(start) => (start, true),
            Event::End(_) | Event::Eof => return Ok(()),
            Event::Text(t) if !t.trim().is_empty() => {
                return Err(Refused::new("text between the children of a structure"));
            }
            Event::GeneralRef(_) | Event::CData(_) => {
                return Err(Refused::new("text between the children of a structure"));
            }
            _ => continue,
        };
        let name = local_name(&start);
        f(reader, Child { name, start, empty })?;
    }
}

// ---------------------------------------------------------------------------
// OMML element handlers
// ---------------------------------------------------------------------------

/// Parsed properties from an `<m:xxxPr>` element.
///
/// A property can sit on the Pr element itself (`<m:dPr m:begChr="["/>`, common in
/// Word) or on a child with `m:val` (`<m:dPr><m:begChr m:val="["/></m:dPr>`, the
/// form Formwork writes); both are read.
#[derive(Default)]
pub(super) struct PrProps {
    /// Raw `chr` attribute value.
    pub(super) chr: Option<String>,
    /// Raw `pos` attribute value.
    pub(super) pos: Option<String>,
    /// Raw `begChr` attribute value.
    pub(super) beg_chr: Option<String>,
    /// Raw `endChr` attribute value.
    pub(super) end_chr: Option<String>,
    /// Raw `type` attribute value.
    pub(super) typ: Option<String>,
    /// Raw `sepChr` attribute value (separator between the elements of a delimiter).
    pub(super) sep_chr: Option<String>,
    /// Raw `limLoc` attribute value (n-ary limits: `undOvr` or `subSup`).
    pub(super) lim_loc: Option<String>,
    /// Raw `subHide` attribute value (n-ary lower limit hidden).
    pub(super) sub_hide: Option<String>,
    /// Raw `supHide` attribute value (n-ary upper limit hidden).
    pub(super) sup_hide: Option<String>,
    /// Raw `opEmu` attribute value (box as an operator).
    pub(super) op_emu: Option<String>,
    /// Raw `mcJc` attribute value (horizontal alignment of a matrix column).
    pub(super) mc_jc: Option<String>,
}

/// Reads the children of a Pr element (`<m:begChr m:val="["/>`) into `pr`, up to its
/// end tag.
fn fill_pr(reader: &mut Xml, pr: &mut PrProps) -> Result<(), Refused> {
    each_child(reader, |reader, child| {
        if let Some(val) = attr_val(&child.start, "val") {
            apply_pr_field(pr, &child.name, val);
        }
        if !child.empty {
            skip(reader)?;
        }
        Ok(())
    })
}

/// Writes one property into `pr`; other names are ignored.
fn apply_pr_field(pr: &mut PrProps, tag: &str, val: String) {
    match tag {
        "chr" => pr.chr = Some(val),
        "pos" => pr.pos = Some(val),
        "begChr" => pr.beg_chr = Some(val),
        "endChr" => pr.end_chr = Some(val),
        "type" => pr.typ = Some(val),
        "sepChr" => pr.sep_chr = Some(val),
        "limLoc" => pr.lim_loc = Some(val),
        "subHide" => pr.sub_hide = Some(val),
        "supHide" => pr.sup_hide = Some(val),
        "opEmu" => pr.op_emu = Some(val),
        "mcJc" => pr.mc_jc = Some(val),
        _ => {}
    }
}

/// Reads the properties written as attributes of the Pr element (`<m:dPr m:begChr="["/>`).
fn apply_pr_attrs(e: &BytesStart, pr: &mut PrProps) {
    for attr in e.attributes().with_checks(false).flatten() {
        let key = attr.key.local_name().as_ref().to_owned();
        if let Ok(val) = unescape(&attr.value) {
            apply_pr_field(pr, &key, val.into_owned());
        }
    }
}

// ---------------------------------------------------------------------------
// Free helpers
// ---------------------------------------------------------------------------

/// The local name of an element, without its prefix (`m:`, `w:`…).
pub(super) fn local_name(e: &BytesStart) -> String {
    e.local_name().as_ref().to_owned()
}

/// The unescaped value of the attribute `m:<name>` or `<name>`.
pub(super) fn attr_val(e: &BytesStart, name: &str) -> Option<String> {
    let prefixed = format!("m:{name}");
    e.attributes()
        .with_checks(false)
        .flatten()
        .find_map(|attr| {
            let key = attr.key.as_ref();
            if key == prefixed || key == name {
                unescape(&attr.value).ok().map(Cow::into_owned)
            } else {
                None
            }
        })
}

/// The text of an entity or character reference (`&lt;`, `&#x2212;`).
pub(super) fn resolve_ref(e: &BytesRef) -> Result<String, Refused> {
    if let Some(c) = e.resolve_char_ref().map_err(xml_error)? {
        return Ok(c.to_string());
    }
    let name: &str = e;
    quick_xml::escape::resolve_predefined_entity(name)
        .map(str::to_owned)
        .ok_or_else(|| Refused::new(format!("unknown entity &{name};")))
}
