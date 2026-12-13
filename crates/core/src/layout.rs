//! Layout rules of a profile variant (SPEC §6.1, V4-D3): table width, rows split across
//! pages, page breaks before and after headings, keep with next, widow control and TOC depth, and the page
//! numbers in the footer (`page_numbers:`, next to `layout:`). Since 4.7 also the pictures
//! (width, alignment, captions), the table cell padding and default borders, the body
//! paragraphs and the heading numbering; since 4.12 the number columns of the tables and
//! the lists kept with their introduction. This module holds the records, the resolved view
//! and the report of what a template already does; the output format's crate applies the
//! rules and fills the report.

use serde::{Deserialize, Deserializer, Serialize};

use crate::typography::is_true;

/// Number of heading levels a layout rule can name: `Heading 1` to `Heading 6`.
pub const HEADING_LEVELS: usize = 6;

/// Deepest level a TOC can list.
pub const MAX_TOC_LEVELS: u8 = 9;

/// The paragraph style the body paragraphs take when a `layout.body` rule is set, or when
/// the template has it (a baked one), so that the rules never reach `Normal`, which the
/// cover and the tables inherit (SPEC §7, LAY-17; applied by WP-119).
pub const BODY_STYLE: &str = "Formwork Body";

/// Twips in a centimetre, as Word rounds them.
const TWIPS_PER_CM: f64 = 1440.0 / 2.54;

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

/// A line spacing from 1 to 3 times single spacing, with at most two decimals (`1.15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct LineSpacing(u16);

/// A length in a profile: a number with at most two decimals and a unit, `cm`, `mm`, `pt`
/// or `in` (`1.25cm`, `6pt`). It is written back as read, without trailing zeros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Length {
    /// The number, in hundredths of `unit`.
    hundredths: u32,
    /// The unit it was written in.
    unit: LengthUnit,
}

/// The unit of a [`Length`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LengthUnit {
    Cm,
    Mm,
    Pt,
    In,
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

impl LineSpacing {
    /// The spacing as `w:line` with `w:lineRule="auto"`: 240 is single spacing.
    pub fn line(self) -> u32 {
        (u32::from(self.0) * 240).div_ceil(100)
    }
}

impl TryFrom<f64> for LineSpacing {
    type Error = String;

    fn try_from(spacing: f64) -> Result<Self, Self::Error> {
        let hundredths = (spacing * 100.0).round();
        if !(1.0..=3.0).contains(&spacing) {
            Err(format!("line_spacing: {spacing} is not between 1 and 3"))
        } else if (spacing * 100.0 - hundredths).abs() > 1e-6 {
            Err(format!(
                "line_spacing: {spacing} has more than two decimals"
            ))
        } else {
            Ok(Self(hundredths as u16))
        }
    }
}

impl From<LineSpacing> for f64 {
    fn from(spacing: LineSpacing) -> Self {
        f64::from(spacing.0) / 100.0
    }
}

impl Length {
    /// A length of `twips`, in centimetres rounded to hundredths, as a report shows it.
    pub fn from_twips(twips: u32) -> Self {
        Self {
            hundredths: (f64::from(twips) * 100.0 / TWIPS_PER_CM).round() as u32,
            unit: LengthUnit::Cm,
        }
    }

    /// The length in twips, rounded.
    pub fn twips(self) -> u32 {
        let per_unit = match self.unit {
            LengthUnit::Cm => TWIPS_PER_CM,
            LengthUnit::Mm => TWIPS_PER_CM / 10.0,
            LengthUnit::Pt => 20.0,
            LengthUnit::In => 1440.0,
        };
        (f64::from(self.hundredths) * per_unit / 100.0).round() as u32
    }

