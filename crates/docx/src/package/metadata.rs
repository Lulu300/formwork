//! The metadata Formwork embeds in a document, in a custom XML part, and the document
//! properties.

use std::fmt::Write as _;

use formwork_core::metadata::NAMESPACE;
use formwork_core::{EmbeddedMetadata, Error, Warning, message};
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::Event;

use super::relationships::{main_target, parse_relationships, rels_name};
use super::{
    Budget, CONTENT_TYPES, Package, REL_BASE, REL_CUSTOM_XML, ROOT_RELS, archive,
    missing_content_types, namespaces_hold, read_part, xml_err, zip_err,
};
use crate::write::xml::is_xml_char;

/// Namespace of `ds:datastoreItem`, the properties of a custom XML part.
pub(super) const DS_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/customXml";

impl Package {
    // ---- Embedded metadata (SPEC §6.3) ----

    /// Reads the Formwork metadata part. `None` when absent (plain mode, WRD-09).
    pub(crate) fn metadata(&self) -> Result<Option<EmbeddedMetadata>, Error> {
        let Some(name) = self.metadata_part()? else {
            return Ok(None);
        };
        let xml = self
            .part_str(&name)
            .ok_or_else(|| Error::Docx(format!("{name} is not UTF-8")))?;
        decode_metadata(xml).map(Some)
    }

    /// Writes the Formwork metadata part, replacing an existing one.
    ///
    /// A new part is `customXml/itemN.xml` with the data item properties Word expects,
    /// linked from the main document and added next to any foreign custom XML parts (TPL-13).
    pub(crate) fn set_metadata(&mut self, metadata: &EmbeddedMetadata) -> Result<(), Error> {
        let json = serde_json::to_string(metadata).map_err(|e| Error::Docx(e.to_string()))?;
        let xml = metadata_xml(&json);
        if let Some(name) = self.metadata_part()? {
            self.set_part(&name, xml.into_bytes());
            return Ok(());
        }
        let n = self.free_custom_xml_number();
        self.add_custom_xml(
            n,
            xml,
            &format!("{{F0A1B2C3-0000-4000-8000-{n:012}}}"),
            NAMESPACE,
        )
    }

    /// The first `n` whose `customXml/item{n}.xml` is free.
    fn free_custom_xml_number(&self) -> usize {
        (1..)
            .find(|n| self.part(&format!("customXml/item{n}.xml")).is_none())
            .unwrap_or(1)
    }

    /// Adds `xml` as a new custom XML part of the main document, with the data item
    /// properties Word expects: its store id `item_id` and its `schema`. Returns the name
    /// of the new part.
    pub(crate) fn add_data_store(
        &mut self,
        xml: String,
        item_id: &str,
        schema: &str,
    ) -> Result<String, Error> {
        let n = self.free_custom_xml_number();
        self.add_custom_xml(n, xml, item_id, schema)?;
        Ok(format!("customXml/item{n}.xml"))
    }

    /// Adds `customXml/item{n}.xml` holding `xml`, linked from the main document, and its
    /// properties part naming `item_id` and `schema`.
    fn add_custom_xml(
        &mut self,
        n: usize,
        xml: String,
        item_id: &str,
        schema: &str,
    ) -> Result<(), Error> {
        let item = format!("customXml/item{n}.xml");
        let props_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><ds:datastoreItem ds:itemID="{item_id}" xmlns:ds="{DS_NAMESPACE}"><ds:schemaRefs><ds:schemaRef ds:uri="{schema}"/></ds:schemaRefs></ds:datastoreItem>"#
        );
        let main = self.main_document()?;
        self.add_part(
            &item,
            "application/xml",
            &main,
            REL_CUSTOM_XML,
            xml.into_bytes(),
        )?;
        self.add_part(
            &format!("customXml/itemProps{n}.xml"),
            "application/vnd.openxmlformats-officedocument.customXmlProperties+xml",
            &item,
            &format!("{REL_BASE}/customXmlProps"),
            props_xml.into_bytes(),
        )?;
        Ok(())
    }

    /// Finds the custom XML part whose root element is in the Formwork namespace.
    fn metadata_part(&self) -> Result<Option<String>, Error> {
        Ok(self
            .main_rels()?
            .iter()
            .filter(|r| r.rel_type == REL_CUSTOM_XML)
            .find(|r| self.part_str(&r.target).is_some_and(is_metadata_xml))
            .map(|r| r.target.clone()))
    }

    // ---- SharePoint properties (TPL-39) ----

    /// The custom XML parts of the main document that hold SharePoint's document
    /// properties stripped of their `p:properties` root, as an ONLYOFFICE save leaves them,
    /// in a form that no XML reader accepts (an unbound prefix such as `xsi:`, or several
    /// top-level elements), each with its repaired text: the elements wrapped back in
    /// `p:properties` with its namespaces.
    pub(crate) fn broken_properties(&self) -> Result<Vec<(String, String)>, Error> {
        Ok(self
            .main_rels()?
            .iter()
            .filter(|r| r.rel_type == REL_CUSTOM_XML)
            .filter_map(|r| {
                Some((
                    r.target.clone(),
                    rewrapped_properties(self.part_str(&r.target)?)?,
                ))
            })
            .collect())
    }

    /// Repairs the parts [`Package::broken_properties`] finds, with one TPL-39 warning
    /// naming them; `None` when there are none.
    pub(crate) fn repair_properties(&mut self) -> Result<Option<Warning>, Error> {
        let broken = self.broken_properties()?;
        if broken.is_empty() {
            return Ok(None);
        }
        let names: Vec<&str> = broken.iter().map(|(name, _)| name.as_str()).collect();
        let warning = Warning::new(message::tpl_39_repaired(names.join(", ")));
        for (name, xml) in broken {
            self.set_part(&name, xml.into_bytes());
        }
        Ok(Some(warning))
    }
}

