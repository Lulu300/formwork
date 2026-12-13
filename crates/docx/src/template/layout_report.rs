//! What a template already does for each layout rule and for its page numbers, as a
//! conversion sees it (SPEC §10, V4-D3): shown next to the rules, so that a rule the
//! template already follows reads as redundant and a heading rule that reaches the cover
//! reads as a warning.

use formwork_core::layout::{
    HEADING_LEVELS, LayoutReport, OutsideBody, PaddingReport, RuleReport, RuleSource,
    TemplateState, Toggle, ValueReport, report_length,
};
use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile};

use super::body_style::{self, rule_source};
use super::convert::{Prepared, prepare};
use super::headings::heading_name;
use super::page_numbers;
use super::toc;
use super::toc_break::{TocGap, follows_toc};
use super::xml::{Element, collapse, paragraphs, parse};
use crate::read::{Styles, on_off};
use crate::write::{
    CAPTION_STYLE, TableStyleFacts, body_style_or_base, jc_name, table_style_facts,
};

/// What the template of `profile` already does for each layout rule, on the template as a
/// conversion sees it: after style learning (TPL-16) and with every heading level past the
/// numbered chain extended (HDG-08), without the heading numbering rule (LAY-18).
pub(crate) fn template_layout(template: &[u8], profile: &Profile) -> Result<LayoutReport, Error> {
    let levels = (1..=HEADING_LEVELS).map(|level| u8::try_from(level).expect("six levels"));
    // What the template does without the heading numbering rule (LAY-18).
    let prepared = prepare(template, profile, Toggle::Template, levels)?.value;
    let styles = Styles::read(&prepared.docx, profile)?;
    let mut headings = Vec::new();
    for level in 1..=HEADING_LEVELS {
        headings.push(prepared.docx.find_style_id(&heading_name(profile, level))?);
    }
    let body_style = body_style_or_base(&prepared.docx, profile)?;
    let property = |id: Option<&str>, name| style_rule(&styles, id, name);

    let document = parse(&prepared.template)?;
    let table_style = prepared
        .docx
        .find_style_id(profile.style(StyleRole::Table))?;
    let table_facts = table_style_facts(&prepared.docx, table_style.as_deref())?;
    let kept = prepared.kept();
    let toc_levels = toc::find(&parse(&kept)?, &kept).map(|field| toc::depth(&field.instr));
    let (first_line_indent, line_spacing, justify) = body_style::report(&prepared.docx, profile)?;
    let table_name = table_style
        .as_deref()
        .and_then(|id| styles.stored_name(id))
        .map(|name| RuleSource::Style {
            name: name.to_owned(),
        });
    Ok(LayoutReport {
        table_width: style_width(&table_facts, table_name.clone()),
        split_rows: style_split(&table_facts, table_name),
        page_break_before: std::array::from_fn(|index| {
            property(headings[index].as_deref(), "w:pageBreakBefore")
        }),
        // A heading style the template lacks gets Formwork's own, which is no hint.
        keep_with_next: combine(headings.iter().flatten().map(|id| keep_rule(&styles, id))),
        widow_control: property(body_style.as_deref(), "w:widowControl"),
        toc_levels,
        page_break_after_toc: page_break_after_toc(&prepared)?,
        image_align: image_align(&styles, body_style.as_deref()),
        cell_padding: cell_padding(&table_facts),
        table_borders: table_borders(&table_facts),
        outside_body: outside_body(&document, &prepared, &styles, &headings),
        page_numbers: page_numbers::detect(
            &prepared.docx,
            &prepared.main,
            &prepared.body,
            profile,
        )?,
        first_line_indent,
        line_spacing,
        justify,
        heading_numbering: heading_numbering(&prepared, &styles, &headings),
        caption_style: prepared.docx.find_style_id(CAPTION_STYLE)?.is_some(),
    })
}

/// Whether the template numbers its headings from one list (HDG-08), with the style of
/// level 1 as source (LAY-18).
fn heading_numbering(
    prepared: &Prepared,
    styles: &Styles,
    headings: &[Option<String>],
) -> RuleReport {
    let first = headings.first().and_then(Option::as_deref);
    match first.and_then(|id| styles.stored_name(id)) {
        Some(name) if prepared.numbered_headings => RuleReport {
            state: TemplateState::On,
            sources: vec![RuleSource::Style {
                name: name.to_owned(),
            }],
        },
        _ => RuleReport::default(),
    }
}

/// What a paragraph in the style `id` gets for the on/off paragraph property `name`, and
/// the style or document defaults that set it.
fn style_rule(styles: &Styles, id: Option<&str>, name: &str) -> RuleReport {
    let Some((element, source)) = styles.paragraph_property(id, name) else {
        return RuleReport::default();
    };
    RuleReport {
        state: if on_off(element.attr("w:val")) {
            TemplateState::On
        } else {
            TemplateState::Off
        },
        sources: vec![rule_source(source)],
    }
}

