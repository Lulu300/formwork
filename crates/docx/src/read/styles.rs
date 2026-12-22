//! Style and numbering lookups: what a style id or a `numId` means (HDG-02, LST-03).

use std::collections::HashMap;

use formwork_core::Error;
use formwork_core::Profile;
use formwork_core::layout::BODY_STYLE;
use formwork_core::profile::StyleRole;

use super::inline::on_off;
use super::xml::{self, Node};
use crate::model::{AlertKind, ListKind};
use crate::package::{Package, REL_NUMBERING, REL_STYLES};

const REL_THEME: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";

/// What Formwork makes of a paragraph or character style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Any style Formwork has no meaning for: a normal paragraph (WRD-07).
    Body,
    /// `Heading 1` to `Heading 9`.
    Heading(u8),
    /// A code block line.
    CodeBlock,
    /// Inline code.
    CodeChar,
    /// A bulleted list item.
    ListBullet,
    /// A numbered list item.
    ListNumber,
    /// A block quote paragraph.
    Quote,
    /// A callout paragraph.
    Callout(AlertKind),
    /// A thematic break.
    Rule,
    /// The hyperlink character style.
    Hyperlink,
}

/// The roles a profile can rename, with what they mean when read back.
const NAMED_ROLES: [(StyleRole, Role); 18] = [
    (StyleRole::Heading1, Role::Heading(1)),
    (StyleRole::Heading2, Role::Heading(2)),
    (StyleRole::Heading3, Role::Heading(3)),
    (StyleRole::Heading4, Role::Heading(4)),
    (StyleRole::Heading5, Role::Heading(5)),
    (StyleRole::Heading6, Role::Heading(6)),
    (StyleRole::CodeChar, Role::CodeChar),
    (StyleRole::CodeBlock, Role::CodeBlock),
    (StyleRole::ListBullet, Role::ListBullet),
    (StyleRole::ListNumber, Role::ListNumber),
    (StyleRole::Quote, Role::Quote),
    (StyleRole::CalloutNote, Role::Callout(AlertKind::Note)),
    (StyleRole::CalloutTip, Role::Callout(AlertKind::Tip)),
    (
        StyleRole::CalloutImportant,
        Role::Callout(AlertKind::Important),
    ),
    (StyleRole::CalloutWarning, Role::Callout(AlertKind::Warning)),
    (StyleRole::CalloutCaution, Role::Callout(AlertKind::Caution)),
    (StyleRole::HorizontalRule, Role::Rule),
    (StyleRole::Hyperlink, Role::Hyperlink),
];

#[derive(Debug, Default)]
struct StyleInfo {
    name: String,
    /// The name as the template stores it (`w:name`), else the id.
    stored_name: String,
    based_on: Option<String>,
    num: Option<(String, u32)>,
    rpr: Option<Node>,
    /// The paragraph properties of the style itself.
    ppr: Option<Node>,
    /// Where the first line starts, in twips, when the style sets `w:ind`.
    first_line: Option<i64>,
    /// Whether that `w:ind` has a hanging indent, when the style sets one.
    hanging: Option<bool>,
    /// Whether the style has a left tab stop of its own.
    left_tab: bool,
}

/// The styles part of a document, with the profile's style names.
#[derive(Debug, Default)]
pub(crate) struct Styles {
    by_id: HashMap<String, StyleInfo>,
    /// Lowercase style name → role.
    named: Vec<(String, Role)>,
    /// The paragraph properties of the document defaults (`w:pPrDefault`).
    default_ppr: Option<Node>,
    /// The run properties of the document defaults (`w:rPrDefault`).
    default_rpr: Option<Node>,
}

/// Where a paragraph property comes from: see [`Styles::paragraph_property`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PropertySource<'a> {
    /// The style that sets it, along the `basedOn` chain.
    Style {
        /// Its name as the template stores it (`w:name`), else its id.
        name: &'a str,
    },
    /// The document defaults (`w:pPrDefault`).
    DocDefaults,
}

