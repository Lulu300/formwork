//! Bake (L5, SPEC §10): the layout rules of a variant that a template can carry, written
//! into the template itself, so that every Word user of the template gets them. The style
//! and settings rules, the TOC depth, the page numbers, the body rules and the heading
//! numbering go in with the code a conversion uses (`layout.rs`, `toc.rs`,
//! `page_numbers.rs`, `body_style.rs`, `headings.rs`); the table width, split rows, cell
//! padding and default borders go into the profile's table style, which a conversion
//! follows (LAY-09, LAY-15, LAY-16). The styles whose proofing language differs from the
//! variant's are listed, and aligned one by one on request (V4-D4, LAY-10).

use std::collections::HashMap;
use std::ops::Range;

use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::layout::{
    BODY_STYLE, HEADING_LEVELS, Layout, Padding, PageNumbers, TableWidth, Toggle,
};
use formwork_core::profile::StyleRole;
use formwork_core::{Error, Output, Profile, Warning, message};
use serde::Serialize;

use super::convert::prepare;
use super::layout::{
    self, KEEP_LINES, KEEP_NEXT, PAGE_BREAK, StyleChanges, WIDOW_CONTROL, set_inner,
};
use super::learn::{Property, RPR_ORDER, STYLE_ORDER, children, merge};
use super::props::{full_tag, lang_element, proofing_tags, related_part, text_part};
use super::xml::{Edit, Element, parse, splice};
use super::{body_style, headings, locate_body, page_numbers, start_heading_ids, toc};
use crate::model::Block;
use crate::package::{Package, REL_STYLES};
use crate::read::{Role, Styles, on_off};
use crate::write::{HEADINGS, StyleKey, default_borders, style_id, table_style_facts};

/// A template with the layout rules of a variant baked in.
#[derive(Debug, Clone, PartialEq)]
pub struct Baked {
    /// The template, rules baked in.
    pub template: Vec<u8>,
    /// What the bake changed, and what stays in the profile.
    pub report: BakeReport,
}

/// What a bake changes in a template and in its variant (L5).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BakeReport {
    /// The changes to the template, in the order they are made.
    pub changes: Vec<BakeChange>,
    /// The rules that leave the profile: the baked template does what they ask, so a
    /// conversion without them gives the same document.
    pub removed: Vec<LayoutKey>,
    /// The rules that stay in the profile, and why (LAY-09).
    pub kept: Vec<KeptRule>,
    /// The styles whose proofing language differs from the variant's, code and no-proof
    /// styles left out (V4-D4, LAY-10), each aligned only when asked.
    pub languages: Vec<StyleLanguage>,
    /// The variant's `layout` after the bake, without the rules it removes.
    pub layout: Layout,
    /// The variant's `page_numbers` after the bake, unset when it removes them.
    pub page_numbers: PageNumbers,
}

/// One change a bake makes to a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BakeChange {
    /// A paragraph property of a style.
    Style {
        /// The style name as the template stores it (`w:name`, e.g. `heading 1`).
        style: String,
        /// The property.
        property: StyleProperty,
        /// Its value: on, or off (`w:val="0"`).
        on: bool,
    },
    /// Widow control in the document defaults (`w:docDefaults`).
    DocDefaults {
        /// Its value.
        on: bool,
    },
    /// The template's TOC field lists this many heading levels (`\o "1-n"`).
    TocLevels {
        /// The number of levels.
        levels: u8,
    },
    /// A TOC style the depth needs, added from the Formwork defaults (TPL-15).
    TocStyle {
        /// Its name, e.g. `TOC 4`.
        style: String,
    },
    /// The footers of the body section show the variant's page numbers (LAY-06 to LAY-08).
    PageNumbers,
    /// The profile's table style gets the default borders of `tables.borders` (LAY-16).
    TableBorders {
        /// The style name as the template stores it.
        style: String,
    },
    /// The profile's table style gets the width of `tables.width` (LAY-09).
    TableWidth {
        /// The style name as the template stores it.
        style: String,
        /// The width it now gives.
        width: TableWidth,
    },
    /// The profile's table style says whether rows split across pages (`tables.split_rows`,
    /// LAY-09).
    SplitRows {
        /// The style name as the template stores it.
        style: String,
        /// Whether rows may split.
        split: bool,
    },
    /// The profile's table style gets the cell padding of `tables.cell_padding` (LAY-15).
    CellPadding {
        /// The style name as the template stores it.
        style: String,
    },
    /// The current language written on a code or no-proof style, so that it keeps it when
    /// the style it is based on is aligned (LAY-10).
    LanguageKept {
        /// The style name as the template stores it.
        style: String,
        /// Its language, e.g. `en-US`.
        lang: String,
    },
    /// The style `Formwork Body`, added or changed to hold the body rules (LAY-17).
    BodyStyle,
    /// The heading styles are numbered, or no longer numbered (LAY-18).
    HeadingNumbering {
        /// Whether they are numbered.
        on: bool,
    },
    /// The proofing language of a style, aligned with the variant's (V4-D4).
    Language {
        /// The style name as the template stores it.
        style: String,
        /// Its language before, e.g. `en-US`.
        from: String,
        /// Its language now, e.g. `fr-FR`.
        to: String,
    },
}