/// The alignment a picture paragraph gets without the rule: the `w:jc` of the body style
/// along its chain, else of the document defaults (LAY-14).
fn image_align(styles: &Styles, body_style: Option<&str>) -> ValueReport<String> {
    let Some((jc, source)) = styles.paragraph_property(body_style, "w:jc") else {
        return ValueReport::default();
    };
    ValueReport {
        value: Some(jc_name(jc.attr("w:val")).to_owned()),
        sources: vec![rule_source(source)],
    }
}

/// The cell padding of the profile's table style, else of the template's default table
/// style, else Word's: 0.19 cm on the left and right, none above and below (LAY-15).
fn cell_padding(facts: &TableStyleFacts) -> ValueReport<PaddingReport> {
    const WORD_HORIZONTAL: u32 = 108;
    let length = |twips: u32| report_length(i64::from(twips));
    let mut sources = Vec::new();
    for (_, style) in [&facts.horizontal, &facts.vertical].into_iter().flatten() {
        let source = RuleSource::Style {
            name: style.clone(),
        };
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    ValueReport {
        value: Some(PaddingReport {
            horizontal: length(facts.horizontal.as_ref().map_or(WORD_HORIZONTAL, |h| h.0)),
            vertical: length(facts.vertical.as_ref().map_or(0, |v| v.0)),
        }),
        sources,
    }
}

/// Whether the profile's table style draws borders, so that `tables.borders` does nothing
/// (LAY-16).
fn table_borders(facts: &TableStyleFacts) -> RuleReport {
    match &facts.borders {
        Some(name) => RuleReport {
            state: TemplateState::On,
            sources: vec![RuleSource::Style { name: name.clone() }],
        },
        None => RuleReport::default(),
    }
}

/// Whether the heading style `id` keeps with the next paragraph as the rule writes it
/// (LAY-05): on only when `w:keepNext` and `w:keepLines` both resolve to on, off when
/// `w:keepNext` is off, and mixed when it keeps with next but lets its lines split.
fn keep_rule(styles: &Styles, id: &str) -> RuleReport {
    let next = style_rule(styles, Some(id), "w:keepNext");
    if next.state != TemplateState::On {
        return next;
    }
    let lines = style_rule(styles, Some(id), "w:keepLines");
    let state = if lines.state == TemplateState::On {
        TemplateState::On
    } else {
        TemplateState::Mixed
    };
    RuleReport {
        state,
        sources: combine([next, lines]).sources,
    }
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

/// What an unset `tables.width` writes: `Off` (full width) when the table style is 100 %
/// wide along `w:basedOn`, else `On` (fits its content). Only the style counts, since the
/// template's sample tables never reach Formwork's tables (LAY-09).
fn style_width(facts: &TableStyleFacts, source: Option<RuleSource>) -> RuleReport {
    RuleReport {
        state: if facts.full_width {
            TemplateState::Off
        } else {
            TemplateState::On
        },
        sources: source.into_iter().collect(),
    }
}

/// What an unset `tables.split_rows` writes: `Off` (rows kept whole) when the table style
/// has `w:cantSplit`, else `On` (rows may split) (LAY-09).
fn style_split(facts: &TableStyleFacts, source: Option<RuleSource>) -> RuleReport {
    RuleReport {
        state: if facts.cant_split == Some(true) {
            TemplateState::Off
        } else {
            TemplateState::On
        },
        sources: source.into_iter().collect(),
    }
}

/// Whether the body starts on a new page after the template TOC: on when a page break,
/// or a section break that is not continuous, comes between them (TPL-18), else unset.
fn page_break_after_toc(prepared: &Prepared) -> Result<RuleReport, Error> {
    Ok(match follows_toc(&prepared.template, &prepared.body)? {
        TocGap::Break => RuleReport {
            state: TemplateState::On,
            sources: vec![RuleSource::PageBreak],
        },
        TocGap::NoToc | TocGap::Empty | TocGap::Content => RuleReport::default(),
    })
}

/// The paragraphs of the main document that the output keeps whose style is the heading
/// style of a level, or is based on one (LAY-02): those a heading rule reaches.
/// `headings` are the heading style ids, level 1 first.
fn outside_body(
    document: &Element,
    prepared: &Prepared,
    styles: &Styles,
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
        let level = styles.based_on_chain(&style).find_map(|id| {
            headings
                .iter()
                .position(|heading| heading.as_deref() == Some(id))
        });
        let (Some(level), Some(name)) = (level, styles.stored_name(&style)) else {
            continue;
        };
        found.push(OutsideBody {
            level: u8::try_from(level + 1).expect("six levels"),
            style: name.to_owned(),
            text: collapse(&paragraph.text),
        });
    }
    found
}
