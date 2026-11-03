//! List numbering: the template's list numbering when it fits, else a Formwork
//! default, with one numbering instance per Markdown list (LST-01, TPL-15).

use formwork_core::{Error, Warning};

use super::xml::{HANGING, INDENT_STEP, element, first_attr};
use crate::package::{Package, REL_NUMBERING, REL_STYLES};

const NUMBERING_PART: &str = "word/numbering.xml";
const NUMBERING_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
const W_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/// Deepest list level Word supports, 0-based (LST-03).
pub(crate) const MAX_LEVEL: u8 = 8;

/// Abstract numbering ids chosen so far, per list kind.
#[derive(Debug, Default)]
pub(super) struct Numbering {
    bullet: Option<u32>,
    ordered: Option<u32>,
}

impl Numbering {
    /// A new numbering instance for one list whose items use paragraph style
    /// `style_id`, starting at `start` on level `level` (LST-01, LST-02).
    pub fn instance(
        &mut self,
        package: &mut Package,
        style_id: &str,
        ordered: bool,
        level: u8,
        start: u32,
        warnings: &mut Vec<Warning>,
    ) -> Result<u32, Error> {
        let cached = if ordered {
            &mut self.ordered
        } else {
            &mut self.bullet
        };
        let abstract_id = match *cached {
            Some(id) => id,
            None => {
                let id = match template_abstract(package, style_id, ordered)? {
                    Some(id) => id,
                    None => add_default(package, ordered, warnings)?,
                };
                *cached = Some(id);
                id
            }
        };
        package.add_numbering_instance_at(abstract_id, level, start)
    }
}

/// The abstract numbering linked to the list style, when its first level has
/// the right kind (bullet or number).
fn template_abstract(
    package: &Package,
    style_id: &str,
    ordered: bool,
) -> Result<Option<u32>, Error> {
    let part_text = |rel: &str| -> Result<Option<String>, Error> {
        Ok(package
            .main_related(rel)?
            .and_then(|part| package.part_str(&part).map(str::to_owned)))
    };
    let (Some(styles), Some(numbering)) = (part_text(REL_STYLES)?, part_text(REL_NUMBERING)?)
    else {
        return Ok(None);
    };
    let found = (|| {
        let style = element(&styles, "style", "styleId", style_id)?;
        let num_id = first_attr(style, "numId", "val")?;
        let num = element(&numbering, "num", "numId", &num_id)?;
        let abstract_id = first_attr(num, "abstractNumId", "val")?;
        let abstract_num = element(&numbering, "abstractNum", "abstractNumId", &abstract_id)?;
        let first_level = element(abstract_num, "lvl", "ilvl", "0")?;
        let is_bullet = first_attr(first_level, "numFmt", "val")? == "bullet";
        (is_bullet != ordered).then(|| abstract_id.parse().ok())?
    })();
    Ok(found)
}

/// Adds the Formwork default abstract numbering, creating the numbering part if needed.
fn add_default(
    package: &mut Package,
    ordered: bool,
    warnings: &mut Vec<Warning>,
) -> Result<u32, Error> {
    let kind = if ordered { "numbered" } else { "bulleted" };
    warnings.push(Warning::new(
        "TPL-15",
        format!("The template has no {kind} list numbering; the Formwork default is added"),
    ));
    if package.main_related(REL_NUMBERING)?.is_none() {
        let main = package.main_document()?;
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering xmlns:w="{W_NAMESPACE}"></w:numbering>"#
        );
        package.add_part(
            NUMBERING_PART,
            NUMBERING_CONTENT_TYPE,
            &main,
            REL_NUMBERING,
            xml.into_bytes(),
        )?;
    }
    package.add_abstract_numbering(&default_levels(ordered))
}

/// Nine levels: bullets `•◦▪`, or numbers `1.`, `a.`, `i.`, indented one step per level.
fn default_levels(ordered: bool) -> String {
    let mut x = r#"<w:multiLevelType w:val="hybridMultilevel"/>"#.to_owned();
    for ilvl in 0..=MAX_LEVEL {
        let i = usize::from(ilvl);
        let (format, text) = if ordered {
            let format = ["decimal", "lowerLetter", "lowerRoman"][i % 3];
            (format, format!("%{}.", ilvl + 1))
        } else {
            ("bullet", ["•", "◦", "▪"][i % 3].to_owned())
        };
        x += &format!(
            r#"<w:lvl w:ilvl="{ilvl}"><w:start w:val="1"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="{HANGING}"/></w:pPr></w:lvl>"#,
            INDENT_STEP * (u32::from(ilvl) + 1)
        );
    }
    x
}