impl Styles {
    /// Reads the styles part of the main document; a missing part gives no styles.
    pub(crate) fn read(package: &Package, profile: &Profile) -> Result<Self, Error> {
        let named: Vec<(String, Role)> = NAMED_ROLES
            .iter()
            .map(|&(role, meaning)| (profile.style(role).to_lowercase(), meaning))
            .collect();
        let mut styles = Self {
            by_id: HashMap::new(),
            named,
            default_ppr: None,
            default_rpr: None,
        };
        let Some(root) = related_part(package, REL_STYLES)? else {
            return Ok(styles);
        };
        let defaults = root.child("w:docDefaults");
        styles.default_ppr = defaults
            .and_then(|d| d.child("w:pPrDefault"))
            .and_then(|d| d.child("w:pPr"))
            .cloned();
        styles.default_rpr = defaults
            .and_then(|d| d.child("w:rPrDefault"))
            .and_then(|d| d.child("w:rPr"))
            .cloned();
        for style in root.elements().filter(|n| n.name == "w:style") {
            let Some(id) = style.attr("w:styleId") else {
                continue;
            };
            let ppr = style.child("w:pPr");
            let ind = ppr.and_then(|p| p.child("w:ind"));
            let num = ppr.and_then(|p| p.child("w:numPr")).and_then(|n| {
                let num_id = n.child_val("w:numId")?.to_owned();
                let level = n.child_val("w:ilvl").and_then(|v| v.parse().ok());
                Some((num_id, level.unwrap_or(0)))
            });
            styles.by_id.insert(
                id.to_owned(),
                StyleInfo {
                    name: style.child_val("w:name").unwrap_or_default().to_lowercase(),
                    stored_name: style.child_val("w:name").unwrap_or(id).to_owned(),
                    based_on: style.child_val("w:basedOn").map(str::to_owned),
                    num,
                    rpr: style.child("w:rPr").cloned(),
                    ppr: ppr.cloned(),
                    first_line: ind.map(first_line_start),
                    hanging: ind.map(|ind| {
                        ind.attr("w:hanging")
                            .and_then(|v| v.parse::<i64>().ok())
                            .is_some_and(|hanging| hanging > 0)
                    }),
                    left_tab: ppr.and_then(|p| p.child("w:tabs")).is_some_and(|tabs| {
                        tabs.elements()
                            .any(|tab| matches!(tab.attr("w:val"), Some("left" | "start")))
                    }),
                },
            );
        }
        Ok(styles)
    }

