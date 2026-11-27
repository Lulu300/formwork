//! Modified for Formwork: comments and errors in English; a first pass refuses input
//! nested too deep, unclosed or with unknown entities, and more than one equation;
//! entity and character references and CDATA are read; the LaTeX written is safe to
//! embed (text `\`, `$`, `{`, `}` escaped, no stray attribute text, attribute values
//! mapped, never a newline); elements that hold content but are not understood or not
//! expected, repeated children, unknown accents and group characters, and content
//! outside the equation are refused rather than dropped or swapped; `m:sPre` is read; the
//! OMML defaults are applied (integral sign, separator of `m:d`, position of `m:bar`);
//! Word's upright function names are read; script bases are braced; templates are
//! filled in one pass. See CHANGES.md.
//!
//! OMML (Office Math Markup Language) to LaTeX converter.
//!
//! Recursive descent over `<m:oMath>` XML, producing a LaTeX string suitable
//! for inclusion in Markdown `$...$` or `$$...$$`.
//!
//! Ported from the Python `markitdown` project (`omml.py`), which itself was
//! adapted from [dwml](https://github.com/xiilei/dwml). The handling of phantoms,
//! border boxes and run styles follows [litchi](https://crates.io/crates/litchi)
//! (Apache-2.0). Sources and licences: NOTICE and the repository's THIRD_PARTY.md.

use std::collections::HashSet;

use quick_xml::Reader;
use quick_xml::events::{BytesRef, BytesStart, Event};

use super::latex_dict::{
    ACCENT_DEFAULT, ACCENTS, ALN, ARRAY_SPEC_TEMPLATE, BAR_POS_DEFAULT, BAR_POSITIONS,
    BIG_OPERATORS, BRK, CHARS, DELIMITER_DEFAULT_LEFT, DELIMITER_DEFAULT_RIGHT,
    DELIMITER_DEFAULT_SEPARATOR, DELIMITER_TEMPLATE, FRACTION_DEFAULT, FRACTION_STYLES, FUNC_NAMES,
    FUNC_PLACE, GROUP_CHR_DEFAULT, GROUP_POS_DEFAULT, LIM_ARROW_FROM, LIM_ARROW_TO,
    LIM_UPPER_TEMPLATE, LIMIT_FUNCTIONS, MATRIX_TEMPLATE, RADICAL_DEFAULT_TEMPLATE,
    RADICAL_DEG_TEMPLATE, SUB_TEMPLATE, SUP_TEMPLATE, TEXT_SYMBOLS, delimiter, group_char,
    run_style_command,
};
use crate::{Refused, is_xml_char};

/// The deepest element nesting read. Real equations stay far below; the limit keeps the
/// recursive descent well within a 2 MiB thread stack.
pub(crate) const MAX_DEPTH: usize = 256;

/// The default character of `m:nary` when `m:chr` is absent.
const NARY_DEFAULT_CHR: &str = "\u{222b}";

/// The reader over an in-memory OMML string.
type Xml<'a> = Reader<&'a [u8]>;

/// Converts an OMML XML string to a LaTeX string.
///
/// The input is one `<m:oMath>` element, bare or inside wrappers (`m:oMathPara`, a root
/// with namespace declarations), or a fragment of OMML elements. Content outside the
/// `m:oMath` (text, or an element after it) is refused, not ignored.
pub(crate) fn convert(omml: &str) -> Result<String, Refused> {
    if check(omml)? == 0 {
        return math_content(&mut Reader::from_str(omml));
    }
    let mut reader = Reader::from_str(omml);
    let mut latex = None;
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) if local_name(&e) == "oMath" => {
                latex = Some(math_content(&mut reader)?)
            }
            Event::Empty(e) if local_name(&e) == "oMath" => latex = Some(String::new()),
            // Properties of a wrapper (`m:oMathParaPr`) hold no content.
            Event::Start(e) if local_name(&e).ends_with("Pr") => {
                skip(&mut reader)?;
            }
            // A wrapper opens before the equation; an element after it is content.
            Event::Start(_) if latex.is_some() => {
                return Err(Refused::new("content after the m:oMath"));
            }
            Event::Text(t) if !t.decode().map_err(xml_error)?.trim().is_empty() => {
                return Err(Refused::new("text outside the m:oMath"));
            }
            Event::GeneralRef(_) | Event::CData(_) => {
                return Err(Refused::new("text outside the m:oMath"));
            }
            Event::Eof => return Ok(latex.unwrap_or_default()),
            _ => {}
        }
    }
}

