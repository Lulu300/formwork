//! The style of the body paragraphs, `Formwork Body` (4.7, SPEC §7, LAY-17): the
//! `layout.body` rules go on it, never on the template's own styles, which the cover, the
//! tables and the other roles inherit. A conversion adds it to its output and a bake to the
//! template; the layout report says what the body paragraphs get without the rules.

use std::collections::BTreeMap;

use formwork_core::layout::{
    BODY_STYLE, BodyRules, RuleReport, RuleSource, TemplateState, Toggle, ValueReport,
    report_length,
};
use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile, Warning};

use super::headings::new_style_id;
use super::layout::set_paragraph_properties;
use super::learn::Property;
use super::props::related_part;
use crate::package::{Package, REL_STYLES};
use crate::read::{PropertySource, Styles};
use crate::write::xml::esc;
use crate::write::{StyleKey, body_style_or_base, style_id};

/// Attributes of `w:ind` that place the first line.
const FIRST_LINE: &[&str] = &["w:firstLine", "w:hanging"];
/// Attributes of `w:ind` that the first-line rule keeps on `Formwork Body`.
const KEPT_INDENT: &[&str] = &["w:left", "w:start", "w:right", "w:end"];
/// Attributes of `w:spacing` that the line spacing rule keeps on `Formwork Body`.
const KEPT_SPACING: &[&str] = &[
    "w:before",
    "w:beforeLines",
    "w:beforeAutospacing",
    "w:after",
    "w:afterLines",
    "w:afterAutospacing",
];
/// `w:line` of single spacing.
const SINGLE: u32 = 240;

/// Writes the body `rules` into `Formwork Body`, added when `package` lacks it: based on the
/// profile's body style (added first when the template lacks it, TPL-15, with its warning
/// in `warnings`), and followed by itself. Each rule the style already gives, itself or
/// through `w:basedOn`, writes nothing (LAY-05). Nothing happens without a rule. Returns
/// whether the styles changed.
pub(crate) fn apply(
    package: &mut Package,
    profile: &Profile,
    rules: &BodyRules,
    warnings: &mut Vec<Warning>,
) -> Result<bool, Error> {
    if rules.is_unset() {
        return Ok(false);
    }
    let (id, added) = match package.find_style_id(BODY_STYLE)? {
        Some(id) => (id, false),
        None => {
            let base = style_id(package, profile, StyleKey::Role(StyleRole::Body), warnings)?;
            let id = match related_part(package, REL_STYLES)? {
                Some((_, xml)) => new_style_id(&xml, BODY_STYLE),
                None => return Ok(false),
            };
            package.add_style(&format!(
                r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="{id}"><w:name w:val="{BODY_STYLE}"/><w:basedOn w:val="{}"/><w:next w:val="{id}"/><w:qFormat/></w:style>"#,
                esc(&base)
            ))?;
            (id, true)
        }
    };
    let styles = Styles::read(package, profile)?;
    let properties = properties(&styles, &id, rules);
    if properties.is_empty() {
        return Ok(added);
    }
    set_paragraph_properties(package, &BTreeMap::from([(id, properties)]), None)?;
    Ok(true)
}

