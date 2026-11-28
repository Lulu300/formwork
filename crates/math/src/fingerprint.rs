//! Added for Formwork (not in easydoc-math). See CHANGES.md.
//!
//! The fingerprint of a Word equation: a canonical form of its OMML that a Word save
//! keeps, so that an equation left unchanged in Word is recognized when it is read back.
//!
//! Word rewrites the OMML of every equation it saves: it adds `m:ctrlPr` and font
//! properties, leaves out properties equal to their defaults, splits runs, writes `ℝ` as
//! `R` with `m:scr`, `−` as `-`, and makes equations bold in bold paragraphs. The canonical
//! form keeps only what is shown: the structure, the properties that change it (with
//! their defaults filled in and on/off values unified), and the text, runs merged, each
//! letter or digit with its alphabet, upright ones tagged. Bold and italic (`m:sty`) are
//! left out, so a bold or italic change alone is not seen. Forms that show the same are
//! made one: a function (`m:func`) and its name and argument side by side, a delimiter of
//! several parts and one part holding them with their separator; tracked deletions are
//! left out, structures Word marks deleted included, and the content of other elements
//! outside the `m` namespace counts.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::MAX_OMML_BYTES;
use crate::omml_to_latex::MAX_DEPTH;

/// Properties that change what an equation shows; the others are dropped.
const KEPT: [&str; 10] = [
    "chr", "begChr", "endChr", "sepChr", "type", "pos", "degHide", "limLoc", "subHide", "supHide",
];

/// The integral signs, whose limits Word sets beside them by default.
const INTEGRALS: [&str; 6] = [
    "\u{222b}", "\u{222c}", "\u{222d}", "\u{222e}", "\u{222f}", "\u{2230}",
];

/// Properties whose value is on or off.
const ON_OFF: [&str; 3] = ["degHide", "subHide", "supHide"];

/// The OMML default of a property, by structure and property, filled in when absent.
const DEFAULTS: [(&str, &str, &str); 9] = [
    ("f", "type", "bar"),
    ("acc", "chr", "\u{302}"),
    ("groupChr", "chr", "\u{23df}"),
    ("groupChr", "pos", "bot"),
    ("d", "begChr", "("),
    ("d", "endChr", ")"),
    ("d", "sepChr", "|"),
    ("nary", "chr", "\u{222b}"),
    ("bar", "pos", "bot"),
];

/// The canonical form of the Word equations in `omml`: each `m:oMath`, bare or inside a
/// wrapper such as `m:oMathPara`, on a line of its own. Two equations that show the same
/// have the same fingerprint, before and after Word saves them. Malformed OMML, or OMML
/// over [`MAX_OMML_BYTES`] or nested deeper than the converters read, gives an empty
/// string, which no equation written by Formwork has.
pub fn fingerprint(omml: &str) -> String {
    if omml.len() > MAX_OMML_BYTES {
        return String::new();
    }
    let Some(mut roots) = parse(omml) else {
        return String::new();
    };
    for root in &mut roots {
        root.join_parts();
    }
    let mut equations = Vec::new();
    for root in &roots {
        root.equations(&mut equations);
    }
    equations
        .into_iter()
        .map(Element::canonical)
        .collect::<Vec<_>>()
        .join("\n")
}

/// An element of the `m` namespace, or another one (`w:rPr`, `w:ins`…) kept only to be
/// skipped.
#[derive(Default)]
struct Element {
    /// Whether the element has the `m` prefix.
    math: bool,
    /// Local name, e.g. `oMath`.
    name: String,
    /// The `m:val` attribute.
    val: Option<String>,
    children: Vec<Element>,
    /// Text content, for `m:t`.
    text: String,
}