/// A paragraph property a bake sets on a style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleProperty {
    /// `w:pageBreakBefore`: the paragraph starts a new page.
    PageBreakBefore,
    /// `w:keepNext`: the paragraph stays with the next one.
    KeepWithNext,
    /// `w:keepLines`: the paragraph's lines stay on one page.
    KeepLines,
    /// `w:widowControl`.
    WidowControl,
}

/// A layout rule of a variant: a key of its `layout` record, or its `page_numbers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutKey {
    /// `layout.tables.width`.
    TableWidth,
    /// `layout.tables.split_rows`.
    SplitRows,
    /// `layout.headings.page_break_before`.
    PageBreakBefore,
    /// `layout.headings.page_break_after`.
    PageBreakAfter,
    /// `layout.headings.keep_with_next`.
    KeepWithNext,
    /// `layout.widow_control`.
    WidowControl,
    /// `layout.toc_levels`.
    TocLevels,
    /// `page_numbers`.
    PageNumbers,
    /// `layout.tables.cell_padding`.
    CellPadding,
    /// `layout.tables.borders`.
    TableBorders,
    /// `layout.images.max_width`.
    ImageMaxWidth,
    /// `layout.images.align`.
    ImageAlign,
    /// `layout.images.captions`.
    Captions,
    /// `layout.body.first_line_indent`.
    FirstLineIndent,
    /// `layout.body.justify`.
    Justify,
    /// `layout.body.line_spacing`.
    LineSpacing,
    /// `layout.headings.numbering`.
    HeadingNumbering,
    /// `layout.tables.align_numbers`.
    AlignNumbers,
    /// `layout.lists.keep_with_intro`.
    KeepWithIntro,
}

/// A rule that stays in the profile after a bake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KeptRule {
    /// The rule.
    pub rule: LayoutKey,
    /// Why it stays.
    pub reason: KeptReason,
}

/// Why a rule stays in the profile after a bake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeptReason {
    /// A table rule Formwork applies by the content of each table, such as the number
    /// columns: no table style carries it (LAY-20).
    Tables,
    /// A table rule a table style carries, but the template lacks the profile's table
    /// style: Formwork adds its own to each document (LAY-09).
    NoTableStyle,
    /// A page break after a heading is a block Formwork writes after it: no style
    /// property carries it (LAY-12).
    BreakAfter,
    /// A picture rule: no template part carries it, since a template has no pictures in
    /// its body (LAY-13, LAY-14, LAY-19).
    Images,
    /// A list rule: Formwork writes it on the paragraphs of each list, by its length and
    /// the paragraph before it; no style carries it (LAY-21).
    Lists,
    /// The TOC depth of a template without a TOC: it shapes the TOC Formwork writes.
    NoTemplateToc,
    /// The layout rules of the variant are turned off (`layout.enabled: false`).
    TurnedOff,
    /// Where the page number goes depends on whether the document's body starts on a new
    /// page, after a cover (LAY-07).
    DependsOnDocument,
    /// The template's page number cannot be changed: its warning says why (LAY-06, LAY-07).
    NotApplied,
    /// The baked template still differs from what the rule asks, as a conversion sees it:
    /// the styles learned from its samples (TPL-16), the copies of its deepest numbered
    /// heading (HDG-08) or the heading styles it lacks (TPL-15). Without the rule, the
    /// output would change.
    StillNeeded,
}

/// A style whose proofing language differs from the variant's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleLanguage {
    /// The style name as the template stores it (`w:name`).
    pub style: String,
    /// Its language, e.g. `en-US`.
    pub lang: String,
    /// The language aligning it gives, the variant's with a region, e.g. `fr-FR`.
    pub to: String,
    /// Whether this bake aligns it.
    pub aligned: bool,
    /// The styles that inherit its language through `w:basedOn`, which aligning it aligns
    /// too, by stored name.
    pub inherited: Vec<String>,
    /// The code and no-proof styles that inherit its language: aligning it writes their
    /// current language on them, so that they keep it.
    pub kept: Vec<String>,
}