/// Refuses, in one pass without recursion, what the converter must not see: elements
/// nested deeper than [`MAX_DEPTH`] (the descent would overflow the stack), an element
/// left open, an unknown entity, a malformed or repeated attribute and more than one
/// `m:oMath`. Returns the number of `m:oMath` elements, 0 or 1.
fn check(omml: &str) -> Result<usize, Refused> {
    let mut reader = Reader::from_str(omml);
    let mut depth = 0_usize;
    let mut equations = 0_usize;
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(Refused::new(format!(
                        "OMML nested deeper than {MAX_DEPTH} elements"
                    )));
                }
                equations += usize::from(local_name(&e) == "oMath");
                check_attributes(&e)?;
            }
            Event::Empty(e) => {
                equations += usize::from(local_name(&e) == "oMath");
                check_attributes(&e)?;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::GeneralRef(e) => {
                resolve_ref(&e)?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if depth > 0 {
        return Err(Refused::new("OMML element left open"));
    }
    if equations > 1 {
        return Err(Refused::new("more than one m:oMath"));
    }
    Ok(equations)
}

/// Refuses an element whose attributes cannot be read, or name one twice.
///
/// Here and below, attributes are read without quick-xml's duplicate check, which takes
/// quadratic time on a tag with many attributes (RUSTSEC-2026-0194); this pass checks
/// duplicates in linear time instead.
fn check_attributes(e: &BytesStart) -> Result<(), Refused> {
    let mut keys = HashSet::new();
    for attr in e.attributes().with_checks(false) {
        let attr = attr.map_err(|err| Refused::new(format!("OMML attribute error: {err}")))?;
        attr.unescape_value().map_err(xml_error)?;
        if !keys.insert(attr.key.as_ref().to_vec()) {
            return Err(Refused::new("repeated OMML attribute"));
        }
    }
    Ok(())
}

/// A malformed XML input.
fn xml_error(e: impl std::fmt::Display) -> Refused {
    Refused::new(format!("OMML XML parse error: {e}"))
}

// ---------------------------------------------------------------------------
// Recursive child processing
// ---------------------------------------------------------------------------

/// Converts the content of the current element, up to its end tag: math elements,
/// and any text outside runs.
fn math_content(reader: &mut Xml) -> Result<String, Refused> {
    let mut out = String::new();
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) => out.push_str(&element(reader, &local_name(&e))?),
            Event::Empty(e) => {
                if local_name(&e) == "brk" {
                    out.push_str(BRK);
                }
            }
            // Text outside `m:t` is kept, except the whitespace that indents the XML.
            Event::Text(t) => {
                let text = t.decode().map_err(xml_error)?;
                if !text.trim().is_empty() {
                    out.push_str(&text_to_latex(&text)?);
                }
            }
            Event::GeneralRef(e) => out.push_str(&text_to_latex(&resolve_ref(&e)?)?),
            Event::CData(c) => out.push_str(&text_to_latex(&c.decode().map_err(xml_error)?)?),
            Event::End(_) | Event::Eof => return Ok(out),
            _ => {}
        }
    }
}