/// Reads the Formwork metadata of a `.docx` or `.docm` file as [`Package::metadata`] does,
/// without unpacking the whole package: only the relationships and the custom XML parts
/// the main document links to are read, never its pictures or its body.
pub(crate) fn read_metadata(bytes: &[u8]) -> Result<Option<EmbeddedMetadata>, Error> {
    let mut zip = archive(bytes)?;
    let mut budget = Budget::docx();
    if zip.index_for_name(CONTENT_TYPES).is_none() {
        return Err(missing_content_types());
    }
    let mut text = |name: &str| -> Result<Option<String>, Error> {
        let Some(i) = zip.index_for_name(name) else {
            return Ok(None);
        };
        let file = zip.by_index(i).map_err(zip_err)?;
        if file.is_dir() {
            return Ok(None);
        }
        let size = file.size();
        Ok(String::from_utf8(read_part(file, size, name, &mut budget)?).ok())
    };
    let rels = |source: &str, xml: Option<String>| match xml {
        Some(xml) => parse_relationships(source, &xml),
        None => Ok(Vec::new()),
    };
    let main = main_target(&rels("", text(ROOT_RELS)?)?)?;
    for rel in rels(&main, text(&rels_name(&main))?)? {
        if rel.rel_type != REL_CUSTOM_XML {
            continue;
        }
        if let Some(xml) = text(&rel.target)?.filter(|xml| is_metadata_xml(xml)) {
            return decode_metadata(&xml).map(Some);
        }
    }
    Ok(None)
}

/// Whether a custom XML part is the Formwork metadata part: its root element is in the
/// Formwork namespace.
fn is_metadata_xml(xml: &str) -> bool {
    xml.contains(&format!(r#"xmlns="{NAMESPACE}""#))
}

/// The metadata the Formwork metadata part `xml` holds as JSON text.
fn decode_metadata(xml: &str) -> Result<EmbeddedMetadata, Error> {
    let mut reader = Reader::from_str(xml);
    let mut json = String::with_capacity(xml.len());
    loop {
        match reader.read_event().map_err(xml_err)? {
            Event::Text(t) => json.push_str(&t),
            Event::GeneralRef(r) => {
                let entity = format!("&{};", &*r);
                json.push_str(&unescape(&entity).map_err(xml_err)?);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    serde_json::from_str(&json).map_err(|e| Error::Docx(format!("bad Formwork metadata: {e}")))
}

/// The Formwork metadata part holding the metadata as `json`, written in one pass. The
/// characters XML cannot hold (U+FFFE, U+FFFF; JSON escapes the controls itself) are
/// escaped the JSON way, so the source keeps them for source reuse instead of a U+FFFD
/// (TXT-12); then the text is escaped for XML.
fn metadata_xml(json: &str) -> String {
    let head = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><formwork xmlns="{NAMESPACE}">"#
    );
    let tail = "</formwork>";
    // Quotes are most of what grows: `"` becomes `&quot;`.
    let mut xml = String::with_capacity(head.len() + json.len() * 5 / 4 + tail.len());
    xml.push_str(&head);
    let mut plain = 0;
    for (at, c) in json.char_indices() {
        let escaped = match c {
            '<' => "&lt;",
            '>' => "&gt;",
            '&' => "&amp;",
            '\'' => "&apos;",
            '"' => "&quot;",
            c if is_xml_char(c) => continue,
            _ => "",
        };
        xml.push_str(&json[plain..at]);
        plain = at + c.len_utf8();
        if escaped.is_empty() {
            let _ = write!(xml, "\\u{:04X}", u32::from(c));
        } else {
            xml.push_str(escaped);
        }
    }
    xml.push_str(&json[plain..]);
    xml.push_str(tail);
    xml
}

/// The opening tag SharePoint writes for its document properties, with the namespaces
/// its columns use: `xsi:nil` on an empty column, `pc:` for managed metadata and people.
const SHAREPOINT_PROPERTIES: &str = r#"<p:properties xmlns:p="http://schemas.microsoft.com/office/2006/metadata/properties" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:pc="http://schemas.microsoft.com/office/infopath/2007/PartnerControls">"#;

/// `xml` wrapped back in SharePoint's `p:properties` root (TPL-39), when it is a
/// properties part that lost it and no longer reads: its first element is
/// `documentManagement`, the element SharePoint puts right under the root, and it uses an
/// unbound prefix or has several top-level elements. `None` for any other part, also for
/// one that lost its root but still reads, and when the wrapped text would not read either.
fn rewrapped_properties(xml: &str) -> Option<String> {
    if !xml.contains("documentManagement") {
        return None;
    }
    let body = match xml.trim_start().strip_prefix("<?xml") {
        Some(rest) => xml.len() - rest.len() + rest.find("?>")? + 2,
        None => 0,
    };
    let content = &xml[body..];
    let first = content.trim_start().strip_prefix("<documentManagement")?;
    if !first.starts_with(['>', '/', ' ', '\t', '\r', '\n']) || namespaces_hold(content) {
        return None;
    }
    let wrapped = format!(
        "{}{SHAREPOINT_PROPERTIES}{content}</p:properties>",
        &xml[..body]
    );
    namespaces_hold(&wrapped).then_some(wrapped)
}
