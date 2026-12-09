//! Page numbers in the footer (`page_numbers:`, SPEC §7.2): what the pages of the body
//! section show, and the changes a variant asks for, made on the output at conversion
//! (LAY-06 to LAY-08). The template itself never changes.

use std::collections::BTreeMap;
use std::ops::Range;

use formwork_core::layout::{
    PageNumberFormat, PageNumberPart, PageNumberPosition, TemplatePageFormat, TemplatePageNumber,
};
use formwork_core::{Error, Profile, Warning, message};

use super::layout::set_inner;
use super::learn::{PPR_ORDER, children, merge};
use super::props::text_part;
use super::toc_break::sections;
use super::xml::{Edit, Element, field_kind, parse, splice, text_element};
use crate::package::{Package, REL_BASE, Relationship};
use crate::read::{Styles, on_off};
use crate::write::field_runs;

/// Children of `w:sectPr`, in schema order.
const SECTION_ORDER: &[&str] = &[
    "w:headerReference",
    "w:footerReference",
    "w:footnotePr",
    "w:endnotePr",
    "w:type",
    "w:pgSz",
    "w:pgMar",
    "w:paperSrc",
    "w:pgBorders",
    "w:lnNumType",
    "w:pgNumType",
    "w:cols",
    "w:formProt",
    "w:vAlign",
    "w:noEndnote",
    "w:titlePg",
    "w:textDirection",
    "w:bidi",
    "w:rtlGutter",
    "w:docGrid",
    "w:printerSettings",
    "w:sectPrChange",
];

/// The page and the total a page number's text shows in reports.
const SAMPLE_PAGE: &str = "3";
const SAMPLE_TOTAL: &str = "12";

/// What a template's body section shows: [`TemplatePageNumber`], from its footer, else
/// its header. `None` when its pages show no page number, or the template has no section
/// properties.
pub(crate) fn detect(
    package: &Package,
    main: &str,
    body: &Range<usize>,
    profile: &Profile,
) -> Result<Option<TemplatePageNumber>, Error> {
    let xml = text_part(package, main)?;
    let root = parse(&xml)?;
    let Some(sections) = Sections::read(package, main, &root, &xml, body)? else {
        return Ok(None);
    };
    let styles = Styles::read(package, profile)?;
    let found = find(package, &sections, &styles)?;
    Ok(summary(&found))
}

/// Applies the `page_numbers` settings of `profile` to the output in `package`, whose main
/// document `main` gets the generated body in `body`. `lang` is the variant language, for
/// the words of `page_of_total`. `body_break`: the generated body starts on a new page.
/// Nothing changes while the layout rules are turned off.
///
/// - A template without a page number gets one when `enabled` is true: one paragraph at
///   the end of the body section's footer, never on the cover (LAY-07).
/// - A page number alone in its paragraph is rewritten for another format or position,
///   and removed for `enabled: false`; a custom text it replaces warns (LAY-08).
/// - A page number that shares its line is never changed: a setting that differs from
///   it warns instead (LAY-06).
/// - A setting equal to what the template does changes nothing (LAY-05).
pub(crate) fn apply(
    package: &mut Package,
    main: &str,
    body: &Range<usize>,
    profile: &Profile,
    lang: &str,
    body_break: bool,
) -> Result<Vec<Warning>, Error> {
    let settings = &profile.page_numbers;
    if !profile.layout.enabled || settings.is_unset() {
        return Ok(Vec::new());
    }
    let xml = text_part(package, main)?;
    let root = parse(&xml)?;
    let Some(sections) = Sections::read(package, main, &root, &xml, body)? else {
        // Without sections there is no footer: "off" already holds.
        if settings.enabled == Some(false) {
            return Ok(Vec::new());
        }
        return Ok(vec![Warning::new(message::lay_07_no_section())]);
    };
    let styles = Styles::read(package, profile)?;
    let found = find(package, &sections, &styles)?;
    let Some(template) = summary(&found) else {
        if settings.enabled == Some(true) {
            let paragraph = new_paragraph(
                package.find_style_id("footer")?.as_deref(),
                settings.format.unwrap_or(PageNumberFormat::PageOfTotal),
                settings.position.unwrap_or(PageNumberPosition::Right),
                lang,
            );
            let cover = sections.cover_on_first_page(body_break);
            add(package, main, &sections, &paragraph, cover)?;
        }
        return Ok(Vec::new());
    };

    let format = settings
        .format
        .filter(|format| template.format.known() != Some(*format));
    let position = settings
        .position
        .filter(|position| *position != template.position);
    let remove = settings.enabled == Some(false);
    if !remove && format.is_none() && position.is_none() {
        return Ok(Vec::new());
    }
    if let Some(shared) = found.iter().find(|found| !found.line.alone) {
        let text = &shared.line.text;
        return Ok(vec![Warning::new(if shared.line.text_box {
            message::lay_06_text_box(text)
        } else {
            message::lay_06_shared_line(text)
        })]);
    }

    let mut warnings = Vec::new();
    let mut edits: BTreeMap<&str, Vec<Edit>> = BTreeMap::new();
    for found in &found {
        let line = &found.line;
        let xml = text_part(package, &found.part)?;
        let part_edits = edits.entry(&found.part).or_default();
        if remove {
            part_edits.push(removal(&xml, line)?);
            continue;
        }
        if let (Some(format), TemplatePageFormat::Custom) = (format, line.format) {
            let new = runs_text(&runs(format, lang, ""));
            warnings.push(Warning::new(message::lay_08_custom_replaced(
                &line.text, &new,
            )));
        }
        part_edits.extend(rewrite(&xml, line, format, position, lang));
    }
    for (part, part_edits) in edits {
        let xml = text_part(package, part)?;
        package.set_part(part, splice(&xml, part_edits).into_bytes());
    }
    Ok(warnings)
}