    /// The style and the styles it is based on, nearest first, with their ids.
    fn chain<'a>(&'a self, id: &str) -> impl Iterator<Item = (&'a str, &'a StyleInfo)> + 'a {
        let mut current = self.by_id.get_key_value(id);
        std::iter::from_fn(move || {
            let (id, info) = current?;
            current = info
                .based_on
                .as_deref()
                .and_then(|base| self.by_id.get_key_value(base));
            Some((id.as_str(), info))
        })
        .take(12)
    }

    /// The ids of the style `id` and of the styles it is based on, nearest first: the
    /// styles a property set on any of them reaches through `basedOn`. Empty for an
    /// unknown id; a `basedOn` loop ends.
    pub(crate) fn based_on_chain<'a>(&'a self, id: &str) -> impl Iterator<Item = &'a str> + 'a {
        self.chain(id).map(|(id, _)| id)
    }

    /// The paragraph property `name` (e.g. `w:keepNext`) of the paragraph style `id`, from
    /// the nearest style along its `basedOn` chain that sets it, with that style. When no
    /// style sets it, or `id` is `None`, it comes from the document defaults; `None` when
    /// they do not set it either. The caller reads its value, e.g. `w:val`.
    pub(crate) fn paragraph_property(
        &self,
        id: Option<&str>,
        name: &str,
    ) -> Option<(&Node, PropertySource<'_>)> {
        self.style_property(id, name).or_else(|| {
            let element = self.default_ppr.as_ref()?.child(name)?;
            Some((element, PropertySource::DocDefaults))
        })
    }

    /// The paragraph property `name` the style `id` sets itself, not through `basedOn`.
    pub(crate) fn own_paragraph_property(&self, id: &str, name: &str) -> Option<&Node> {
        self.by_id.get(id)?.ppr.as_ref()?.child(name)
    }

    /// [`Styles::paragraph_property`] without the document defaults.
    fn style_property(&self, id: Option<&str>, name: &str) -> Option<(&Node, PropertySource<'_>)> {
        self.style_property_with(id, name, &[])
    }

    /// Like [`Styles::paragraph_property`], for an element whose attributes are set one by
    /// one along the chain, such as `w:ind` or `w:spacing`: the nearest element `name` that
    /// has one of `attributes`.
    pub(crate) fn paragraph_attribute(
        &self,
        id: Option<&str>,
        name: &str,
        attributes: &[&str],
    ) -> Option<(&Node, PropertySource<'_>)> {
        self.style_property_with(id, name, attributes).or_else(|| {
            let element = self.default_ppr.as_ref()?.child(name)?;
            has_any(element, attributes).then_some((element, PropertySource::DocDefaults))
        })
    }

    /// The nearest element `name` along the chain of `id` that has one of `attributes`, or
    /// any such element when `attributes` is empty.
    fn style_property_with(
        &self,
        id: Option<&str>,
        name: &str,
        attributes: &[&str],
    ) -> Option<(&Node, PropertySource<'_>)> {
        self.chain(id?).find_map(|(_, info)| {
            let element = info.ppr.as_ref()?.child(name)?;
            if !has_any(element, attributes) {
                return None;
            }
            let source = PropertySource::Style {
                name: &info.stored_name,
            };
            Some((element, source))
        })
    }

    /// The meaning of a style, from its name or the name of a style it is based on.
    /// `Formwork Body` is the body style, whatever it is based on (LAY-17).
    pub(crate) fn role(&self, id: Option<&str>) -> Role {
        let Some(id) = id else { return Role::Body };
        self.chain(id)
            .find_map(|(_, info)| match info.name == BODY_STYLE.to_lowercase() {
                true => Some(Role::Body),
                false => self.role_of_name(&info.name),
            })
            .unwrap_or(Role::Body)
    }

    fn role_of_name(&self, name: &str) -> Option<Role> {
        if let Some((_, role)) = self.named.iter().find(|(n, _)| n == name) {
            return Some(*role);
        }
        if let Some(level) = name.strip_prefix("heading ") {
            return level
                .parse()
                .ok()
                .filter(|l| (1..=9).contains(l))
                .map(Role::Heading);
        }
        if name.starts_with("list bullet") {
            Some(Role::ListBullet)
        } else if name.starts_with("list number") {
            Some(Role::ListNumber)
        } else {
            None
        }
    }

    /// The numbering a paragraph style carries, e.g. `List Bullet`.
    pub(crate) fn numbering_of(&self, id: &str) -> Option<(&str, u32)> {
        self.chain(id)
            .find_map(|(_, info)| info.num.as_ref())
            .map(|(num_id, level)| (num_id.as_str(), *level))
    }

    /// Run properties a character style adds, nearest style last so it wins.
    pub(crate) fn run_properties(&self, id: &str) -> Vec<&Node> {
        let mut found: Vec<&Node> = self.chain(id).filter_map(|(_, i)| i.rpr.as_ref()).collect();
        found.reverse();
        found
    }

    /// Whether a paragraph style starts a new page (`w:pageBreakBefore`), itself or
    /// through a style it is based on (TPL-18).
    pub(crate) fn starts_page(&self, id: &str) -> bool {
        self.style_property(Some(id), "w:pageBreakBefore")
            .is_some_and(|(element, _)| on_off(element.attr("w:val")))
    }

    /// Where the first line of a paragraph style starts, in twips from the margin, from
    /// the nearest `w:ind` along its `w:basedOn` chain; 0 without one.
    pub(crate) fn first_line_start(&self, id: &str) -> u32 {
        self.chain(id)
            .find_map(|(_, info)| info.first_line)
            .map_or(0, |start| u32::try_from(start).unwrap_or(0))
    }

    /// Whether a paragraph style places the text after a leading tab itself: with a
    /// hanging indent (in the nearest `w:ind` along its `w:basedOn` chain) or a left tab
    /// stop of its own (in any style of the chain).
    pub(crate) fn places_tabbed_text(&self, id: &str) -> bool {
        self.chain(id)
            .find_map(|(_, info)| info.hanging)
            .unwrap_or(false)
            || self.chain(id).any(|(_, info)| info.left_tab)
    }

    /// The lowercase name of a style.
    pub(crate) fn name(&self, id: &str) -> Option<&str> {
        self.by_id.get(id).map(|i| i.name.as_str())
    }

    /// The name of a style as the template stores it (`w:name`), else its id: the form
    /// the profile's `styles:` map takes.
    pub(crate) fn stored_name(&self, id: &str) -> Option<&str> {
        self.by_id.get(id).map(|i| i.stored_name.as_str())
    }
}

/// The font family of body text in the paragraph style `body` (MER-03): the `w:rFonts`
/// of the nearest style along its `basedOn` chain that names a font, then the document
/// defaults, then the theme minor font. A theme slot (`w:asciiTheme`) wins over a name
/// (`w:ascii`), as in Word. `None` when nothing names one.
pub(crate) fn body_font_family(
    package: &Package,
    profile: &Profile,
    body: Option<&str>,
) -> Result<Option<String>, Error> {
    let styles = Styles::read(package, profile)?;
    let along_chain = body
        .into_iter()
        .flat_map(|id| styles.chain(id))
        .filter_map(|(_, info)| info.rpr.as_ref());
    let fonts = along_chain
        .chain(styles.default_rpr.as_ref())
        .filter_map(|rpr| rpr.child("w:rFonts"));
    for fonts in fonts {
        if let Some(slot) = fonts.attr("w:asciiTheme") {
            return theme_font(package, slot);
        }
        if let Some(name) = fonts.attr("w:ascii").filter(|name| !name.is_empty()) {
            return Ok(Some(name.to_owned()));
        }
    }
    theme_font(package, "minorHAnsi")
}