/// Reads OMML into elements, without recursion. `None` when it is malformed or nested
/// deeper than [`MAX_DEPTH`].
fn parse(omml: &str) -> Option<Vec<Element>> {
    let mut reader = Reader::from_str(omml);
    let mut stack: Vec<Element> = Vec::new();
    let mut roots = Vec::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(start) => {
                if stack.len() >= MAX_DEPTH {
                    return None;
                }
                stack.push(Element::new(&start)?);
            }
            Event::Empty(start) => {
                let element = Element::new(&start)?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(element),
                    None => roots.push(element),
                }
            }
            Event::End(_) => {
                let element = stack.pop()?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(element),
                    None => roots.push(element),
                }
            }
            Event::Text(text) => push_text(&mut stack, &text),
            Event::CData(data) => push_text(&mut stack, &data),
            Event::GeneralRef(reference) => {
                let entity = format!("&{};", &*reference);
                push_text(&mut stack, &quick_xml::escape::unescape(&entity).ok()?);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    stack.is_empty().then_some(roots)
}

/// Adds text to the open element when it is a text element (`m:t`, or `w:t` inside a run).
fn push_text(stack: &mut [Element], text: &str) {
    if let Some(element) = stack.last_mut()
        && element.name == "t"
    {
        element.text.push_str(text);
    }
}

impl Element {
    /// The element a start tag opens. `None` when its attributes cannot be read.
    fn new(start: &BytesStart) -> Option<Self> {
        let qualified = start.name().as_ref().to_owned();
        let (math, name) = match qualified.split_once(':') {
            Some((prefix, local)) => (prefix == "m", local.to_owned()),
            None => (false, qualified),
        };
        let mut val = None;
        // The value of a property, or the character code of a `w:sym`.
        let key = if !math && name == "sym" {
            "w:char"
        } else {
            "m:val"
        };
        // Without quick-xml's duplicate check, quadratic before 0.41 (RUSTSEC-2026-0194).
        for attribute in start.attributes().with_checks(false) {
            let attribute = attribute.ok()?;
            if attribute.key.as_ref() == key && val.is_none() {
                val = Some(
                    quick_xml::escape::unescape(&attribute.value)
                        .ok()?
                        .into_owned(),
                );
            }
        }
        Some(Self {
            math,
            name,
            val,
            ..Self::default()
        })
    }

    /// Whether this is the `m` element `name`.
    fn is(&self, name: &str) -> bool {
        self.math && self.name == name
    }