/// A header or a footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Header,
    Footer,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Footer => "footer",
        }
    }

    /// The `w:sectPr` child that references a part of this kind.
    fn reference(self) -> String {
        format!("w:{}Reference", self.word())
    }

    fn rel_type(self) -> String {
        format!("{REL_BASE}/{}", self.word())
    }

    fn content_type(self) -> String {
        format!(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.{}+xml",
            self.word()
        )
    }
}

/// The sections of a main document as the output keeps them, and the one the generated
/// body goes into.
struct Sections<'a> {
    xml: &'a str,
    /// The `w:sectPr` of each section, in order; those in the replaced body are left out.
    list: Vec<&'a Element>,
    /// Index of the body's section in `list`.
    body: usize,
    /// Where the generated body starts.
    body_start: usize,
    /// The relationships of the main document.
    rels: Vec<Relationship>,
    /// Whether even pages have their own header and footer (`w:evenAndOddHeaders`).
    even_pages: bool,
}

/// A header or footer part a section shows.
struct Shown {
    part: String,
    /// The relationship id of the reference.
    id: String,
    /// Whether the body's section references it itself, rather than through a section
    /// before it.
    own: bool,
}

impl<'a> Sections<'a> {
    /// The sections of the main document `xml`, parsed as `root`, whose body is replaced
    /// in `body`; `None` without section properties after the body.
    fn read(
        package: &Package,
        main: &str,
        root: &'a Element,
        xml: &'a str,
        body: &Range<usize>,
    ) -> Result<Option<Self>, Error> {
        let list: Vec<&Element> = sections(root)
            .into_iter()
            .filter(|section| !body.contains(&section.span.start))
            .collect();
        let Some(index) = list.iter().position(|s| s.span.start >= body.end) else {
            return Ok(None);
        };
        Ok(Some(Self {
            xml,
            list,
            body: index,
            body_start: body.start,
            rels: package.relationships(main)?,
            even_pages: even_pages(package)?,
        }))
    }

