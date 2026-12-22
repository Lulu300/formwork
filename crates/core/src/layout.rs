//! Layout rules of a profile variant (SPEC §6.1, V4-D3): table width, rows split across
//! pages, page breaks before and after headings, keep with next, widow control and TOC depth, and the page
//! numbers in the footer (`page_numbers:`, next to `layout:`). Since 4.7 also the pictures
//! (width, alignment, captions), the table cell padding and default borders, the body
//! paragraphs and the heading numbering; since 4.12 the number columns of the tables and
//! the lists kept with their introduction. This module holds the records, the resolved view
//! and the report of what a template already does; the output format's crate applies the
//! rules and fills the report.

use length::{cell_padding_horizontal, cell_padding_vertical, first_line_indent};
use serde::{Deserialize, Deserializer, Serialize};

use crate::typography::is_true;

mod length;
mod report;

pub use length::{Length, LineSpacing};
pub use report::{
    LayoutReport, OutsideBody, PaddingReport, PageNumberPart, RuleReport, RuleSource,
    TemplatePageFormat, TemplatePageNumber, TemplateState, ValueReport, report_length,
};

/// Number of heading levels a layout rule can name: `Heading 1` to `Heading 6`.
pub const HEADING_LEVELS: usize = 6;

/// Deepest level a TOC can list.
pub const MAX_TOC_LEVELS: u8 = 9;

/// The paragraph style the body paragraphs take when a `layout.body` rule is set, or when
/// the template has it (a baked one), so that the rules never reach `Normal`, which the
/// cover and the tables inherit (SPEC §7, LAY-17; applied by WP-119).
pub const BODY_STYLE: &str = "Formwork Body";

/// The `layout` record of a variant, as in `profile.yaml`. A rule left unset leaves the
/// template as it is, except the table width ([`Layout::rules`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// `false` skips every rule, the table width included: the output is laid out as in
    /// Formwork 3.0. Set for one conversion by `ConvertRequest::skip_layout`.
    #[serde(skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// Rules for the tables Formwork writes in the body.
    #[serde(skip_serializing_if = "TableLayout::is_unset")]
    pub tables: TableLayout,
    /// Rules for the pictures Formwork writes in the body (4.7).
    #[serde(skip_serializing_if = "ImageLayout::is_unset")]
    pub images: ImageLayout,
    /// Rules for the body paragraphs (4.7).
    #[serde(skip_serializing_if = "BodyLayout::is_unset")]
    pub body: BodyLayout,
    /// Rules for the lists Formwork writes in the body (4.12).
    #[serde(skip_serializing_if = "ListLayout::is_unset")]
    pub lists: ListLayout,
    /// Rules for the heading styles.
    #[serde(skip_serializing_if = "HeadingLayout::is_unset")]
    pub headings: HeadingLayout,
    /// Widow and orphan control for the whole document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widow_control: Option<bool>,
    /// The heading levels the TOC lists, from 1 to this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toc_levels: Option<TocLevels>,
}

/// The `tables` rules of a [`Layout`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TableLayout {
    /// How wide a table is. Unset follows the profile's table style: [`TableWidth::Page`]
    /// when it says 100 %, else [`TableWidth::Content`] (V4-D3, LAY-09).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<TableWidth>,
    /// `false`: a row never splits across two pages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split_rows: Option<bool>,
    /// The space between a cell's border and its text (4.7, LAY-15).
    #[serde(skip_serializing_if = "CellPadding::is_unset")]
    pub cell_padding: CellPadding,
    /// The borders of a table whose table style has none (4.7, LAY-16).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borders: Option<TableBorders>,
    /// `true`: a column whose body cells all hold numbers or amounts is right-aligned,
    /// unless the Markdown aligns it (4.12, LAY-20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align_numbers: Option<bool>,
}

/// The `lists` rules of a [`Layout`] (4.12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListLayout {
    /// `true`: a list stays on the page of the paragraph that introduces it, whole when
    /// it is short (LAY-21).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_with_intro: Option<bool>,
}

/// The `cell_padding` of a [`TableLayout`]: each side pair left unset follows the table
/// style.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CellPadding {
    /// Left and right padding, 0 to 2 cm.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "cell_padding_horizontal"
    )]
    pub horizontal: Option<Length>,
    /// Top and bottom padding, 0 to 2 cm.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "cell_padding_vertical"
    )]
    pub vertical: Option<Length>,
}

