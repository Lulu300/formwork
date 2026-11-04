//! The numbered heading chain of a template, and the headings deeper than it, which take
//! its look and numbering (HDG-04, HDG-08).

use std::collections::BTreeSet;

use formwork_core::{Error, Profile, Warning, message};
use quick_xml::escape::escape;

use super::learn::{PPR_ORDER, Property, STYLE_ORDER, children, merge};
use super::props::related_part;
use super::toc::{Level, style_list};
use super::xml::{Element, parse, splice};
use crate::package::{Package, REL_NUMBERING, REL_STYLES};
use crate::write::HEADINGS;

/// Deepest Markdown heading level.
const MAX_HEADING: usize = 6;

/// Paragraph properties a deep heading sets itself instead of copying them.
const OWN_PPR: &[&str] = &["w:numPr", "w:outlineLvl", "w:ind"];

/// Style children that make the look of a heading: a deep heading takes them all from the
/// heading it imitates, dropping its own.
const LOOK: &[&str] = &["w:basedOn", "w:pPr", "w:rPr"];

/// Style children a new heading style does not copy from the heading it imitates.
const NOT_COPIED: &[&str] = &["w:name", "w:aliases", "w:link", "w:rsid", "w:pPr", "w:rPr"];

/// The numbered heading chain: the styles `heading 1`…`heading k` numbered from one
/// `numId`, at levels 0…k−1 of its list.
pub(crate) struct Chain {
    num_id: String,
    /// The list levels, by index.
    levels: Vec<Option<Level>>,
    /// Style ids of `heading 1`…`heading k`.
    styles: Vec<String>,
}

/// A left indent with its hanging or first-line indent, in twips (`w:ind`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Indent {
    left: i64,
    /// `w:hanging` or `w:firstLine`, with its value.
    special: Option<(&'static str, i64)>,
}

impl Indent {
    /// The indent of a `w:ind` element; `w:start` stands for `w:left`.
    pub fn read(ind: &Element, xml: &str) -> Self {
        let number = |name: &str| ind.attr(xml, name)?.parse().ok();
        Self {
            left: number("w:left").or_else(|| number("w:start")).unwrap_or(0),
            special: ["w:hanging", "w:firstLine"]
                .into_iter()
                .find_map(|name| Some((name, number(name)?))),
        }
    }

