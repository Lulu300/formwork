//! What a template already does for each layout rule, as the output format's crate reports
//! it.

use serde::{Deserialize, Serialize};

use super::length::Length;
use super::{HEADING_LEVELS, PageNumberFormat, PageNumberPosition};

/// What a template already does for each layout rule, as a conversion sees it (after
/// style learning, TPL-16). Shown next to the rules so that a rule the template already
/// follows reads as redundant, and a style rule that reaches the cover reads as a warning.
///
/// The table rules are the exception: Formwork writes the body tables itself, so they
/// report what an unset rule writes, from the profile's table style alone (LAY-09), and a
/// table rule that matches it is never a no-op.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutReport {
    /// What an unset width writes: [`TemplateState::On`] when the table style fits the
    /// content, [`TemplateState::Off`] when it is 100 % wide. A hint only: see above.
    pub table_width: RuleReport,
    /// What unset split rows write: [`TemplateState::Off`] when the table style keeps
    /// rows whole (`w:cantSplit`), else [`TemplateState::On`]. A hint only: see above.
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