/// The Latin typeface of a theme font slot: `majorHAnsi` and the other `major…` slots name
/// the heading font, any other the body font.
fn theme_font(package: &Package, slot: &str) -> Result<Option<String>, Error> {
    let Some(theme) = related_part(package, REL_THEME)? else {
        return Ok(None);
    };
    let scheme = if slot.starts_with("major") {
        "a:majorFont"
    } else {
        "a:minorFont"
    };
    Ok(theme
        .descendants(scheme, &[])
        .first()
        .and_then(|font| font.child("a:latin"))
        .and_then(|latin| latin.attr("typeface"))
        .filter(|typeface| !typeface.is_empty())
        .map(str::to_owned))
}

/// Whether `element` has one of `attributes`; any element does when there are none.
fn has_any(element: &Node, attributes: &[&str]) -> bool {
    attributes.is_empty() || attributes.iter().any(|key| element.attr(key).is_some())
}

/// Where the first line of a `w:ind` starts: the left indent (`w:start` stands for it),
/// less a hanging indent or plus a first-line one.
fn first_line_start(ind: &Node) -> i64 {
    let number = |name: &str| ind.attr(name).and_then(|v| v.parse::<i64>().ok());
    let left = number("w:left").or_else(|| number("w:start")).unwrap_or(0);
    left.saturating_sub(number("w:hanging").unwrap_or(0))
        .saturating_add(number("w:firstLine").unwrap_or(0))
}

#[derive(Debug)]
struct Level {
    format: String,
    start: u32,
}

#[derive(Debug, Default)]
struct Num {
    abstract_id: String,
    start_overrides: HashMap<u32, u32>,
}

/// The numbering part: what kind of list a `numId` and level make (LST-03).
#[derive(Debug, Default)]
pub(super) struct Numbering {
    nums: HashMap<String, Num>,
    abstracts: HashMap<String, HashMap<u32, Level>>,
}

impl Numbering {
    /// Reads the numbering part of the main document; a missing part gives none.
    pub(super) fn read(package: &Package) -> Result<Self, Error> {
        let mut numbering = Self::default();
        let Some(root) = related_part(package, REL_NUMBERING)? else {
            return Ok(numbering);
        };
        for node in root.elements() {
            match node.name.as_str() {
                "w:abstractNum" => {
                    let levels = node
                        .elements()
                        .filter(|n| n.name == "w:lvl")
                        .map(|lvl| {
                            let level = Level {
                                format: lvl.child_val("w:numFmt").unwrap_or("decimal").to_owned(),
                                start: lvl
                                    .child_val("w:start")
                                    .and_then(|v| v.parse().ok())
                                    .unwrap_or(1),
                            };
                            (
                                lvl.attr("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0),
                                level,
                            )
                        })
                        .collect();
                    if let Some(id) = node.attr("w:abstractNumId") {
                        numbering.abstracts.insert(id.to_owned(), levels);
                    }
                }
                "w:num" => {
                    let (Some(id), Some(abstract_id)) =
                        (node.attr("w:numId"), node.child_val("w:abstractNumId"))
                    else {
                        continue;
                    };
                    let start_overrides = node
                        .elements()
                        .filter(|n| n.name == "w:lvlOverride")
                        .filter_map(|o| {
                            let level = o.attr("w:ilvl")?.parse().ok()?;
                            Some((level, o.child_val("w:startOverride")?.parse().ok()?))
                        })
                        .collect();
                    let num = Num {
                        abstract_id: abstract_id.to_owned(),
                        start_overrides,
                    };
                    numbering.nums.insert(id.to_owned(), num);
                }
                _ => {}
            }
        }
        Ok(numbering)
    }

    /// Kind and start of the list at this level. `None` when the numbering part does not know it.
    pub(super) fn kind(&self, num_id: &str, level: u32) -> Option<ListKind> {
        let num = self.nums.get(num_id)?;
        let defined = self.abstracts.get(&num.abstract_id)?.get(&level)?;
        if defined.format == "bullet" {
            return Some(ListKind::Bullet);
        }
        let start = num
            .start_overrides
            .get(&level)
            .copied()
            .unwrap_or(defined.start);
        Some(ListKind::Ordered { start })
    }
}

/// The parsed root of the first part the main document relates to with this type.
pub(super) fn related_part(package: &Package, rel_type: &str) -> Result<Option<Node>, Error> {
    let main = package.main_document()?;
    let Some(rel) = package
        .relationships_of_type(&main, rel_type)?
        .into_iter()
        .next()
    else {
        return Ok(None);
    };
    // A relationship to a part the package lacks is the same as no part.
    let Some(xml) = package.part_str(&rel.target) else {
        return Ok(None);
    };
    Ok(xml::parse(xml)?.into_iter().next())
}
