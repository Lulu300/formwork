//! The data stores that content controls are bound to (`w:dataBinding`): custom XML
//! parts, and the core properties. A bound control shows the value of its store node, so
//! filling it also writes the value there (TPL-19).

use std::sync::LazyLock;

use formwork_core::Error;
use quick_xml::escape::escape;
use regex::Regex;

use super::xml::{Element, parse, splice};
use crate::package::{Package, REL_CUSTOM_XML};

/// Store id Word gives the core properties part.
const CORE_STORE_ID: &str = "{6C3C8BC8-F283-45AE-878A-BAB7291924A1}";
/// Part name of the core properties.
const CORE_PART: &str = "docProps/core.xml";
/// Relationship type of the properties of a custom XML part.
const REL_CUSTOM_XML_PROPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps";

/// One data store: a part that content controls can be bound to.
struct Store {
    /// Store id, e.g. `{6C3C8BC8-…}`, upper case.
    id: String,
    part: String,
    xml: String,
    changed: bool,
}

/// The data stores of a package. Write the values with [`Stores::set`], then [`Stores::save`]
/// them: only the stores that changed go back into the package.
pub(crate) struct Stores {
    items: Vec<Store>,
}

impl Stores {
    /// Reads the custom XML parts of the main document, each under the id its properties
    /// part gives, and the core properties.
    pub fn load(package: &Package) -> Result<Self, Error> {
        static ITEM_ID: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"itemID="([^"]+)""#).expect("valid regex"));
        let main = package.main_document()?;
        let mut items = Vec::new();
        for rel in package.relationships_of_type(&main, REL_CUSTOM_XML)? {
            let props = package.relationships_of_type(&rel.target, REL_CUSTOM_XML_PROPS)?;
            let id = props
                .first()
                .and_then(|p| package.part_str(&p.target))
                .and_then(|xml| Some(ITEM_ID.captures(xml)?[1].to_uppercase()));
            if let (Some(id), Some(xml)) = (id, package.part_str(&rel.target)) {
                items.push(Store {
                    id,
                    part: rel.target,
                    xml: xml.to_owned(),
                    changed: false,
                });
            }
        }
        if let Some(xml) = package.part_str(CORE_PART) {
            items.push(Store {
                id: CORE_STORE_ID.to_owned(),
                part: CORE_PART.to_owned(),
                xml: xml.to_owned(),
                changed: false,
            });
        }
        Ok(Self { items })
    }

    /// Writes `value` into the node `xpath` of the store `store_id`. Returns `false`, and
    /// changes nothing, when the store or the node is missing or the path is not a plain
    /// element path.
    pub fn set(&mut self, store_id: &str, xpath: &str, value: &str) -> bool {
        let Some(store) = self
            .items
            .iter_mut()
            .find(|s| s.id.eq_ignore_ascii_case(store_id))
        else {
            return false;
        };
        let Some(edit) = parse(&store.xml)
            .ok()
            .and_then(|root| text_edit(&root, &store.xml, xpath, value))
        else {
            return false;
        };
        store.xml = splice(&store.xml, vec![edit]);
        store.changed = true;
        true
    }

    /// Writes the changed stores back into `package`.
    pub fn save(self, package: &mut Package) {
        for store in self.items.into_iter().filter(|s| s.changed) {
            package.set_part(&store.part, store.xml.into_bytes());
        }
    }
}

/// The edit that sets the text of the element `xpath` selects. Only absolute paths of
/// named steps with an optional position (`/a:b[1]/c:d[2]`) are understood; steps match
/// the local name of an element. The node must hold text only.
fn text_edit(
    root: &Element,
    xml: &str,
    xpath: &str,
    value: &str,
) -> Option<(std::ops::Range<usize>, String)> {
    let mut node = root;
    for step in xpath.strip_prefix('/')?.split('/') {
        let (name, position) = match step.split_once('[') {
            Some((name, rest)) => (name, rest.strip_suffix(']')?.parse::<usize>().ok()?),
            None => (step, 1),
        };
        let local = name.rsplit(':').next().filter(|l| is_name(l))?;
        node = node
            .children
            .iter()
            .filter(|c| c.name.rsplit(':').next() == Some(local))
            .nth(position.checked_sub(1)?)?;
    }
    if !node.children.is_empty() {
        return None;
    }
    let text = escape(value);
    if node.inner.is_empty() && xml[node.span.clone()].ends_with("/>") {
        // `<x a="b"/>` becomes `<x a="b">text</x>`.
        let open = xml[node.span.clone()].trim_end_matches("/>").trim_end();
        Some((node.span.clone(), format!("{open}>{text}</{}>", node.name)))
    } else {
        Some((node.inner.clone(), text.into_owned()))
    }
}

/// Whether `step` is a plain element name: no axis, wildcard or attribute.
fn is_name(step: &str) -> bool {
    !step.is_empty()
        && step
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited(xml: &str, xpath: &str, value: &str) -> Option<String> {
        let root = parse(xml).unwrap();
        text_edit(&root, xml, xpath, value).map(|e| splice(xml, vec![e]))
    }

    #[test]
    fn tpl_19_paths_select_nodes_by_local_name_and_position() {
        let xml = r#"<r:root xmlns:r="urn:r"><r:a>1</r:a><r:a>2</r:a><r:b/></r:root>"#;
        let set = |path| edited(xml, path, "x & y");
        assert_eq!(
            set("/ns0:root[1]/ns0:a[2]").unwrap(),
            r#"<r:root xmlns:r="urn:r"><r:a>1</r:a><r:a>x &amp; y</r:a><r:b/></r:root>"#
        );
        assert_eq!(
            set("/root/b").unwrap(),
            r#"<r:root xmlns:r="urn:r"><r:a>1</r:a><r:a>2</r:a><r:b>x &amp; y</r:b></r:root>"#
        );
        for unsupported in ["/root/a[3]", "/root/@id", "//a", "/root/*", "/root"] {
            assert_eq!(set(unsupported), None, "{unsupported}");
        }
    }
}
