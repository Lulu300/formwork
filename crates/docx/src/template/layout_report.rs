//! What a template already does for each layout rule, as a conversion sees it (SPEC §10,
//! V4-D3): shown next to the rules, so that a rule the template already follows reads as
//! redundant and a heading rule that reaches the cover reads as a warning.

use std::collections::HashMap;

use formwork_core::layout::{
    HEADING_LEVELS, LayoutReport, OutsideBody, RuleReport, RuleSource, TemplateState,
};
use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile};

use super::convert::{Prepared, prepare};
use super::headings::heading_name;
use super::props::related_part;
use super::toc;
use super::toc_break::follows_toc;
use super::xml::{Element, collapse, paragraphs, parse};
use crate::package::REL_STYLES;
use crate::read::on_off;

/// Paragraph property that starts a new page.
const PAGE_BREAK: &str = "w:pageBreakBefore";
/// Paragraph property that keeps a paragraph with the next one.
const KEEP_NEXT: &str = "w:keepNext";
/// Paragraph property for widow and orphan control.
const WIDOW_CONTROL: &str = "w:widowControl";

/// What the template of `profile` already does for each layout rule, on the template as a
/// conversion sees it: after style learning (TPL-16) and with every heading level past the
/// numbered chain extended (HDG-08).
pub(crate) fn template_layout(template: &[u8], profile: &Profile) -> Result<LayoutReport, Error> {
    let levels = (1..=HEADING_LEVELS).map(|level| u8::try_from(level).expect("six levels"));
    let prepared = prepare(template, profile, levels)?.value;
    let styles_xml = related_part(&prepared.docx, REL_STYLES)?.map(|(_, xml)| xml);
    let sheet = StyleSheet::read(styles_xml.as_deref().unwrap_or_default())?;
    let mut headings = Vec::new();
    for level in 1..=HEADING_LEVELS {
        headings.push(prepared.docx.find_style_id(&heading_name(profile, level))?);
    }
    let body_style = prepared
        .docx
        .find_style_id(profile.style(StyleRole::Body))?
        .or_else(|| sheet.default.clone());

    let document = parse(&prepared.template)?;
    let tables = sample_tables(&document, &prepared);
    let kept = prepared.kept();
    let toc_levels = toc::find(&parse(&kept)?, &kept).map(|field| toc::depth(&field.instr));
    Ok(LayoutReport {
        table_width: combine(
            tables
                .iter()
                .map(|table| table_width(table, &prepared.template)),
        ),
        split_rows: combine(
            tables
                .iter()
                .flat_map(|table| table.children_named("w:tr"))
                .map(|row| row_split(row, &prepared.template)),
        ),
        page_break_before: std::array::from_fn(|index| {
            sheet.resolve(headings[index].as_deref(), PAGE_BREAK)
        }),
        // A heading style the template lacks gets Formwork's own, which is no hint.
        keep_with_next: combine(
            headings
                .iter()
                .flatten()
                .map(|id| sheet.resolve(Some(id), KEEP_NEXT)),
        ),
        widow_control: sheet.resolve(body_style.as_deref(), WIDOW_CONTROL),
        toc_levels,
        page_break_after_toc: page_break_after_toc(&document, &prepared)?,
        outside_body: outside_body(&document, &prepared, &sheet, &headings),
    })
}

/// The paragraph styles of a styles part and its document defaults, as far as the layout
/// rules read them.
#[derive(Default)]
struct StyleSheet {
    by_id: HashMap<String, StyleEntry>,
    /// Id of the default paragraph style (`w:default="1"`).
    default: Option<String>,
    /// The on/off paragraph properties of `w:pPrDefault`.
    defaults: HashMap<String, bool>,
}

/// One paragraph style of a [`StyleSheet`].
struct StyleEntry {
    /// The name as the template stores it (`w:name`), else the id.
    name: String,
    based_on: Option<String>,
    /// The on/off paragraph properties the style sets itself.
    toggles: HashMap<String, bool>,
}

impl StyleSheet {
    fn read(xml: &str) -> Result<Self, Error> {
        let mut sheet = Self::default();
        let root = parse(xml)?;
        let Some(styles) = root.child("w:styles") else {
            return Ok(sheet);
        };
        if let Some(ppr) = styles
            .child("w:docDefaults")
            .and_then(|d| d.child("w:pPrDefault"))
            .and_then(|d| d.child("w:pPr"))
        {
            sheet.defaults = toggles(ppr, xml);
        }
        for style in styles.children_named("w:style") {
            let Some(id) = style.attr(xml, "w:styleId") else {
                continue;
            };
            if style.attr(xml, "w:type").as_deref() != Some("paragraph") {
                continue;
            }
            if style.attr(xml, "w:default").as_deref() == Some("1") {
                sheet.default = Some(id.clone());
            }
            let entry = StyleEntry {
                name: style.child_val(xml, "w:name").unwrap_or_else(|| id.clone()),
                based_on: style.child_val(xml, "w:basedOn"),
                toggles: style
                    .child("w:pPr")
                    .map_or_else(HashMap::new, |ppr| toggles(ppr, xml)),
            };
            sheet.by_id.insert(id, entry);
        }
        Ok(sheet)
    }