/// The borders a table gets when its table style draws none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableBorders {
    /// Every border: around the table and between its rows and columns.
    Grid,
    /// Lines only: above and below the table and between its rows.
    Horizontal,
}

/// The `images` rules of a [`Layout`] (4.7): the pictures alone in their paragraph, a
/// Mermaid diagram included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageLayout {
    /// The widest a picture may be, in percent of the text width (LAY-13).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_width: Option<ImageWidth>,
    /// Where a picture goes on its line (LAY-14).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<ImageAlign>,
    /// `true`: a picture with a title gets a numbered caption under it (LAY-19).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub captions: Option<bool>,
}

/// The widest a picture may be, in percent of the text width, from 10 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct ImageWidth(u8);

/// Where a picture goes on its line: the same three places as a page number.
pub type ImageAlign = PageNumberPosition;

/// The `body` rules of a [`Layout`] (4.7, LAY-17): they go on [`BODY_STYLE`], never on the
/// template's own styles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BodyLayout {
    /// The indent of a paragraph's first line, 0 to 5 cm; `0cm` removes the template's.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "first_line_indent"
    )]
    pub first_line_indent: Option<Length>,
    /// `true` justifies the body paragraphs, `false` aligns them left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub justify: Option<bool>,
    /// The line spacing, as a multiple of single spacing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_spacing: Option<LineSpacing>,
}

/// The `headings` rules of a [`Layout`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeadingLayout {
    /// The levels whose headings start a new page. The levels left out never do, so `[]`
    /// removes the page breaks of the template's heading styles.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "page_break_before"
    )]
    pub page_break_before: Option<HeadingLevels>,
    /// The levels whose headings end their page: the block after each one starts a new
    /// page (LAY-12). No template style can do it, so the levels left out never do.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "page_break_after"
    )]
    pub page_break_after: Option<HeadingLevels>,
    /// A heading stays on the same page as the paragraph after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_with_next: Option<bool>,
    /// Whether the heading styles are numbered (4.7, LAY-18).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering: Option<bool>,
}

/// How wide a table Formwork writes is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableWidth {
    /// The columns fit their content, and the table is no wider than they need.
    Content,
    /// The table spans the text width with equal columns, as in Formwork 3.0.
    Page,
}

/// Heading levels, each from 1 to [`HEADING_LEVELS`] and listed once. Kept in ascending
/// order, whatever the order written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(into = "Vec<u8>")]
pub struct HeadingLevels(Vec<u8>);

/// A TOC depth, from 1 to [`MAX_TOC_LEVELS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct TocLevels(u8);

/// The `page_numbers` record of a variant, next to `layout:` in `profile.yaml`: page numbers
/// in the footer of the body section. Each setting left unset follows the template. It is
/// a variant key of its own, not a key of `layout:`, so that Formwork 4.0, which keeps the
/// variant keys it does not know, keeps it too. `layout.enabled: false` skips it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageNumbers {
    /// Whether the pages show a number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// What the number says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<PageNumberFormat>,
    /// Where the number goes on its line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<PageNumberPosition>,
}

/// What a page number says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageNumberFormat {
    /// `3`.
    Number,
    /// `3 / 12`.
    OfTotal,
    /// `Page 3 of 12`, or `Page 3 sur 12` in a French variant.
    PageOfTotal,
}

/// Where a page number goes on its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageNumberPosition {
    /// At the left margin.
    Left,
    /// Centred.
    Center,
    /// At the right margin.
    Right,
}

impl PageNumbers {
    /// Whether the record sets nothing, so a variant without one stays without one.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

/// What a conversion does about one rule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Toggle {
    /// Nothing: the template's own setting stays.
    #[default]
    Template,
    /// The rule is turned on, whatever the template says.
    On,
    /// The rule is turned off, whatever the template says.
    Off,
}