    /// The body's section.
    fn section(&self) -> &'a Element {
        self.list[self.body]
    }

    /// The part a reference element points to.
    fn target(&self, reference: &Element) -> Option<String> {
        let id = reference.attr(self.xml, "r:id")?;
        self.rels
            .iter()
            .find(|rel| rel.id == id && !rel.external)
            .map(|rel| rel.target.clone())
    }

    /// The `kind` reference of `page` type (`default`, `first`, `even`) in `section`.
    fn reference(&self, section: &'a Element, kind: Kind, page: &str) -> Option<&'a Element> {
        let name = kind.reference();
        section.children.iter().find(|reference| {
            reference.name == name
                && reference
                    .attr(self.xml, "w:type")
                    .as_deref()
                    .unwrap_or("default")
                    == page
        })
    }

    /// The `kind` part the body's pages of `page` type show: the body section's own, else
    /// the one of the nearest section before it that has one.
    fn shown(&self, kind: Kind, page: &str) -> Option<Shown> {
        self.list[..=self.body]
            .iter()
            .rev()
            .find_map(|section| self.reference(section, kind, page))
            .and_then(|reference| {
                Some(Shown {
                    part: self.target(reference)?,
                    id: reference.attr(self.xml, "r:id")?,
                    own: self
                        .section()
                        .children
                        .iter()
                        .any(|c| std::ptr::eq(c, reference)),
                })
            })
    }

    /// The page types whose header and footer the body's numbered pages show: `default`,
    /// and `even` when even pages have their own.
    fn page_types(&self) -> &'static [&'static str] {
        if self.even_pages {
            &["default", "even"]
        } else {
            &["default"]
        }
    }

    /// Whether the section after the body's has a different first page (`w:titlePg`).
    fn next_title_page(&self) -> bool {
        self.list.get(self.body + 1).is_some_and(|next| {
            next.child("w:titlePg")
                .is_some_and(|title| on_off(title.attr(self.xml, "w:val").as_deref()))
        })
    }

    /// The section after the body's when it has no `kind` reference of `page` type of its
    /// own, so that it shows the body's.
    fn inheriting(&self, kind: Kind, page: &str) -> Option<&'a Element> {
        let next = *self.list.get(self.body + 1)?;
        self.reference(next, kind, page).is_none().then_some(next)
    }

    /// Whether a change to `part`, the body section's own `kind` part of `page` type,
    /// would reach other pages: another reference points to it, or the next section
    /// shows it by inheritance.
    fn shared(&self, part: &str, kind: Kind, page: &str) -> bool {
        let own = self.reference(self.section(), kind, page);
        self.inheriting(kind, page).is_some()
            || self.list.iter().any(|section| {
                [Kind::Header, Kind::Footer].iter().any(|other| {
                    section
                        .children_named(&other.reference())
                        .filter(|reference| own.is_none_or(|own| !std::ptr::eq(*reference, own)))
                        .any(|reference| self.target(reference).as_deref() == Some(part))
                })
            })
    }

    /// Whether the body's section is the first one and starts with a cover, while its first
    /// page shows the same footer as the others. A cover is content before the body, then
    /// a page break before the body: one in the template (a page break, or a paragraph that
    /// starts a page by its own properties), or `body_break`, the generated body starting
    /// on a new page (a page break after the template's TOC, TPL-18, or a first heading
    /// whose style starts a page). A title on the body's first page is none.
    fn cover_on_first_page(&self, body_break: bool) -> bool {
        let before = &self.xml[..self.body_start];
        let Some(content) = ["<w:t>", "<w:t ", "<w:drawing", "<w:pict", "<w:tbl"]
            .iter()
            .filter_map(|tag| before.find(tag))
            .min()
        else {
            return false;
        };
        let after = &before[content..];
        let template_break = after.contains(r#"w:type="page""#) || starts_page(after);
        self.body == 0
            && self
                .section()
                .child("w:titlePg")
                .is_none_or(|title| !on_off(title.attr(self.xml, "w:val").as_deref()))
            && (template_break || body_break)
    }
}

/// Whether a paragraph in `xml` starts a page by its own `w:pageBreakBefore`.
fn starts_page(xml: &str) -> bool {
    xml.match_indices("<w:pageBreakBefore").any(|(at, _)| {
        let tag = &xml[at..at + xml[at..].find('>').unwrap_or(0)];
        !["\"0\"", "\"false\"", "\"off\""]
            .iter()
            .any(|off| tag.contains(off))
    })
}

/// Whether the settings part turns on separate headers and footers for even pages.
fn even_pages(package: &Package) -> Result<bool, Error> {
    let Some(part) = package.main_related(&format!("{REL_BASE}/settings"))? else {
        return Ok(false);
    };
    let xml = text_part(package, &part)?;
    let root = parse(&xml)?;
    Ok(root
        .child("w:settings")
        .and_then(|settings| settings.child("w:evenAndOddHeaders"))
        .is_some_and(|even| on_off(even.attr(&xml, "w:val").as_deref())))
}

/// A paragraph with a page number in a header or footer the body's pages show.
struct Found {
    part: String,
    kind: Kind,
    line: Line,
}

/// The paragraphs with a page number that the body's numbered pages show: those of the
/// footers, then of the headers, each part once.
fn find(package: &Package, sections: &Sections, styles: &Styles) -> Result<Vec<Found>, Error> {
    let normal = package.find_style_id("normal")?;
    let mut parts: Vec<(Kind, String)> = Vec::new();
    for kind in [Kind::Footer, Kind::Header] {
        for page in sections.page_types() {
            if let Some(shown) = sections.shown(kind, page)
                && !parts.iter().any(|(_, part)| *part == shown.part)
            {
                parts.push((kind, shown.part));
            }
        }
    }
    let mut found = Vec::new();
    for (kind, part) in parts {
        let xml = text_part(package, &part)?;
        let root = parse(&xml)?;
        for paragraph in root.descendants().into_iter().filter(|e| e.name == "w:p") {
            let at = paragraph.span.start;
            // The fallback copy of a text box repeats its paragraphs.
            if root.enclosing("mc:Fallback", at).is_some() {
                continue;
            }
            let Some(mut line) = Line::read(paragraph, &xml, styles, normal.as_deref()) else {
                continue;
            };
            // A text box is never edited.
            if root.enclosing("w:txbxContent", at).is_some() {
                line.alone = false;
                line.text_box = true;
            }
            found.push(Found {
                part: part.clone(),
                kind,
                line,
            });
        }
    }
    Ok(found)
}