    fn xml(&self) -> String {
        let special = self
            .special
            .map_or_else(String::new, |(name, value)| format!(r#" {name}="{value}""#));
        format!(r#"<w:ind w:left="{}"{special}/>"#, self.left)
    }
}

/// The name of the heading style of `level`: the profile's mapping (HDG-02), else the
/// built-in name.
pub(crate) fn heading_name(profile: &Profile, level: usize) -> String {
    match level.checked_sub(1).and_then(|i| HEADINGS.get(i)) {
        Some(role) if profile.styles.contains_key(role) => profile.style(*role).to_owned(),
        _ => format!("heading {level}"),
    }
}

/// The numbered heading chain of `package`, after style learning. `None` when
/// `heading 1` is not numbered.
pub(crate) fn chain(package: &Package, profile: &Profile) -> Result<Option<Chain>, Error> {
    let (Some((_, styles_xml)), Some((_, numbering_xml))) = (
        related_part(package, REL_STYLES)?,
        related_part(package, REL_NUMBERING)?,
    ) else {
        return Ok(None);
    };
    let styles = parse(&styles_xml)?;
    let numbering = parse(&numbering_xml)?;
    let mut chain: Option<Chain> = None;
    for ilvl in 0..MAX_HEADING {
        let Some(id) = package.find_style_id(&heading_name(profile, ilvl + 1))? else {
            break;
        };
        let Some(list) = style_list(&styles, &styles_xml, &numbering, &numbering_xml, &id)
            .filter(|list| list.ilvl == ilvl)
        else {
            break;
        };
        match &mut chain {
            Some(chain) if chain.num_id == list.num_id => chain.styles.push(id),
            Some(_) => break,
            None => {
                chain = Some(Chain {
                    num_id: list.num_id,
                    levels: list.levels,
                    styles: vec![id],
                });
            }
        }
    }
    Ok(chain)
}

/// Gives `heading N`, for each level N of `levels` deeper than the chain, the look of the
/// chain's last heading, level N of its list and an extrapolated indent (HDG-08). A style
/// missing from the template is added. Returns one warning per extended level.
pub(crate) fn extend(
    package: &mut Package,
    profile: &Profile,
    chain: &Chain,
    levels: impl IntoIterator<Item = u8>,
) -> Result<Vec<Warning>, Error> {
    let k = chain.styles.len();
    let deep: BTreeSet<usize> = levels
        .into_iter()
        .map(usize::from)
        .filter(|level| (k + 1..=MAX_HEADING).contains(level))
        .collect();
    let mut warnings = Vec::new();
    for level in deep {
        let (part, xml) = related_part(package, REL_STYLES)?
            .ok_or_else(|| Error::Docx("package has no styles part".into()))?;
        let root = parse(&xml)?;
        let find = |id: &str| {
            root.child("w:styles")?
                .children_named("w:style")
                .find(|s| s.attr(&xml, "w:styleId").as_deref() == Some(id))
        };
        let Some(last) = find(&chain.styles[k - 1]) else {
            break;
        };
        let indent = |heading: usize| {
            find(&chain.styles[heading - 1]).map_or_else(Indent::default, |style| {
                heading_indent(style, &xml, chain.levels[heading - 1].as_ref())
            })
        };
        let deepest = indent(k);
        let step = match k {
            1 => 0,
            _ => (deepest.left - indent(k - 1).left).max(0),
        };
        let mut own: Vec<Property> = vec![
            (
                "w:ind".into(),
                Indent {
                    left: deepest.left + step * i64::try_from(level - k).unwrap_or(0),
                    ..deepest
                }
                .xml(),
            ),
            (
                "w:outlineLvl".into(),
                format!(r#"<w:outlineLvl w:val="{}"/>"#, level - 1),
            ),
        ];
        let numbered = chain
            .levels
            .get(level - 1)
            .and_then(Option::as_ref)
            .is_some_and(|l| l.format != "none");
        // `numId` 0 stops a numbering inherited through `w:basedOn`.
        let num_id = if numbered {
            escape(chain.num_id.as_str()).into_owned()
        } else {
            "0".to_owned()
        };
        own.push((
            "w:numPr".into(),
            format!(
                r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{num_id}"/></w:numPr>"#,
                level - 1
            ),
        ));
        let copied: Vec<Property> = last
            .child("w:pPr")
            .map_or_else(Vec::new, |p| children(p, &xml))
            .into_iter()
            .filter(|(name, _)| !OWN_PPR.contains(&name.as_str()))
            .collect();
        let mut look = vec![(
            "w:pPr".to_owned(),
            format!("<w:pPr>{}</w:pPr>", merge(copied, &own, PPR_ORDER)),
        )];
        for name in ["w:basedOn", "w:rPr"] {
            look.extend(
                last.child(name)
                    .map(|e| (name.to_owned(), e.raw(&xml).to_owned())),
            );
        }

        let name = heading_name(profile, level);
        match package.find_style_id(&name)?.as_deref().and_then(find) {
            Some(target) => {
                let kept = children(target, &xml)
                    .into_iter()
                    .filter(|(n, _)| !LOOK.contains(&n.as_str()))
                    .collect();
                let inner = merge(kept, &look, STYLE_ORDER);
                let edit = (target.inner.clone(), inner);
                package.set_part(&part, splice(&xml, vec![edit]).into_bytes());
            }
            None => {
                let kept = children(last, &xml)
                    .into_iter()
                    .filter(|(n, _)| !NOT_COPIED.contains(&n.as_str()))
                    .collect();
                look.push(("w:name".into(), format!(r#"<w:name w:val="{name}"/>"#)));
                let inner = merge(kept, &look, STYLE_ORDER);
                let id = new_style_id(&xml, &name);
                package.add_style(&format!(
                    r#"<w:style w:type="paragraph" w:styleId="{id}">{inner}</w:style>"#
                ))?;
            }
        }
        let model = heading_name(profile, k);
        warnings.push(Warning::new(if numbered {
            message::hdg_08_numbered(name, model, level)
        } else {
            message::hdg_08_unnumbered(name, model, level)
        }));
    }
    Ok(warnings)
}

/// The indent of a chain heading: its style's own, else the one of its list level.
fn heading_indent(style: &Element, xml: &str, level: Option<&Level>) -> Indent {
    style
        .child("w:pPr")
        .and_then(|p| p.child("w:ind"))
        .map(|ind| Indent::read(ind, xml))
        .or_else(|| level?.indent.clone())
        .unwrap_or_default()
}

/// An id for a new style named `name`, unused in `styles_xml`: the name in PascalCase as
/// Word names built-in style ids (`footnote reference` → `FootnoteReference`), numbered
/// when taken.
pub(crate) fn new_style_id(styles_xml: &str, name: &str) -> String {
    let mut base: String = name
        .split_whitespace()
        .flat_map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|c| c.to_ascii_uppercase())
                .into_iter()
                .chain(chars)
        })
        .filter(char::is_ascii_alphanumeric)
        .collect();
    if base.is_empty() {
        base = "Formwork".into();
    }
    (1..)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base}{n}")
            }
        })
        .find(|id| !styles_xml.contains(&format!(r#"w:styleId="{id}""#)))
        .unwrap_or(base)
}
