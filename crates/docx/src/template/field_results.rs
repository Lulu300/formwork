//! The results of the Word fields Formwork can work out (SPEC §10, FLD-04): `IF` with
//! string and number comparisons, `STYLEREF`, `REF`, `DOCPROPERTY` and the property fields
//! (`TITLE`, `AUTHOR`…), nested fields from the inside out.
//!
//! Word computes these fields as it lays out a document. ONLYOFFICE shows the result a
//! file stores, and LibreOffice shows an `IF` whose condition holds another field, or a
//! character-style `STYLEREF`, wrong. So Formwork stores each result it can work out in
//! the DOCX it makes ([`write_results`]) and in the copy of any DOCX it hands ONLYOFFICE
//! for a PDF ([`store_results`]), and turns the fields LibreOffice gets wrong into plain
//! text in the copy it hands LibreOffice ([`flatten_for_libreoffice`]).

use std::ops::Range;

use formwork_core::{Error, Output, Warning, message};

use super::checkbox::glyph;
use super::fill::{text_parts, warn_once};
use super::props::{self, Standard, set_content, text_part};
use super::xml::{
    Edit, Element, collapse, is_checkbox, parse, parse_outside, run_with_text, splice,
};
use crate::package::{Package, REL_STYLES};
use crate::write::xml::esc;

/// Stores, in the text parts of `package`, the result of each field Formwork can work
/// out, so that ONLYOFFICE and a first opening show it, reading the document as it is:
/// the body must be in it already. A field of the kinds above that Formwork cannot work
/// out stays as it is, with an FLD-04 warning per field code.
/// A `STYLEREF` whose style occurs more than once depends on the page: it keeps its
/// field and its stored result, silently.
///
/// `body` is the byte range of the main document that holds the body a conversion wrote,
/// if known. Its fields (TOC, `PAGEREF`, `SEQ`) vary with the page, so it is read only for
/// a field that may look into it: a `REF` to a bookmark, or a `STYLEREF` to a style the
/// body may use, such as a heading's.
pub(crate) fn write_results(
    package: &mut Package,
    body: Option<Range<usize>>,
) -> Result<Vec<Warning>, Error> {
    Ok(results(package, body)?.warnings)
}

/// [`write_results`], giving also whether a stored result changed: none does in a DOCX
/// Formwork made, whose results are already right.
pub(crate) fn store_results(package: &mut Package) -> Result<Output<bool>, Error> {
    results(package, None)
}

/// [`store_results`], with the body at `body` of the main document read only when a field
/// may look into it.
fn results(package: &mut Package, body: Option<Range<usize>>) -> Result<Output<bool>, Error> {
    each_part(package, body, |sources, fields, xml, warnings| {
        let mut edits = Vec::new();
        for (index, field) in fields.iter().enumerate() {
            match sources.outcome(fields, index) {
                Outcome::Value(value) => edits.extend(store_result(field, xml, &value)),
                Outcome::Cannot if !field.nested => warn(warnings, fields, index),
                _ => {}
            }
        }
        outermost(edits)
    })
}

/// Turns, in the text parts of `package`, each field LibreOffice gets wrong into the
/// result Formwork works out for it, as plain text in the field's formatting: an `IF`
/// whose code holds another field, and a character-style `STYLEREF`, which LibreOffice
/// cannot find. Other fields stay fields, so LibreOffice computes page numbers and the
/// `STYLEREF` of each page. Gives whether a part changed, and an FLD-04 warning for each
/// such `IF` it cannot work out.
pub(crate) fn flatten_for_libreoffice(package: &mut Package) -> Result<Output<bool>, Error> {
    each_part(package, None, |sources, fields, xml, warnings| {
        let mut edits = Vec::new();
        for (index, field) in fields.iter().enumerate() {
            let Shape::Complex { begin, end, .. } = field.shape else {
                continue;
            };
            let kind = keyword(field);
            let wrong = match kind.as_str() {
                "IF" => field.code.iter().any(|p| matches!(p, Piece::Field(_))),
                "STYLEREF" => sources.character_style(field),
                _ => false,
            };
            if field.nested || !wrong {
                continue;
            }
            match (sources.outcome(fields, index), end) {
                (Outcome::Value(value), Some(end)) => {
                    let whole = begin.span.start..end.span.end;
                    let rpr = result_properties(field, xml);
                    edits.extend(replace(xml, whole, rpr, &value));
                }
                (Outcome::Cannot, _) if kind == "IF" => warn(warnings, fields, index),
                _ => {}
            }
        }
        edits
    })
}