/// The rules of one conversion: a [`Layout`] record with its defaults resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutRules {
    /// How wide tables are; `None` follows the profile's table style: full width when it
    /// says 100 %, else [`TableWidth::Content`] (V4-D3, LAY-09).
    pub table_width: Option<TableWidth>,
    /// Whether table rows may split across pages; [`Toggle::Off`] keeps each row on one page.
    pub split_rows: Toggle,
    /// Whether the headings of each level start a new page; index 0 is level 1.
    pub page_break_before: [Toggle; HEADING_LEVELS],
    /// Whether the block after each heading of a level starts a new page; index 0 is
    /// level 1. A template never does it (LAY-12), so it has no "as the template" state.
    pub page_break_after: [bool; HEADING_LEVELS],
    /// Whether headings stay with the paragraph after them.
    pub keep_with_next: Toggle,
    /// Widow and orphan control.
    pub widow_control: Toggle,
    /// How many heading levels the TOC lists; `None` keeps the template's depth, and
    /// Formwork's own for a TOC it writes.
    pub toc_levels: Option<u8>,
    /// The widest a picture may be, in percent of the text width; 100 as before 4.7.
    pub image_max_width: u8,
    /// Where a picture alone in its paragraph goes; `None` keeps the body style's alignment.
    pub image_align: Option<ImageAlign>,
    /// Whether a picture with a title gets a caption. A template never does it, so it has
    /// no "as the template" state.
    pub captions: bool,
    /// The cell padding of the body tables, in twips; `None` keeps the table style's.
    pub cell_padding: Padding,
    /// The borders of a body table whose table style has none; `None` writes none.
    pub table_borders: Option<TableBorders>,
    /// The rules of the body paragraphs.
    pub body: BodyRules,
    /// Whether the heading styles are numbered.
    pub heading_numbering: Toggle,
    /// Whether the columns of numbers of the body tables are right-aligned (LAY-20). A
    /// template never aligns the tables Formwork writes, so it has no "as the template"
    /// state.
    pub align_numbers: bool,
    /// Whether a list keeps with the paragraph before it, and a short one with itself
    /// (LAY-21). No style can tell a list's introduction, so it has no "as the template"
    /// state.
    pub keep_list_intro: bool,
}

/// Cell padding in twips, each pair of sides `None` when it follows the table style.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Padding {
    /// Left and right.
    pub horizontal: Option<u32>,
    /// Top and bottom.
    pub vertical: Option<u32>,
}

/// The body paragraph rules of one conversion, resolved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BodyRules {
    /// The first-line indent in twips; `None` keeps the template's.
    pub first_line_indent: Option<u32>,
    /// [`Toggle::On`] justifies, [`Toggle::Off`] aligns left.
    pub justify: Toggle,
    /// The line spacing as `w:line` with `w:lineRule="auto"`, in 240ths of a line;
    /// `None` keeps the template's.
    pub line_spacing: Option<u32>,
}

impl BodyRules {
    /// Whether no body rule is set, so the body paragraphs take [`BODY_STYLE`] only when the
    /// template has it.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            enabled: true,
            tables: TableLayout::default(),
            images: ImageLayout::default(),
            body: BodyLayout::default(),
            lists: ListLayout::default(),
            headings: HeadingLayout::default(),
            widow_control: None,
            toc_levels: None,
        }
    }
}

impl Layout {
    /// Whether the record sets nothing, so a variant without one stays without one.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }

    /// The rules of a conversion with this record: each rule set here, else "as the
    /// template", and tables fit their content unless `width` or a full-width table style
    /// says otherwise. A record
    /// turned off gives [`LayoutRules::OFF`].
    pub fn rules(&self) -> LayoutRules {
        if !self.enabled {
            return LayoutRules::OFF;
        }
        let listed = |levels: &Option<HeadingLevels>, index: usize| {
            let level = u8::try_from(index + 1).expect("six levels fit in u8");
            levels.as_ref().map(|levels| levels.0.contains(&level))
        };
        let before = &self.headings.page_break_before;
        let after = &self.headings.page_break_after;
        LayoutRules {
            table_width: self.tables.width,
            split_rows: self.tables.split_rows.into(),
            page_break_before: std::array::from_fn(|index| listed(before, index).into()),
            page_break_after: std::array::from_fn(|index| listed(after, index) == Some(true)),
            keep_with_next: self.headings.keep_with_next.into(),
            widow_control: self.widow_control.into(),
            toc_levels: self.toc_levels.map(u8::from),
            image_max_width: self.images.max_width.map_or(100, u8::from),
            image_align: self.images.align,
            captions: self.images.captions == Some(true),
            cell_padding: Padding {
                horizontal: self.tables.cell_padding.horizontal.map(Length::twips),
                vertical: self.tables.cell_padding.vertical.map(Length::twips),
            },
            table_borders: self.tables.borders,
            body: BodyRules {
                first_line_indent: self.body.first_line_indent.map(Length::twips),
                justify: self.body.justify.into(),
                line_spacing: self.body.line_spacing.map(LineSpacing::line),
            },
            heading_numbering: self.headings.numbering.into(),
            align_numbers: self.tables.align_numbers == Some(true),
            keep_list_intro: self.lists.keep_with_intro == Some(true),
        }
    }
}

