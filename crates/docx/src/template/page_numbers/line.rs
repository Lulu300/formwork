//! The paragraphs of headers and footers that show a page number, and what they show.

use std::ops::Range;

use formwork_core::Error;
use formwork_core::layout::{
    PageNumberPart, PageNumberPosition, TemplatePageFormat, TemplatePageNumber,
};

use super::{Kind, Sections};
use crate::package::Package;
use crate::read::Styles;
use crate::template::props::text_part;
use crate::template::xml::{Element, field_kind, parse};

/// The page and the total a page number's text shows in reports.
const SAMPLE_PAGE: &str = "3";

const SAMPLE_TOTAL: &str = "12";

/// A paragraph with a page number in a header or footer the body's pages show.
pub(super) struct Found {
    pub(super) part: String,
    kind: Kind,
    pub(super) line: Line,
}

/// The paragraphs with a page number that the body's numbered pages show: those of the
/// footers, then of the headers, each part once.
pub(super) fn find(
    package: &Package,
    sections: &Sections,
    styles: &Styles,
) -> Result<Vec<Found>, Error> {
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
pub(super) fn summary(found: &[Found]) -> Option<TemplatePageNumber> {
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
pub(super) struct Line {
    /// Byte span of the paragraph in its part.
    pub(super) span: Range<usize>,
    pub(super) format: TemplatePageFormat,
    position: PageNumberPosition,
    /// Its text, the fields shown as sample numbers.
    pub(super) text: String,
    /// Whether it holds only the number and its label.
    pub(super) alone: bool,
    /// Whether it is in a text box, which is never edited.
    pub(super) text_box: bool,
    /// The tab characters before the number, which place it.
    pub(super) tabs: Vec<Range<usize>>,
    /// Raw run properties of the number.
    pub(super) rpr: String,
}

/// A piece of a paragraph, as a page number line reads.
pub(super) enum Token {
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
pub(super) struct Walk {
    pub(super) tokens: Vec<Token>,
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
    pub(super) fn element(&mut self, element: &Element, xml: &str) {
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
pub(super) fn line_text(tokens: &[Token]) -> String {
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