/// Applies to each text part of `package` the edits `edit` finds, given the sources, the
/// fields of the part and its text. Gives whether a part changed, with the warnings `edit`
/// gave. The fields of the main document at `body`, if given, are not read: see
/// [`write_results`].
fn each_part(
    package: &mut Package,
    body: Option<Range<usize>>,
    mut edit: impl FnMut(&Sources, &[Field], &str, &mut Vec<Warning>) -> Vec<Edit>,
) -> Result<Output<bool>, Error> {
    let names = text_parts(package)?;
    let texts = names
        .iter()
        .map(|name| text_part(package, name))
        .collect::<Result<Vec<_>, _>>()?;
    let mut warnings = Vec::new();
    // Most templates have none of these fields: nothing more to read.
    let has_fields = |xml: &str| xml.contains("w:fldChar") || xml.contains("w:fldSimple");
    let outside = |index: usize, xml: &'_ str| match (index, &body) {
        (0, Some(body)) => has_fields(&xml[..body.start]) || has_fields(&xml[body.end..]),
        _ => has_fields(xml),
    };
    if !texts.iter().enumerate().any(|(i, xml)| outside(i, xml)) {
        return Ok(Output {
            value: false,
            warnings,
        });
    }
    let mut sources = Sources::load(package, texts, body)?;
    if sources.parts[0].body.is_some()
        && (sources.parts.iter()).any(|part| sources.reads_body(&fields(&part.root, &part.xml)))
    {
        sources.parts[0] = Part::new(std::mem::take(&mut sources.parts[0].xml), None)?;
    }
    let mut changed = Vec::new();
    for (name, part) in names.into_iter().zip(&sources.parts) {
        let fields = fields(&part.root, &part.xml);
        let edits = edit(&sources, &fields, &part.xml, &mut warnings);
        if !edits.is_empty() {
            changed.push((name, splice(&part.xml, edits)));
        }
    }
    let value = !changed.is_empty();
    for (name, xml) in changed {
        package.set_part(&name, xml.into_bytes());
    }
    Ok(Output { value, warnings })
}

/// Adds the FLD-04 warning for field `index`, once per field code.
fn warn(warnings: &mut Vec<Warning>, fields: &[Field], index: usize) {
    let code = display(fields, index);
    warn_once(warnings, Warning::new(message::fld_04_not_worked_out(code)));
}

/// A field of a part: complex (`w:fldChar`) or simple (`w:fldSimple`).
struct Field<'a> {
    /// The field code: its text and the fields nested in it, in order.
    code: Vec<Piece>,
    shape: Shape<'a>,
    /// Whether the field sits in the code of another field.
    nested: bool,
}

/// A piece of a field code.
enum Piece {
    Text(String),
    /// A nested field, by its index among the fields of the part.
    Field(usize),
}

/// Where a field sits in its part.
enum Shape<'a> {
    /// The runs of its `begin`, `separate` and `end` characters; a field cut short by the
    /// end of the part has no `end`.
    Complex {
        begin: &'a Element,
        separate: Option<&'a Element>,
        end: Option<&'a Element>,
    },
    /// The `w:fldSimple` element.
    Simple(&'a Element),
}

/// What Formwork makes of a field.
enum Outcome {
    /// Its result.
    Value(String),
    /// Left to the app that shows it, as it should be: a field of another kind, or a
    /// `STYLEREF` whose result depends on the page.
    Varies,
    /// A field of a kind Formwork works out, which it cannot work out here.
    Cannot,
}

