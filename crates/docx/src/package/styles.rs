//! The styles and the numbering of a package: finding their ids and adding new ones.

use formwork_core::Error;
use quick_xml::Reader;
use quick_xml::events::Event;

use super::{
    Numbering, Package, REL_NUMBERING, REL_STYLES, StyleIds, attr_value, attr_values,
    expand_empty_root, insert_before_root_end, max_attr_value, rfind, root_end, xml_err,
};

impl Package {
    // ---- Styles (HDG-02) ----

    /// Finds a style id by its built-in name (`w:name`, case-insensitive), e.g.
    /// `heading 1` finds `Titre1` in a French template. Never match on the id (HDG-02).
    pub(crate) fn find_style_id(&self, name: &str) -> Result<Option<String>, Error> {
        let Some(part) = self.main_related(REL_STYLES)? else {
            return Ok(None);
        };
        let key = name.to_ascii_lowercase();
        let found = |styles: &StyleIds| match (styles.ids.get(&key), &styles.error) {
            (Some(id), _) => Ok(Some(id.clone())),
            (None, Some(error)) => Err(Error::Docx(error.clone())),
            (None, None) => Ok(None),
        };
        if let Some((cached, styles)) = self.cache.styles.get()
            && *cached == part
        {
            return found(styles);
        }
        let xml = self
            .part_str(&part)
            .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
        let styles = style_ids(xml);
        let result = found(&styles);
        // Kept unless the cache holds another styles part, which cannot happen.
        let _ = self.cache.styles.set((part, styles));
        result
    }

    /// Adds a style given as a complete `<w:style>...</w:style>` snippet.
    /// Check [`Package::find_style_id`] first to avoid duplicates.
    pub(crate) fn add_style(&mut self, style_xml: &str) -> Result<(), Error> {
        let part = self
            .main_related(REL_STYLES)?
            .ok_or_else(|| Error::Docx("package has no styles part".into()))?;
        self.insert_at_root_end(&part, style_xml)?;
        // The new style comes last: the names it adds go to the cache, after the others.
        let added = style_ids(style_xml);
        match self.cache.styles.get_mut() {
            Some((cached, styles)) if *cached == part && added.error.is_none() => {
                if styles.error.is_none() {
                    for (name, id) in added.ids {
                        styles.ids.entry(name).or_insert(id);
                    }
                }
            }
            _ => {
                self.cache.styles.take();
            }
        }
        Ok(())
    }

    // ---- Numbering (LST-01) ----

    /// Creates a numbering instance (`w:num`) on abstract numbering `abstract_id`
    /// whose level `ilvl` starts at `start`: the level of the list, nested or not
    /// (LST-03). One instance per Markdown list makes each list restart (LST-01).
    /// Returns the new `numId`.
    pub(crate) fn add_numbering_instance_at(
        &mut self,
        abstract_id: u32,
        ilvl: u8,
        start: u32,
    ) -> Result<u32, Error> {
        let part = self
            .main_related(REL_NUMBERING)?
            .ok_or_else(|| Error::Docx("package has no numbering part".into()))?;
        let numbering = match self.cache.numbering.take() {
            Some(numbering) if numbering.part == part => numbering,
            _ => {
                let xml = self
                    .part_str(&part)
                    .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
                Numbering {
                    next_num: max_attr_value(xml, r#"w:numId=""#) + 1,
                    abstracts: attr_values(xml, r#"w:abstractNumId=""#)
                        .map(str::to_owned)
                        .collect(),
                    part,
                }
            }
        };
        if !numbering.abstracts.contains(&abstract_id.to_string()) {
            let error = format!("abstract numbering {abstract_id} not found");
            self.cache.numbering = Some(numbering);
            return Err(Error::Docx(error));
        }
        let id = numbering.next_num;
        let num = format!(
            r#"<w:num w:numId="{id}"><w:abstractNumId w:val="{abstract_id}"/><w:lvlOverride w:ilvl="{ilvl}"><w:startOverride w:val="{start}"/></w:lvlOverride></w:num>"#
        );
        self.insert_numbering_instance(&numbering.part, &num)?;
        self.cache.numbering = Some(Numbering {
            next_num: id + 1,
            ..numbering
        });
        Ok(id)
    }

    /// Inserts `num` after the last numbering instance of part `name`, else after its
    /// last abstract numbering, else at the end. Schema order: abstractNum*, num*,
    /// numIdMacAtCleanup.
    fn insert_numbering_instance(&mut self, name: &str, num: &str) -> Result<(), Error> {
        let missing = || Error::Docx(format!("{name} is missing"));
        let &i = self.index.get(name).ok_or_else(missing)?;
        let data = &mut self.parts[i].1;
        let after = |tag: &[u8]| rfind(data, tag).map(|at| at + tag.len());
        let at = after(b"</w:num>")
            .or_else(|| after(b"</w:abstractNum>"))
            .or_else(|| rfind(data, b"</"));
        match at {
            Some(at) => {
                data.splice(at..at, num.bytes());
            }
            None => {
                let xml = std::str::from_utf8(data).map_err(|_| missing())?;
                *data = insert_before_root_end(xml, num)?.into_bytes();
            }
        }
        Ok(())
    }

    /// Adds an abstract numbering whose children (`w:multiLevelType`, `w:lvl`...)
    /// are `content`, and returns its `abstractNumId`. Used when the template has
    /// no list numbering to reuse (TPL-15).
    pub(crate) fn add_abstract_numbering(&mut self, content: &str) -> Result<u32, Error> {
        let part = self
            .main_related(REL_NUMBERING)?
            .ok_or_else(|| Error::Docx("package has no numbering part".into()))?;
        let xml = self
            .part_str(&part)
            .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
        let id = max_attr_value(xml, r#"w:abstractNumId=""#) + 1;
        self.edit_text_part(&part, |xml| {
            let xml = expand_empty_root(xml);
            let abstract_num =
                format!(r#"<w:abstractNum w:abstractNumId="{id}">{content}</w:abstractNum>"#);
            // Schema order: numPicBullet*, abstractNum*, num*, numIdMacAtCleanup.
            let at = ["<w:num ", "<w:num>", "<w:numIdMacAtCleanup"]
                .iter()
                .filter_map(|tag| xml.find(tag))
                .min();
            let at = match at {
                Some(at) => at,
                None => root_end(&xml)?,
            };
            Ok(format!("{}{abstract_num}{}", &xml[..at], &xml[at..]))
        })?;
        Ok(id)
    }
}

/// What a styles part, or a snippet of styles, says of style names: each lower-case
/// built-in name (`w:name`) with the id of the first style that has it (HDG-02).
fn style_ids(xml: &str) -> StyleIds {
    let mut styles = StyleIds::default();
    let mut reader = Reader::from_str(xml);
    let mut current: Option<String> = None;
    let mut read = || -> Result<(), Error> {
        loop {
            match reader.read_event().map_err(xml_err)? {
                Event::Start(e) if e.local_name().as_ref() == "style" => {
                    current = attr_value(&e, "styleId")?;
                }
                Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "name" => {
                    let name = attr_value(&e, "val")?;
                    if let (Some(id), Some(name)) = (&current, name) {
                        styles
                            .ids
                            .entry(name.to_ascii_lowercase())
                            .or_insert_with(|| id.clone());
                    }
                }
                Event::End(e) if e.local_name().as_ref() == "style" => current = None,
                Event::Eof => return Ok(()),
                _ => {}
            }
        }
    };
    if let Err(error) = read() {
        styles.error = Some(match error {
            Error::Docx(text) => text,
            other => other.to_string(),
        });
    }
    styles
}
