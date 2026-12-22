//! The relationships between parts: reading, adding and resolving their targets.

use formwork_core::Error;
use quick_xml::Reader;
use quick_xml::events::Event;

use super::{
    CONTENT_TYPES, Package, REL_NUMBERING, REL_OFFICE_DOCUMENT, REL_STYLES, ROOT_RELS, attr_value,
    xml_err,
};
use crate::write::xml::esc;

/// Content type of the main part of a Word document (`.docx`).
pub(super) const DOCUMENT_MAIN: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

/// Content type of the main part of a Word template (`.dotx`).
pub(super) const TEMPLATE_MAIN: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml";

/// One relationship of a part, with its target resolved to a package part name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Relationship {
    /// Relationship id, e.g. `rId4`.
    pub id: String,
    /// Full relationship type URI, e.g. [`REL_STYLES`].
    pub rel_type: String,
    /// Part name of the target (no leading slash), or the raw URL when `external`.
    pub target: String,
    /// True for links outside the package, e.g. hyperlinks.
    pub external: bool,
}

impl Package {
    /// Lists the relationships of `source` (a part name, or `""` for the package).
    /// A part without a `.rels` part has none.
    pub(crate) fn relationships(&self, source: &str) -> Result<Vec<Relationship>, Error> {
        if self.is_main(source) {
            return Ok(self.main_rels()?.to_vec());
        }
        self.read_relationships(source)
    }

    /// The relationships of `source`, read from its `.rels` part.
    fn read_relationships(&self, source: &str) -> Result<Vec<Relationship>, Error> {
        match self.part_str(&rels_name(source)) {
            Some(xml) => parse_relationships(source, xml),
            None => Ok(Vec::new()),
        }
    }

    /// Relationships of `source` that have the given type.
    pub(crate) fn relationships_of_type(
        &self,
        source: &str,
        rel_type: &str,
    ) -> Result<Vec<Relationship>, Error> {
        let mut rels = self.relationships(source)?;
        rels.retain(|r| r.rel_type == rel_type);
        Ok(rels)
    }

    /// Part name of the main document, usually `word/document.xml`.
    pub(crate) fn main_document(&self) -> Result<String, Error> {
        self.main_name().map(str::to_owned)
    }

    /// [`Package::main_document`], read once.
    fn main_name(&self) -> Result<&str, Error> {
        if let Some(main) = self.cache.main.get() {
            return Ok(main);
        }
        let main = main_target(&self.read_relationships("")?)?;
        Ok(self.cache.main.get_or_init(|| main))
    }

    /// Whether `source` is the main document, as far as it is known already.
    fn is_main(&self, source: &str) -> bool {
        self.cache.main.get().is_some_and(|main| main == source)
    }

    /// The relationships of the main document, read once.
    pub(super) fn main_rels(&self) -> Result<&[Relationship], Error> {
        if let Some(rels) = self.cache.main_rels.get() {
            return Ok(rels);
        }
        let rels = self.read_relationships(self.main_name()?)?;
        Ok(self.cache.main_rels.get_or_init(|| rels))
    }

    /// Declares the main part a document when it is declared a template, as in a `.dotx`,
    /// so that Word opens the output as a `.docx` (WRD-10). Only that `Override` of
    /// `[Content_Types].xml` changes; any other type, a macro-enabled one included, stays.
    pub(crate) fn declare_document(&mut self) -> Result<(), Error> {
        let part_name = format!("/{}", self.main_document()?);
        let xml = self
            .part_str(CONTENT_TYPES)
            .ok_or_else(|| Error::Docx(format!("{CONTENT_TYPES} is not UTF-8")))?;
        let mut reader = Reader::from_str(xml);
        loop {
            let start = usize::try_from(reader.buffer_position()).map_err(xml_err)?;
            match reader.read_event().map_err(xml_err)? {
                Event::Empty(e) | Event::Start(e)
                    if e.local_name().as_ref() == "Override"
                        && attr_value(&e, "PartName")?
                            .is_some_and(|name| name.eq_ignore_ascii_case(&part_name))
                        && attr_value(&e, "ContentType")?.as_deref() == Some(TEMPLATE_MAIN) =>
                {
                    let end = usize::try_from(reader.buffer_position()).map_err(xml_err)?;
                    let element = xml[start..end].replacen(TEMPLATE_MAIN, DOCUMENT_MAIN, 1);
                    let edited = format!("{}{element}{}", &xml[..start], &xml[end..]);
                    self.set_part(CONTENT_TYPES, edited.into_bytes());
                    return Ok(());
                }
                Event::Eof => return Ok(()),
                _ => {}
            }
        }
    }

    /// Target of the first relationship of the main document with this type.
    pub(crate) fn main_related(&self, rel_type: &str) -> Result<Option<String>, Error> {
        Ok(self
            .main_rels()?
            .iter()
            .find(|r| r.rel_type == rel_type)
            .map(|r| r.target.clone()))
    }