    /// Reads `text` as a length of at most `max`; an error names `key`, the rule it belongs
    /// to.
    fn parse(key: &str, text: &str, max: Length) -> Result<Self, String> {
        let invalid = || format!("{key}: `{text}` is not a length such as 1.25cm, 12pt or 0.5in");
        let trimmed = text.trim();
        let split = trimmed
            .find(|c: char| c.is_ascii_alphabetic())
            .ok_or_else(invalid)?;
        let (number, unit) = trimmed.split_at(split);
        let unit = match unit {
            "cm" => LengthUnit::Cm,
            "mm" => LengthUnit::Mm,
            "pt" => LengthUnit::Pt,
            "in" => LengthUnit::In,
            _ => return Err(invalid()),
        };
        let (whole, decimals) = number
            .trim_end()
            .split_once('.')
            .unwrap_or((number.trim_end(), ""));
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !digits(whole) || !digits(decimals) || decimals.len() > 2 {
            return Err(invalid());
        }
        let whole: u32 = whole.parse().map_err(|_| invalid())?;
        let decimals: u32 = format!("{decimals:0<2}").parse().map_err(|_| invalid())?;
        let length = Self {
            hundredths: whole
                .checked_mul(100)
                .and_then(|value| value.checked_add(decimals))
                .ok_or_else(invalid)?,
            unit,
        };
        if length.twips() > max.twips() {
            return Err(format!("{key}: {length} is not between 0 and {max}"));
        }
        Ok(length)
    }

    /// `whole` centimetres.
    const fn cm(whole: u32) -> Self {
        Self {
            hundredths: whole * 100,
            unit: LengthUnit::Cm,
        }
    }
}

impl std::fmt::Display for Length {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let unit = match self.unit {
            LengthUnit::Cm => "cm",
            LengthUnit::Mm => "mm",
            LengthUnit::Pt => "pt",
            LengthUnit::In => "in",
        };
        let (whole, decimals) = (self.hundredths / 100, self.hundredths % 100);
        match decimals {
            0 => write!(f, "{whole}{unit}"),
            _ if decimals % 10 == 0 => write!(f, "{whole}.{}{unit}", decimals / 10),
            _ => write!(f, "{whole}.{decimals:02}{unit}"),
        }
    }
}

impl Serialize for Length {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Reads `body.first_line_indent`.
fn first_line_indent<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Length>, D::Error> {
    length(deserializer, "first_line_indent", Length::cm(5))
}

/// Reads `tables.cell_padding.horizontal`.
fn cell_padding_horizontal<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Length>, D::Error> {
    length(deserializer, "cell_padding.horizontal", Length::cm(2))
}

/// Reads `tables.cell_padding.vertical`.
fn cell_padding_vertical<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Length>, D::Error> {
    length(deserializer, "cell_padding.vertical", Length::cm(2))
}

/// Reads the length of the rule `key`, at most `max`, failing with an error that names it.
/// A bare `0` needs no unit.
fn length<'de, D: Deserializer<'de>>(
    deserializer: D,
    key: &str,
    max: Length,
) -> Result<Option<Length>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|text| match text.trim() {
            "0" => Ok(Length::cm(0)),
            _ => Length::parse(key, &text, max),
        })
        .transpose()
        .map_err(serde::de::Error::custom)
}