impl TableLayout {
    /// Whether no table rule is set.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

impl HeadingLayout {
    /// Whether no heading rule is set.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

impl CellPadding {
    /// Whether neither pair of sides is set.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

impl ImageLayout {
    /// Whether no picture rule is set.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

impl BodyLayout {
    /// Whether no body rule is set.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

impl ListLayout {
    /// Whether no list rule is set.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

impl LayoutRules {
    /// The rules that change nothing: the template stays as it is and tables span the
    /// page, as in Formwork 3.0.
    pub const OFF: Self = Self {
        table_width: Some(TableWidth::Page),
        split_rows: Toggle::Template,
        page_break_before: [Toggle::Template; HEADING_LEVELS],
        page_break_after: [false; HEADING_LEVELS],
        keep_with_next: Toggle::Template,
        widow_control: Toggle::Template,
        toc_levels: None,
        image_max_width: 100,
        image_align: None,
        captions: false,
        cell_padding: Padding {
            horizontal: None,
            vertical: None,
        },
        table_borders: None,
        body: BodyRules {
            first_line_indent: None,
            justify: Toggle::Template,
            line_spacing: None,
        },
        heading_numbering: Toggle::Template,
        align_numbers: false,
        keep_list_intro: false,
    };
}

/// An unset rule is [`Toggle::Template`].
impl From<Option<bool>> for Toggle {
    fn from(value: Option<bool>) -> Self {
        match value {
            None => Self::Template,
            Some(true) => Self::On,
            Some(false) => Self::Off,
        }
    }
}

impl HeadingLevels {
    /// The levels of `levels`, checked and sorted; an error names `key`, the rule they
    /// belong to.
    fn new(key: &str, mut levels: Vec<u8>) -> Result<Self, String> {
        let max = HEADING_LEVELS as u8;
        if let Some(level) = levels.iter().find(|level| !(1..=max).contains(*level)) {
            return Err(format!(
                "{key}: heading level {level} is not between 1 and {max}"
            ));
        }
        levels.sort_unstable();
        if let Some(pair) = levels.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(format!("{key}: heading level {} is listed twice", pair[0]));
        }
        Ok(Self(levels))
    }
}

/// Reads the levels of `headings.page_break_before`.
fn page_break_before<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<HeadingLevels>, D::Error> {
    heading_levels(deserializer, "page_break_before")
}

/// Reads the levels of `headings.page_break_after`.
fn page_break_after<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<HeadingLevels>, D::Error> {
    heading_levels(deserializer, "page_break_after")
}

/// Reads the heading levels of the rule `key`, failing with an error that names it.
fn heading_levels<'de, D: Deserializer<'de>>(
    deserializer: D,
    key: &str,
) -> Result<Option<HeadingLevels>, D::Error> {
    Option::<Vec<u8>>::deserialize(deserializer)?
        .map(|levels| HeadingLevels::new(key, levels))
        .transpose()
        .map_err(serde::de::Error::custom)
}

impl From<HeadingLevels> for Vec<u8> {
    fn from(levels: HeadingLevels) -> Self {
        levels.0
    }
}

impl TryFrom<u8> for TocLevels {
    type Error = String;

    fn try_from(levels: u8) -> Result<Self, Self::Error> {
        if (1..=MAX_TOC_LEVELS).contains(&levels) {
            Ok(Self(levels))
        } else {
            Err(format!(
                "toc_levels: {levels} is not between 1 and {MAX_TOC_LEVELS}"
            ))
        }
    }
}

impl From<TocLevels> for u8 {
    fn from(levels: TocLevels) -> Self {
        levels.0
    }
}

impl TryFrom<u32> for ImageWidth {
    type Error = String;

    fn try_from(percent: u32) -> Result<Self, Self::Error> {
        match u8::try_from(percent) {
            Ok(percent @ 10..=100) => Ok(Self(percent)),
            _ => Err(format!("max_width: {percent} is not between 10 and 100")),
        }
    }
}

impl From<ImageWidth> for u8 {
    fn from(width: ImageWidth) -> Self {
        width.0
    }
}

impl From<ImageWidth> for u32 {
    fn from(width: ImageWidth) -> Self {
        width.0.into()
    }
}

#[cfg(test)]
mod tests;