/// What the template shows, from the first paragraph found; alone only when every one is.
fn summary(found: &[Found]) -> Option<TemplatePageNumber> {
    let first = found.first()?;
    Some(TemplatePageNumber {
        part: match first.kind {
            Kind::Footer => PageNumberPart::Footer,
            Kind::Header => PageNumberPart::Header,
        },
        format: first.line.format,
        position: first.line.position,
        text: first.line.text.clone(),
        alone: found.iter().all(|found| found.line.alone),
    })
}

/// What a header or footer paragraph that holds a page number shows.
struct Line {
    /// Byte span of the paragraph in its part.
    span: Range<usize>,
    format: TemplatePageFormat,
    position: PageNumberPosition,
    /// Its text, the fields shown as sample numbers.
    text: String,
    /// Whether it holds only the number and its label.
    alone: bool,
    /// Whether it is in a text box, which is never edited.
    text_box: bool,
    /// The tab characters before the number, which place it.
    tabs: Vec<Range<usize>>,
    /// Raw run properties of the number.
    rpr: String,
}

/// A piece of a paragraph, as a page number line reads.
enum Token {
    Text(String),
    /// A tab character; a positional tab says where it goes.
    Tab(Range<usize>, Option<PageNumberPosition>),
    /// A `PAGE` field.
    Page,
    /// A `NUMPAGES` or `SECTIONPAGES` field.
    Total,
    /// Anything else that shows: another field, a picture, a content control, a break.
    Other,
}

/// The pieces of a paragraph, outside field results.
#[derive(Default)]
struct Walk {
    tokens: Vec<Token>,
    /// The codes of the open complex fields, outermost first.
    open: Vec<String>,
    /// Whether a `PAGE` field is nested in another field.
    nested_page: bool,
    /// Raw run properties of the run that starts the first `PAGE` field.
    rpr: Option<String>,
    /// Raw run properties of the run that starts the open outermost field.
    begin_rpr: String,
    /// Whether the paragraph holds a content control.
    control: bool,
}

impl Walk {
    fn element(&mut self, element: &Element, xml: &str) {
        for child in &element.children {
            match child.name.as_str() {
                "w:pPr"
                | "w:del"
                | "w:moveFrom"
                | "w:proofErr"
                | "w:bookmarkStart"
                | "w:bookmarkEnd"
                | "w:commentRangeStart"
                | "w:commentRangeEnd"
                | "w:permStart"
                | "w:permEnd" => {}
                "w:r" => self.run(child, xml),
                "w:fldSimple" => {
                    let instr = child.attr(xml, "w:instr").unwrap_or_default();
                    if self.open.is_empty() {
                        let rpr = child.find("w:rPr").map_or("", |rpr| rpr.raw(xml));
                        self.field(&instr, rpr);
                    } else if field_kind(&instr).0 == "PAGE" {
                        self.nested_page = true;
                    }
                }
                "w:hyperlink" | "w:smartTag" | "w:customXml" | "w:ins" | "w:moveTo" => {
                    self.element(child, xml);
                }
                // A content control is a place a field may fill: its line is never edited.
                "w:sdt" => {
                    self.control = true;
                    if let Some(content) = child.child("w:sdtContent") {
                        self.element(content, xml);
                    }
                }
                _ => {
                    if self.open.is_empty() && child.find("w:t").is_some() {
                        self.tokens.push(Token::Other);
                    }
                }
            }
        }
    }

    fn run(&mut self, run: &Element, xml: &str) {
        for child in &run.children {
            match child.name.as_str() {
                "w:fldChar" => match child.attr(xml, "w:fldCharType").as_deref() {
                    Some("begin") => {
                        if self.open.is_empty() {
                            let rpr = run.child("w:rPr").map_or("", |rpr| rpr.raw(xml));
                            self.begin_rpr = rpr.to_owned();
                        }
                        self.open.push(String::new());
                    }
                    Some("end") => {
                        if let Some(instr) = self.open.pop() {
                            if self.open.is_empty() {
                                let rpr = std::mem::take(&mut self.begin_rpr);
                                self.field(&instr, &rpr);
                            } else if field_kind(&instr).0 == "PAGE" {
                                self.nested_page = true;
                            }
                        }
                    }
                    _ => {}
                },
                "w:instrText" => {
                    if let Some(instr) = self.open.last_mut() {
                        instr.push_str(&child.text(xml));
                    }
                }
                _ if !self.open.is_empty() => {}
                "w:t" => self.tokens.push(Token::Text(child.text(xml))),
                "w:tab" => self.tokens.push(Token::Tab(child.span.clone(), None)),
                "w:ptab" => {
                    let at = child.attr(xml, "w:alignment").map(|a| align(&a));
                    self.tokens.push(Token::Tab(child.span.clone(), at));
                }
                "w:noBreakHyphen" => self.tokens.push(Token::Text("-".into())),
                "w:rPr" | "w:softHyphen" | "w:lastRenderedPageBreak" => {}
                _ => self.tokens.push(Token::Other),
            }
        }
    }