/// Every field below `root`, in the order of their start, nested ones included.
fn fields<'a>(root: &'a Element, xml: &str) -> Vec<Field<'a>> {
    let mut out: Vec<Field<'a>> = Vec::new();
    // Indices of the complex fields still open, innermost last.
    let mut open: Vec<usize> = Vec::new();
    let in_code = |out: &[Field], open: &[usize]| {
        open.last()
            .copied()
            .filter(|&i| matches!(out[i].shape, Shape::Complex { separate: None, .. }))
    };
    let add = |out: &mut Vec<Field<'a>>, open: &[usize], shape, code| {
        let parent = in_code(out, open);
        let index = out.len();
        if let Some(parent) = parent {
            out[parent].code.push(Piece::Field(index));
        }
        out.push(Field {
            code,
            shape,
            nested: parent.is_some(),
        });
        index
    };
    for element in root.descendants() {
        if element.name == "w:fldSimple" {
            let code = element.attr(xml, "w:instr").unwrap_or_default();
            add(
                &mut out,
                &open,
                Shape::Simple(element),
                vec![Piece::Text(code)],
            );
            continue;
        }
        if element.name != "w:r" {
            continue;
        }
        for child in &element.children {
            match child.name.as_str() {
                "w:fldChar" => match child.attr(xml, "w:fldCharType").as_deref() {
                    Some("begin") => {
                        let shape = Shape::Complex {
                            begin: element,
                            separate: None,
                            end: None,
                        };
                        let index = add(&mut out, &open, shape, Vec::new());
                        open.push(index);
                    }
                    Some("separate") => {
                        if let Some(&i) = open.last()
                            && let Shape::Complex { separate, .. } = &mut out[i].shape
                        {
                            *separate = Some(element);
                        }
                    }
                    Some("end") => {
                        if let Some(i) = open.pop()
                            && let Shape::Complex { end, .. } = &mut out[i].shape
                        {
                            *end = Some(element);
                        }
                    }
                    _ => {}
                },
                "w:instrText" => {
                    if let Some(i) = in_code(&out, &open) {
                        out[i].code.push(Piece::Text(child.text(xml)));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The field type, upper case, e.g. `IF`.
fn keyword(field: &Field) -> String {
    match field.code.first() {
        Some(Piece::Text(text)) => text
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_uppercase(),
        _ => String::new(),
    }
}

/// The code of field `index` as Word shows it, nested fields in braces.
fn display(fields: &[Field], index: usize) -> String {
    let code: String = fields[index]
        .code
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => text.clone(),
            Piece::Field(nested) => format!("{{ {} }}", display(fields, *nested)),
        })
        .collect();
    collapse(&code)
}

/// A part as text and its tree.
struct Part {
    xml: String,
    root: Element,
    /// The byte range of the body a conversion wrote, which `root` leaves out.
    body: Option<Range<usize>>,
}

impl Part {
    /// The part `xml`, its tree without the elements at `body`, if given.
    fn new(xml: String, body: Option<Range<usize>>) -> Result<Self, Error> {
        let root = match &body {
            Some(body) => parse_outside(&xml, body.clone())?,
            None => parse(&xml)?,
        };
        Ok(Self { xml, root, body })
    }
}

/// What the fields read: the text parts, the styles and properties.
struct Sources<'p> {
    package: &'p Package,
    /// The main document, then its headers and footers.
    parts: Vec<Part>,
    /// The styles part.
    styles: Option<Part>,
}

/// A style a `STYLEREF` names.
struct Style {
    id: String,
    character: bool,
    /// Whether paragraphs without a style have it.
    default: bool,
}

impl<'p> Sources<'p> {
    /// The sources of the text parts `parts`, in [`text_parts`] order, the main document
    /// without the elements at `body`, if given.
    fn load(
        package: &'p Package,
        parts: Vec<String>,
        body: Option<Range<usize>>,
    ) -> Result<Self, Error> {
        let mut body = body;
        let parts = (parts.into_iter())
            .map(|xml| Part::new(xml, body.take()))
            .collect::<Result<_, _>>()?;
        let styles = match package.main_related(REL_STYLES)? {
            Some(name) => Some(Part::new(text_part(package, &name)?, None)?),
            None => None,
        };
        Ok(Self {
            package,
            parts,
            styles,
        })
    }

    /// The outcome of field `index` of `fields`, the fields of one part.
    fn outcome(&self, fields: &[Field], index: usize) -> Outcome {
        let field = &fields[index];
        let kind = keyword(field);
        if !matches!(kind.as_str(), "IF" | "STYLEREF" | "REF" | "DOCPROPERTY")
            && props::displayed_property(&kind).is_none()
        {
            return Outcome::Varies;
        }
        // Nested fields first; the field depends on their results.
        let mut code = Vec::new();
        for piece in &field.code {
            match piece {
                Piece::Text(text) => code.extend(text.chars().map(|c| (c, false))),
                Piece::Field(nested) => match self.outcome(fields, *nested) {
                    Outcome::Value(value) => code.extend(value.chars().map(|c| (c, true))),
                    _ => return Outcome::Cannot,
                },
            }
        }
        let Some(code) = Code::read(&code) else {
            return Outcome::Cannot;
        };
        let value = match kind.as_str() {
            "IF" => code.condition(),
            "STYLEREF" => match self.style_text(&code) {
                Some(Outcome::Value(value)) => Some(value),
                Some(other) => return other,
                None => None,
            },
            "REF" => code
                .only_switches(&["h"])
                .then(|| self.bookmark_text(code.args.first()?))
                .flatten(),
            "DOCPROPERTY" => code
                .only_switches(&[])
                .then(|| self.property(code.args.first()?))
                .flatten(),
            // `TITLE "New title"` would set the property.
            _ => (code.args.is_empty() && code.only_switches(&[]))
                .then(|| self.property(&props::displayed_property(&kind)?))
                .flatten(),
        };
        match value.map(|value| code.format(value)) {
            Some(Some(value)) => Outcome::Value(value),
            _ => Outcome::Cannot,
        }
    }

    /// The outcome of a `STYLEREF`: the text of its style when the style occurs once in
    /// the document, [`Outcome::Varies`] when it occurs more often. `None` when it cannot
    /// be worked out.
    fn style_text(&self, code: &Code) -> Option<Outcome> {
        if !code.only_switches(&["l"]) {
            return None;
        }
        let style = self.style(code.args.first()?)?;
        let main = &self.parts[0];
        let mut texts = (main.root.descendants().into_iter())
            .filter(|e| e.name == "w:p")
            .flat_map(|p| style_texts(p, &main.xml, &style));
        match (texts.next(), texts.next()) {
            (Some(text), None) => Some(Outcome::Value(text)),
            (Some(_), Some(_)) => Some(Outcome::Varies),
            _ => None,
        }
    }

    /// Whether a field of `fields` may read the body the main document's tree leaves out:
    /// a `REF`, when the body holds bookmarks (each heading has one, LNK-01), or a
    /// `STYLEREF` to a style the body may use. A field with a nested one in its code may.
    fn reads_body(&self, fields: &[Field]) -> bool {
        let main = &self.parts[0];
        let Some(body) = main.body.clone() else {
            return false;
        };
        let body = &main.xml[body];
        fields.iter().any(|field| {
            let nested = field.code.iter().any(|p| matches!(p, Piece::Field(_)));
            match keyword(field).as_str() {
                "REF" => body.contains("<w:bookmarkStart"),
                "STYLEREF" if nested => true,
                "STYLEREF" => self.named_style(field).is_some_and(|style| {
                    style.default || body.contains(&format!("w:val=\"{}\"", esc(&style.id)))
                }),
                _ => false,
            }
        })
    }

    /// Whether `field` is a `STYLEREF` to a character style.
    fn character_style(&self, field: &Field) -> bool {
        self.named_style(field).is_some_and(|style| style.character)
    }

    /// The style the first argument of `field` names, its nested fields left out.
    fn named_style(&self, field: &Field) -> Option<Style> {
        let code: Vec<(char, bool)> = field
            .code
            .iter()
            .filter_map(|piece| match piece {
                Piece::Text(text) => Some(text),
                Piece::Field(_) => None,
            })
            .flat_map(|text| text.chars().map(|c| (c, false)))
            .collect();
        Code::read(&code).and_then(|code| self.style(code.args.first()?))
    }

    /// The paragraph or character style called `name`, else whose id is `name`.
    fn style(&self, name: &str) -> Option<Style> {
        let part = self.styles.as_ref()?;
        let styles: Vec<&Element> = part
            .root
            .descendants()
            .into_iter()
            .filter(|e| e.name == "w:style")
            .collect();
        let named = |style: &&&Element| {
            style
                .child_val(&part.xml, "w:name")
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        };
        let with_id =
            |style: &&&Element| style.attr(&part.xml, "w:styleId").as_deref() == Some(name);
        let style = styles
            .iter()
            .find(named)
            .or_else(|| styles.iter().find(with_id))?;
        let kind = style.attr(&part.xml, "w:type");
        if !matches!(kind.as_deref(), Some("paragraph" | "character")) {
            return None;
        }
        Some(Style {
            id: style.attr(&part.xml, "w:styleId")?,
            character: kind.as_deref() == Some("character"),
            default: style.attr(&part.xml, "w:default").as_deref() == Some("1"),
        })
    }

    /// The text of the bookmark `name`, when it lies inside one paragraph.
    fn bookmark_text(&self, name: &str) -> Option<String> {
        self.parts.iter().find_map(|part| {
            let (xml, root) = (&part.xml, &part.root);
            let elements = root.descendants();
            let start = elements.iter().find(|e| {
                e.name == "w:bookmarkStart"
                    && e.attr(xml, "w:name")
                        .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })?;
            let id = start.attr(xml, "w:id")?;
            let end = elements.iter().find(|e| {
                e.name == "w:bookmarkEnd" && e.attr(xml, "w:id").as_deref() == Some(id.as_str())
            })?;
            let paragraph = root.enclosing("w:p", start.span.start)?;
            if !paragraph.span.contains(&end.span.start) {
                return None;
            }
            let mut text = String::new();
            text_of(paragraph, xml, &(start.span.end..end.span.start), &mut text);
            Some(text)
        })
    }

    /// The value of the document property `name`: a core or extended property (empty
    /// when not set), else a custom property. `None` for a custom property the document
    /// does not have, which Word shows as an error, and for a cover page property, which
    /// Word shows only through the content controls bound to it, never in a field.
    fn property(&self, name: &str) -> Option<String> {
        let standard = Standard::of(name);
        if matches!(standard, Some(Standard::CoverPage(_))) {
            return None;
        }
        let value = props::property(self.package, name).ok()?;
        match standard {
            Some(_) => Some(value.unwrap_or_default()),
            None => value,
        }
    }
}

/// The texts paragraph `p` holds in `style`: its whole text for a paragraph style, each
/// stretch of runs in the style for a character style.
fn style_texts(p: &Element, xml: &str, style: &Style) -> Vec<String> {
    if !style.character {
        let id = p
            .child("w:pPr")
            .and_then(|ppr| ppr.child_val(xml, "w:pStyle"));
        let mine = match id {
            Some(id) => id == style.id,
            None => style.default,
        };
        if !mine {
            return Vec::new();
        }
        let mut text = String::new();
        text_of(p, xml, &p.inner, &mut text);
        return vec![text];
    }
    let runs = own_runs(p);
    let styled = |run: &&Element| {
        run.child("w:rPr")
            .and_then(|rpr| rpr.child_val(xml, "w:rStyle"))
            .is_some_and(|id| id == style.id)
    };
    let mut texts: Vec<String> = Vec::new();
    let mut previous = false;
    for run in &runs {
        let mine = styled(run);
        if mine {
            if !previous {
                texts.push(String::new());
            }
            if let Some(text) = texts.last_mut() {
                text_of(run, xml, &run.span, text);
            }
        }
        previous = mine;
    }
    texts
}

/// The runs of paragraph `p`, in order, without those of paragraphs nested in it.
fn own_runs(p: &Element) -> Vec<&Element> {
    fn collect<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
        for child in &element.children {
            match child.name.as_str() {
                "w:r" => out.push(child),
                "w:p" => {}
                _ => collect(child, out),
            }
        }
    }
    let mut out = Vec::new();
    collect(p, &mut out);
    out
}

/// Appends the text `element` shows inside the byte range `within`, as Word reads it:
/// text, tabs, and the glyph of a checkbox control; never a nested paragraph's.
fn text_of(element: &Element, xml: &str, within: &Range<usize>, out: &mut String) {
    for child in &element.children {
        if child.span.end <= within.start || child.span.start >= within.end {
            continue;
        }
        let inside = within.start <= child.span.start && child.span.end <= within.end;
        match child.name.as_str() {
            "w:t" if inside => out.push_str(&child.text(xml)),
            "w:tab" if inside => out.push('\t'),
            "w:p" => {}
            "w:sdt" if inside && is_checkbox(child) && child.find("w:t").is_none() => {
                let checked = child
                    .find("w14:checked")
                    .and_then(|c| c.attr(xml, "w14:val"))
                    .is_some_and(|v| v == "1" || v == "true");
                out.push(glyph(child, xml, checked));
            }
            _ => text_of(child, xml, within, out),
        }
    }
}

/// A field code read into its words: the arguments and switches after the field type.
struct Code {
    args: Vec<Arg>,
    /// Switches without their `\`, e.g. `h`, each with its argument for `\*`, `\@`, `\#`.
    switches: Vec<(String, Option<String>)>,
}

/// One argument of a field code, with whether it was quoted.
struct Arg {
    text: String,
    quoted: bool,
}

impl std::ops::Deref for Arg {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl Code {
    /// Reads a code given as characters, each with whether it comes from a nested field's
    /// result: such text is never a quote, a space between words or a switch. `None` when
    /// a quote is not closed.
    fn read(code: &[(char, bool)]) -> Option<Self> {
        let mut words: Vec<Arg> = Vec::new();
        let mut at = 0;
        while at < code.len() {
            let (c, nested) = code[at];
            if !nested && c.is_whitespace() {
                at += 1;
                continue;
            }
            let mut text = String::new();
            let quoted = !nested && c == '"';
            if quoted {
                at += 1;
                loop {
                    let (c, nested) = *code.get(at)?;
                    at += 1;
                    match (c, nested) {
                        ('"', false) => break,
                        ('\\', false)
                            if code
                                .get(at)
                                .is_some_and(|n| matches!(n, ('"' | '\\', false))) =>
                        {
                            text.push(code[at].0);
                            at += 1;
                        }
                        _ => text.push(c),
                    }
                }
            } else {
                while let Some(&(c, nested)) = code.get(at) {
                    if !nested && (c.is_whitespace() || c == '"') {
                        break;
                    }
                    text.push(c);
                    at += 1;
                }
            }
            words.push(Arg { text, quoted });
        }
        let mut words = words.into_iter().skip(1);
        let mut args = Vec::new();
        let mut switches = Vec::new();
        while let Some(word) = words.next() {
            match word.text.strip_prefix('\\').filter(|_| !word.quoted) {
                Some(switch) => {
                    let takes = matches!(switch, "*" | "@" | "#");
                    let arg = if takes {
                        words.next().map(|w| w.text)
                    } else {
                        None
                    };
                    switches.push((switch.to_owned(), arg));
                }
                None => args.push(word),
            }
        }
        Some(Self { args, switches })
    }

    /// Whether every switch is a format switch (`\*`) or one of `allowed`.
    fn only_switches(&self, allowed: &[&str]) -> bool {
        self.switches
            .iter()
            .all(|(s, _)| s == "*" || allowed.contains(&s.as_str()))
    }

    /// `value` with the format switches applied; `None` for a format Formwork does not
    /// apply, such as a date or number picture.
    fn format(&self, value: String) -> Option<String> {
        let mut value = value;
        for (switch, arg) in &self.switches {
            if switch != "*" {
                continue;
            }
            value = match arg.as_deref().map(str::to_lowercase).as_deref() {
                Some("mergeformat" | "charformat") => value,
                Some("upper") => value.to_uppercase(),
                Some("lower") => value.to_lowercase(),
                Some("firstcap") => first_cap(&value),
                Some("caps") => value
                    .split(' ')
                    .map(first_cap)
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => return None,
            };
        }
        Some(value)
    }

    /// The result of an `IF`: `IF left operator right true-text [false-text]`. Strings
    /// compare as they are, `right` with Word's `?` and `*` wildcards for `=` and `<>`;
    /// numbers compare as numbers. `None` for another shape, or an order between texts.
    fn condition(&self) -> Option<String> {
        if !self.only_switches(&[]) {
            return None;
        }
        let [left, operator, right, yes, rest @ ..] = self.args.as_slice() else {
            return None;
        };
        let no = match rest {
            [] => "",
            [no] => &no.text,
            _ => return None,
        };
        let numbers = left
            .trim()
            .parse::<f64>()
            .ok()
            .zip(right.trim().parse::<f64>().ok());
        let holds = match (operator.text.as_str(), numbers) {
            ("=", None) => wildcard_match(left, right),
            ("<>", None) => !wildcard_match(left, right),
            (op, Some((l, r))) => match op {
                "=" => l == r,
                "<>" => l != r,
                "<" => l < r,
                ">" => l > r,
                "<=" => l <= r,
                ">=" => l >= r,
                _ => return None,
            },
            _ => return None,
        };
        Some(if holds {
            yes.text.clone()
        } else {
            no.to_owned()
        })
    }
}

/// `text` with its first letter upper case.
fn first_cap(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Whether `text` matches `pattern`, in which `?` stands for one character and `*` for
/// any number of them, as in a Word `IF`.
fn wildcard_match(text: &str, pattern: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    // Positions to resume from after the last `*`.
    let (mut t, mut p) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, t));
                p += 1;
            }
            Some(&c) if c == '?' || c == text[t] => {
                t += 1;
                p += 1;
            }
            _ => match star {
                Some((sp, st)) => {
                    p = sp + 1;
                    t = st + 1;
                    star = Some((sp, st + 1));
                }
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

/// The raw run properties a field's result takes: those of its first result run with
/// text, else those of its `begin` run.
fn result_properties<'x>(field: &Field, xml: &'x str) -> &'x str {
    let Shape::Complex {
        begin,
        separate,
        end,
    } = field.shape
    else {
        return "";
    };
    separate
        .zip(end)
        .and_then(|(separate, end)| first_text_run(&xml[separate.span.end..end.span.start]))
        .or_else(|| begin.child("w:rPr").map(|rpr| rpr.raw(xml)))
        .unwrap_or("")
}