/// Every rule, in the order the report lists them.
const RULES: [LayoutKey; 19] = [
    LayoutKey::TableWidth,
    LayoutKey::SplitRows,
    LayoutKey::PageBreakBefore,
    LayoutKey::PageBreakAfter,
    LayoutKey::KeepWithNext,
    LayoutKey::WidowControl,
    LayoutKey::TocLevels,
    LayoutKey::PageNumbers,
    LayoutKey::CellPadding,
    LayoutKey::TableBorders,
    LayoutKey::ImageMaxWidth,
    LayoutKey::ImageAlign,
    LayoutKey::Captions,
    LayoutKey::FirstLineIndent,
    LayoutKey::Justify,
    LayoutKey::LineSpacing,
    LayoutKey::HeadingNumbering,
    LayoutKey::AlignNumbers,
    LayoutKey::KeepWithIntro,
];

impl LayoutKey {
    /// Removes this rule from `layout` and `numbers`, and returns records that set only it.
    fn take(self, layout: &mut Layout, numbers: &mut PageNumbers) -> (Layout, PageNumbers) {
        let mut only = Layout::default();
        let mut only_numbers = PageNumbers::default();
        match self {
            Self::TableWidth => only.tables.width = layout.tables.width.take(),
            Self::SplitRows => only.tables.split_rows = layout.tables.split_rows.take(),
            Self::PageBreakBefore => {
                only.headings.page_break_before = layout.headings.page_break_before.take();
            }
            Self::PageBreakAfter => {
                only.headings.page_break_after = layout.headings.page_break_after.take();
            }
            Self::KeepWithNext => {
                only.headings.keep_with_next = layout.headings.keep_with_next.take();
            }
            Self::WidowControl => only.widow_control = layout.widow_control.take(),
            Self::TocLevels => only.toc_levels = layout.toc_levels.take(),
            Self::PageNumbers => only_numbers = std::mem::take(numbers),
            Self::CellPadding => {
                only.tables.cell_padding = std::mem::take(&mut layout.tables.cell_padding);
            }
            Self::TableBorders => only.tables.borders = layout.tables.borders.take(),
            Self::ImageMaxWidth => only.images.max_width = layout.images.max_width.take(),
            Self::ImageAlign => only.images.align = layout.images.align.take(),
            Self::Captions => only.images.captions = layout.images.captions.take(),
            Self::FirstLineIndent => {
                only.body.first_line_indent = layout.body.first_line_indent.take();
            }
            Self::Justify => only.body.justify = layout.body.justify.take(),
            Self::LineSpacing => only.body.line_spacing = layout.body.line_spacing.take(),
            Self::HeadingNumbering => {
                only.headings.numbering = layout.headings.numbering.take();
            }
            Self::AlignNumbers => only.tables.align_numbers = layout.tables.align_numbers.take(),
            Self::KeepWithIntro => {
                only.lists.keep_with_intro = layout.lists.keep_with_intro.take();
            }
        }
        (only, only_numbers)
    }

    /// Whether `profile` sets this rule.
    fn is_set(self, profile: &Profile) -> bool {
        let (layout, numbers) = self.take(
            &mut profile.layout.clone(),
            &mut profile.page_numbers.clone(),
        );
        !layout.is_unset() || !numbers.is_unset()
    }

    /// `profile` with this rule alone, turned on.
    fn alone(self, profile: &Profile) -> Profile {
        let (layout, page_numbers) = self.take(
            &mut profile.layout.clone(),
            &mut profile.page_numbers.clone(),
        );
        Profile {
            layout,
            page_numbers,
            ..profile.clone()
        }
    }
}