    /// The `m` child `name`.
    fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.is(name))
    }

    /// Collects the outermost `m:oMath` elements, in order.
    fn equations<'a>(&'a self, out: &mut Vec<&'a Element>) {
        if self.is("oMath") {
            out.push(self);
            return;
        }
        for child in &self.children {
            child.equations(out);
        }
    }

    /// The canonical form of the content: runs merged into quoted text, each structure as
    /// `name[properties](content)`. Elements outside the `m` namespace, property
    /// containers and `m:ctrlPr` are left out.
    fn canonical(&self) -> String {
        let mut parts = Vec::new();
        let mut text = String::new();
        for child in self.shown_children() {
            if child.is("r") || child.is_text() {
                text += &child.run_text();
                continue;
            }
            if !child.math || child.name.ends_with("Pr") {
                continue;
            }
            if !text.is_empty() {
                parts.push(format!("'{}'", std::mem::take(&mut text)));
            }
            parts.push(format!(
                "{}[{}]({})",
                child.name,
                child.properties(),
                child.canonical()
            ));
        }
        if !text.is_empty() {
            parts.push(format!("'{text}'"));
        }
        parts.join(" ")
    }

    /// The children as the equation shows them. A function (`m:func`) is its name and
    /// its argument side by side, as LaTeX writes `\sin x`. Tracked deletions are not
    /// shown: `w:del` and `w:moveFrom`, and a structure whose control properties Word
    /// marks deleted. Any other element outside the `m` namespace (`w:ins`, `w:moveTo`,
    /// `w:customXml`, `w:hyperlink`…) shows its content, and its text (`w:t`, `w:sym`)
    /// is text: nothing in an equation goes unseen.
    fn shown_children(&self) -> Vec<&Element> {
        let mut out = Vec::new();
        for child in &self.children {
            if child.is("func") {
                for part in child.children.iter().filter(|p| p.is("fName") || p.is("e")) {
                    out.extend(part.shown_children());
                }
            } else if child.math {
                if !child.is_deleted_structure() {
                    out.push(child);
                }
            } else if child.is_text() {
                out.push(child);
            } else if !is_deletion(&child.name) {
                out.extend(child.shown_children());
            }
        }
        out
    }

    /// Whether this is text outside the `m` namespace: `w:t`, or a `w:sym` character.
    fn is_text(&self) -> bool {
        !self.math && matches!(self.name.as_str(), "t" | "sym")
    }

    /// Whether Word marks this structure deleted, in the control properties of its
    /// property element (`m:accPr/m:ctrlPr/w:del`).
    fn is_deleted_structure(&self) -> bool {
        self.child(&format!("{}Pr", self.name))
            .and_then(|pr| pr.child("ctrlPr"))
            .is_some_and(|ctrl| {
                ctrl.children
                    .iter()
                    .any(|c| !c.math && is_deletion(&c.name))
            })
    }

    /// Joins the parts of each delimiter (an `m:d` with several `m:e`) into one part,
    /// their separator as text between them, as they show: `(a,b)` looks the same with
    /// one part or two. The separator property goes, as for a delimiter of one part.
    fn join_parts(&mut self) {
        for child in &mut self.children {
            child.join_parts();
        }
        if !self.is("d") || self.children.iter().filter(|c| c.is("e")).count() < 2 {
            return;
        }
        let separator = self
            .child("dPr")
            .and_then(|pr| pr.child("sepChr"))
            .and_then(|sep| sep.val.clone())
            .filter(|sep| !sep.is_empty())
            .unwrap_or_else(|| "|".to_owned());
        let mut joined = Element {
            math: true,
            name: "e".to_owned(),
            ..Element::default()
        };
        let mut first = true;
        for mut child in std::mem::take(&mut self.children) {
            if child.is("e") {
                if !first {
                    joined.children.push(text_run(&separator));
                }
                first = false;
                joined.children.append(&mut child.children);
            } else {
                if child.is("dPr") {
                    child.children.retain(|property| !property.is("sepChr"));
                }
                self.children.push(child);
            }
        }
        self.children.push(joined);
    }

    /// The properties of a structure that change what it shows, defaults filled in,
    /// sorted by name: `begChr=(,endChr=)`.
    fn properties(&self) -> String {
        let mut values: Vec<(&str, String)> = Vec::new();
        if let Some(container) = self.child(&format!("{}Pr", self.name)) {
            for property in container.children.iter().filter(|p| p.math) {
                let Some(&name) = KEPT.iter().find(|&&kept| kept == property.name) else {
                    continue;
                };
                let value = property.val.clone().unwrap_or_default();
                // An empty separator is the default one, as Word reads it.
                if name == "sepChr" && value.is_empty() {
                    continue;
                }
                let value = if ON_OFF.contains(&name) {
                    on_off(property.val.as_deref()).to_owned()
                } else {
                    value
                };
                if !values.iter().any(|(kept, _)| *kept == name) {
                    values.push((name, value));
                }
            }
        }
        for (owner, name, default) in DEFAULTS {
            if owner == self.name && !values.iter().any(|(kept, _)| *kept == name) {
                values.push((name, default.to_owned()));
            }
        }
        // The limits of an n-ary operator without `m:limLoc` sit as Word's document
        // defaults put them: beside an integral (`m:intLim`), above and below another
        // operator (`m:naryLim`).
        if self.is("nary") && !values.iter().any(|(kept, _)| *kept == "limLoc") {
            let chr = values.iter().find(|(kept, _)| *kept == "chr");
            let integral = chr.is_some_and(|(_, chr)| INTEGRALS.contains(&chr.as_str()));
            let lim_loc = if integral { "subSup" } else { "undOvr" };
            values.push(("limLoc", lim_loc.to_owned()));
        }
        values.sort();
        values
            .into_iter()
            .filter(|(_, value)| value != "off")
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The text of a run, each letter or digit tagged with its alphabet: a math
    /// alphanumeric character or a run alphabet (`m:scr`) other than roman, or `nor` for
    /// upright text: a run in normal text (`m:nor`, as Formwork writes `\sin` and
    /// `\mathrm`) or in plain style without an alphabet (`m:sty p`, as Word writes its
    /// function names). `−` is `-`, as Word writes it.
    fn run_text(&self) -> String {
        let properties = self.child("rPr");
        let script = properties
            .and_then(|p| p.child("scr"))
            .and_then(|scr| scr.val.as_deref())
            .filter(|scr| *scr != "roman");
        let normal = properties
            .and_then(|p| p.child("nor"))
            .is_some_and(|nor| on_off(nor.val.as_deref()) == "on");
        let plain = properties
            .and_then(|p| p.child("sty"))
            .is_some_and(|sty| sty.val.as_deref() == Some("p"))
            && properties.and_then(|p| p.child("scr")).is_none();
        let mut text = String::new();
        self.collect_text(&mut text);
        let mut out = String::new();
        for c in text.chars() {
            let c = if c == '\u{2212}' { '-' } else { c };
            if let Some((base, alphabet)) = math_alphanumeric(c) {
                out.push(base);
                if let Some(alphabet) = alphabet {
                    out += &format!("<{alphabet}>");
                }
            } else if c.is_alphanumeric() && (normal || plain) {
                out += &format!("{c}<nor>");
            } else if let (true, Some(script)) = (c.is_alphanumeric(), script) {
                out += &format!("{c}<{script}>");
            } else {
                out.push(c);
            }
        }
        out
    }

    /// The text inside (`m:t`, `w:t`, `w:sym`), in order, tracked deletions left out.
    fn collect_text(&self, out: &mut String) {
        if self.name == "t" {
            out.push_str(&self.text);
        }
        if self.is_text() && self.name == "sym" {
            let code = self
                .val
                .as_deref()
                .and_then(|v| u32::from_str_radix(v, 16).ok());
            match code.and_then(char::from_u32) {
                Some(c) => out.push(c),
                None => out.push('\u{fffd}'),
            }
        }
        for child in self.shown_children() {
            child.collect_text(out);
        }
    }
}