/// The raw `w:rPr` of the first run with text in the XML fragment `slice`.
fn first_text_run(slice: &str) -> Option<&str> {
    let fragment = parse(slice).ok()?;
    let run = fragment
        .descendants()
        .into_iter()
        .find(|e| e.name == "w:r" && e.child("w:t").is_some())?;
    Some(run.child("w:rPr")?.raw(slice))
}

/// The edit that stores `value` as the result of `field`, unless it shows it already or
/// its result cannot be replaced, e.g. one that spans paragraphs.
fn store_result(field: &Field, xml: &str, value: &str) -> Option<Edit> {
    match field.shape {
        Shape::Simple(simple) => {
            let mut shown = String::new();
            text_of(simple, xml, &simple.span, &mut shown);
            if shown == value {
                return None;
            }
            let rpr = simple.find("w:rPr").map_or("", |rpr| rpr.raw(xml));
            Some(set_content(simple, xml, &run_with_text(rpr, value)))
        }
        Shape::Complex {
            separate: Some(separate),
            end: Some(end),
            ..
        } => {
            let result = separate.span.end..end.span.start;
            let fragment = parse(&xml[result.clone()]).ok()?;
            let mut shown = String::new();
            text_of(&fragment, &xml[result.clone()], &fragment.span, &mut shown);
            if shown == value {
                return None;
            }
            replace(xml, result, result_properties(field, xml), value)
        }
        Shape::Complex {
            begin,
            separate: None,
            end: Some(end),
        } => {
            let rpr = begin.child("w:rPr").map_or("", |rpr| rpr.raw(xml));
            let at = end.span.start;
            let separate = format!(r#"<w:r>{rpr}<w:fldChar w:fldCharType="separate"/></w:r>"#);
            Some((at..at, format!("{separate}{}", text_run(rpr, value))))
        }
        Shape::Complex { end: None, .. } => None,
    }
}

/// The edit that replaces the byte range `range` of `xml` with `value` in a run with
/// properties `rpr`, keeping the bookmarks it holds. `None` when the range does not hold
/// whole elements of one paragraph.
fn replace(xml: &str, range: Range<usize>, rpr: &str, value: &str) -> Option<Edit> {
    let slice = &xml[range.clone()];
    let fragment = parse(slice).ok()?;
    if fragment.descendants().iter().any(|e| e.name == "w:p") {
        return None;
    }
    let kept: String = fragment
        .children
        .iter()
        .filter(|e| matches!(e.name.as_str(), "w:bookmarkStart" | "w:bookmarkEnd"))
        .map(|e| e.raw(slice))
        .collect();
    Some((range, format!("{kept}{}", text_run(rpr, value))))
}

/// A run showing `value`, or nothing for an empty value.
fn text_run(rpr: &str, value: &str) -> String {
    if value.is_empty() {
        String::new()
    } else {
        run_with_text(rpr, value)
    }
}

/// The edits that no other edit holds: the result of a field replaces the fields its old
/// result held.
fn outermost(mut edits: Vec<Edit>) -> Vec<Edit> {
    edits.sort_by_key(|(range, _)| (range.start, std::cmp::Reverse(range.end)));
    let mut out: Vec<Edit> = Vec::new();
    for edit in edits {
        let held = out.last().is_some_and(|(last, _)| {
            last.start <= edit.0.start && edit.0.end <= last.end && !last.is_empty()
        });
        if !held {
            out.push(edit);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The result of an `IF` code without nested fields.
    fn condition(code: &str) -> Option<String> {
        let code: Vec<(char, bool)> = code.chars().map(|c| (c, false)).collect();
        Code::read(&code)?.condition()
    }

    #[test]
    fn fld_04_if_compares_texts_with_wildcards_and_numbers() {
        assert_eq!(
            condition(r#"IF "☒ A" = "☒ A" "yes" "no""#).as_deref(),
            Some("yes")
        );
        assert_eq!(condition(r#"IF "☐ A" = "☒ A" "yes""#).as_deref(), Some(""));
        assert_eq!(
            condition(r#"IF abc <> "a?c" yes no"#).as_deref(),
            Some("no")
        );
        assert_eq!(
            condition(r#"IF "Draft 2" = "Dr*" "yes" "no""#).as_deref(),
            Some("yes")
        );
        assert_eq!(
            condition(r#"IF "Draft" = "draft" "yes" "no""#).as_deref(),
            Some("no")
        );
        assert_eq!(
            condition(r#"IF 1.50 = 1.5 "yes" "no""#).as_deref(),
            Some("yes")
        );
        assert_eq!(condition(r#"IF 9 < 10 "yes" "no""#).as_deref(), Some("yes"));
        assert_eq!(
            condition(r#"IF "say \"hi\"" = "say \"hi\"" "yes""#).as_deref(),
            Some("yes")
        );
        // An order between texts, a date picture or an open quote is not worked out.
        assert_eq!(condition(r#"IF "b" > "a" "yes" "no""#), None);
        assert_eq!(condition(r#"IF 1 = 1 "yes" "no" \@ "d MMMM""#), None);
        assert_eq!(condition(r#"IF "a = "a" "yes""#), None);
    }

    #[test]
    fn fld_04_nested_results_are_one_word_and_formats_apply() {
        // A nested result with spaces and quotes stays one operand.
        let mut code: Vec<(char, bool)> = "IF ".chars().map(|c| (c, false)).collect();
        code.extend("say \"x\" now".chars().map(|c| (c, true)));
        code.extend(r#" = "say \"x\" now" "Yes" \* Upper"#.chars().map(|c| (c, false)));
        let code = Code::read(&code).unwrap();
        let result = code.condition().and_then(|value| code.format(value));
        assert_eq!(result.as_deref(), Some("YES"));
    }
}