/// Bakes the layout rules of `profile`, a variant in the language `lang`, into `template`:
///
/// - the page breaks before headings, keep with next and widow control, into the styles
///   and the document defaults, as a conversion writes them into its output;
/// - the TOC depth, into the template's TOC field, with the `TOC n` styles it needs;
/// - the page numbers, into the footers of the body section, unless where they go depends
///   on the document (LAY-07);
/// - the body rules, into a `Formwork Body` style, and the heading numbering, into the
///   heading styles and the numbering part, as a conversion writes them (LAY-17, LAY-18);
/// - the table width, split rows, cell padding and default borders, into the profile's
///   table style when the template has it (LAY-09, LAY-15, LAY-16).
///
/// The number columns (LAY-20), the page breaks after headings (LAY-12), the picture
/// rules (LAY-13, LAY-14, LAY-19) and the list rule (LAY-21) stay in the profile. A rule
/// leaves the profile only when
/// the baked template, prepared as a conversion prepares it, already does all it asks;
/// else it stays, so the output never changes. The styles in another proofing language than
/// `lang` are listed, and those named in `align` (by name or id) take it (V4-D4). The
/// warnings are those of the page numbers (LAY-06 to LAY-08).
pub(crate) fn bake(
    template: &[u8],
    profile: &Profile,
    lang: &str,
    align: &[String],
) -> Result<Output<Baked>, Error> {
    let mut docx = Package::open(template)?;
    let mut warnings = Vec::new();
    let mut report = BakeReport {
        layout: profile.layout.clone(),
        page_numbers: profile.page_numbers.clone(),
        ..BakeReport::default()
    };
    let (languages, aligned) = align_languages(&mut docx, profile, lang, Align::Named(align))?;
    report.languages = languages;

    let set: Vec<LayoutKey> = RULES
        .into_iter()
        .filter(|rule| rule.is_set(profile))
        .collect();
    if !profile.layout.enabled {
        report.kept = set
            .into_iter()
            .map(|rule| KeptRule {
                rule,
                reason: KeptReason::TurnedOff,
            })
            .collect();
        report.changes = aligned;
        return Ok(Output {
            value: Baked {
                template: docx.save()?,
                report,
            },
            warnings,
        });
    }

    let changes = layout::plan(&mut docx, profile, &[], &mut Vec::new())?;
    layout::write(&mut docx, &changes)?;
    report.changes = style_changes(&docx, profile, &changes)?;
    let rules = profile.layout.rules();
    if body_style::apply(&mut docx, profile, &rules.body, &mut Vec::new())? {
        report.changes.push(BakeChange::BodyStyle);
    }
    let numbering = rules.heading_numbering;
    if headings::number(&mut docx, profile, numbering, &[], &mut Vec::new())? {
        let on = numbering == Toggle::On;
        report.changes.push(BakeChange::HeadingNumbering { on });
    }
    let mut reasons = HashMap::from([
        (LayoutKey::PageBreakAfter, KeptReason::BreakAfter),
        (LayoutKey::ImageMaxWidth, KeptReason::Images),
        (LayoutKey::ImageAlign, KeptReason::Images),
        (LayoutKey::Captions, KeptReason::Images),
        (LayoutKey::AlignNumbers, KeptReason::Tables),
        (LayoutKey::KeepWithIntro, KeptReason::Lists),
    ]);
    match bake_table_style(&mut docx, profile)? {
        Some(changes) => report.changes.extend(changes),
        None => reasons.extend(TABLE_STYLE_RULES.map(|rule| (rule, KeptReason::NoTableStyle))),
    }
    if !profile.page_numbers.is_unset() {
        match bake_page_numbers(&mut docx, profile, lang)? {
            None => {
                reasons.insert(LayoutKey::PageNumbers, KeptReason::DependsOnDocument);
            }
            Some((changed, numbers)) => {
                if changed {
                    report.changes.push(BakeChange::PageNumbers);
                }
                if !changed && !numbers.is_empty() {
                    reasons.insert(LayoutKey::PageNumbers, KeptReason::NotApplied);
                }
                warnings.extend(numbers);
            }
        }
    }
    if let Some(levels) = profile.layout.rules().toc_levels
        && !bake_toc(&mut docx, profile, levels, &mut report.changes)?
    {
        reasons.insert(LayoutKey::TocLevels, KeptReason::NoTemplateToc);
    }
    report.changes.extend(aligned);
    let baked = docx.save()?;

    for rule in set {
        if redundant(&baked, profile, lang, rule)? {
            rule.take(&mut report.layout, &mut report.page_numbers);
            report.removed.push(rule);
        } else {
            let reason = reasons
                .get(&rule)
                .copied()
                .unwrap_or(KeptReason::StillNeeded);
            report.kept.push(KeptRule { rule, reason });
        }
    }
    Ok(Output {
        value: Baked {
            template: baked,
            report,
        },
        warnings,
    })
}

/// Writes the TOC depth `levels` into the TOC field of the template, with the `TOC n` styles
/// it needs, and adds what changed to `changes`. Returns whether the template has a TOC.
fn bake_toc(
    docx: &mut Package,
    profile: &Profile,
    levels: u8,
    changes: &mut Vec<BakeChange>,
) -> Result<bool, Error> {
    let (main, document, body) = body_of(docx, profile)?;
    let Some(deeper) = toc::with_toc_depth(&document, &body, levels)? else {
        return Ok(false);
    };
    if deeper != document {
        docx.set_part(&main, deeper.into_bytes());
        changes.push(BakeChange::TocLevels { levels });
    }
    for level in 1..=levels {
        let mut added = Vec::new();
        style_id(docx, profile, StyleKey::Toc(level), &mut added)?;
        if !added.is_empty() {
            let style = format!("TOC {level}");
            changes.push(BakeChange::TocStyle { style });
        }
    }
    Ok(true)
}

/// The table rules a table style carries (LAY-09, LAY-15, LAY-16).
const TABLE_STYLE_RULES: [LayoutKey; 4] = [
    LayoutKey::TableWidth,
    LayoutKey::SplitRows,
    LayoutKey::CellPadding,
    LayoutKey::TableBorders,
];

