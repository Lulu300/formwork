//! What a bake changed in the template and which rules the profile keeps.

use formwork_core::Profile;
use formwork_core::layout::{Layout, PageNumbers, TableWidth};
use serde::Serialize;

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

impl LayoutKey {
    /// Removes this rule from `layout` and `numbers`, and returns records that set only it.
    pub(super) fn take(
        self,
        layout: &mut Layout,
        numbers: &mut PageNumbers,
    ) -> (Layout, PageNumbers) {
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
    pub(super) fn is_set(self, profile: &Profile) -> bool {
        let (layout, numbers) = self.take(
            &mut profile.layout.clone(),
            &mut profile.page_numbers.clone(),
        );
        !layout.is_unset() || !numbers.is_unset()
    }

    /// `profile` with this rule alone, turned on.
    pub(super) fn alone(self, profile: &Profile) -> Profile {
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