/// The paragraph properties `rules` set on the style `id`, each one it does not give yet.
fn properties(styles: &Styles, id: &str, rules: &BodyRules) -> Vec<Property> {
    let mut properties = Vec::new();
    if let Some(indent) = rules.first_line_indent {
        let current = first_line(styles, id);
        let indent = i64::from(indent);
        if current.map_or(0, |(value, _)| value) != indent {
            let hanging = current.is_some_and(|(value, _)| value < 0);
            let mut attributes = kept(styles, id, "w:ind", KEPT_INDENT);
            attributes.push_str(&format!(r#" w:firstLine="{indent}""#));
            if hanging {
                attributes.push_str(r#" w:hanging="0""#);
            }
            properties.push(("w:ind".to_owned(), format!("<w:ind{attributes}/>")));
        }
    }
    let alignment = alignment(styles, id).map(|(value, _)| value);
    let wanted = match rules.justify {
        Toggle::On if !matches!(alignment, Some("both" | "distribute")) => Some("both"),
        Toggle::Off if !matches!(alignment, None | Some("left" | "start")) => Some("left"),
        _ => None,
    };
    if let Some(value) = wanted {
        properties.push(("w:jc".to_owned(), format!(r#"<w:jc w:val="{value}"/>"#)));
    }
    if let Some(line) = rules.line_spacing
        && line_spacing(styles, id).map_or(Spacing::Auto(SINGLE), |(spacing, _)| spacing)
            != Spacing::Auto(line)
    {
        let attributes = kept(styles, id, "w:spacing", KEPT_SPACING);
        properties.push((
            "w:spacing".to_owned(),
            format!(r#"<w:spacing{attributes} w:line="{line}" w:lineRule="auto"/>"#),
        ));
    }
    properties
}

/// The `keep` attributes of the element `name` the style `id` has itself, as XML.
fn kept(styles: &Styles, id: &str, name: &str, keep: &[&str]) -> String {
    let own = styles.own_paragraph_property(id, name);
    keep.iter()
        .filter_map(|key| {
            let value = own?.attr(key)?;
            Some(format!(r#" {key}="{}""#, esc(value)))
        })
        .collect()
}

/// A line spacing as `w:spacing` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spacing {
    /// A multiple of single spacing, in 240ths of a line (`w:lineRule="auto"`).
    Auto(u32),
    /// A fixed height in twips (`exact`).
    Exact(u32),
    /// A least height in twips (`atLeast`).
    AtLeast(u32),
}

/// Where the first line of a paragraph in the style `id` starts, from its left indent, in
/// twips: negative for a hanging indent. From the nearest `w:ind` that places it, along the
/// `w:basedOn` chain, else the document defaults; `None` when none does. A hanging indent of
/// 0 leaves the first-line one, as the rule writes it.
fn first_line<'a>(styles: &'a Styles, id: &str) -> Option<(i64, PropertySource<'a>)> {
    let (ind, source) = styles.paragraph_attribute(Some(id), "w:ind", FIRST_LINE)?;
    let number = |key: &str| ind.attr(key).and_then(|value| value.parse::<i64>().ok());
    let value = match number("w:hanging") {
        Some(hanging) if hanging != 0 => -hanging,
        _ => number("w:firstLine").unwrap_or(0),
    };
    Some((value, source))
}

/// The alignment (`w:jc`) of a paragraph in the style `id`, and where it comes from.
fn alignment<'a>(styles: &'a Styles, id: &str) -> Option<(&'a str, PropertySource<'a>)> {
    let (jc, source) = styles.paragraph_property(Some(id), "w:jc")?;
    Some((jc.attr("w:val")?, source))
}

/// The line spacing of a paragraph in the style `id`, and where it comes from.
fn line_spacing<'a>(styles: &'a Styles, id: &str) -> Option<(Spacing, PropertySource<'a>)> {
    let (spacing, source) = styles.paragraph_attribute(Some(id), "w:spacing", &["w:line"])?;
    let line = spacing.attr("w:line")?.parse().ok()?;
    let spacing = match spacing.attr("w:lineRule") {
        Some("exact") => Spacing::Exact(line),
        Some("atLeast") => Spacing::AtLeast(line),
        _ => Spacing::Auto(line),
    };
    Some((spacing, source))
}

/// What the body paragraphs of `package` get without the body rules (SPEC §10, Layout
/// report): the first-line indent, the line spacing and whether they are justified, from
/// `Formwork Body` when the template has it, else the body style's chain, else the
/// document defaults.
pub(crate) fn report(
    package: &Package,
    profile: &Profile,
) -> Result<(ValueReport<String>, ValueReport<String>, RuleReport), Error> {
    let styles = Styles::read(package, profile)?;
    let Some(id) = package
        .find_style_id(BODY_STYLE)?
        .map_or_else(|| body_style_or_base(package, profile), |id| Ok(Some(id)))?
    else {
        return Ok(Default::default());
    };
    let indent =
        first_line(&styles, &id).map_or_else(ValueReport::default, |(value, source)| ValueReport {
            value: Some(report_length(value)),
            sources: vec![rule_source(source)],
        });
    let spacing =
        line_spacing(&styles, &id).map_or_else(ValueReport::default, |(spacing, source)| {
            let value = match spacing {
                Spacing::Auto(line) => decimal(line, SINGLE),
                Spacing::Exact(twips) => format!("exact {}pt", decimal(twips, 20)),
                Spacing::AtLeast(twips) => format!("at least {}pt", decimal(twips, 20)),
            };
            ValueReport {
                value: Some(value),
                sources: vec![rule_source(source)],
            }
        });
    let justify =
        alignment(&styles, &id).map_or_else(RuleReport::default, |(value, source)| RuleReport {
            state: match value {
                "both" | "distribute" => TemplateState::On,
                _ => TemplateState::Off,
            },
            sources: vec![rule_source(source)],
        });
    Ok((indent, spacing, justify))
}

/// `value / unit` with at most two decimals, without trailing zeros (`1.15`, `12`).
fn decimal(value: u32, unit: u32) -> String {
    let hundredths = (f64::from(value) * 100.0 / f64::from(unit)).round();
    format!("{}", hundredths / 100.0)
}

/// A report source for where a style property comes from.
pub(super) fn rule_source(source: PropertySource) -> RuleSource {
    match source {
        PropertySource::Style { name } => RuleSource::Style {
            name: name.to_owned(),
        },
        PropertySource::DocDefaults => RuleSource::DocDefaults,
    }
}