/// Children of `w:tblPr`, in schema order.
const TBL_PR_ORDER: &[&str] = &[
    "w:tblStyle",
    "w:tblpPr",
    "w:tblOverlap",
    "w:bidiVisual",
    "w:tblStyleRowBandSize",
    "w:tblStyleColBandSize",
    "w:tblW",
    "w:jc",
    "w:tblCellSpacing",
    "w:tblInd",
    "w:tblBorders",
    "w:shd",
    "w:tblLayout",
    "w:tblCellMar",
    "w:tblLook",
];

/// Writes the table rules of `profile` that a table style carries into the profile's
/// table style, as a conversion then reads them (LAY-09, LAY-15, LAY-16): the width
/// (`w:tblW`, 100 % or auto), whether rows split (`w:cantSplit` in its `w:trPr`), the cell
/// padding (`w:tblCellMar`) and, when the style draws none, the default borders. Returns
/// the changes, or `None` when the template lacks that style.
fn bake_table_style(
    docx: &mut Package,
    profile: &Profile,
) -> Result<Option<Vec<BakeChange>>, Error> {
    let Some(id) = docx.find_style_id(profile.style(StyleRole::Table))? else {
        return Ok(None);
    };
    let facts = table_style_facts(docx, Some(&id))?;
    let Some((part, xml)) = related_part(docx, REL_STYLES)? else {
        return Ok(None);
    };
    let root = parse(&xml)?;
    let Some(style) = table_style(&root, &xml, &id) else {
        return Ok(None);
    };
    let name = style.child_val(&xml, "w:name").unwrap_or(id);
    let tables = &profile.layout.tables;
    let mut table_pr: Vec<Property> = Vec::new();
    let mut row_pr: Vec<Property> = Vec::new();
    let mut changes = Vec::new();
    if let Some(width) = tables.width
        && (width == TableWidth::Page) != facts.full_width
    {
        let element = match width {
            TableWidth::Page => r#"<w:tblW w:w="5000" w:type="pct"/>"#,
            TableWidth::Content => r#"<w:tblW w:w="0" w:type="auto"/>"#,
        };
        table_pr.push(("w:tblW".to_owned(), element.to_owned()));
        let style = name.clone();
        changes.push(BakeChange::TableWidth { style, width });
    }
    if let Some(split) = tables.split_rows
        && (facts.cant_split == Some(true)) == split
    {
        let element = if split {
            r#"<w:cantSplit w:val="0"/>"#
        } else {
            "<w:cantSplit/>"
        };
        row_pr.push(("w:cantSplit".to_owned(), element.to_owned()));
        let style = name.clone();
        changes.push(BakeChange::SplitRows { style, split });
    }
    let padding = profile.layout.rules().cell_padding;
    if let Some(margins) = padded_margins(style, &xml, padding) {
        table_pr.push(("w:tblCellMar".to_owned(), margins));
        let style = name.clone();
        changes.push(BakeChange::CellPadding { style });
    }
    if let Some(borders) = tables.borders
        && facts.borders.is_none()
    {
        table_pr.push(("w:tblBorders".to_owned(), default_borders(borders)));
        changes.push(BakeChange::TableBorders { style: name });
    }
    let mut parts: Vec<Property> = Vec::new();
    for (tag, direct, order) in [
        ("w:tblPr", table_pr, TBL_PR_ORDER),
        ("w:trPr", row_pr, &["w:cantSplit"][..]),
    ] {
        if direct.is_empty() {
            continue;
        }
        let current = style
            .child(tag)
            .map_or_else(Vec::new, |pr| children(pr, &xml));
        let inner = merge(current, &direct, order);
        parts.push((tag.to_owned(), format!("<{tag}>{inner}</{tag}>")));
    }
    if !parts.is_empty() {
        let inner = merge(children(style, &xml), &parts, STYLE_ORDER);
        let edit = set_inner(style, &xml, inner);
        docx.set_part(&part, splice(&xml, vec![edit]).into_bytes());
    }
    Ok(Some(changes))
}

/// The table style `id` among the styles of `root`.
fn table_style<'a>(root: &'a Element, xml: &str, id: &str) -> Option<&'a Element> {
    root.child("w:styles")?
        .children_named("w:style")
        .find(|style| style.attr(xml, "w:styleId").as_deref() == Some(id))
}

