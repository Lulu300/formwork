//! Style lookup by name, with Formwork default definitions for styles the
//! template lacks (TPL-15).

use std::collections::BTreeMap;

use formwork_core::layout::{MAX_TOC_LEVELS, TableBorders};
use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile, Warning, message};
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::Event;

use super::HEADINGS;
use super::xml::{element, esc, first_element};
use crate::package::{Package, REL_STYLES};
use crate::read::on_off;
use crate::template::headings::new_style_id;
use crate::template::props::related_part;
use crate::template::xml::{Element, parse};

/// Monospace font of the default code styles (COD-10).
const CODE_FONT: &str = "Consolas";
/// Muted text color of the default `Code Char` style.
const CODE_TEXT: &str = "A33A3A";
/// Fill color of the default `Code Block` style.
const CODE_FILL: &str = "F8F3E3";
/// Namespace of WordprocessingML.
const W_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/// Relationship type of the font table part.
const REL_FONT_TABLE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable";

/// A style the body needs: a profile role, or a style with a fixed built-in name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum StyleKey {
    /// A role whose name the profile can override.
    Role(StyleRole),
    /// `footnote reference`, the footnote number style.
    FootnoteReference,
    /// `TOC 1` to `TOC 9`.
    Toc(u8),
    /// [`CAPTION_STYLE`], the style of figure captions (LAY-19).
    Caption,
}

/// The name of Word's built-in caption style, which figure captions take (LAY-19).
pub(crate) const CAPTION_STYLE: &str = "caption";

impl StyleKey {
    fn name(self, profile: &Profile) -> String {
        match self {
            Self::Role(role) => profile.style(role).to_owned(),
            Self::FootnoteReference => "footnote reference".to_owned(),
            Self::Toc(level) => format!("TOC {level}"),
            Self::Caption => CAPTION_STYLE.to_owned(),
        }
    }
}

/// Style ids resolved so far, so each style is looked up or added once.
#[derive(Debug, Default)]
pub(super) struct Styles {
    ids: BTreeMap<StyleKey, String>,
    /// How many styles were added to the template so far: the styles part changes only then.
    added: usize,
}

impl Styles {
    /// How many styles were added to the template so far.
    pub(super) fn added(&self) -> usize {
        self.added
    }

    /// The style id for `key`. A style missing from the template is added from
    /// the Formwork defaults, with a TPL-15 warning.
    pub(super) fn id(
        &mut self,
        package: &mut Package,
        profile: &Profile,
        key: StyleKey,
        warnings: &mut Vec<Warning>,
    ) -> Result<String, Error> {
        if let Some(id) = self.ids.get(&key) {
            return Ok(id.clone());
        }
        let name = key.name(profile);
        let id = match package.find_style_id(&name)? {
            Some(id) => id,
            None => {
                warnings.push(Warning::new(message::tpl_15_style(&name)));
                self.added += 1;
                add_default(package, key, &name)?
            }
        };
        self.ids.insert(key, id.clone());
        Ok(id)
    }
}

/// The id of the style for `key`, added from the Formwork defaults with a TPL-15 warning
/// when the template lacks it, as the body writer adds it.
pub(crate) fn style_id(
    package: &mut Package,
    profile: &Profile,
    key: StyleKey,
    warnings: &mut Vec<Warning>,
) -> Result<String, Error> {
    Styles::default().id(package, profile, key, warnings)
}

/// The Formwork definition of every style the converter uses, as `w:style` elements named
/// by `profile`, so a template can ship them natively instead of getting them added with a
/// TPL-15 warning. `Normal` is left out: the template defines it. So is [`CAPTION_STYLE`],
/// which only the opt-in figure captions take (LAY-19), so that the built-in template and
/// its output stay as they are. Style ids are the names without spaces.
pub fn default_styles(profile: &Profile) -> Vec<String> {
    use StyleRole::*;
    let roles = [
        CodeChar,
        CodeBlock,
        ListBullet,
        ListNumber,
        Quote,
        CalloutNote,
        CalloutTip,
        CalloutImportant,
        CalloutWarning,
        CalloutCaution,
        Table,
        Hyperlink,
        FootnoteText,
        HorizontalRule,
    ];
    let keys = HEADINGS
        .into_iter()
        .chain(roles)
        .map(StyleKey::Role)
        .chain([StyleKey::FootnoteReference])
        .chain((1..=MAX_TOC_LEVELS).map(StyleKey::Toc));
    keys.map(|key| {
        let name = key.name(profile);
        definition(key, &name, &name.replace(' ', ""), Some("Normal"))
    })
    .collect()
}