/// What a template already does for each layout rule, as a conversion sees it (after
/// style learning, TPL-16). Shown next to the rules so that a rule the template already
/// follows reads as redundant, and a style rule that reaches the cover reads as a warning.
///
/// The table rules are the exception: Formwork writes the body tables itself and never
/// copies the template's sample tables, so a [`RuleSource::SampleTable`] source only hints
/// at what the template's author wanted. A table rule that matches it is never a no-op.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutReport {
    /// [`TemplateState::On`] when the template's sample tables fit their content,
    /// [`TemplateState::Off`] when they span the page. A hint only: see above.
    pub table_width: RuleReport,
    /// [`TemplateState::Off`] when the rows of the sample tables never split across pages.
    /// A hint only: with the rule unset, the rows Formwork writes may split, unless the
    /// profile's table style says otherwise.
    pub split_rows: RuleReport,
    /// Whether the heading style of each level starts a new page; index 0 is level 1.
    pub page_break_before: [RuleReport; HEADING_LEVELS],
    /// Whether the heading styles stay with the paragraph after them, with their lines kept
    /// together as the rule writes them: on only when both are, off when they do not keep
    /// with next, mixed when they keep with next but let their lines split.
    pub keep_with_next: RuleReport,
    /// Widow and orphan control of the body text.
    pub widow_control: RuleReport,
    /// How many heading levels the template's TOC lists, as a conversion keeps it: the
    /// upper bound of its `\o` range, else 3 (TPL-10). `None` when the template has no TOC.
    pub toc_levels: Option<u8>,
    /// Whether the body already starts on a new page after the template's TOC (TPL-18).
    pub page_break_after_toc: RuleReport,
    /// The alignment a picture paragraph gets without the rule (4.7, LAY-14).
    #[serde(default)]
    pub image_align: ValueReport<String>,
    /// The cell padding of the profile's table style, a hint only (4.7, LAY-15).
    #[serde(default)]
    pub cell_padding: ValueReport<PaddingReport>,
    /// [`TemplateState::On`] when the profile's table style draws borders, so the rule
    /// does nothing (4.7, LAY-16).
    #[serde(default)]
    pub table_borders: RuleReport,
    /// The template paragraphs outside the body in a heading style, which a heading rule
    /// reaches too (LAY-02).
    pub outside_body: Vec<OutsideBody>,
    /// The page number of the body section's pages, from its footer or else its header;
    /// `None` when the template shows none.
    #[serde(default)]
    pub page_numbers: Option<TemplatePageNumber>,
    /// The first-line indent the body paragraphs get without the rule (4.7, LAY-17), in
    /// centimetres; a hanging indent is negative (`-0.63cm`).
    #[serde(default)]
    pub first_line_indent: ValueReport<String>,
    /// The line spacing the body paragraphs get without the rule (4.7, LAY-17): a multiple
    /// of single spacing (`1.15`), else `exact 12pt` or `at least 12pt`.
    #[serde(default)]
    pub line_spacing: ValueReport<String>,
    /// Whether the body paragraphs are justified without the rule (4.7, LAY-17):
    /// [`TemplateState::On`] for `both` or `distribute`, [`TemplateState::Off`] for another
    /// alignment.
    #[serde(default)]
    pub justify: RuleReport,
    /// [`TemplateState::On`] when the template numbers its headings from one list (the
    /// numbered heading chain, HDG-08), with the style of level 1 as source (4.7, LAY-18).
    #[serde(default)]
    pub heading_numbering: RuleReport,
    /// Whether the template has the `caption` style that captions take; without it,
    /// Formwork adds its own (4.7, LAY-19, TPL-15). Captions themselves have no report: no
    /// template captions the pictures Formwork writes.
    #[serde(default)]
    pub caption_style: bool,
}

/// A length in twips as a report gives it: centimetres with at most two decimals, in the
/// profile's form (`0.19cm`), negative for a hanging indent (`-0.63cm`).
pub fn report_length(twips: i64) -> String {
    let length = Length::from_twips(u32::try_from(twips.unsigned_abs()).unwrap_or(u32::MAX));
    let sign = if twips < 0 && length.hundredths > 0 {
        "-"
    } else {
        ""
    };
    format!("{sign}{length}")
}

/// The page number a template shows on the pages of its body section: a `PAGE` field in
/// the footer or the header those pages use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplatePageNumber {
    /// Whether it is in the footer or the header.
    pub part: PageNumberPart,
    /// What it says.
    pub format: TemplatePageFormat,
    /// Where it is on its line: from a tab stop the number follows, else the paragraph's
    /// alignment.
    pub position: PageNumberPosition,
    /// Its text, with 3 for the page and 12 for the total, e.g. `Pg. 3 – Acme`.
    pub text: String,
    /// Whether its paragraph holds only the number and its label. Otherwise it shares its
    /// line with other content, and Formwork never changes it (LAY-06).
    pub alone: bool,
}