/// The `w:tblCellMar` the table style `style` needs for `padding`, its other sides kept;
/// `None` when its own margins already give each side `padding` sets (LAY-15).
fn padded_margins(style: &Element, xml: &str, padding: Padding) -> Option<String> {
    let own = style
        .child("w:tblPr")
        .and_then(|pr| pr.child("w:tblCellMar"));
    // Each side in schema order, with its other name (`w:start` for `w:left`).
    let sides = [
        ("w:top", padding.vertical, "w:top"),
        ("w:left", padding.horizontal, "w:start"),
        ("w:bottom", padding.vertical, "w:bottom"),
        ("w:right", padding.horizontal, "w:end"),
    ];
    let mut changed = false;
    let mut inner = String::new();
    for (side, wanted, other) in sides {
        let current = own.and_then(|mar| mar.child(side).or_else(|| mar.child(other)));
        match wanted {
            Some(twips) => {
                let dxa = current.filter(|el| el.attr(xml, "w:type").is_none_or(|t| t == "dxa"));
                let have = dxa.and_then(|el| el.attr(xml, "w:w")?.parse::<u32>().ok());
                changed |= have != Some(twips);
                inner += &format!(r#"<{side} w:w="{twips}" w:type="dxa"/>"#);
            }
            None => inner += current.map_or("", |el| el.raw(xml)),
        }
    }
    changed.then(|| format!("<w:tblCellMar>{inner}</w:tblCellMar>"))
}

/// The report lines of the style and document default `changes`, named as the template
/// stores the styles.
fn style_changes(
    docx: &Package,
    profile: &Profile,
    changes: &StyleChanges,
) -> Result<Vec<BakeChange>, Error> {
    let styles = Styles::read(docx, profile)?;
    let mut lines = Vec::new();
    for (id, properties) in &changes.styles {
        let style = styles.stored_name(id).unwrap_or(id).to_owned();
        for (name, on) in properties {
            let property = match *name {
                PAGE_BREAK => StyleProperty::PageBreakBefore,
                KEEP_NEXT => StyleProperty::KeepWithNext,
                KEEP_LINES => StyleProperty::KeepLines,
                WIDOW_CONTROL => StyleProperty::WidowControl,
                _ => continue,
            };
            lines.push(BakeChange::Style {
                style: style.clone(),
                property,
                on: *on,
            });
        }
    }
    lines.extend(
        changes
            .widow_control
            .map(|on| BakeChange::DocDefaults { on }),
    );
    Ok(lines)
}

/// The main document of `docx`: its part name, its text, and the range the generated
/// body replaces.
fn body_of(docx: &Package, profile: &Profile) -> Result<(String, String, Range<usize>), Error> {
    let main = docx.main_document()?;
    let document = text_part(docx, &main)?;
    let h1 = start_heading_ids(docx, profile)?;
    let body = locate_body(&document, profile.body.start, &h1)?.value;
    Ok((main, document, body))
}

/// Writes the page numbers of `profile` into the footers of `docx`, as a conversion
/// writes them. `None`, with nothing written, when where they go depends on whether the
/// document's body starts on a new page (LAY-07); else whether anything changed, and the
/// warnings.
fn bake_page_numbers(
    docx: &mut Package,
    profile: &Profile,
    lang: &str,
) -> Result<Option<(bool, Vec<Warning>)>, Error> {
    let (main, _, body) = body_of(docx, profile)?;
    let mut flowing = docx.clone();
    let warnings = page_numbers::apply(&mut flowing, &main, &body, profile, lang, false)?;
    let mut breaking = docx.clone();
    page_numbers::apply(&mut breaking, &main, &body, profile, lang, true)?;
    if flowing != breaking {
        return Ok(None);
    }
    let changed = flowing != *docx;
    *docx = flowing;
    Ok(Some((changed, warnings)))
}

/// Whether `rule` of `profile` changes nothing in a conversion with the `baked` template,
/// so it can leave the profile: the template, prepared as a conversion prepares it for a
/// document with every heading level (TPL-15, TPL-16, HDG-08), already does what it asks.
fn redundant(baked: &[u8], profile: &Profile, lang: &str, rule: LayoutKey) -> Result<bool, Error> {
    let alone = rule.alone(profile);
    let levels = (1..=HEADING_LEVELS).map(|level| u8::try_from(level).expect("six levels"));
    let prepared = prepare(baked, &alone, Toggle::Template, levels.clone())?.value;
    let mut docx = prepared.docx.clone();
    let rules = alone.layout.rules();
    match rule {
        LayoutKey::PageBreakAfter
        | LayoutKey::ImageMaxWidth
        | LayoutKey::ImageAlign
        | LayoutKey::Captions
        | LayoutKey::AlignNumbers
        | LayoutKey::KeepWithIntro => Ok(false),
        // The profile's table style, when the template has it, now does what the rule
        // asks: a conversion without the rule follows it.
        LayoutKey::TableWidth
        | LayoutKey::SplitRows
        | LayoutKey::CellPadding
        | LayoutKey::TableBorders => {
            let Some(id) = docx.find_style_id(alone.style(StyleRole::Table))? else {
                return Ok(false);
            };
            let facts = table_style_facts(&docx, Some(&id))?;
            let tables = &alone.layout.tables;
            Ok(match rule {
                LayoutKey::TableWidth => tables
                    .width
                    .is_some_and(|width| (width == TableWidth::Page) == facts.full_width),
                LayoutKey::SplitRows => tables
                    .split_rows
                    .is_some_and(|split| (facts.cant_split == Some(true)) != split),
                LayoutKey::CellPadding => {
                    let (_, xml) = related_part(&docx, REL_STYLES)?.unwrap_or_default();
                    let root = parse(&xml)?;
                    table_style(&root, &xml, &id).is_some_and(|style| {
                        padded_margins(style, &xml, rules.cell_padding).is_none()
                    })
                }
                _ => facts.borders.is_some(),
            })
        }
        LayoutKey::PageBreakBefore | LayoutKey::KeepWithNext | LayoutKey::WidowControl => {
            // The heading styles the template lacks are added first, so that only the
            // rule's own changes count.
            for role in HEADINGS {
                style_id(&mut docx, &alone, StyleKey::Role(role), &mut Vec::new())?;
            }
            let headings: Vec<Block> = levels
                .map(|level| Block::Heading {
                    level,
                    content: Vec::new(),
                })
                .collect();
            Ok(layout::plan(&mut docx, &alone, &headings, &mut Vec::new())?.is_empty())
        }
        LayoutKey::TocLevels => {
            let Some(levels) = alone.layout.toc_levels.map(u8::from) else {
                return Ok(true);
            };
            let same = toc::with_toc_depth(&prepared.template, &prepared.body, levels)?
                .is_some_and(|document| document == prepared.template);
            let mut added = Vec::new();
            for level in 1..=levels {
                style_id(&mut docx, &alone, StyleKey::Toc(level), &mut added)?;
            }
            Ok(same && added.is_empty())
        }
        // The template's `Formwork Body` already gives what the rule asks.
        LayoutKey::FirstLineIndent | LayoutKey::Justify | LayoutKey::LineSpacing => {
            Ok(docx.find_style_id(BODY_STYLE)?.is_some()
                && !body_style::apply(&mut docx, &alone, &rules.body, &mut Vec::new())?)
        }
        LayoutKey::HeadingNumbering => Ok(!headings::number(
            &mut docx,
            &alone,
            rules.heading_numbering,
            &[],
            &mut Vec::new(),
        )?),
        LayoutKey::PageNumbers => {
            for body_break in [false, true] {
                let mut numbered = prepared.docx.clone();
                let warnings = page_numbers::apply(
                    &mut numbered,
                    &prepared.main,
                    &prepared.body,
                    &alone,
                    lang,
                    body_break,
                )?;
                if numbered != prepared.docx || !warnings.is_empty() {
                    return Ok(false);
                }
            }
            Ok(true)
        }
    }
}

/// Which styles in another proofing language [`align_languages`] aligns.
#[derive(Clone, Copy)]
pub(super) enum Align<'a> {
    /// Those named, by name or id (a bake, V4-D4); a name not listed fails.
    Named(&'a [String]),
    /// Every one (a conversion with `align_proofing`, TPL-14).
    All,
}

/// The styles of `docx` whose own proofing language is not `lang`'s (V4-D4): never a code
/// style of `profile` or a style based on one, nor a style that turns proofing off
/// (`w:noProof`), itself or through `w:basedOn` (LAY-10). Each one `align` asks for takes
/// `lang` with a region, as TPL-14 writes it, and so do the styles that inherit its
/// language through `w:basedOn`; a code or no-proof style among them gets its current
/// language written on itself, so that it keeps it. Returns the list and the changes made.
pub(super) fn align_languages(
    docx: &mut Package,
    profile: &Profile,
    lang: &str,
    align: Align,
) -> Result<(Vec<StyleLanguage>, Vec<BakeChange>), Error> {
    let mut listed: Vec<(String, StyleLanguage)> = Vec::new();
    let mut changes = Vec::new();
    let primary = primary_subtag(lang);
    if let Some((part, xml)) = related_part(docx, REL_STYLES)?
        && primary != UNDETERMINED
    {
        let root = parse(&xml)?;
        let styles = Styles::read(docx, profile)?;
        let element = root.child("w:styles");
        let to = element.and_then(|styles| full_tag(&primary, &proofing_tags(styles, &xml)));
        let all: Vec<&Element> = element
            .into_iter()
            .flat_map(|styles| styles.children_named("w:style"))
            .collect();
        let own = own_languages(&all, &xml);
        // The style whose own language a style shows: the nearest of its chain with one.
        let source = |id: &str| {
            styles
                .based_on_chain(id)
                .find(|link| own.contains_key(*link))
                .map(str::to_owned)
        };
        let keeps = |id: &str| {
            matches!(styles.role(Some(id)), Role::CodeBlock | Role::CodeChar)
                || no_proof(&styles, id)
        };
        let mut edits: Vec<Edit> = Vec::new();
        for style in &all {
            let (Some(id), Some(to)) = (style.attr(&xml, "w:styleId"), to.as_ref()) else {
                continue;
            };
            let Some((old, from)) = own.get(&id) else {
                continue;
            };
            if primary_subtag(from) == primary || keeps(&id) {
                continue;
            }
            let name = styles.stored_name(&id).unwrap_or(&id).to_owned();
            let aligned = match align {
                Align::Named(names) => names
                    .iter()
                    .any(|asked| asked.eq_ignore_ascii_case(&name) || *asked == id),
                Align::All => true,
            };
            let mut inherited = Vec::new();
            let mut kept = Vec::new();
            for heir in &all {
                let Some(heir_id) = heir.attr(&xml, "w:styleId") else {
                    continue;
                };
                if heir_id == id || source(&heir_id).as_deref() != Some(id.as_str()) {
                    continue;
                }
                let heir_name = styles.stored_name(&heir_id).unwrap_or(&heir_id).to_owned();
                if !keeps(&heir_id) {
                    inherited.push(heir_name);
                    continue;
                }
                if aligned {
                    edits.push(pinned_language(heir, &xml, from));
                    changes.push(BakeChange::LanguageKept {
                        style: heir_name.clone(),
                        lang: from.clone(),
                    });
                }
                kept.push(heir_name);
            }
            if aligned {
                edits.push((old.span.clone(), lang_element(&xml, Some(old), to)));
                changes.push(BakeChange::Language {
                    style: name.clone(),
                    from: from.clone(),
                    to: to.clone(),
                });
            }
            listed.push((
                id,
                StyleLanguage {
                    style: name,
                    lang: from.clone(),
                    to: to.clone(),
                    aligned,
                    inherited,
                    kept,
                },
            ));
        }
        if !edits.is_empty() {
            docx.set_part(&part, splice(&xml, edits).into_bytes());
        }
    }
    if let Align::Named(names) = align {
        check_listed(names, &listed, lang)?;
    }
    Ok((
        listed.into_iter().map(|(_, style)| style).collect(),
        changes,
    ))
}

/// The language element and value each of `styles` has of its own, by style id.
fn own_languages<'e>(styles: &[&'e Element], xml: &str) -> HashMap<String, (&'e Element, String)> {
    let mut own = HashMap::new();
    for style in styles {
        let id = style.attr(xml, "w:styleId");
        let old = style.child("w:rPr").and_then(|rpr| rpr.child("w:lang"));
        if let (Some(id), Some(old)) = (id, old)
            && let Some(value) = old.attr(xml, "w:val")
        {
            own.insert(id, (old, value));
        }
    }
    own
}

