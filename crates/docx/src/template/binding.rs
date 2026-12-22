//! The data stores that content controls are bound to (`w:dataBinding`): custom XML
//! parts, and the core and extended properties. A bound control shows the value of its
//! store node, so filling it also writes the value there (TPL-19). A binding whose path
//! uses a prefix it does not declare is reported, never changed (TPL-30).

use std::sync::LazyLock;

use formwork_core::{Error, Warning, message};
use regex::Regex;

use super::fill::text_parts;
use super::props::text_part;
use super::xml::{Element, control_alias, control_name, parse, splice};
use crate::package::{Package, REL_CUSTOM_XML};
use crate::write::xml::esc;

/// Store id Word gives the core properties part.
pub(crate) const CORE_STORE_ID: &str = "{6C3C8BC8-F283-45AE-878A-BAB7291924A1}";
/// Part name of the core properties.
const CORE_PART: &str = "docProps/core.xml";
/// Store id Word gives the extended properties part.
pub(crate) const EXTENDED_STORE_ID: &str = "{6668398D-A668-4E3E-A5EB-62B293D839F1}";
/// Part name of the extended properties.
const EXTENDED_PART: &str = "docProps/app.xml";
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
    /// part gives, and the core and extended properties.
    pub(crate) fn load(package: &Package) -> Result<Self, Error> {
        let mut items = Vec::new();
        for (id, part) in custom_stores(package)? {
            if let Some(xml) = package.part_str(&part) {
                items.push(Store {
                    id,
                    part,
                    xml: xml.to_owned(),
                    changed: false,
                });
            }
        }
        for (id, part) in [
            (CORE_STORE_ID, CORE_PART),
            (EXTENDED_STORE_ID, EXTENDED_PART),
        ] {
            if let Some(xml) = package.part_str(part) {
                items.push(Store {
                    id: id.to_owned(),
                    part: part.to_owned(),
                    xml: xml.to_owned(),
                    changed: false,
                });
            }
        }
        Ok(Self { items })
    }

    /// The text of the node `xpath` of the store `store_id`; `None` when the store or the
    /// node is missing, the node holds elements, or the path is not a plain element path.
    pub(crate) fn get(&self, store_id: &str, xpath: &str) -> Option<String> {
        let store = (self.items.iter()).find(|s| s.id.eq_ignore_ascii_case(store_id))?;
        let root = parse(&store.xml).ok()?;
        let node = text_node(&root, xpath)?;
        Some(node.text(&store.xml))
    }

    /// Writes `value` into the node `xpath` of the store `store_id`. Returns `false`, and
    /// changes nothing, when the store or the node is missing or the path is not a plain
    /// element path.
    pub(crate) fn set(&mut self, store_id: &str, xpath: &str, value: &str) -> bool {
        let Some(store) = (self.items.iter_mut()).find(|s| s.id.eq_ignore_ascii_case(store_id))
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
    pub(crate) fn save(self, package: &mut Package) {
        for store in self.items.into_iter().filter(|s| s.changed) {
            package.set_part(&store.part, store.xml.into_bytes());
        }
    }
}

/// The custom XML parts of the main document, each with the store id its properties part
/// gives, upper case. A part without one is left out.
fn custom_stores(package: &Package) -> Result<Vec<(String, String)>, Error> {
    static ITEM_ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"itemID="([^"]+)""#).expect("valid regex"));
    let main = package.main_document()?;
    let mut stores = Vec::new();
    for rel in package.relationships_of_type(&main, REL_CUSTOM_XML)? {
        let props = package.relationships_of_type(&rel.target, REL_CUSTOM_XML_PROPS)?;
        let id = props
            .first()
            .and_then(|p| package.part_str(&p.target))
            .and_then(|xml| Some(ITEM_ID.captures(xml)?[1].to_uppercase()));
        if let Some(id) = id {
            stores.push((id, rel.target));
        }
    }
    Ok(stores)
}

/// The custom XML part whose store id is `store_id`, if the package holds one.
pub(crate) fn store_part(package: &Package, store_id: &str) -> Result<Option<String>, Error> {
    Ok(custom_stores(package)?
        .into_iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(store_id))
        .map(|(_, part)| part))
}

/// The steps of `xpath`, each as the local name and the 1-based position it selects:
/// `/ns0:a[1]/b` gives `a` 1, `b` 1. Only absolute paths of named steps with an optional
/// position are understood; `None` for any other path.
pub(crate) fn path_steps(xpath: &str) -> Option<Vec<(&str, usize)>> {
    let steps = xpath.strip_prefix('/')?.split('/').map(|step| {
        let (name, position) = match step.split_once('[') {
            Some((name, rest)) => (name, rest.strip_suffix(']')?.parse::<usize>().ok()?),
            None => (step, 1),
        };
        let local = name.rsplit(':').next().filter(|l| is_name(l))?;
        (position > 0).then_some((local, position))
    });
    steps.collect()
}

/// The element `xpath` selects ([`path_steps`]), matching the local names of the elements,
/// when it holds text only.
fn text_node<'e>(root: &'e Element, xpath: &str) -> Option<&'e Element> {
    let mut node = root;
    for (local, position) in path_steps(xpath)? {
        node = (node.children.iter())
            .filter(|c| c.name.rsplit(':').next() == Some(local))
            .nth(position - 1)?;
    }
    node.children.is_empty().then_some(node)
}