/// A run of plain text.
fn text_run(text: &str) -> Element {
    let t = Element {
        math: true,
        name: "t".to_owned(),
        text: text.to_owned(),
        ..Element::default()
    };
    Element {
        math: true,
        name: "r".to_owned(),
        children: vec![t],
        ..Element::default()
    }
}

/// Whether a revision mark outside the `m` namespace deletes content.
fn is_deletion(name: &str) -> bool {
    matches!(name, "del" | "moveFrom")
}

/// An on/off value: `on` when absent, as OMML reads it.
fn on_off(value: Option<&str>) -> &'static str {
    match value {
        None | Some("1" | "on" | "true") => "on",
        Some(_) => "off",
    }
}

/// The base character of a math alphanumeric character (U+1D400–U+1D7FF, or one of the
/// letterlike symbols that fill its gaps), with its alphabet as `m:scr` names it; `None`
/// as alphabet for bold and italic ones, which differ by style only. `None` for any other
/// character.
fn math_alphanumeric(c: char) -> Option<(char, Option<&'static str>)> {
    /// The alphabets of the Latin letters, 52 characters each from U+1D400.
    const LATIN: [Option<&str>; 13] = [
        None,                  // bold
        None,                  // italic
        None,                  // bold italic
        Some("script"),        // script
        Some("script"),        // bold script
        Some("fraktur"),       // fraktur
        Some("double-struck"), // double-struck
        Some("fraktur"),       // bold fraktur
        Some("sans-serif"),    // sans-serif
        Some("sans-serif"),    // sans-serif bold
        Some("sans-serif"),    // sans-serif italic
        Some("sans-serif"),    // sans-serif bold italic
        Some("monospace"),     // monospace
    ];
    /// The alphabets of the Greek letters, 58 characters each from U+1D6A8.
    const GREEK: [Option<&str>; 5] = [
        None,               // bold
        None,               // italic
        None,               // bold italic
        Some("sans-serif"), // sans-serif bold
        Some("sans-serif"), // sans-serif bold italic
    ];
    /// The alphabets of the digits, 10 characters each from U+1D7CE.
    const DIGITS: [Option<&str>; 5] = [
        None,                  // bold
        Some("double-struck"), // double-struck
        Some("sans-serif"),    // sans-serif
        Some("sans-serif"),    // sans-serif bold
        Some("monospace"),     // monospace
    ];
    /// Letterlike symbols used as math letters, with their base letter.
    const LETTERLIKE: [(char, char, Option<&str>); 23] = [
        ('ℂ', 'C', Some("double-struck")),
        ('ℍ', 'H', Some("double-struck")),
        ('ℕ', 'N', Some("double-struck")),
        ('ℙ', 'P', Some("double-struck")),
        ('ℚ', 'Q', Some("double-struck")),
        ('ℝ', 'R', Some("double-struck")),
        ('ℤ', 'Z', Some("double-struck")),
        ('ℊ', 'g', Some("script")),
        ('ℋ', 'H', Some("script")),
        ('ℐ', 'I', Some("script")),
        ('ℒ', 'L', Some("script")),
        ('ℛ', 'R', Some("script")),
        ('ℬ', 'B', Some("script")),
        ('ℰ', 'E', Some("script")),
        ('ℱ', 'F', Some("script")),
        ('ℳ', 'M', Some("script")),
        ('ℯ', 'e', Some("script")),
        ('ℌ', 'H', Some("fraktur")),
        ('ℑ', 'I', Some("fraktur")),
        ('ℜ', 'R', Some("fraktur")),
        ('ℨ', 'Z', Some("fraktur")),
        ('ℭ', 'C', Some("fraktur")),
        ('ℎ', 'h', None),
    ];
    if let Some(&(_, base, alphabet)) = LETTERLIKE.iter().find(|(symbol, ..)| *symbol == c) {
        return Some((base, alphabet));
    }
    let code = u32::from(c);
    match code {
        0x1D400..=0x1D6A3 => {
            let offset = code - 0x1D400;
            let letter = offset % 52;
            let base = if letter < 26 {
                u32::from('A') + letter
            } else {
                u32::from('a') + letter - 26
            };
            Some((char::from_u32(base)?, LATIN[(offset / 52) as usize]))
        }
        0x1D6A4 => Some(('ı', None)),
        0x1D6A5 => Some(('ȷ', None)),
        0x1D6A8..=0x1D7C9 => {
            let offset = code - 0x1D6A8;
            Some((greek(offset % 58)?, GREEK[(offset / 58) as usize]))
        }
        0x1D7CA => Some(('Ϝ', None)),
        0x1D7CB => Some(('ϝ', None)),
        0x1D7CE..=0x1D7FF => {
            let offset = code - 0x1D7CE;
            let base = char::from_u32(u32::from('0') + offset % 10)?;
            Some((base, DIGITS[(offset / 10) as usize]))
        }
        _ => None,
    }
}

/// The Greek character at `index` of a math Greek alphabet: the capitals (with `ϴ` in the
/// gap of U+03A2), `∇`, the small letters, then `∂ϵϑϰϕϱϖ`.
fn greek(index: u32) -> Option<char> {
    match index {
        17 => Some('ϴ'),
        0..=24 => char::from_u32(0x391 + index),
        25 => Some('∇'),
        26..=50 => char::from_u32(0x3B1 + index - 26),
        _ => "∂ϵϑϰϕϱϖ".chars().nth((index - 51) as usize),
    }
}

#[cfg(test)]
mod tests;