/// The content of the heading list of the built-in default template (decimal, `1.`,
/// `1.1.`…, a hanging indent per level): nine levels, the first six linked to the paragraph
/// styles of `style_ids` (`w:pStyle`), by level, when given. A template that numbers no
/// heading gets it when `layout.headings.numbering` is on (LAY-18).
pub fn default_heading_list(style_ids: &[Option<&str>]) -> String {
    let levels: String = (0..9)
        .map(|i| {
            let text: String = (1..=i + 1).map(|n| format!("%{n}.")).collect();
            let style = style_ids
                .get(i)
                .copied()
                .flatten()
                .map_or_else(String::new, |id| {
                    format!(r#"<w:pStyle w:val="{}"/>"#, esc(id))
                });
            let indent = 432 + 144 * i.min(5);
            format!(
                r#"<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="decimal"/>{style}<w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{indent}" w:hanging="{indent}"/></w:pPr></w:lvl>"#
            )
        })
        .collect();
    format!(r#"<w:multiLevelType w:val="multilevel"/>{levels}"#)
}

/// Gives a package without a styles part one made of the Formwork defaults named by
/// `profile`, with a TPL-15 warning. A package that has a styles part is left as it is.
pub(crate) fn ensure_styles_part(
    package: &mut Package,
    profile: &Profile,
) -> Result<Option<Warning>, Error> {
    if package.main_related(REL_STYLES)?.is_some() {
        return Ok(None);
    }
    let normal = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>"#;
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="{W_NAMESPACE}">{normal}{}</w:styles>"#,
        default_styles(profile).concat()
    );
    let main = package.main_document()?;
    package.add_part(
        "word/styles.xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml",
        &main,
        REL_STYLES,
        xml.into_bytes(),
    )?;
    Ok(Some(Warning::new(message::tpl_15_no_styles())))
}

/// The id of the style a style Formwork adds is based on: the one named `Normal`, if any.
pub(crate) fn added_style_base(package: &Package) -> Result<Option<String>, Error> {
    package.find_style_id("Normal")
}

/// The style body paragraphs get: the profile's body style, else the style it will be
/// added on, since a style the template lacks is added based on it (TPL-15).
pub(crate) fn body_style_or_base(
    package: &Package,
    profile: &Profile,
) -> Result<Option<String>, Error> {
    match package.find_style_id(profile.style(StyleRole::Body))? {
        Some(id) => Ok(Some(id)),
        None => added_style_base(package),
    }
}

/// Adds the Formwork definition of `key` under `name` and returns its new id.
fn add_default(package: &mut Package, key: StyleKey, name: &str) -> Result<String, Error> {
    let styles_part = package
        .main_related(REL_STYLES)?
        .ok_or_else(|| Error::Docx("package has no styles part".into()))?;
    let styles_xml = package.part_str(&styles_part).unwrap_or_default();
    let id = new_style_id(styles_xml, name);
    let normal = added_style_base(package)?;
    package.add_style(&definition(key, name, &id, normal.as_deref()))?;
    if matches!(
        key,
        StyleKey::Role(StyleRole::CodeBlock | StyleRole::CodeChar)
    ) {
        declare_code_font(package)?;
    }
    Ok(id)
}

/// Shape of a default style: its type and property elements.
struct Definition {
    kind: &'static str,
    custom: bool,
    ui_priority: Option<u32>,
    p_pr: String,
    r_pr: String,
    tbl_pr: &'static str,
}

impl Definition {
    fn paragraph(p_pr: impl Into<String>, r_pr: impl Into<String>) -> Self {
        Self {
            kind: "paragraph",
            custom: false,
            ui_priority: None,
            p_pr: p_pr.into(),
            r_pr: r_pr.into(),
            tbl_pr: "",
        }
    }

    fn character(r_pr: impl Into<String>) -> Self {
        Self {
            kind: "character",
            ..Self::paragraph("", r_pr)
        }
    }

    fn custom(self) -> Self {
        Self {
            custom: true,
            ..self
        }
    }

    fn priority(self, ui_priority: u32) -> Self {
        Self {
            ui_priority: Some(ui_priority),
            ..self
        }
    }
}

/// The `w:style` element of a Formwork default style, children in schema order.
fn definition(key: StyleKey, name: &str, id: &str, normal: Option<&str>) -> String {
    let code_font = format!(
        r#"<w:rFonts w:ascii="{CODE_FONT}" w:hAnsi="{CODE_FONT}" w:eastAsia="{CODE_FONT}" w:cs="{CODE_FONT}"/><w:noProof/>"#
    );
    let def = match key {
        StyleKey::Role(role) => match role {
            StyleRole::Heading1
            | StyleRole::Heading2
            | StyleRole::Heading3
            | StyleRole::Heading4
            | StyleRole::Heading5
            | StyleRole::Heading6 => {
                let level = heading_level(role);
                let size = [32, 28, 26, 24, 22, 22][usize::from(level - 1)];
                Definition::paragraph(
                    format!(
                        r#"<w:keepNext/><w:keepLines/><w:spacing w:before="240" w:after="60"/><w:outlineLvl w:val="{}"/>"#,
                        level - 1
                    ),
                    format!(r#"<w:b/><w:sz w:val="{size}"/>"#),
                )
                .priority(9)
            }
            StyleRole::Body => Definition::paragraph("", ""),
            StyleRole::TableText => {
                Definition::paragraph(r#"<w:spacing w:before="0" w:after="0"/>"#, "")
            }
            // No shading: run shading covers the whole line height.
            StyleRole::CodeChar => Definition::character(format!(
                r#"{code_font}<w:color w:val="{CODE_TEXT}"/><w:sz w:val="20"/>"#
            ))
            .custom(),
            // Borders in the fill color pad the box; consecutive lines share one box,
            // with space around it but not between its lines.
            StyleRole::CodeBlock => {
                let border = |side: &str| {
                    format!(
                        r#"<w:{side} w:val="single" w:sz="4" w:space="4" w:color="{CODE_FILL}"/>"#
                    )
                };
                let borders: String = ["top", "left", "bottom", "right"].map(border).concat();
                Definition::paragraph(
                    format!(
                        r#"<w:pBdr>{borders}</w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="{CODE_FILL}"/><w:spacing w:before="120" w:after="120" w:line="240" w:lineRule="auto"/><w:contextualSpacing/>"#
                    ),
                    format!(r#"{code_font}<w:sz w:val="20"/>"#),
                )
                .custom()
            }
            StyleRole::ListBullet | StyleRole::ListNumber => {
                Definition::paragraph(r#"<w:spacing w:after="60"/><w:contextualSpacing/>"#, "")
            }
            StyleRole::Quote => Definition::paragraph(
                r#"<w:spacing w:before="120" w:after="120"/><w:ind w:left="720" w:right="720"/>"#,
                r#"<w:i/><w:color w:val="57606A"/>"#,
            )
            .priority(29),
            StyleRole::CalloutNote
            | StyleRole::CalloutTip
            | StyleRole::CalloutImportant
            | StyleRole::CalloutWarning
            | StyleRole::CalloutCaution => {
                let (line, fill) = callout_colors(role);
                Definition::paragraph(
                    format!(
                        r#"<w:pBdr><w:left w:val="single" w:sz="24" w:space="8" w:color="{line}"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="{fill}"/><w:spacing w:before="0" w:after="0"/><w:ind w:left="240" w:right="240"/>"#
                    ),
                    "",
                )
                .custom()
            }
            StyleRole::Table => Definition {
                kind: "table",
                tbl_pr: r#"<w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tblBorders><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar>"#,
                ..Definition::paragraph(r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#, "")
            }
            .priority(39),
            StyleRole::Hyperlink => {
                Definition::character(r#"<w:color w:val="0563C1"/><w:u w:val="single"/>"#)
                    .priority(99)
            }
            StyleRole::FootnoteText => Definition::paragraph(
                r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
                r#"<w:sz w:val="20"/>"#,
            )
            .priority(99),
            StyleRole::HorizontalRule => Definition::paragraph(
                r#"<w:pBdr><w:bottom w:val="single" w:sz="6" w:space="1" w:color="auto"/></w:pBdr><w:spacing w:before="120" w:after="120"/>"#,
                "",
            )
            .custom(),
        },
        StyleKey::FootnoteReference => {
            Definition::character(r#"<w:vertAlign w:val="superscript"/>"#).priority(99)
        }
        StyleKey::Toc(level) => Definition::paragraph(
            format!(
                r#"<w:spacing w:after="100"/><w:ind w:left="{}"/>"#,
                220 * u32::from(level.saturating_sub(1))
            ),
            "",
        )
        .priority(39),
        // As Word's own: small italic text in a muted blue.
        StyleKey::Caption => Definition::paragraph(
            r#"<w:spacing w:after="200" w:line="240" w:lineRule="auto"/>"#,
            r#"<w:i/><w:iCs/><w:color w:val="44546A"/><w:sz w:val="18"/><w:szCs w:val="18"/>"#,
        )
        .priority(35),
    };
    let custom = if def.custom {
        r#" w:customStyle="1""#
    } else {
        ""
    };
    let mut x = format!(
        r#"<w:style w:type="{}"{custom} w:styleId="{}"><w:name w:val="{}"/>"#,
        def.kind,
        esc(id),
        esc(name)
    );
    if def.kind == "paragraph"
        && let Some(normal) = normal.filter(|normal| *normal != id)
    {
        x += &format!(
            r#"<w:basedOn w:val="{0}"/><w:next w:val="{0}"/>"#,
            esc(normal)
        );
    }
    if let Some(priority) = def.ui_priority {
        x += &format!(r#"<w:uiPriority w:val="{priority}"/>"#);
    }
    x += "<w:qFormat/>";
    if !def.p_pr.is_empty() {
        x += &format!("<w:pPr>{}</w:pPr>", def.p_pr);
    }
    if !def.r_pr.is_empty() {
        x += &format!("<w:rPr>{}</w:rPr>", def.r_pr);
    }
    if !def.tbl_pr.is_empty() {
        x += &format!("<w:tblPr>{}</w:tblPr>", def.tbl_pr);
    }
    x + "</w:style>"
}

/// Heading level of a heading role, 1 to 6.
fn heading_level(role: StyleRole) -> u8 {
    match role {
        StyleRole::Heading1 => 1,
        StyleRole::Heading2 => 2,
        StyleRole::Heading3 => 3,
        StyleRole::Heading4 => 4,
        StyleRole::Heading5 => 5,
        _ => 6,
    }
}

/// Border and shading colors of a callout style, as on GitHub.
fn callout_colors(role: StyleRole) -> (&'static str, &'static str) {
    match role {
        StyleRole::CalloutTip => ("1A7F37", "DAFBE1"),
        StyleRole::CalloutImportant => ("8250DF", "FBEFFF"),
        StyleRole::CalloutWarning => ("9A6700", "F7F4E8"),
        StyleRole::CalloutCaution => ("CF222E", "FFEBE9"),
        _ => ("115DF2", "D4F4F2"),
    }
}

/// Declares the code font in the font table as a fixed-pitch modern font with
/// Menlo as alternate, so readers without Consolas substitute a monospace font
/// such as Menlo or DejaVu Sans Mono (COD-10).
fn declare_code_font(package: &mut Package) -> Result<(), Error> {
    let Some(part) = package.main_related(REL_FONT_TABLE)? else {
        return Ok(());
    };
    let declared = package
        .part_str(&part)
        .is_some_and(|xml| xml.contains(&format!(r#"w:name="{CODE_FONT}""#)));
    if declared {
        return Ok(());
    }
    package.append_to_part(
        &part,
        &format!(
            r#"<w:font w:name="{CODE_FONT}"><w:altName w:val="Menlo"/><w:charset w:val="00"/><w:family w:val="modern"/><w:pitch w:val="fixed"/></w:font>"#
        ),
    )
}

/// The rule a table style draws under its header row, and the border between rows
/// inside the header, as `w:bottom` cell borders (TBL-11).
pub(super) struct HeaderRule {
    /// Bottom border of the first-row formatting: the rule under the header.
    pub rule: String,
    /// Inside horizontal border of the first-row formatting, else of the table.
    pub inner: String,
}

/// The header rule of table style `style_id`, when its first-row formatting sets a
/// bottom cell border and the style says which border goes between rows (TBL-11).
pub(super) fn header_rule(package: &Package, style_id: &str) -> Result<Option<HeaderRule>, Error> {
    let Some(part) = package.main_related(REL_STYLES)? else {
        return Ok(None);
    };
    let styles = package.part_str(&part).unwrap_or_default();
    Ok((|| {
        let style = element(styles, "style", "styleId", style_id)?;
        let first_row = element(style, "tblStylePr", "type", "firstRow")?;
        let borders = first_element(first_row, "tcBorders")?;
        let rule = first_element(borders, "bottom")?;
        // The style's own table properties come before its conditional formatting.
        let own = &style[..style.find("tblStylePr").unwrap_or(style.len())];
        let inner = first_element(borders, "insideH").or_else(|| {
            let table_borders = first_element(own, "tblBorders")?;
            first_element(table_borders, "insideH")
        })?;
        Some(HeaderRule {
            rule: bottom_border(rule)?,
            inner: bottom_border(inner)?,
        })
    })())
}

/// What a table style says about its borders, cell margins, width and rows, along
/// `w:basedOn` (LAY-09, LAY-15, LAY-16).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TableStyleFacts {
    /// The name (`w:name`) of the nearest style that draws a border: in its `w:tblBorders`
    /// or in those or the `w:tcBorders` of its conditional formats. A border set to `nil`
    /// or `none` draws nothing.
    pub borders: Option<String>,
    /// The left and right cell margin in twips, with the style that sets it.
    pub horizontal: Option<(u32, String)>,
    /// The top and bottom cell margin in twips, with the style that sets it.
    pub vertical: Option<(u32, String)>,
    /// Whether the nearest style with a `w:tblW` makes tables 100 % wide (`pct` 5000).
    pub full_width: bool,
    /// The `w:cantSplit` of the rows, from the nearest style whose `w:trPr` has one:
    /// `true` keeps each row on one page.
    pub cant_split: Option<bool>,
}

/// What the table style `style_id` says about borders, width and rows (its own chain only)
/// and cell margins (its chain, else the chain of the template's default table style).
/// `None` reads the default table style alone.
pub(crate) fn table_style_facts(
    package: &Package,
    style_id: Option<&str>,
) -> Result<TableStyleFacts, Error> {
    let Some((_, xml)) = related_part(package, REL_STYLES)? else {
        return Ok(TableStyleFacts::default());
    };
    let root = parse(&xml)?;
    let styles: Vec<&Element> = root
        .child("w:styles")
        .into_iter()
        .flat_map(|styles| styles.children_named("w:style"))
        .collect();
    let by_id = |id: &str| {
        styles
            .iter()
            .find(|style| style.attr(&xml, "w:styleId").as_deref() == Some(id))
    };
    // The style and the styles it is based on, nearest first; a loop ends.
    let chain = |first: Option<String>| {
        let mut chain: Vec<&Element> = Vec::new();
        let mut next = first;
        while let Some(style) = next.as_deref().and_then(by_id)
            && chain.len() < 12
        {
            chain.push(style);
            next = style.child_val(&xml, "w:basedOn");
        }
        chain
    };
    let own = chain(style_id.map(str::to_owned));
    let default = chain(styles.iter().find_map(|style| {
        let is_default = style.attr(&xml, "w:type").as_deref() == Some("table")
            && style
                .attr(&xml, "w:default")
                .is_some_and(|v| on_off(Some(&v)));
        is_default.then(|| style.attr(&xml, "w:styleId")).flatten()
    }));
    let named = |style: &Element| {
        style
            .child_val(&xml, "w:name")
            .or_else(|| style.attr(&xml, "w:styleId"))
            .unwrap_or_default()
    };
    let margin = |sides: &[&str]| {
        own.iter().chain(&default).find_map(|style| {
            let mar = style.child("w:tblPr")?.child("w:tblCellMar")?;
            let twips = sides.iter().find_map(|side| {
                let side = mar.child(side)?;
                let dxa = side.attr(&xml, "w:type").is_none_or(|kind| kind == "dxa");
                side.attr(&xml, "w:w")?.parse().ok().filter(|_| dxa)
            })?;
            Some((twips, named(style)))
        })
    };
    Ok(TableStyleFacts {
        borders: own
            .iter()
            .find(|style| draws_border(style, &xml))
            .map(|style| named(style)),
        horizontal: margin(&["w:left", "w:start", "w:right", "w:end"]),
        vertical: margin(&["w:top", "w:bottom"]),
        full_width: own
            .iter()
            .find_map(|style| style.child("w:tblPr")?.child("w:tblW"))
            .is_some_and(|width| full_width(width, &xml)),
        cant_split: own.iter().find_map(|style| {
            let split = style.child("w:trPr")?.child("w:cantSplit")?;
            Some(on_off(split.attr(&xml, "w:val").as_deref()))
        }),
    })
}

/// Whether a `w:tblW` spans the whole text width: `pct` 5000 (fiftieths of a percent), or
/// `100%` as the strict form writes it.
fn full_width(width: &Element, xml: &str) -> bool {
    let value = width.attr(xml, "w:w").unwrap_or_default();
    if width.attr(xml, "w:type").as_deref() != Some("pct") {
        return false;
    }
    match value.strip_suffix('%') {
        Some(percent) => percent.trim().parse::<f64>().is_ok_and(|p| p >= 100.0),
        None => value
            .parse::<u32>()
            .is_ok_and(|fiftieths| fiftieths >= 5000),
    }
}

/// Whether a table style draws a border: any side of a `w:tblBorders` or `w:tcBorders` of
/// its own or of its conditional formats that is not `nil` or `none`.
fn draws_border(style: &Element, xml: &str) -> bool {
    fn table_borders(place: &Element) -> impl Iterator<Item = &Element> {
        place.children_named("w:tblBorders")
    }
    let mut found: Vec<&Element> = style
        .children_named("w:tblPr")
        .flat_map(table_borders)
        .collect();
    for format in style.children_named("w:tblStylePr") {
        found.extend(format.children_named("w:tblPr").flat_map(table_borders));
        found.extend(
            format
                .children_named("w:tcPr")
                .flat_map(|cell| cell.children_named("w:tcBorders")),
        );
    }
    found
        .into_iter()
        .flat_map(|borders| &borders.children)
        .any(|side| !matches!(side.attr(xml, "w:val").as_deref(), Some("nil" | "none")))
}

/// The `w:tblBorders` a table gets from `layout.tables.borders` (LAY-16): `grid` draws all
/// six, `horizontal` the lines above, below and between rows.
pub(crate) fn default_borders(borders: TableBorders) -> String {
    let line = |side: &str, drawn: bool| {
        if drawn {
            format!(r#"<w:{side} w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#)
        } else {
            format!(r#"<w:{side} w:val="nil"/>"#)
        }
    };
    let grid = borders == TableBorders::Grid;
    let sides = [
        ("top", true),
        ("left", grid),
        ("bottom", true),
        ("right", grid),
        ("insideH", true),
        ("insideV", grid),
    ];
    let lines: String = sides
        .iter()
        .map(|(side, drawn)| line(side, *drawn))
        .collect();
    format!("<w:tblBorders>{lines}</w:tblBorders>")
}

/// A border element of the styles part as a `w:bottom` cell border: the styles part may
/// give WordprocessingML another prefix than the body's `w:`. Only the attributes in the
/// element's own namespace are kept.
fn bottom_border(element: &str) -> Option<String> {
    let mut reader = Reader::from_str(element);
    let Ok(Event::Empty(e)) = reader.read_event() else {
        return None;
    };
    let prefix = e.name().prefix().map(|p| p.as_ref().to_owned());
    let mut border = String::from("<w:bottom");
    for attr in e.attributes() {
        let attr = attr.ok()?;
        if attr.key.prefix().map(|p| p.as_ref().to_owned()) == prefix {
            let name = attr.key.local_name().as_ref().to_owned();
            let value = unescape(&attr.value).ok()?;
            border += &format!(r#" w:{name}="{}""#, esc(&value));
        }
    }
    Some(border + "/>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpl_15_code_styles_have_no_run_shading_and_one_padded_box() {
        let code = |role| definition(StyleKey::Role(role), "Code", "Code", Some("Normal"));
        let char_style = code(StyleRole::CodeChar);
        assert!(!char_style.contains("w:shd"), "{char_style}");
        assert!(char_style.contains(&format!(r#"<w:color w:val="{CODE_TEXT}"/>"#)));
        let block = code(StyleRole::CodeBlock);
        for side in ["top", "left", "bottom", "right"] {
            let border =
                format!(r#"<w:{side} w:val="single" w:sz="4" w:space="4" w:color="{CODE_FILL}"/>"#);
            assert!(block.contains(&border), "{border} missing");
        }
        assert!(block.contains(&format!(r#"w:fill="{CODE_FILL}""#)));
        assert!(block.contains("<w:contextualSpacing/>"));
    }
}