    /// Appends a relationship to `source`'s `.rels` part, creating the part if needed.
    pub(super) fn add_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        target: &str,
    ) -> Result<String, Error> {
        self.insert_relationship(source, rel_type, target, false)
    }

    /// Appends a relationship, to a part of the package or, when `external`, to a URL.
    fn insert_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        target: &str,
        external: bool,
    ) -> Result<String, Error> {
        let name = rels_name(source);
        let next = match self.cache.next_rel.get(&name) {
            Some(&next) => next,
            None => {
                let highest = |rels: &[Relationship]| {
                    rels.iter()
                        .filter_map(|r| r.id.strip_prefix("rId")?.parse::<u32>().ok())
                        .max()
                        .unwrap_or(0)
                };
                let highest = if self.is_main(source) {
                    highest(self.main_rels()?)
                } else {
                    highest(&self.read_relationships(source)?)
                };
                highest + 1
            }
        };
        let id = format!("rId{next}");
        let mode = if external {
            r#" TargetMode="External""#
        } else {
            ""
        };
        let entry = format!(
            r#"<Relationship Id="{id}" Type="{}" Target="{}"{mode}/>"#,
            esc(rel_type),
            esc(target)
        );
        if self.part(&name).is_some() {
            self.insert_at_root_end(&name, &entry)?;
        } else {
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{entry}</Relationships>"#
            );
            self.put(&name, xml.into_bytes());
        }
        self.cache.next_rel.insert(name, next + 1);
        if self.is_main(source) {
            if let Some(rels) = self.cache.main_rels.get_mut() {
                rels.push(Relationship {
                    id: id.clone(),
                    rel_type: rel_type.to_owned(),
                    target: if external {
                        target.to_owned()
                    } else {
                        resolve_target(source, target)
                    },
                    external,
                });
            }
            // The main document may have just got its styles or numbering part.
            if rel_type == REL_STYLES {
                self.cache.styles.take();
            }
            if rel_type == REL_NUMBERING {
                self.cache.numbering = None;
            }
        }
        Ok(id)
    }

    // ---- Body writing (WP-07) ----

    /// Adds a relationship from `source` to a URL outside the package, e.g. a
    /// hyperlink target. Returns the new relationship id.
    pub(crate) fn add_external_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        url: &str,
    ) -> Result<String, Error> {
        self.insert_relationship(source, rel_type, url, true)
    }

    /// Links `source` to the existing part `name`, e.g. an image already embedded
    /// for another part. Returns the new relationship id.
    pub(crate) fn link_part(
        &mut self,
        source: &str,
        rel_type: &str,
        name: &str,
    ) -> Result<String, Error> {
        self.add_relationship(source, rel_type, &relative_target(source, name))
    }
}

/// The relationships of a `.rels` part `xml`, with their targets resolved against the
/// folder of `source`.
pub(super) fn parse_relationships(source: &str, xml: &str) -> Result<Vec<Relationship>, Error> {
    let mut reader = Reader::from_str(xml);
    let mut rels = Vec::new();
    loop {
        match reader.read_event().map_err(xml_err)? {
            Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "Relationship" => {
                let external = attr_value(&e, "TargetMode")?.as_deref() == Some("External");
                let raw = attr_value(&e, "Target")?.unwrap_or_default();
                rels.push(Relationship {
                    id: attr_value(&e, "Id")?.unwrap_or_default(),
                    rel_type: attr_value(&e, "Type")?.unwrap_or_default(),
                    target: if external {
                        raw
                    } else {
                        resolve_target(source, &raw)
                    },
                    external,
                });
            }
            Event::Eof => return Ok(rels),
            _ => {}
        }
    }
}

/// The main document part among the package relationships `rels`.
pub(super) fn main_target(rels: &[Relationship]) -> Result<String, Error> {
    rels.iter()
        .find(|r| r.rel_type == REL_OFFICE_DOCUMENT)
        .map(|r| r.target.clone())
        .ok_or_else(|| Error::Docx("no main document relationship".into()))
}

/// Name of the `.rels` part of `source` (`""` is the package root).
pub(super) fn rels_name(source: &str) -> String {
    match source.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None if source.is_empty() => ROOT_RELS.to_owned(),
        None => format!("_rels/{source}.rels"),
    }
}

/// Folder segments of a part name.
fn dir_segments(part: &str) -> Vec<&str> {
    let dir = part.rsplit_once('/').map_or("", |(d, _)| d);
    dir.split('/').filter(|s| !s.is_empty()).collect()
}

/// Resolves a relationship target against the folder of its source part.
fn resolve_target(source: &str, target: &str) -> String {
    let mut segments = if target.starts_with('/') {
        Vec::new()
    } else {
        dir_segments(source)
    };
    for s in target.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            s => segments.push(s),
        }
    }
    segments.join("/")
}

/// Path from `source`'s folder to the part `name`, as written in a `.rels` file.
pub(super) fn relative_target(source: &str, name: &str) -> String {
    let dir = dir_segments(source);
    let target: Vec<&str> = name.split('/').collect();
    let common = dir.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let ups = std::iter::repeat_n("..", dir.len() - common);
    ups.chain(target[common..].iter().copied())
        .collect::<Vec<_>>()
        .join("/")
}