    /// An outermost field with this code, whose first run has the properties `rpr`.
    fn field(&mut self, instr: &str, rpr: &str) {
        let token = match field_kind(instr).0.as_str() {
            "PAGE" => {
                if self.rpr.is_none() {
                    self.rpr = Some(rpr.to_owned());
                }
                Token::Page
            }
            "NUMPAGES" | "SECTIONPAGES" => Token::Total,
            _ => Token::Other,
        };
        self.tokens.push(token);
    }
}

impl Line {
    /// The page number line of `paragraph`, `None` when it holds no `PAGE` field. `normal`
    /// is the style of a paragraph without one.
    fn read(paragraph: &Element, xml: &str, styles: &Styles, normal: Option<&str>) -> Option<Self> {
        let mut walk = Walk::default();
        walk.element(paragraph, xml);
        let tokens = &walk.tokens;
        let page = tokens.iter().position(|t| matches!(t, Token::Page));
        if page.is_none() && !walk.nested_page {
            return None;
        }
        // The pieces between tabs; the number's is the one with `PAGE`.
        let mut segments: Vec<&[Token]> = Vec::new();
        let mut start = 0;
        for (index, token) in tokens.iter().enumerate() {
            if matches!(token, Token::Tab(..)) {
                segments.push(&tokens[start..index]);
                start = index + 1;
            }
        }
        segments.push(&tokens[start..]);
        let number = segments
            .iter()
            .position(|segment| segment.iter().any(|t| matches!(t, Token::Page)));
        let shows = |segment: &&[Token]| {
            segment.iter().any(|token| match token {
                Token::Text(text) => !text.trim().is_empty(),
                Token::Tab(..) => false,
                Token::Page | Token::Total | Token::Other => true,
            })
        };
        let alone = !walk.nested_page
            && !walk.control
            && !tokens.iter().any(|t| matches!(t, Token::Other))
            && segments.iter().filter(|segment| shows(segment)).count() == 1;
        let tabs: Vec<(Range<usize>, Option<PageNumberPosition>)> = tokens
            .iter()
            .filter_map(|token| match token {
                Token::Tab(span, at) => Some((span.clone(), *at)),
                _ => None,
            })
            .take(number.unwrap_or(0))
            .collect();
        let ppr = paragraph.child("w:pPr");
        let style = ppr
            .and_then(|ppr| ppr.child_val(xml, "w:pStyle"))
            .or_else(|| normal.map(str::to_owned));
        let position = match tabs.last() {
            Some((_, Some(at))) => *at,
            Some(_) => tab_stop(ppr, xml, styles, style.as_deref(), tabs.len()),
            None => {
                let own = ppr.and_then(|ppr| ppr.child_val(xml, "w:jc"));
                let jc = own.or_else(|| {
                    let (jc, _) = styles.paragraph_property(style.as_deref(), "w:jc")?;
                    jc.attr("w:val").map(str::to_owned)
                });
                jc.map_or(PageNumberPosition::Left, |jc| align(&jc))
            }
        };
        let format = number.map_or(TemplatePageFormat::Custom, |n| format_of(segments[n]));
        Some(Self {
            span: paragraph.span.clone(),
            format,
            position,
            text: line_text(tokens),
            alone,
            text_box: false,
            tabs: tabs.into_iter().map(|(span, _)| span).collect(),
            rpr: walk.rpr.unwrap_or_default(),
        })
    }
}

/// A position from an alignment value (`w:jc`, `w:val` of a tab stop, `w:alignment` of
/// a positional tab).
fn align(value: &str) -> PageNumberPosition {
    match value {
        "center" => PageNumberPosition::Center,
        "right" | "end" => PageNumberPosition::Right,
        _ => PageNumberPosition::Left,
    }
}