/// The part of a page that shows a template's page number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageNumberPart {
    /// The footer.
    Footer,
    /// The header.
    Header,
}

/// What a template's page number says: one of the formats of [`PageNumberFormat`], in
/// English or French, or another text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplatePageFormat {
    /// `3`.
    Number,
    /// `3 / 12`.
    OfTotal,
    /// `Page 3 of 12` or `Page 3 sur 12`.
    PageOfTotal,
    /// Any other text, shown in [`TemplatePageNumber::text`].
    Custom,
}

impl TemplatePageFormat {
    /// The format of a profile this one is, `None` for a custom text.
    pub fn known(self) -> Option<PageNumberFormat> {
        match self {
            Self::Number => Some(PageNumberFormat::Number),
            Self::OfTotal => Some(PageNumberFormat::OfTotal),
            Self::PageOfTotal => Some(PageNumberFormat::PageOfTotal),
            Self::Custom => None,
        }
    }
}

/// What the template gives a rule that takes a value, and where it says so (4.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueReport<T> {
    /// The value; `None` when the template does not say.
    pub value: Option<T>,
    /// Where the template sets it; empty when it is unset or Word's default.
    pub sources: Vec<RuleSource>,
}

impl<T> Default for ValueReport<T> {
    fn default() -> Self {
        Self {
            value: None,
            sources: Vec::new(),
        }
    }
}

/// The cell padding a table style gives, each side pair as a length in centimetres
/// (`0.19cm`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaddingReport {
    /// Left and right.
    pub horizontal: String,
    /// Top and bottom.
    pub vertical: String,
}

/// What the template does for one rule, and where it says so.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleReport {
    /// What the template does.
    pub state: TemplateState,
    /// Where the template sets it; empty when it is unset.
    pub sources: Vec<RuleSource>,
}

/// What a template does for one rule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TemplateState {
    /// The template does not say: Word's and LibreOffice's defaults apply.
    #[default]
    Unset,
    /// The template turns the rule on.
    On,
    /// The template turns the rule off.
    Off,
    /// Some of the places it applies to turn it on, others off.
    Mixed,
}

/// Where a template sets a rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleSource {
    /// A style: the one along the `basedOn` chain that sets the property, e.g. `heading 1`
    /// when `heading 2` only inherits it.
    Style {
        /// The style name as the template stores it (`w:name`, e.g. `heading 1`), the form
        /// the profile's `styles:` map takes. The app shows it localised.
        name: String,
    },
    /// The document defaults (`w:docDefaults`) or the settings part.
    DocDefaults,
    /// The tables of the template's sample content. They never reach the tables Formwork
    /// writes, so a table rule that matches them is never a no-op.
    SampleTable,
    /// The template's TOC field.
    TocField,
    /// A page or section break in the template content.
    PageBreak,
}