/// Fails when one of the `asked` styles, by name or id, is not among the `listed` ones,
/// those in another proofing language than `lang`.
fn check_listed(
    asked: &[String],
    listed: &[(String, StyleLanguage)],
    lang: &str,
) -> Result<(), Error> {
    let unknown: Vec<&str> = asked
        .iter()
        .filter(|asked| {
            !listed
                .iter()
                .any(|(id, style)| asked.eq_ignore_ascii_case(&style.style) || *asked == id)
        })
        .map(String::as_str)
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    let candidates: Vec<&str> = listed.iter().map(|(_, s)| s.style.as_str()).collect();
    let candidates = if candidates.is_empty() {
        "-".to_owned()
    } else {
        candidates.join(", ")
    };
    Err(Error::Usage(message::usage_align_unknown_style(
        unknown.join(", "),
        lang,
        candidates,
    )))
}

/// The edit that writes the language `lang` on the style `style` itself, in its run
/// properties, so that it keeps it when the style it is based on changes language.
fn pinned_language(style: &Element, xml: &str, lang: &str) -> Edit {
    let pin = ("w:lang".to_owned(), lang_element(xml, None, lang));
    let current = style
        .child("w:rPr")
        .map_or_else(Vec::new, |rpr| children(rpr, xml));
    let rpr = format!("<w:rPr>{}</w:rPr>", merge(current, &[pin], RPR_ORDER));
    let inner = merge(
        children(style, xml),
        &[("w:rPr".to_owned(), rpr)],
        STYLE_ORDER,
    );
    set_inner(style, xml, inner)
}

/// Whether text in the style `id` is never proofed (`w:noProof`, the nearest style of its
/// `w:basedOn` chain that says so).
fn no_proof(styles: &Styles, id: &str) -> bool {
    styles
        .run_properties(id)
        .iter()
        .rev()
        .find_map(|rpr| rpr.child("w:noProof"))
        .is_some_and(|element| on_off(element.attr("w:val")))
}
