//! A minimal XML tree over `quick-xml`, for the small parts a DOCX body is made of.

use formwork_core::Error;
use quick_xml::Reader;
use quick_xml::escape::{escape, unescape};
use quick_xml::events::{BytesStart, Event};

/// The most levels of elements a part may nest. The trees read from it are walked, and
/// dropped, by recursion: without a bound, a crafted file overflows the stack. Word nests
/// far less, and Formwork's deepest formulas stay under it.
pub(crate) const MAX_DEPTH: usize = 512;

/// The error for a part nested past [`MAX_DEPTH`], for a parser with `open` elements open.
pub(crate) fn check_depth(open: usize) -> Result<(), Error> {
    if open <= MAX_DEPTH {
        return Ok(());
    }
    Err(xml_err(format!(
        "elements are nested more than {MAX_DEPTH} levels deep"
    )))
}

/// An XML element. Names and attributes keep their prefix, e.g. `w:val`.
#[derive(Debug, Default, Clone)]
pub(crate) struct Node {
    /// Qualified element name, e.g. `w:p`.
    pub name: String,
    attrs: Vec<(String, String)>,
    /// Child elements and text, in document order.
    pub children: Vec<Child>,
}

/// A child of a [`Node`].
#[derive(Debug, Clone)]
pub(crate) enum Child {
    /// A child element.
    Node(Node),
    /// Character data.
    Text(String),
}

impl Node {
    /// Value of the attribute with this qualified name.
    pub(crate) fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Child elements, in order.
    pub(crate) fn elements(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().filter_map(|c| match c {
            Child::Node(n) => Some(n),
            Child::Text(_) => None,
        })
    }

    /// The first child element with this name.
    pub(crate) fn child(&self, name: &str) -> Option<&Node> {
        self.elements().find(|n| n.name == name)
    }

    /// The `w:val` attribute of the child element with this name.
    pub(crate) fn child_val(&self, name: &str) -> Option<&str> {
        self.child(name).and_then(|n| n.attr("w:val"))
    }

    /// Direct character data of this element.
    pub(crate) fn text(&self) -> String {
        self.children
            .iter()
            .filter_map(|c| match c {
                Child::Text(t) => Some(t.as_str()),
                Child::Node(_) => None,
            })
            .collect()
    }

    /// All descendant elements with this name, in document order, not entering
    /// elements named in `skip`.
    pub(crate) fn descendants<'a>(&'a self, name: &str, skip: &[&str]) -> Vec<&'a Node> {
        descendants_of(self.elements(), name, skip)
    }

    /// How many elements this one is made of, itself included.
    pub(crate) fn size(&self) -> usize {
        1 + self.elements().map(Node::size).sum::<usize>()
    }

    /// The same element with other children.
    pub(crate) fn with_children(&self, children: Vec<Child>) -> Self {
        Self {
            name: self.name.clone(),
            attrs: self.attrs.clone(),
            children,
        }
    }

    /// The element as XML text, its prefixes kept and not declared.
    pub(crate) fn to_xml(&self) -> String {
        let mut out = String::new();
        self.write_xml(&mut out);
        out
    }

    fn write_xml(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (key, value) in &self.attrs {
            out.push_str(&format!(" {key}=\"{}\"", escape(value)));
        }
        out.push('>');
        for child in &self.children {
            match child {
                Child::Node(node) => node.write_xml(out),
                Child::Text(text) => out.push_str(&escape(text)),
            }
        }
        out.push_str(&format!("</{}>", self.name));
    }
}

/// The elements named `name` among `nodes` and their descendants, in document order, not
/// entering elements named in `skip`: a body range searched as one tree.
pub(super) fn descendants_of<'a>(
    nodes: impl IntoIterator<Item = &'a Node>,
    name: &str,
    skip: &[&str],
) -> Vec<&'a Node> {
    fn collect<'a>(node: &'a Node, name: &str, skip: &[&str], out: &mut Vec<&'a Node>) {
        if node.name == name {
            out.push(node);
        }
        if !skip.contains(&node.name.as_str()) {
            for child in node.elements() {
                collect(child, name, skip, out);
            }
        }
    }
    let mut out = Vec::new();
    for node in nodes {
        collect(node, name, skip, &mut out);
    }
    out
}

fn xml_err(e: impl std::fmt::Display) -> Error {
    Error::Docx(format!("invalid XML: {e}"))
}

fn element(e: &BytesStart<'_>) -> Result<Node, Error> {
    let mut node = Node {
        name: e.name().as_ref().to_owned(),
        ..Node::default()
    };
    for a in e.attributes() {
        let a = a.map_err(xml_err)?;
        node.attrs.push((
            a.key.as_ref().to_owned(),
            unescape(&a.value).map_err(xml_err)?.into_owned(),
        ));
    }
    Ok(node)
}

/// Parses XML text into its top-level elements. The text may hold several roots,
/// as a body range does.
pub(super) fn parse(xml: &str) -> Result<Vec<Node>, Error> {
    let mut reader = Reader::from_str(xml);
    let mut roots = Vec::new();
    let mut stack: Vec<Node> = Vec::new();
    loop {
        let finished = match reader.read_event().map_err(xml_err)? {
            Event::Start(e) => {
                stack.push(element(&e)?);
                check_depth(stack.len())?;
                None
            }
            Event::Empty(e) => Some(element(&e)?),
            Event::End(_) => Some(stack.pop().ok_or_else(|| xml_err("unbalanced tags"))?),
            Event::Text(t) => {
                add_text(&mut stack, t.into_inner().into_owned());
                None
            }
            Event::CData(t) => {
                add_text(&mut stack, t.into_inner().into_owned());
                None
            }
            Event::GeneralRef(r) => {
                let entity = format!("&{};", &*r);
                add_text(&mut stack, unescape(&entity).map_err(xml_err)?.into_owned());
                None
            }
            Event::Eof => return Ok(roots),
            _ => None,
        };
        if let Some(node) = finished {
            match stack.last_mut() {
                Some(parent) => parent.children.push(Child::Node(node)),
                None => roots.push(node),
            }
        }
    }
}

fn add_text(stack: &mut [Node], text: String) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(Child::Text(text));
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{MAX_DEPTH, parse};

    #[test]
    fn elements_nested_too_deep_are_refused() {
        let nested = |depth: usize| "<w:sdt>".repeat(depth) + &"</w:sdt>".repeat(depth);
        assert!(parse(&nested(MAX_DEPTH)).is_ok());
        let error = parse(&nested(100_000)).unwrap_err().to_string();
        assert!(
            error.contains("nested more than 512 levels deep"),
            "{error}"
        );
    }

    #[test]
    fn a_tag_with_many_attributes_parses_fast() {
        // quick-xml before 0.41 checked duplicate attributes in quadratic time: a crafted
        // part with 60,000 attributes on one tag took seconds (RUSTSEC-2026-0194).
        let attributes: String = (0..60_000).map(|i| format!(" a{i}=\"\"")).collect();
        let xml = format!("<w:p{attributes}/>");
        let start = Instant::now();
        let nodes = parse(&xml).unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(nodes[0].attrs.len(), 60_000);
        let twice = parse(r#"<w:p a="1" a="2"/>"#);
        assert!(twice.is_err(), "a repeated attribute is refused");
    }
}