/// Converts the element just opened, `name` being its local name, up to its end tag.
fn element(reader: &mut Xml, name: &str) -> Result<String, Refused> {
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
fn skip(reader: &mut Xml) -> Result<String, Refused> {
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
struct Child<'a> {
    /// The local name, without prefix.
    name: String,
    /// The start tag, for its attributes.
    start: BytesStart<'a>,
    /// Whether it is an empty element (`<m:e/>`), with nothing more to read.
    empty: bool,
}

impl Child<'_> {
    /// Converts the child's content.
    fn content(&self, reader: &mut Xml) -> Result<String, Refused> {
        if self.empty {
            Ok(String::new())
        } else {
            math_content(reader)
        }
    }

    /// Reads the child as a property element (`m:fPr`…) into `pr`.
    fn props(&self, reader: &mut Xml, pr: &mut PrProps) -> Result<(), Refused> {
        apply_pr_attrs(&self.start, pr);
        if !self.empty {
            fill_pr(reader, pr)?;
        }
        Ok(())
    }

    /// Reads a child the structure does not expect: skipped when it is empty or a property
    /// element, refused when it holds content.
    fn other(&self, reader: &mut Xml) -> Result<(), Refused> {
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
fn each_part<'a>(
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
/// Text between the children of a structure is not part of the equation.
fn each_child<'a>(
    reader: &mut Xml<'a>,
    mut f: impl FnMut(&mut Xml<'a>, Child<'a>) -> Result<(), Refused>,
) -> Result<(), Refused> {
    loop {
        let (start, empty) = match reader.read_event().map_err(xml_error)? {
            Event::Start(start) => (start, false),
            Event::Empty(start) => (start, true),
            Event::End(_) | Event::Eof => return Ok(()),
            _ => continue,
        };
        let name = local_name(&start);
        f(reader, Child { name, start, empty })?;
    }
}

// ---------------------------------------------------------------------------
// OMML element handlers
// ---------------------------------------------------------------------------

/// `<m:r>` -- text run. Maps each character through the symbol table and
/// escapes LaTeX special characters.
///
/// Consumes through the closing `</m:r>` tag (depth-tracked). Honors the
/// run style from `<m:rPr>`: `<m:sty>` (`p`/`b`/`i`/`bi`) and `<m:scr>`
/// (double-struck, script, ...) wrap the run text in the corresponding
/// LaTeX style command (`\mathrm{}`, `\mathbf{}`, ...).
fn run(reader: &mut Xml) -> Result<String, Refused> {
    let mut text = String::new();
    let mut in_text = false;
    let mut depth = 1_u32;
    let mut sty_cmd: Option<&'static str> = None;
    let mut scr_cmd: Option<&'static str> = None;
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) => {
                depth += 1;
                let tag = local_name(&e);
                if tag == "t" {
                    in_text = true;
                } else if tag == "sty" || tag == "scr" {
                    capture_run_style(&e, &tag, &mut sty_cmd, &mut scr_cmd);
                }
            }
            Event::Empty(e) => {
                let tag = local_name(&e);
                if tag == "sty" || tag == "scr" {
                    capture_run_style(&e, &tag, &mut sty_cmd, &mut scr_cmd);
                }
            }
            Event::Text(t) if in_text => text.push_str(&t.decode().map_err(xml_error)?),
            Event::GeneralRef(e) if in_text => text.push_str(&resolve_ref(&e)?),
            Event::CData(c) if in_text => text.push_str(&c.decode().map_err(xml_error)?),
            Event::End(_) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                in_text = false;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let content = text_to_latex(&text)?;
    if content.is_empty() {
        return Ok(content);
    }
    // `<m:scr>` says more than `<m:sty>` and wins over it.
    Ok(match scr_cmd.or(sty_cmd) {
        Some(cmd) => format!("{cmd}{{{content}}}"),
        None => content,
    })
}

/// `<m:f>` -- fraction. Extracts `<m:num>` and `<m:den>` children and
/// applies the fraction style from `<m:fPr>`.
fn fraction(reader: &mut Xml) -> Result<String, Refused> {
    let mut num = String::new();
    let mut den = String::new();
    let mut pr = PrProps::default();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "num" => num = child.content(reader)?,
            "den" => den = child.content(reader)?,
            "fPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let template = pr
        .typ
        .as_deref()
        .and_then(|t| FRACTION_STYLES.get(t))
        .map_or(FRACTION_DEFAULT, |s| *s);
    Ok(fill(template, &[("{num}", &num), ("{den}", &den)]))
}

/// `<m:rad>` -- radical (square root or n-th root).
fn radical(reader: &mut Xml) -> Result<String, Refused> {
    let mut text = String::new();
    let mut deg = String::new();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => text = child.content(reader)?,
            "deg" => deg = child.content(reader)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    Ok(if deg.is_empty() {
        fill(RADICAL_DEFAULT_TEMPLATE, &[("{text}", &text)])
    } else {
        fill(RADICAL_DEG_TEMPLATE, &[("{deg}", &deg), ("{text}", &text)])
    })
}