/// The edit that sets the text of the element `xpath` selects ([`text_node`]).
fn text_edit(
    root: &Element,
    xml: &str,
    xpath: &str,
    value: &str,
) -> Option<(std::ops::Range<usize>, String)> {
    let node = text_node(root, xpath)?;
    let text = esc(value);
    if node.inner.is_empty() && xml[node.span.clone()].ends_with("/>") {
        // `<x a="b"/>` becomes `<x a="b">text</x>`.
        let open = xml[node.span.clone()].trim_end_matches("/>").trim_end();
        Some((node.span.clone(), format!("{open}>{text}</{}>", node.name)))
    } else {
        Some((node.inner.clone(), text))
    }
}

/// The TPL-30 warning of `template`: the content controls of its text parts whose binding
/// path (`w:xpath`) uses a prefix that their `w:prefixMappings` do not declare, each named
/// by its title, else its tag, else its path, with those prefixes. LibreOffice before 24.2
/// cannot open a document with such a binding. `None` when every prefix is declared.
pub(crate) fn undeclared_prefixes(template: &[u8]) -> Result<Option<Warning>, Error> {
    let package = Package::open(template)?;
    let mut controls = Vec::new();
    for name in text_parts(&package)? {
        let xml = text_part(&package, &name)?;
        let root = parse(&xml)?;
        for sdt in root.descendants().into_iter().filter(|e| e.name == "w:sdt") {
            let Some(binding) = sdt
                .child("w:sdtPr")
                .and_then(|pr| pr.child("w:dataBinding"))
            else {
                continue;
            };
            let xpath = binding.attr(&xml, "w:xpath").unwrap_or_default();
            let mappings = binding.attr(&xml, "w:prefixMappings").unwrap_or_default();
            let missing = undeclared(&xpath, &mappings);
            if !missing.is_empty() {
                let control = bound_control_name(sdt, &xml, xpath);
                controls.push(format!("{control} ({})", missing.join(", ")));
            }
        }
    }
    Ok((!controls.is_empty())
        .then(|| Warning::new(message::tpl_30_undeclared_prefix(controls.join(", ")))))
}

/// How a warning names a bound content control: its title, else its tag, else its binding
/// path `xpath`.
pub(crate) fn bound_control_name(sdt: &Element, xml: &str, xpath: String) -> String {
    (control_alias(sdt, xml).or_else(|| control_name(sdt, xml))).unwrap_or(xpath)
}

/// The prefixes `xpath` uses that `mappings` (`xmlns:ns0='…' …`) do not declare, in order,
/// each once. Quoted literals and axes (`child::`) are not prefixes; `xml` is always
/// declared.
fn undeclared(xpath: &str, mappings: &str) -> Vec<String> {
    static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"'[^']*'|"[^"]*"|([A-Za-z_][\w.-]*)(::?)"#).expect("valid regex")
    });
    static DECLARED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"xmlns:([\w.-]+)\s*=").expect("valid regex"));
    let declared: Vec<&str> = (DECLARED.captures_iter(mappings))
        .map(|c| c.get(1).expect("a prefix").as_str())
        .collect();
    let mut missing: Vec<String> = Vec::new();
    for found in PREFIX.captures_iter(xpath) {
        if let (Some(prefix), Some(":")) = (found.get(1), found.get(2).map(|m| m.as_str()))
            && let prefix = prefix.as_str()
            && prefix != "xml"
            && !declared.contains(&prefix)
            && !missing.iter().any(|m| m == prefix)
        {
            missing.push(prefix.to_owned());
        }
    }
    missing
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

    #[test]
    fn tpl_30_finds_the_prefixes_a_binding_does_not_declare() {
        let mappings = "xmlns:ns0='urn:a' xmlns:ns3='urn:b'";
        assert!(
            undeclared(
                "/ns0:properties[1]/documentManagement[1]/ns3:Client[1]",
                mappings
            )
            .is_empty()
        );
        assert_eq!(
            undeclared(
                "/ns0:a[1]/ns1:b[@xsi:nil='p:q']/child::ns1:c/@xml:lang",
                mappings
            ),
            ["ns1", "xsi"]
        );
    }
}
