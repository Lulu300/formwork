//! Text runs as LaTeX: upright and styled runs, symbols and the escaping of characters.
//! Part of the converter described by the module above it, which lists its sources.

use std::borrow::Cow;

use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};

use super::tree::{attr_val, local_name, resolve_ref};
use super::{Xml, xml_error};
use crate::latex_dict::{CHARS, FUNC_NAMES, FUNC_PLACE, TEXT_SYMBOLS, run_style_command};
use crate::{Refused, is_xml_char};

/// `<m:r>` -- text run. Maps each character through the symbol table and
/// escapes LaTeX special characters.
///
/// Consumes through the closing `</m:r>` tag (depth-tracked). Honors the
/// run style from `<m:rPr>`: `<m:sty>` (`p`/`b`/`i`/`bi`) and `<m:scr>`
/// (double-struck, script, ...) wrap the run text in the corresponding
/// LaTeX style command (`\mathrm{}`, `\mathbf{}`, ...). A run in normal text
/// (`<m:nor/>`, as `\text`, `\mathrm` and function names are written) is upright
/// text: see [`upright`]. Text outside `m:t` is refused, and tracked deletions inside
/// the run are left out.
pub(super) fn run(reader: &mut Xml) -> Result<String, Refused> {
    let mut text = String::new();
    let mut in_text = false;
    let mut depth = 1_u32;
    // Depth inside a `w:del` or `w:moveFrom`, whose text is not part of the equation.
    let mut deleted = 0_u32;
    let mut normal = false;
    let mut sty_cmd: Option<&'static str> = None;
    let mut scr_cmd: Option<&'static str> = None;
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) => {
                depth += 1;
                let tag = local_name(&e);
                if deleted > 0 || tag == "del" || tag == "moveFrom" {
                    deleted += 1;
                } else if tag == "t" {
                    in_text = true;
                } else if tag == "sym" {
                    text.push(symbol(&e)?);
                } else if tag == "sty" || tag == "scr" {
                    capture_run_style(&e, &tag, &mut sty_cmd, &mut scr_cmd);
                } else if tag == "nor" {
                    normal = is_on(attr_val(&e, "val").as_deref());
                }
            }
            Event::Empty(e) if deleted == 0 => {
                let tag = local_name(&e);
                if tag == "sym" {
                    text.push(symbol(&e)?);
                } else if tag == "sty" || tag == "scr" {
                    capture_run_style(&e, &tag, &mut sty_cmd, &mut scr_cmd);
                } else if tag == "nor" {
                    normal = is_on(attr_val(&e, "val").as_deref());
                }
            }
            Event::Text(t) if deleted == 0 => {
                let t: &str = &t;
                if in_text {
                    text.push_str(t);
                } else if !t.trim().is_empty() {
                    return Err(Refused::new("text in m:r outside m:t"));
                }
            }
            Event::GeneralRef(e) if deleted == 0 => {
                if !in_text {
                    return Err(Refused::new("text in m:r outside m:t"));
                }
                text.push_str(&resolve_ref(&e)?);
            }
            Event::CData(c) if deleted == 0 => {
                if !in_text {
                    return Err(Refused::new("text in m:r outside m:t"));
                }
                text.push_str(&c);
            }
            Event::End(_) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                deleted = deleted.saturating_sub(1);
                in_text = false;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if text.is_empty() {
        return Ok(text);
    }
    // `<m:scr>` says more than `<m:sty>` and `<m:nor>`, and wins over them.
    if scr_cmd.is_none() && (normal || sty_cmd == Some(UPRIGHT)) {
        return upright(&text, normal);
    }
    let content = text_to_latex(&text)?;
    Ok(match scr_cmd.or(sty_cmd) {
        Some(cmd) => format!("{cmd}{{{content}}}"),
        None => content,
    })
}

/// The command `m:sty p` maps to.
const UPRIGHT: &str = "\\mathrm";

/// Upright run text as LaTeX: a function name as its command (`\sin `), letters and
/// digits in `\mathrm{…}`, and other text of a normal-text run (`normal`), or with a
/// space, in `\text{…}`, as Formwork writes `\text`. Other text of an `m:sty p` run is
/// `\mathrm{…}` of its LaTeX.
fn upright(text: &str, normal: bool) -> Result<String, Refused> {
    if let Some(template) = FUNC_NAMES.get(text) {
        return Ok(template.replace(FUNC_PLACE, ""));
    }
    if text.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Ok(format!("{UPRIGHT}{{{text}}}"));
    }
    if !normal && !text.contains(' ') {
        return Ok(format!("{UPRIGHT}{{{}}}", text_to_latex(text)?));
    }
    let mut out = String::from("\\text{");
    for c in text.chars() {
        match c {
            '{' | '}' | '%' | '&' | '_' | '#' | '$' => {
                out.push('\\');
                out.push(c);
            }
            '\\' => out.push_str("\\textbackslash{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '\u{a0}' => out.push('~'),
            '\t' | '\n' | '\r' => out.push(' '),
            c if !is_xml_char(c) => {
                return Err(Refused::new(format!(
                    "invalid character U+{:04X} in OMML",
                    u32::from(c)
                )));
            }
            c => out.push(c),
        }
    }
    out.push('}');
    Ok(out)
}

/// The character of a `w:sym` (its `w:char`, in hex). One of a symbol font's private
/// codes (U+F000 and up) has no Unicode meaning: it is refused, not dropped.
fn symbol(e: &BytesStart) -> Result<char, Refused> {
    let code = e
        .attributes()
        .with_checks(false)
        .flatten()
        .find(|attr| attr.key.local_name().as_ref() == "char")
        .and_then(|attr| unescape(&attr.value).ok().map(Cow::into_owned))
        .and_then(|value| u32::from_str_radix(&value, 16).ok())
        .ok_or_else(|| Refused::new("w:sym without a character"))?;
    match char::from_u32(code) {
        Some(c) if code < 0xF000 && is_xml_char(c) => Ok(c),
        _ => Err(Refused::new(format!("symbol-font character U+{code:04X}"))),
    }
}

/// An OMML on/off value: on when absent.
fn is_on(value: Option<&str>) -> bool {
    matches!(value, None | Some("1" | "on" | "true"))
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
pub(super) fn text_to_latex(text: &str) -> Result<String, Refused> {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let mut char_buf = [0u8; 4];
        if let Some(replacement) = TEXT_SYMBOLS.get(c.encode_utf8(&mut char_buf) as &str) {
            out.push_str(replacement);
            continue;
        }
        match c {
            '\\' => out.push_str("\\backslash "),
            // A space is shown in OMML, and ignored in LaTeX math.
            ' ' => out.push_str("\\text{ }"),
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
