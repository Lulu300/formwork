//! The styles of a Word template that a profile can name (TPL-15).

use std::io::Cursor;

use formwork_core::Error;
use formwork_core::archive::{MAX_DOCX_PART_BYTES, docx_part_too_large, read_limited};
use formwork_core::profile::ProfileStore;
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::profiles::{variant_key, variant_template};

/// What a style of a template formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleKind {
    /// A paragraph style.
    Paragraph,
    /// A character style.
    Character,
    /// A table style.
    Table,
}

/// A style of a variant's template, as the styles mapping of a profile can name it
/// (TPL-15). Serializes as `{id, name, kind, built_in}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateStyle {
    /// The style id (`w:styleId`), which identifies it in the template.
    pub id: String,
    /// The name Word shows (`w:name`); the id when the style has none.
    pub name: String,
    /// What the style formats.
    pub kind: StyleKind,
    /// `true` for a style Word ships, `false` for one the template's author made
    /// (`w:customStyle`).
    pub built_in: bool,
}

/// The styles of the template of a variant of the installed profile `id` (`lang`, else the
/// default variant): paragraph, character and table styles in template order (the styles
/// mapping of a profile names them, TPL-15). A template without a styles part has none; a
/// language without a Word template fails with [`Error::Usage`] (PRF-08).
pub fn template_styles(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<Vec<TemplateStyle>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (_, template) = variant_template(&package, &key)?;
    styles_of(&template)
}

/// The paragraph, character and table styles of the DOCX `template`, from its
/// `word/styles.xml`.
fn styles_of(template: &[u8]) -> Result<Vec<TemplateStyle>, Error> {
    const PART: &str = "word/styles.xml";
    let bad = |e: &dyn std::fmt::Display| Error::Docx(format!("{PART}: {e}"));
    let mut zip = ZipArchive::new(Cursor::new(template)).map_err(|e| bad(&e))?;
    let Ok(entry) = zip.by_name(PART) else {
        return Ok(Vec::new());
    };
    let size = entry.size();
    let data = read_limited(entry, size, MAX_DOCX_PART_BYTES)
        .map_err(|e| bad(&e))?
        .ok_or_else(|| docx_part_too_large(PART, MAX_DOCX_PART_BYTES))?;
    let xml = String::from_utf8(data).map_err(|e| bad(&e))?;
    let mut reader = Reader::from_str(&xml);
    let mut styles = Vec::new();
    // The style being read, named by its `w:name` child.
    let mut current: Option<TemplateStyle> = None;
    loop {
        match reader.read_event().map_err(|e| bad(&e))? {
            Event::Start(e) if e.local_name().as_ref() == "style" => {
                current = style_start(&e).map_err(|e| bad(&e))?;
            }
            Event::Empty(e) if e.local_name().as_ref() == "style" => {
                styles.extend(style_start(&e).map_err(|e| bad(&e))?);
            }
            Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "name" => {
                if let (Some(style), Some(name)) = (&mut current, attribute(&e, "val")) {
                    style.name = name.map_err(|e| bad(&e))?;
                }
            }
            Event::End(e) if e.local_name().as_ref() == "style" => {
                styles.extend(current.take());
            }
            Event::Eof => return Ok(styles),
            _ => {}
        }
    }
}

/// The style a `w:style` start tag opens, named after its id until a `w:name` follows;
/// `None` for a type that is not a paragraph, character or table style (numbering).
fn style_start(e: &BytesStart<'_>) -> Result<Option<TemplateStyle>, quick_xml::Error> {
    let kind = match attribute(e, "type").transpose()?.as_deref() {
        Some("paragraph") => StyleKind::Paragraph,
        Some("character") => StyleKind::Character,
        Some("table") => StyleKind::Table,
        _ => return Ok(None),
    };
    let Some(id) = attribute(e, "styleId").transpose()? else {
        return Ok(None);
    };
    let custom = attribute(e, "customStyle").transpose()?;
    Ok(Some(TemplateStyle {
        name: id.clone(),
        id,
        kind,
        built_in: !matches!(custom.as_deref(), Some("1" | "true" | "on")),
    }))
}

/// The unescaped value of the attribute `key` (local name) of `e`.
fn attribute(e: &BytesStart<'_>, key: &str) -> Option<Result<String, quick_xml::Error>> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == key)
        .map(|a| {
            unescape(&a.value)
                .map(|value| value.into_owned())
                .map_err(quick_xml::Error::from)
        })
}

#[cfg(test)]
mod tests;