/// Where the `count`-th tab of a paragraph goes: its tab stop, from the paragraph's own
/// stops and those of its style; a default stop, left, past them.
fn tab_stop(
    ppr: Option<&Element>,
    xml: &str,
    styles: &Styles,
    style: Option<&str>,
    count: usize,
) -> PageNumberPosition {
    let mut stops: Vec<(i64, String)> = Vec::new();
    if let Some((tabs, _)) = styles.paragraph_property(style, "w:tabs") {
        for tab in tabs.elements() {
            let value = tab.attr("w:val").unwrap_or_default();
            let at = tab.attr("w:pos").and_then(|p| p.parse().ok()).unwrap_or(0);
            stops.push((at, value.to_owned()));
        }
    }
    for tab in ppr
        .and_then(|ppr| ppr.child("w:tabs"))
        .into_iter()
        .flat_map(|tabs| tabs.children_named("w:tab"))
    {
        let value = tab.attr(xml, "w:val").unwrap_or_default();
        let at = tab
            .attr(xml, "w:pos")
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        stops.retain(|(pos, _)| *pos != at);
        stops.push((at, value));
    }
    stops.retain(|(_, value)| value != "clear" && value != "bar");
    stops.sort_by_key(|(at, _)| *at);
    stops
        .get(count - 1)
        .map_or(PageNumberPosition::Left, |(_, value)| align(value))
}

/// The format of the pieces around a page number: one of the three, in English or
/// French, whatever the spaces and the case, else custom.
fn format_of(segment: &[Token]) -> TemplatePageFormat {
    let mut pattern = String::new();
    for token in segment {
        match token {
            Token::Text(text) => pattern.push_str(&text.to_lowercase()),
            Token::Page => pattern.push_str(" # "),
            Token::Total => pattern.push_str(" * "),
            Token::Tab(..) | Token::Other => pattern.push_str(" ? "),
        }
    }
    let words = pattern.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.as_str() {
        "#" => TemplatePageFormat::Number,
        "# / *" => TemplatePageFormat::OfTotal,
        "page # of *" | "page # sur *" => TemplatePageFormat::PageOfTotal,
        _ => TemplatePageFormat::Custom,
    }
}