/// `<m:d>` -- delimiter (parentheses, brackets, etc.). Several `<m:e>` sit side by side,
/// with the separator character (`m:sepChr`, `|` by default) between them.
fn delimited(reader: &mut Xml) -> Result<String, Refused> {
    let mut texts = Vec::new();
    let mut pr = PrProps::default();
    each_part(reader, &["e"], |reader, child| {
        match child.name.as_str() {
            "e" => texts.push(child.content(reader)?),
            "dPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let left = delimiter_latex(pr.beg_chr.as_deref().unwrap_or(DELIMITER_DEFAULT_LEFT))?;
    let right = delimiter_latex(pr.end_chr.as_deref().unwrap_or(DELIMITER_DEFAULT_RIGHT))?;
    let separator = text_to_latex(pr.sep_chr.as_deref().unwrap_or(DELIMITER_DEFAULT_SEPARATOR))?;
    let text = texts.join(&separator);
    Ok(fill(
        DELIMITER_TEMPLATE,
        &[("{left}", left), ("{text}", &text), ("{right}", right)],
    ))
}

/// The LaTeX form of a delimiter character, refused when LaTeX has none.
fn delimiter_latex(chr: &str) -> Result<&'static str, Refused> {
    delimiter(chr).ok_or_else(|| Refused::new(format!("unsupported delimiter {chr:?}")))
}

/// `<m:acc>` -- accent (hat, tilde, bar, etc.).
fn accent(reader: &mut Xml) -> Result<String, Refused> {
    let mut inner = String::new();
    let mut pr = PrProps::default();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => inner = child.content(reader)?,
            "accPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    // The default accent only when `m:chr` is absent: an unknown one is refused.
    let template = match pr.chr.as_deref() {
        None => ACCENT_DEFAULT,
        Some(c) => ACCENTS
            .get(c)
            .copied()
            .ok_or_else(|| Refused::new(format!("unsupported accent {c:?}")))?,
    };
    Ok(fill(template, &[("{0}", &inner)]))
}

/// `<m:bar>` -- overbar / underline.
fn bar(reader: &mut Xml) -> Result<String, Refused> {
    let mut inner = String::new();
    let mut pr = PrProps::default();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => inner = child.content(reader)?,
            "barPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let template = pr
        .pos
        .as_deref()
        .and_then(|p| BAR_POSITIONS.get(p))
        .map_or(BAR_POS_DEFAULT, |s| *s);
    Ok(fill(template, &[("{0}", &inner)]))
}

/// `<m:nary>` -- n-ary operator (sum, integral, product, etc.).
///
/// Structure: `<m:nary><m:naryPr><m:chr m:val="∑"/></m:naryPr>
/// <m:sub>lower</m:sub><m:sup>upper</m:sup><m:e>base</m:e></m:nary>`.
/// LaTeX: `\sum_{lower}^{upper}base`, an empty script left out, with `\limits` or
/// `\nolimits` when `limLoc` departs from the operator's LaTeX default, and without the
/// scripts `subHide`/`supHide` hide.
/// Without `m:chr`, the operator is an integral, the OMML default.
fn nary(reader: &mut Xml) -> Result<String, Refused> {
    let mut sub = String::new();
    let mut sup = String::new();
    let mut base = String::new();
    let mut pr = PrProps::default();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "naryPr" => child.props(reader, &mut pr)?,
            "sub" => sub = child.content(reader)?,
            "sup" => sup = child.content(reader)?,
            "e" => base = child.content(reader)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let op_chr = pr.chr.as_deref().unwrap_or(NARY_DEFAULT_CHR);
    let bo = match BIG_OPERATORS.get(op_chr) {
        Some(command) => (*command).to_owned(),
        None => text_to_latex(op_chr)?,
    };
    // subHide/supHide=1 leave out their script, even when it has content.
    if pr.sub_hide.as_deref() == Some("1") {
        sub.clear();
    }
    if pr.sup_hide.as_deref() == Some("1") {
        sup.clear();
    }
    // \sum\limits_{sub}^{sup}base, without the scripts when both are empty.
    let mut result = bo.clone();
    if !sub.is_empty() || !sup.is_empty() {
        // limLoc is written only when it departs from the operator's LaTeX default:
        // \limits for sums, \nolimits for integrals; bo must be a known command.
        let wants_limits = pr.lim_loc.as_deref() == Some("undOvr");
        if bo.starts_with('\\') && wants_limits == is_integral_operator(op_chr) {
            if wants_limits {
                result.push_str("\\limits");
            } else {
                result.push_str("\\nolimits");
            }
        }
        // An empty script is left out: `^{}` would read back as an empty box.
        if !sub.is_empty() {
            result.push_str(&format!("_{{{sub}}}"));
        }
        if !sup.is_empty() {
            result.push_str(&format!("^{{{sup}}}"));
        }
    } else if bo.starts_with('\\') && !base.is_empty() {
        // A command right before the base would read as another command (\sumx).
        result.push(' ');
    }
    result.push_str(&base);
    Ok(result)
}

/// `<m:func>` -- function application (sin, cos, etc.).
fn func(reader: &mut Xml) -> Result<String, Refused> {
    let mut func_name = String::new();
    let mut arg = String::new();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "fName" if !child.empty => func_name = func_name_of(reader)?,
            "e" => arg = child.content(reader)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    if func_name.contains(FUNC_PLACE) {
        Ok(fill(&func_name, &[(FUNC_PLACE, &arg)]))
    } else {
        Ok(format!("{func_name}{arg}"))
    }
}

/// Process the `<m:fName>` child of `<m:func>`.
fn func_name_of(reader: &mut Xml) -> Result<String, Refused> {
    let mut parts = Vec::new();
    each_child(reader, |reader, child| {
        if child.empty {
            return Ok(());
        }
        if child.name == "r" {
            let text = run(reader)?;
            match FUNC_NAMES.get(plain_name(&text)) {
                Some(template) => parts.push((*template).to_owned()),
                None => parts.push(text),
            }
        } else {
            parts.push(element(reader, &child.name)?);
        }
        Ok(())
    })?;
    let joined = parts.join("");
    if joined.contains(FUNC_PLACE) {
        Ok(joined)
    } else {
        Ok(format!("{joined}{FUNC_PLACE}"))
    }
}

/// `<m:sSub>`, `<m:sSup>`, `<m:sSubSup>` -- a base with scripts. A base that already ends
/// with a script is braced (`{x^{2}}^{3}`): LaTeX refuses a double script.
fn scripts(reader: &mut Xml) -> Result<String, Refused> {
    let mut base = String::new();
    let mut sub = None;
    let mut sup = None;
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => base = child.content(reader)?,
            "sub" => sub = Some(child.content(reader)?),
            "sup" => sup = Some(child.content(reader)?),
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let mut out = script_base(base);
    if let Some(sub) = sub {
        out.push_str(&fill(SUB_TEMPLATE, &[("{0}", &sub)]));
    }
    if let Some(sup) = sup {
        out.push_str(&fill(SUP_TEMPLATE, &[("{0}", &sup)]));
    }
    Ok(out)
}

/// `<m:groupChr>` -- group character (underbrace, overbrace, etc.), by character and
/// position (`m:pos`). The defaults (`⏟`, `bot`) apply only when absent; a character
/// LaTeX has no command for at that position is refused.
fn group_chr(reader: &mut Xml) -> Result<String, Refused> {
    let mut inner = String::new();
    let mut pr = PrProps::default();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => inner = child.content(reader)?,
            "groupChrPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let chr = pr.chr.as_deref().unwrap_or(GROUP_CHR_DEFAULT);
    let pos = pr.pos.as_deref().unwrap_or(GROUP_POS_DEFAULT);
    let template = group_char(chr, pos)
        .ok_or_else(|| Refused::new(format!("unsupported group character {chr:?} at {pos}")))?;
    Ok(fill(template, &[("{0}", &inner)]))
}

/// The base and the limit of `<m:limLow>` or `<m:limUpp>`.
fn base_and_limit(reader: &mut Xml) -> Result<(String, String), Refused> {
    let mut base = String::new();
    let mut limit = String::new();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => base = child.content(reader)?,
            "lim" if !child.empty => limit = lim(reader)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    Ok((base, limit))
}

/// `<m:limLow>` -- lower-limit object.
fn lim_low(reader: &mut Xml) -> Result<String, Refused> {
    let (base, limit) = base_and_limit(reader)?;
    Ok(match LIMIT_FUNCTIONS.get(plain_name(&base)) {
        Some(template) => fill(template, &[("{lim}", &limit)]),
        None => format!("{}_{{{limit}}}", script_base(base)),
    })
}

/// `<m:limUpp>` -- upper-limit object.
fn lim_upp(reader: &mut Xml) -> Result<String, Refused> {
    let (base, limit) = base_and_limit(reader)?;
    Ok(fill(
        LIM_UPPER_TEMPLATE,
        &[("{lim}", &limit), ("{text}", &base)],
    ))
}

/// `<m:lim>` -- limit text (used inside limLow / limUpp).
/// Replaces `\rightarrow` with `\to`.
fn lim(reader: &mut Xml) -> Result<String, Refused> {
    let inner = math_content(reader)?;
    Ok(inner.replace(LIM_ARROW_FROM, LIM_ARROW_TO))
}

/// A matrix cell: its content and its horizontal alignment (`l`, `r`, `c`; `None` when
/// not given, which centres it).
type MatrixCell = (String, Option<char>);

/// `<m:m>` -- matrix.
///
/// Reads `mPr` (layout properties without a LaTeX form, ignored), the rows `mr` and the
/// column sequences `mcs` (cells laid out in one row, content kept). The cells'
/// alignment `mcPr/mcJc` becomes the column format of `\begin{array}{lcr}`; when every
/// column is centred, the result stays `\begin{matrix}`.
fn matrix(reader: &mut Xml) -> Result<String, Refused> {
    let mut rows: Vec<Vec<MatrixCell>> = Vec::new();
    each_part(reader, &["mr", "mcs"], |reader, child| {
        match child.name.as_str() {
            "mr" | "mcs" if !child.empty => rows.push(matrix_row(reader)?),
            "mPr" => child.props(reader, &mut PrProps::default())?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    // A column is aligned left or right when all its cells with a mcJc agree; centred else.
    let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut col_jc = vec!['c'; ncols];
    for (c, col) in col_jc.iter_mut().enumerate() {
        let mut jc: Option<char> = None;
        let mut uniform = true;
        for row in &rows {
            if let Some((_, Some(cell_jc))) = row.get(c) {
                match jc {
                    None => jc = Some(*cell_jc),
                    Some(prev) if prev != *cell_jc => {
                        uniform = false;
                        break;
                    }
                    _ => {}
                }
            }
        }
        if uniform && let Some(j) = jc {
            *col = j;
        }
    }
    let text = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|(cell, _)| cell.as_str())
                .collect::<Vec<_>>()
                .join(ALN)
        })
        .collect::<Vec<_>>()
        .join(BRK);
    if col_jc.iter().all(|&j| j == 'c') {
        Ok(fill(MATRIX_TEMPLATE, &[("{text}", &text)]))
    } else {
        let spec: String = col_jc.iter().collect();
        Ok(fill(
            ARRAY_SPEC_TEMPLATE,
            &[("{spec}", &spec), ("{text}", &text)],
        ))
    }
}

/// `<m:mr>` -- a row of a matrix, or `<m:mcs>` -- a column sequence, whose `mc` cells
/// are laid out in document order as one row (content kept, layout approximated).
fn matrix_row(reader: &mut Xml) -> Result<Vec<MatrixCell>, Refused> {
    let mut cells = Vec::new();
    each_part(reader, &["e", "mc"], |reader, child| {
        match child.name.as_str() {
            "e" => cells.push((child.content(reader)?, None)),
            "mc" if !child.empty => cells.push(matrix_cell(reader)?),
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    Ok(cells)
}

/// `<m:mc>` -- matrix cell with properties (`mcPr/mcJc` and `e`).
fn matrix_cell(reader: &mut Xml) -> Result<MatrixCell, Refused> {
    let mut content = String::new();
    let mut pr = PrProps::default();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => content = child.content(reader)?,
            "mcPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    Ok((content, pr.mc_jc.as_deref().and_then(jc_char)))
}

/// `<m:eqArr>` -- equation array.
///
/// The `baseJc` of `eqArrPr` becomes the column format of an array.
fn eq_arr(reader: &mut Xml) -> Result<String, Refused> {
    let mut rows = Vec::new();
    let mut pr = PrProps::default();
    each_part(reader, &["e"], |reader, child| {
        match child.name.as_str() {
            "e" => rows.push(child.content(reader)?),
            "eqArrPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let text = rows.join(BRK);
    let spec = pr.base_jc.as_deref().and_then(jc_char).unwrap_or('c');
    Ok(fill(
        ARRAY_SPEC_TEMPLATE,
        &[("{spec}", &spec.to_string()), ("{text}", &text)],
    ))
}

/// `<m:sPre>` -- pre-sub-superscript.
///
/// Structure: `<m:sPre><m:sub>bot</m:sub><m:sup>top</m:sup><m:e>base</m:e></m:sPre>`
///
/// LaTeX output: `{}^{top}_{bot}base`
fn pre_scripts(reader: &mut Xml) -> Result<String, Refused> {
    let mut base = String::new();
    let mut upper_script = String::new();
    let mut lower_script = String::new();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => base = child.content(reader)?,
            "sup" => upper_script = child.content(reader)?,
            "sub" => lower_script = child.content(reader)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    let mut result = String::new();
    if !upper_script.is_empty() || !lower_script.is_empty() {
        result.push_str("{}");
        if !upper_script.is_empty() {
            result.push_str(&format!("^{{{upper_script}}}"));
        }
        if !lower_script.is_empty() {
            result.push_str(&format!("_{{{lower_script}}}"));
        }
    }
    result.push_str(&base);
    Ok(result)
}

/// `<m:box>` -- boxed expression.
///
/// Reads `boxPr`: `opEmu` (operator emulator, the content behaves as a big operator)
/// gives `\mathop{...}`; `noBreak` and `diff` change nothing in LaTeX.
fn boxed_expression(reader: &mut Xml) -> Result<String, Refused> {
    let mut inner = String::new();
    let mut pr = PrProps::default();
    each_part(reader, &[], |reader, child| {
        match child.name.as_str() {
            "e" => inner = child.content(reader)?,
            "boxPr" => child.props(reader, &mut pr)?,
            _ => child.other(reader)?,
        }
        Ok(())
    })?;
    if pr.op_emu.as_deref() == Some("1") {
        Ok(format!("\\mathop{{{inner}}}"))
    } else {
        Ok(inner)
    }
}

// ---------------------------------------------------------------------------
// Property parsing
// ---------------------------------------------------------------------------

/// Parsed properties from an `<m:xxxPr>` element.
///
/// A property can sit on the Pr element itself (`<m:dPr m:begChr="["/>`, common in
/// Word) or on a child with `m:val` (`<m:dPr><m:begChr m:val="["/></m:dPr>`, the
/// form Formwork writes); both are read.
#[derive(Default)]
struct PrProps {
    /// Raw `chr` attribute value.
    chr: Option<String>,
    /// Raw `pos` attribute value.
    pos: Option<String>,
    /// Raw `begChr` attribute value.
    beg_chr: Option<String>,
    /// Raw `endChr` attribute value.
    end_chr: Option<String>,
    /// Raw `type` attribute value.
    typ: Option<String>,
    /// Raw `sepChr` attribute value (separator between the elements of a delimiter).
    sep_chr: Option<String>,
    /// Raw `limLoc` attribute value (n-ary limits: `undOvr` or `subSup`).
    lim_loc: Option<String>,
    /// Raw `subHide` attribute value (n-ary lower limit hidden).
    sub_hide: Option<String>,
    /// Raw `supHide` attribute value (n-ary upper limit hidden).
    sup_hide: Option<String>,
    /// Raw `opEmu` attribute value (box as an operator).
    op_emu: Option<String>,
    /// Raw `baseJc` attribute value (alignment of a matrix or equation array).
    base_jc: Option<String>,
    /// Raw `mcJc` attribute value (horizontal alignment of a matrix column).
    mc_jc: Option<String>,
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
        "baseJc" => pr.base_jc = Some(val),
        "mcJc" => pr.mc_jc = Some(val),
        _ => {}
    }
}

/// Reads the properties written as attributes of the Pr element (`<m:dPr m:begChr="["/>`).
fn apply_pr_attrs(e: &BytesStart, pr: &mut PrProps) {
    for attr in e.attributes().with_checks(false).flatten() {
        let key = String::from_utf8_lossy(attr.key.local_name().as_ref()).into_owned();
        if let Ok(val) = attr.unescape_value() {
            apply_pr_field(pr, &key, val.into_owned());
        }
    }
}

// ---------------------------------------------------------------------------
// Free helpers
// ---------------------------------------------------------------------------

/// A script base, braced when it already ends with a script (`x^{2}` → `{x^{2}}`).
fn script_base(base: String) -> String {
    if ends_with_script(&base) {
        format!("{{{base}}}")
    } else {
        base
    }
}

/// Whether LaTeX ends with a script group: `^{…}` or `_{…}`.
fn ends_with_script(latex: &str) -> bool {
    let chars: Vec<char> = latex.chars().collect();
    // A brace or caret after a backslash is text (`\}`), not syntax.
    let escaped = |i: usize| i > 0 && chars[i - 1] == '\\';
    let Some(mut i) = chars.len().checked_sub(1) else {
        return false;
    };
    if chars[i] != '}' || escaped(i) {
        return false;
    }
    let mut depth = 0;
    loop {
        match chars[i] {
            '}' if !escaped(i) => depth += 1,
            '{' if !escaped(i) => {
                depth -= 1;
                if depth == 0 {
                    return i > 0 && matches!(chars[i - 1], '^' | '_') && !escaped(i - 1);
                }
            }
            _ => {}
        }
        if i == 0 {
            return false;
        }
        i -= 1;
    }
}

/// A name without the `\mathrm{…}` that an upright run (`m:sty p`, as Word writes function
/// names) puts around it, for the function and limit tables.
fn plain_name(latex: &str) -> &str {
    latex
        .strip_prefix("\\mathrm{")
        .and_then(|name| name.strip_suffix('}'))
        .filter(|name| name.chars().all(|c| c.is_ascii_alphabetic() || c == ' '))
        .unwrap_or(latex)
}

/// The local name of an element, without its prefix (`m:`, `w:`…).
fn local_name(e: &BytesStart) -> String {
    String::from_utf8_lossy(e.local_name().as_ref()).into_owned()
}

/// The unescaped value of the attribute `m:<name>` or `<name>`.
fn attr_val(e: &BytesStart, name: &str) -> Option<String> {
    let prefixed = format!("m:{name}");
    e.attributes()
        .with_checks(false)
        .flatten()
        .find_map(|attr| {
            let key = attr.key.as_ref();
            if key == prefixed.as_bytes() || key == name.as_bytes() {
                attr.unescape_value().ok().map(std::borrow::Cow::into_owned)
            } else {
                None
            }
        })
}

/// The text of an entity or character reference (`&lt;`, `&#x2212;`).
fn resolve_ref(e: &BytesRef) -> Result<String, Refused> {
    if let Some(c) = e.resolve_char_ref().map_err(xml_error)? {
        return Ok(c.to_string());
    }
    let name = e.decode().map_err(xml_error)?;
    quick_xml::escape::resolve_predefined_entity(&name)
        .map(str::to_owned)
        .ok_or_else(|| Refused::new(format!("unknown entity &{name};")))
}

/// Whether an n-ary operator is an integral, whose limits LaTeX sets beside it
/// (`\nolimits`); sums and products set them above and below (`\limits`).
fn is_integral_operator(chr: &str) -> bool {
    matches!(
        chr,
        "\u{222b}" | "\u{222c}" | "\u{222d}" | "\u{222e}" | "\u{222f}" | "\u{2230}"
    )
}

/// OMML alignment (`left`, `center`, `right`) as a LaTeX array column format character.
fn jc_char(val: &str) -> Option<char> {
    match val {
        "left" => Some('l'),
        "right" => Some('r'),
        "center" | "centre" => Some('c'),
        _ => None,
    }
}

/// Capture the run style from an `<m:sty>` / `<m:scr>` element into the
/// corresponding slot. `<m:scr>` wins over `<m:sty>` when both are present.
fn capture_run_style(
    e: &BytesStart,
    tag: &str,
    sty_cmd: &mut Option<&'static str>,
    scr_cmd: &mut Option<&'static str>,
) {
    let Some(val) = attr_val(e, "val") else {
        return;
    };
    let Some(cmd) = run_style_command(&val) else {
        return;
    };
    if tag == "scr" {
        *scr_cmd = Some(cmd);
    } else {
        *sty_cmd = Some(cmd);
    }
}

/// Converts the text of a run to LaTeX: symbols through the symbol table, LaTeX
/// special characters escaped (a backslash too), tabs and line breaks as spaces, so
/// that the result never breaks a Markdown paragraph. A character XML forbids is refused.
fn text_to_latex(text: &str) -> Result<String, Refused> {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let mut char_buf = [0u8; 4];
        if let Some(replacement) = TEXT_SYMBOLS.get(c.encode_utf8(&mut char_buf) as &str) {
            out.push_str(replacement);
            continue;
        }
        match c {
            '\\' => out.push_str("\\backslash "),
            '\t' | '\n' | '\r' => out.push(' '),
            c if CHARS.contains(&c) => {
                out.push('\\');
                out.push(c);
            }
            c if !is_xml_char(c) => {
                return Err(Refused::new(format!(
                    "invalid character U+{:04X} in OMML",
                    u32::from(c)
                )));
            }
            c => out.push(c),
        }
    }
    Ok(out)
}

/// Fills the `{name}` placeholders of a template in one pass, so that a value which
/// holds a placeholder's text (`x_{den}`) is never filled again.
fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(c) = rest.chars().next() {
        if let Some((key, value)) = values.iter().find(|(key, _)| rest.starts_with(key)) {
            out.push_str(value);
            rest = &rest[key.len()..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

#[cfg(test)]
mod tests;