    /// The style `id` and the styles it is based on, nearest first, with their ids.
    fn chain<'a>(&'a self, id: &'a str) -> impl Iterator<Item = (&'a str, &'a StyleEntry)> {
        let mut current = self.by_id.get_key_value(id);
        std::iter::from_fn(move || {
            let (id, entry) = current?;
            current = entry
                .based_on
                .as_deref()
                .and_then(|base| self.by_id.get_key_value(base));
            Some((id.as_str(), entry))
        })
        // A `basedOn` loop stops here.
        .take(12)
    }

    /// What a paragraph in the style `id` gets for the on/off `property`: from the nearest
    /// style along its `basedOn` chain that sets it, else from the document defaults.
    fn resolve(&self, id: Option<&str>, property: &str) -> RuleReport {
        let from_style = id
            .into_iter()
            .flat_map(|id| self.chain(id))
            .find_map(|(_, entry)| {
                let on = *entry.toggles.get(property)?;
                Some((
                    on,
                    RuleSource::Style {
                        name: entry.name.clone(),
                    },
                ))
            });
        let found = from_style.or_else(|| {
            let on = *self.defaults.get(property)?;
            Some((on, RuleSource::DocDefaults))
        });
        match found {
            Some((on, source)) => RuleReport {
                state: if on {
                    TemplateState::On
                } else {
                    TemplateState::Off
                },
                sources: vec![source],
            },
            None => RuleReport::default(),
        }
    }
}

/// The on/off properties among the children of a `w:pPr`, with their value.
fn toggles(ppr: &Element, xml: &str) -> HashMap<String, bool> {
    ppr.children
        .iter()
        .filter(|child| [PAGE_BREAK, KEEP_NEXT, WIDOW_CONTROL].contains(&child.name.as_str()))
        .map(|child| {
            let on = on_off(child.attr(xml, "w:val").as_deref());
            (child.name.clone(), on)
        })
        .collect()
}

/// One report for several places: their common state, else [`TemplateState::Mixed`],
/// with each source once. No place gives [`TemplateState::Unset`].
fn combine(reports: impl IntoIterator<Item = RuleReport>) -> RuleReport {
    let mut reports = reports.into_iter();
    let Some(mut all) = reports.next() else {
        return RuleReport::default();
    };
    for report in reports {
        if report.state != all.state {
            all.state = TemplateState::Mixed;
        }
        for source in report.sources {
            if !all.sources.contains(&source) {
                all.sources.push(source);
            }
        }
    }
    all
}

/// The tables of the template body that the generated body replaces, outermost only.
fn sample_tables<'a>(document: &'a Element, prepared: &Prepared) -> Vec<&'a Element> {
    let mut tables = Vec::new();
    let mut stack = vec![document];
    while let Some(element) = stack.pop() {
        for child in &element.children {
            if child.span.end <= prepared.body.start || child.span.start >= prepared.body.end {
                continue;
            }
            if child.name == "w:tbl" {
                tables.push(child);
            } else {
                stack.push(child);
            }
        }
    }
    tables.sort_by_key(|table| table.span.start);
    tables
}

/// Whether a sample table fits its content: on for `w:tblW` `auto` (the default without
/// one), off for a width in `pct` or `dxa`, which spans the page.
fn table_width(table: &Element, xml: &str) -> RuleReport {
    let kind = table
        .child("w:tblPr")
        .and_then(|pr| pr.child("w:tblW"))
        .and_then(|width| width.attr(xml, "w:type"));
    let state = match kind.as_deref() {
        Some("pct" | "dxa") => TemplateState::Off,
        _ => TemplateState::On,
    };
    RuleReport {
        state,
        sources: vec![RuleSource::SampleTable],
    }
}

/// Whether a row of a sample table may split across pages: off with `w:cantSplit`, on
/// when it is turned off, unset without it.
fn row_split(row: &Element, xml: &str) -> RuleReport {
    match row.child("w:trPr").and_then(|pr| pr.child("w:cantSplit")) {
        Some(cant) => RuleReport {
            state: if on_off(cant.attr(xml, "w:val").as_deref()) {
                TemplateState::Off
            } else {
                TemplateState::On
            },
            sources: vec![RuleSource::SampleTable],
        },
        None => RuleReport::default(),
    }
}

/// Whether the body starts on a new page after the template TOC: on when the template
/// TOC comes before the body and something between them keeps the conversion from adding
/// its own page break (TPL-18); unset without a TOC before the body, or when the body
/// follows the TOC with nothing that breaks.
fn page_break_after_toc(document: &Element, prepared: &Prepared) -> Result<RuleReport, Error> {
    let before_body = toc::locate(document, &prepared.template)
        .is_some_and(|(_, _, last)| last.span.end <= prepared.body.start);
    if !before_body || follows_toc(&prepared.template, prepared.body.start)? {
        return Ok(RuleReport::default());
    }
    Ok(RuleReport {
        state: TemplateState::On,
        sources: vec![RuleSource::PageBreak],
    })
}

/// The paragraphs of the main document that the output keeps, in a heading style directly
/// or through `basedOn` (LAY-02). `headings` are the heading style ids, level 1 first.
fn outside_body(
    document: &Element,
    prepared: &Prepared,
    sheet: &StyleSheet,
    headings: &[Option<String>],
) -> Vec<OutsideBody> {
    let xml = &prepared.template;
    let mut found = Vec::new();
    for paragraph in paragraphs(document, xml) {
        let at = paragraph.element.span.start;
        // The fallback copy of a text box repeats its paragraphs.
        if prepared.body.contains(&at) || document.enclosing("mc:Fallback", at).is_some() {
            continue;
        }
        let Some(style) = paragraph
            .element
            .child("w:pPr")
            .and_then(|ppr| ppr.child_val(xml, "w:pStyle"))
        else {
            continue;
        };
        let level = sheet.chain(&style).find_map(|(id, _)| {
            headings
                .iter()
                .position(|heading| heading.as_deref() == Some(id))
        });
        let (Some(level), Some(entry)) = (level, sheet.by_id.get(&style)) else {
            continue;
        };
        found.push(OutsideBody {
            level: u8::try_from(level + 1).expect("six levels"),
            style: entry.name.clone(),
            text: collapse(&paragraph.text),
        });
    }
    found
}