/// The text of a line, the fields shown as page 3 of 12, other content as `…`.
fn line_text(tokens: &[Token]) -> String {
    let text: String = tokens
        .iter()
        .map(|token| match token {
            Token::Text(text) => text.as_str(),
            Token::Tab(..) => " ",
            Token::Page => SAMPLE_PAGE,
            Token::Total => SAMPLE_TOTAL,
            Token::Other => "…",
        })
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The edit that removes the page number paragraph `line`: the paragraph goes, or is
/// left empty when its container would hold no block without it.
fn removal(xml: &str, line: &Line) -> Result<Edit, Error> {
    let root = parse(xml)?;
    let paragraph = root
        .descendants()
        .into_iter()
        .find(|e| e.name == "w:p" && e.span == line.span)
        .ok_or_else(|| Error::Docx("a page number paragraph was lost".into()))?;
    let parent = root
        .descendants()
        .into_iter()
        .find(|e| e.children.iter().any(|c| std::ptr::eq(c, paragraph)));
    let blocks = parent.map_or(0, |parent| {
        parent
            .children
            .iter()
            .filter(|c| matches!(c.name.as_str(), "w:p" | "w:tbl" | "w:sdt"))
            .count()
    });
    let replacement = if blocks > 1 {
        String::new()
    } else {
        let ppr = paragraph.child("w:pPr").map_or("", |ppr| ppr.raw(xml));
        format!("<w:p>{ppr}</w:p>")
    };
    Ok((line.span.clone(), replacement))
}

/// The edits that give the page number paragraph `line` another `format` and `position`
/// (`None`: as it is). Another format replaces its content and keeps its tabs unless the
/// position changes too; another position sets the paragraph's alignment and drops the
/// tabs before the number.
fn rewrite(
    xml: &str,
    line: &Line,
    format: Option<PageNumberFormat>,
    position: Option<PageNumberPosition>,
    lang: &str,
) -> Vec<Edit> {
    let Ok(root) = parse(&xml[line.span.clone()]) else {
        return Vec::new();
    };
    let Some(paragraph) = root.child("w:p") else {
        return Vec::new();
    };
    let offset = line.span.start;
    let local = &xml[line.span.clone()];
    let shift = |range: &Range<usize>| range.start + offset..range.end + offset;
    let ppr = paragraph.child("w:pPr");
    let mut edits = Vec::new();
    if let Some(position) = position {
        let jc = (
            "w:jc".to_owned(),
            format!(r#"<w:jc w:val="{}"/>"#, jc_value(position)),
        );
        match ppr {
            Some(ppr) => {
                let inner = merge(children(ppr, local), &[jc], PPR_ORDER);
                let (range, text) = set_inner(ppr, local, inner);
                edits.push((shift(&range), text));
            }
            None => {
                let at = paragraph.inner.start + offset;
                edits.push((at..at, format!("<w:pPr>{}</w:pPr>", jc.1)));
            }
        }
    }
    match format {
        Some(format) => {
            let start = ppr.map_or(paragraph.inner.start, |ppr| ppr.span.end) + offset;
            let end = paragraph.inner.end + offset;
            let tabs: String = if position.is_none() {
                line.tabs
                    .iter()
                    .map(|tab| format!("<w:r>{}{}</w:r>", line.rpr, &xml[tab.clone()]))
                    .collect()
            } else {
                String::new()
            };
            edits.push((start..end, tabs + &runs(format, lang, &line.rpr)));
        }
        None if position.is_some() => {
            edits.extend(line.tabs.iter().map(|tab| (tab.clone(), String::new())));
        }
        None => {}
    }
    edits
}

/// The `w:jc` value of a position.
pub(crate) fn jc_value(position: PageNumberPosition) -> &'static str {
    match position {
        PageNumberPosition::Left => "left",
        PageNumberPosition::Center => "center",
        PageNumberPosition::Right => "right",
    }
}

/// A complex field with its code and a cached result, which Word and LibreOffice update
/// as they lay out the pages, each run with the properties `rpr`.
fn cached_field(rpr: &str, code: &str, cached: &str) -> String {
    let (begin, end) = field_runs(code, rpr);
    format!("{begin}<w:r>{rpr}{}</w:r>{end}", text_element(cached))
}

/// The runs of a page number in `format`, in the variant language `lang`.
fn runs(format: PageNumberFormat, lang: &str, rpr: &str) -> String {
    let text = |text: &str| format!("<w:r>{rpr}{}</w:r>", text_element(text));
    let page = cached_field(rpr, "PAGE", "1");
    let total = cached_field(rpr, "NUMPAGES", "1");
    match format {
        PageNumberFormat::Number => page,
        PageNumberFormat::OfTotal => [page, text(" / "), total].concat(),
        PageNumberFormat::PageOfTotal => {
            let (label, of) = page_words(lang);
            [
                text(&format!("{label} ")),
                page,
                text(&format!(" {of} ")),
                total,
            ]
            .concat()
        }
    }
}

/// The words of `page_of_total` in the language `lang`: French, else English.
fn page_words(lang: &str) -> (&'static str, &'static str) {
    let primary = lang.split(['-', '_']).next().unwrap_or_default();
    if primary.eq_ignore_ascii_case("fr") {
        ("Page", "sur")
    } else {
        ("Page", "of")
    }
}

/// The text runs show, the fields as page 3 of 12: what a report or a warning names.
fn runs_text(runs: &str) -> String {
    let wrapped = format!("<w:p>{runs}</w:p>");
    let Ok(root) = parse(&wrapped) else {
        return String::new();
    };
    let mut walk = Walk::default();
    if let Some(paragraph) = root.child("w:p") {
        walk.element(paragraph, &wrapped);
    }
    line_text(&walk.tokens)
}

/// A new page number paragraph, in the footer style `style` when the template has one.
fn new_paragraph(
    style: Option<&str>,
    format: PageNumberFormat,
    position: PageNumberPosition,
    lang: &str,
) -> String {
    let style = style.map_or_else(String::new, |id| {
        format!(r#"<w:pStyle w:val="{}"/>"#, crate::write::xml::esc(id))
    });
    format!(
        r#"<w:p><w:pPr>{style}<w:jc w:val="{}"/></w:pPr>{}</w:p>"#,
        jc_value(position),
        runs(format, lang, "")
    )
}

/// Adds `paragraph` at the end of the footer of each page type the body's numbered pages
/// show (LAY-07). A footer that other pages show too is copied first, so that only the
/// body's section gets the number, and a section without a footer gets one. The section
/// after the body's, when it would show the body's footer by inheritance, gets a
/// reference to the footer it showed before. When `cover` shares the body's section, its
/// first page gets a header and a footer of its own, copies of the template's, with no
/// number.
fn add(
    package: &mut Package,
    main: &str,
    sections: &Sections,
    paragraph: &str,
    cover: bool,
) -> Result<(), Error> {
    let mut references: Vec<(Kind, &str, String)> = Vec::new();
    let mut next_references: Vec<(Kind, &str, String)> = Vec::new();
    if cover {
        for kind in [Kind::Header, Kind::Footer] {
            if sections
                .reference(sections.section(), kind, "first")
                .is_some()
            {
                continue;
            }
            if let Some(shown) = sections.shown(kind, "default") {
                let (_, id) = copy(package, main, &shown.part, kind)?;
                references.push((kind, "first", id));
                // A next section with its own first page would show the copy instead.
                if sections.next_title_page() && sections.inheriting(kind, "first").is_some() {
                    let before = match sections.shown(kind, "first") {
                        Some(shown) => shown.id,
                        None => new_part(package, main, kind, "<w:p/>")?.1,
                    };
                    next_references.push((kind, "first", before));
                }
            }
        }
    }
    for page in sections.page_types() {
        let kind = Kind::Footer;
        let shown = sections.shown(kind, page);
        if sections.inheriting(kind, page).is_some() {
            let id = match &shown {
                Some(shown) => shown.id.clone(),
                None => new_part(package, main, kind, "<w:p/>")?.1,
            };
            next_references.push((kind, page, id));
        }
        let part = match shown {
            Some(shown) if shown.own && !sections.shared(&shown.part, kind, page) => shown.part,
            Some(shown) => {
                let (copy, id) = copy(package, main, &shown.part, kind)?;
                references.push((kind, page, id));
                copy
            }
            None => {
                let (name, id) = new_part(package, main, kind, "")?;
                references.push((kind, page, id));
                name
            }
        };
        package.append_to_part(&part, paragraph)?;
    }
    let mut edits = Vec::new();
    if !references.is_empty() || cover {
        edits.push(section_edit(
            sections,
            sections.section(),
            &references,
            cover,
        ));
    }
    if let Some(next) = sections.list.get(sections.body + 1)
        && !next_references.is_empty()
    {
        edits.push(section_edit(sections, next, &next_references, false));
    }
    if !edits.is_empty() {
        edits.extend(namespace_edit(sections.xml));
        package.set_part(main, splice(sections.xml, edits).into_bytes());
    }
    Ok(())
}

/// Adds a `kind` part holding `content`, linked from the main document `main`. Returns
/// its name and relationship id.
fn new_part(
    package: &mut Package,
    main: &str,
    kind: Kind,
    content: &str,
) -> Result<(String, String), Error> {
    let name = new_part_name(package, main, kind);
    let root = match kind {
        Kind::Header => "w:hdr",
        Kind::Footer => "w:ftr",
    };
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><{root} xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">{content}</{root}>"#
    );
    let id = package.add_part(
        &name,
        &kind.content_type(),
        main,
        &kind.rel_type(),
        xml.into_bytes(),
    )?;
    Ok((name, id))
}

/// Adds a copy of the `kind` part `part`, linked from the main document `main`. Returns
/// its name and relationship id.
fn copy(
    package: &mut Package,
    main: &str,
    part: &str,
    kind: Kind,
) -> Result<(String, String), Error> {
    let name = new_part_name(package, main, kind);
    let id = package.copy_part(part, &name, &kind.content_type(), main, &kind.rel_type())?;
    Ok((name, id))
}

/// A name for a new `kind` part next to the main document `main`, e.g. `word/footer4.xml`.
fn new_part_name(package: &Package, main: &str, kind: Kind) -> String {
    let folder = main.rsplit_once('/').map_or("", |(folder, _)| folder);
    (1..)
        .map(|n| {
            if folder.is_empty() {
                format!("{}{n}.xml", kind.word())
            } else {
                format!("{folder}/{}{n}.xml", kind.word())
            }
        })
        .find(|name| package.part(name).is_none())
        .expect("a free part name")
}

/// The edit of the main document that gives `section` the `references` (kind, page type,
/// relationship id), each replacing its own of the same kind and type, and a different
/// first page when `title_page`.
fn section_edit<'a>(
    sections: &Sections<'a>,
    section: &'a Element,
    references: &[(Kind, &str, String)],
    title_page: bool,
) -> Edit {
    let xml = sections.xml;
    let mut kids = children(section, xml);
    for (kind, page, id) in references {
        let raw = format!(r#"<{} w:type="{page}" r:id="{id}"/>"#, kind.reference());
        let own = sections.reference(section, *kind, page);
        match own.and_then(|own| section.children.iter().position(|c| std::ptr::eq(c, own))) {
            Some(index) => kids[index].1 = raw,
            None => {
                let at = kids
                    .iter()
                    .rposition(|(name, _)| name.ends_with("Reference"))
                    .map_or(0, |index| index + 1);
                kids.insert(at, (kind.reference(), raw));
            }
        }
    }
    let title: &[(String, String)] = if title_page {
        &[("w:titlePg".to_owned(), "<w:titlePg/>".to_owned())]
    } else {
        &[]
    };
    set_inner(section, xml, merge(kids, title, SECTION_ORDER))
}

/// The edit that declares the relationships namespace on the document element of the
/// main document `xml`, which the references need; `None` when it is declared.
fn namespace_edit(xml: &str) -> Option<Edit> {
    let start = xml.find("<w:document")?;
    let end = start + xml[start..].find('>')?;
    if xml[start..end].contains("xmlns:r=") {
        return None;
    }
    let declaration =
        r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    Some((end..end, declaration.to_owned()))
}