/// A template paragraph outside the body in a heading style, such as a cover title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideBody {
    /// The heading level whose style it uses, directly or through `basedOn`.
    pub level: u8,
    /// The paragraph's own style, as the template stores its name (`w:name`, e.g.
    /// `heading 1`), the form the profile's `styles:` map takes. The app shows it localised.
    pub style: String,
    /// The paragraph text.
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The YAML of the proposal (§4.1), every rule set.
    const FULL: &str = "tables:\n  width: content\n  split_rows: false\nheadings:\n  \
                        page_break_before:\n  - 1\n  page_break_after:\n  - 2\n  \
                        keep_with_next: true\nwidow_control: true\ntoc_levels: 3\n";

    #[test]
    fn the_record_reads_and_writes_every_rule() {
        let record: Layout = serde_saphyr::from_str(FULL).unwrap();
        assert_eq!(record.tables.width, Some(TableWidth::Content));
        assert_eq!(record.tables.split_rows, Some(false));
        assert_eq!(
            record.headings.page_break_before,
            Some(HeadingLevels(vec![1]))
        );
        assert_eq!(record.toc_levels, Some(TocLevels(3)));
        assert_eq!(serde_saphyr::to_string(&record).unwrap(), FULL);

        // `[]` is a value: it removes the template's breaks.
        let none: Layout = serde_saphyr::from_str("headings: {page_break_before: []}\n").unwrap();
        assert_eq!(
            none.headings.page_break_before,
            Some(HeadingLevels(Vec::new()))
        );
        let again: Layout =
            serde_saphyr::from_str(&serde_saphyr::to_string(&none).unwrap()).unwrap();
        assert_eq!(again, none);
        assert_eq!(
            none.rules().page_break_before,
            [Toggle::Off; HEADING_LEVELS]
        );

        // Levels are kept in order; unknown keys are ignored, as in the rest of a profile,
        // so a Formwork that predates a heading rule (4.4 and `page_break_after`) still
        // reads the record.
        let unordered: Layout = serde_saphyr::from_str(
            "headings: {page_break_before: [3, 1], spacing: 2}\nmargins: wide\n",
        )
        .unwrap();
        assert_eq!(
            unordered.headings.page_break_before,
            Some(HeadingLevels(vec![1, 3]))
        );
        assert!(Layout::default().is_unset());
        assert!(!unordered.is_unset());
        let off = Layout {
            enabled: false,
            ..Layout::default()
        };
        assert_eq!(serde_saphyr::to_string(&off).unwrap(), "enabled: false\n");
        assert_eq!(
            serde_saphyr::from_str::<Layout>("enabled: false\n").unwrap(),
            off
        );
    }

    #[test]
    fn unset_rules_leave_the_template_and_tables_fit_their_content() {
        let rules = Layout::default().rules();
        assert_eq!(rules.table_width, None);
        assert_eq!(
            rules,
            LayoutRules {
                table_width: None,
                ..LayoutRules::OFF
            }
        );

        let record: Layout = serde_saphyr::from_str(FULL).unwrap();
        let rules = record.rules();
        assert_eq!(rules.split_rows, Toggle::Off);
        assert_eq!(
            rules.page_break_before,
            [
                Toggle::On,
                Toggle::Off,
                Toggle::Off,
                Toggle::Off,
                Toggle::Off,
                Toggle::Off
            ]
        );
        assert_eq!(
            rules.page_break_after,
            [false, true, false, false, false, false]
        );
        assert_eq!(rules.keep_with_next, Toggle::On);
        assert_eq!(rules.widow_control, Toggle::On);
        assert_eq!(rules.toc_levels, Some(3));
        // `[]` breaks after no heading, as unset does: a template never does it (LAY-12).
        let none: Layout = serde_saphyr::from_str("headings: {page_break_after: []}\n").unwrap();
        assert_eq!(none.rules().page_break_after, [false; HEADING_LEVELS]);
        assert!(!none.is_unset());

        let page: Layout = serde_saphyr::from_str("tables: {width: page}\n").unwrap();
        assert_eq!(page.rules().table_width, Some(TableWidth::Page));
        // Turned off, nothing applies, the table width included.
        let off = Layout {
            enabled: false,
            ..record
        };
        assert_eq!(off.rules(), LayoutRules::OFF);
    }

    #[test]
    fn invalid_rules_fail_with_a_clear_error() {
        for (yaml, error) in [
            (
                "headings: {page_break_before: [0]}\n",
                "heading level 0 is not between 1 and 6",
            ),
            (
                "headings: {page_break_before: [1, 7]}\n",
                "heading level 7 is not between 1 and 6",
            ),
            (
                "headings: {page_break_before: [2, 1, 2]}\n",
                "page_break_before: heading level 2 is listed twice",
            ),
            (
                "headings: {page_break_after: [0]}\n",
                "page_break_after: heading level 0 is not between 1 and 6",
            ),
            (
                "headings: {page_break_after: [3, 3]}\n",
                "page_break_after: heading level 3 is listed twice",
            ),
            ("toc_levels: 0\n", "toc_levels: 0 is not between 1 and 9"),
            ("toc_levels: 10\n", "toc_levels: 10 is not between 1 and 9"),
            ("tables: {width: wide}\n", "wide"),
        ] {
            let message = serde_saphyr::from_str::<Layout>(yaml)
                .unwrap_err()
                .to_string();
            assert!(message.contains(error), "{yaml}: {message}");
        }
    }

    /// Every 4.7 rule set, as Formwork writes it.
    const FULL_4_7: &str = "tables:\n  cell_padding:\n    horizontal: 0.25cm\n    vertical: 2pt\n  \
                            borders: horizontal\nimages:\n  max_width: 80\n  align: center\n  \
                            captions: true\nbody:\n  first_line_indent: 1.5cm\n  justify: true\n  \
                            line_spacing: 1.15\nheadings:\n  numbering: false\n";

    #[test]
    fn the_4_7_rules_read_write_and_resolve() {
        let record: Layout = serde_saphyr::from_str(FULL_4_7).unwrap();
        assert_eq!(serde_saphyr::to_string(&record).unwrap(), FULL_4_7);
        let rules = record.rules();
        assert_eq!(rules.image_max_width, 80);
        assert_eq!(rules.image_align, Some(ImageAlign::Center));
        assert!(rules.captions);
        // 0.25 cm is 141.7 twips, 2 pt is 40.
        assert_eq!(
            rules.cell_padding,
            Padding {
                horizontal: Some(142),
                vertical: Some(40)
            }
        );
        assert_eq!(rules.table_borders, Some(TableBorders::Horizontal));
        assert_eq!(
            rules.body,
            BodyRules {
                first_line_indent: Some(850),
                justify: Toggle::On,
                line_spacing: Some(276),
            }
        );
        assert!(!rules.body.is_unset());
        assert_eq!(rules.heading_numbering, Toggle::Off);

        // Lengths come back as written, in their unit, without trailing zeros; a bare 0
        // needs none.
        for (written, read) in [
            ("1.50cm", "1.5cm"),
            ("12 pt", "12pt"),
            ("0.5in", "0.5in"),
            ("5mm", "5mm"),
            ("0", "0cm"),
            ("0.05cm", "0.05cm"),
        ] {
            let yaml = format!("body: {{first_line_indent: {written}}}\n");
            let record: Layout = serde_saphyr::from_str(&yaml).unwrap();
            let indent = record.body.first_line_indent.unwrap();
            assert_eq!(indent.to_string(), read, "{written}");
        }
        let single: Layout = serde_saphyr::from_str("body: {line_spacing: 1}\n").unwrap();
        assert_eq!(single.rules().body.line_spacing, Some(240));
        assert_eq!(
            serde_saphyr::from_str::<Layout>(&serde_saphyr::to_string(&single).unwrap()).unwrap(),
            single
        );

        // `captions: false` is the same as unset: a template never captions (LAY-19).
        let no_captions: Layout = serde_saphyr::from_str("images: {captions: false}\n").unwrap();
        assert!(!no_captions.is_unset());
        assert!(!no_captions.rules().captions);
        // Turned off, none applies.
        let off = Layout {
            enabled: false,
            ..record
        };
        assert_eq!(off.rules(), LayoutRules::OFF);
    }

    #[test]
    fn a_4_6_record_resolves_as_in_4_6() {
        let record: Layout = serde_saphyr::from_str(FULL).unwrap();
        assert!(record.images.is_unset() && record.body.is_unset());
        assert!(record.tables.cell_padding.is_unset());
        assert_eq!(serde_saphyr::to_string(&record).unwrap(), FULL);
        let rules = record.rules();
        assert_eq!(
            (
                rules.image_max_width,
                rules.image_align,
                rules.captions,
                rules.cell_padding,
                rules.table_borders,
                rules.body,
                rules.heading_numbering,
            ),
            (
                LayoutRules::OFF.image_max_width,
                LayoutRules::OFF.image_align,
                LayoutRules::OFF.captions,
                LayoutRules::OFF.cell_padding,
                LayoutRules::OFF.table_borders,
                LayoutRules::OFF.body,
                LayoutRules::OFF.heading_numbering,
            )
        );
    }

    #[test]
    fn invalid_4_7_rules_name_their_key() {
        for (yaml, error) in [
            (
                "images: {max_width: 5}\n",
                "max_width: 5 is not between 10 and 100",
            ),
            (
                "images: {max_width: 101}\n",
                "max_width: 101 is not between 10 and 100",
            ),
            (
                "images: {max_width: 1000}\n",
                "max_width: 1000 is not between 10 and 100",
            ),
            ("images: {align: justify}\n", "justify"),
            (
                "body: {first_line_indent: 6cm}\n",
                "first_line_indent: 6cm is not between 0 and 5cm",
            ),
            (
                "body: {first_line_indent: \"1,5cm\"}\n",
                "first_line_indent: `1,5cm` is not a length",
            ),
            (
                "body: {first_line_indent: 2}\n",
                "first_line_indent: `2` is not a length",
            ),
            (
                "body: {first_line_indent: 1.255cm}\n",
                "first_line_indent: `1.255cm` is not a length",
            ),
            (
                "body: {first_line_indent: -1cm}\n",
                "first_line_indent: `-1cm` is not a length",
            ),
            (
                "body: {line_spacing: 0.5}\n",
                "line_spacing: 0.5 is not between 1 and 3",
            ),
            (
                "body: {line_spacing: 1.125}\n",
                "line_spacing: 1.125 has more than two decimals",
            ),
            (
                "tables: {cell_padding: {horizontal: 3cm}}\n",
                "cell_padding.horizontal: 3cm is not between 0 and 2cm",
            ),
            (
                "tables: {cell_padding: {vertical: 1em}}\n",
                "cell_padding.vertical: `1em` is not a length",
            ),
            ("tables: {borders: double}\n", "double"),
        ] {
            let message = serde_saphyr::from_str::<Layout>(yaml)
                .unwrap_err()
                .to_string();
            assert!(message.contains(error), "{yaml}: {message}");
        }
    }

    #[test]
    fn each_4_7_rule_counts_in_the_profile_hash() {
        let package = crate::family::built_in_default().unwrap();
        let hash = package.hash().unwrap();
        let mut changed = package.clone();
        let variant = changed.family.variants.values_mut().next().unwrap();
        variant.layout = serde_saphyr::from_str("images: {captions: true}\n").unwrap();
        let captions = changed.hash().unwrap();
        assert_ne!(captions, hash);
        let variant = changed.family.variants.values_mut().next().unwrap();
        variant.layout = serde_saphyr::from_str("body: {first_line_indent: 1cm}\n").unwrap();
        assert_ne!(changed.hash().unwrap(), captions);
        assert_ne!(changed.hash().unwrap(), hash);
        let variant = changed.family.variants.values_mut().next().unwrap();
        variant.layout = Layout::default();
        assert_eq!(changed.hash().unwrap(), hash);
    }

    #[test]
    fn lay_20_lay_21_rules_read_write_and_resolve_off_when_unset() {
        let yaml = "tables:\n  align_numbers: true\nlists:\n  keep_with_intro: true\n";
        let record: Layout = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(serde_saphyr::to_string(&record).unwrap(), yaml);
        let rules = record.rules();
        assert!(rules.align_numbers && rules.keep_list_intro);
        // Unset and `false` are the same: no template does either.
        let unset = Layout::default().rules();
        assert!(!unset.align_numbers && !unset.keep_list_intro);
        let off: Layout = serde_saphyr::from_str(
            "tables: {align_numbers: false}\nlists: {keep_with_intro: false}\n",
        )
        .unwrap();
        assert!(!off.is_unset());
        assert!(!off.rules().align_numbers && !off.rules().keep_list_intro);
        // Turned off, neither applies.
        let disabled = Layout {
            enabled: false,
            ..record
        };
        assert_eq!(disabled.rules(), LayoutRules::OFF);
    }

    #[test]
    fn page_numbers_read_and_write_each_setting() {
        let yaml = "enabled: true\nformat: page_of_total\nposition: center\n";
        let record: PageNumbers = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(
            record,
            PageNumbers {
                enabled: Some(true),
                format: Some(PageNumberFormat::PageOfTotal),
                position: Some(PageNumberPosition::Center),
            }
        );
        assert_eq!(serde_saphyr::to_string(&record).unwrap(), yaml);
        let of_total: PageNumbers = serde_saphyr::from_str("format: of_total\n").unwrap();
        assert_eq!(of_total.format, Some(PageNumberFormat::OfTotal));
        assert!(PageNumbers::default().is_unset() && !of_total.is_unset());
        let message = serde_saphyr::from_str::<PageNumbers>("position: middle\n")
            .unwrap_err()
            .to_string();
        assert!(message.contains("middle"), "{message}");
        assert_eq!(TemplatePageFormat::Custom.known(), None);
        assert_eq!(
            TemplatePageFormat::OfTotal.known(),
            Some(PageNumberFormat::OfTotal)
        );
    }

    #[test]
    fn the_report_reads_as_json() {
        let mut report = LayoutReport::default();
        report.page_break_before[0] = RuleReport {
            state: TemplateState::On,
            sources: vec![RuleSource::Style {
                name: "heading 1".into(),
            }],
        };
        report.outside_body.push(OutsideBody {
            level: 1,
            style: "heading 1".into(),
            text: "Cover title".into(),
        });
        report.page_numbers = Some(TemplatePageNumber {
            part: PageNumberPart::Footer,
            format: TemplatePageFormat::Custom,
            position: PageNumberPosition::Right,
            text: "Pg. 3 – Acme".into(),
            alone: true,
        });
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(
            json["page_numbers"],
            serde_json::json!({ "part": "footer", "format": "custom", "position": "right", "text": "Pg. 3 – Acme", "alone": true })
        );
        assert_eq!(
            json["page_break_before"][0],
            serde_json::json!({ "state": "on", "sources": [{ "kind": "style", "name": "heading 1" }] })
        );
        assert_eq!(json["table_width"]["state"], "unset");
        assert_eq!(json["toc_levels"], serde_json::Value::Null);
        assert_eq!(json["outside_body"][0]["text"], "Cover title");
        let again: LayoutReport = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(again, report);
        // A report of Formwork 4.0 has no page numbers.
        let mut older = json;
        older.as_object_mut().unwrap().remove("page_numbers");
        let older: LayoutReport = serde_json::from_value(older).unwrap();
        assert_eq!(older.page_numbers, None);
    }

    #[test]
    fn lay_17_lay_18_lay_19_reports_read_without_their_fields_and_give_lengths_in_cm() {
        let mut report = LayoutReport {
            first_line_indent: ValueReport {
                value: Some(report_length(-357)),
                sources: vec![RuleSource::DocDefaults],
            },
            ..LayoutReport::default()
        };
        report.heading_numbering.state = TemplateState::On;
        report.caption_style = true;
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(
            json["first_line_indent"],
            serde_json::json!({ "value": "-0.63cm", "sources": [{ "kind": "doc_defaults" }] })
        );
        assert_eq!(json["line_spacing"]["value"], serde_json::Value::Null);
        assert_eq!(json["heading_numbering"]["state"], "on");
        // A report of Formwork 4.6 has none of the 4.7 fields.
        let mut older = json;
        for key in [
            "first_line_indent",
            "line_spacing",
            "justify",
            "heading_numbering",
            "caption_style",
        ] {
            older.as_object_mut().unwrap().remove(key);
        }
        let older: LayoutReport = serde_json::from_value(older).unwrap();
        assert_eq!(older.heading_numbering, RuleReport::default());
        assert!(!older.caption_style);
        assert_eq!(report_length(567), "1cm");
        assert_eq!(report_length(108), "0.19cm");
        assert_eq!(report_length(0), "0cm");
    }
}
