//! Document properties and the fields that show them (TPL-12), and the proofing language (TPL-14).
//! The standard properties live in three stores: the core properties, the extended ones
//! and Word's cover page properties, a custom XML part; any other name is a custom
//! property.

use std::time::SystemTime;

use chrono::{DateTime, SecondsFormat, Utc};
use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::front_matter::read_date;
use formwork_core::profile::StyleRole;
use formwork_core::{Error, FrontMatter, Profile, Warning, message};

use super::bake::{Align, align_languages};
use super::binding::{CORE_STORE_ID, EXTENDED_STORE_ID, store_part};
use super::xml::{Edit, Element, field_kind, fields, parse, run_with_text, splice};
use crate::package::{Package, REL_BASE, REL_STYLES};
use crate::write::xml::esc;

const REL_CORE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
/// Namespaces of the core property elements Formwork writes.
const CORE_NAMESPACES: [(&str, &str); 4] = [
    (
        "cp",
        "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
    ),
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("dcterms", "http://purl.org/dc/terms/"),
    ("xsi", "http://www.w3.org/2001/XMLSchema-instance"),
];
/// Format id that Word gives every custom property.
const CUSTOM_FMTID: &str = "{D5CDD505-2E9C-101B-9397-08002B2CF9AE}";

/// Core properties by the names Word shows, with the field type that displays each.
const CORE: [(&str, &str, Option<&str>); 9] = [
    ("title", "dc:title", Some("TITLE")),
    ("subject", "dc:subject", Some("SUBJECT")),
    ("author", "dc:creator", Some("AUTHOR")),
    ("creator", "dc:creator", Some("AUTHOR")),
    ("keywords", "cp:keywords", Some("KEYWORDS")),
    ("comments", "dc:description", Some("COMMENTS")),
    ("description", "dc:description", Some("COMMENTS")),
    ("category", "cp:category", None),
    ("status", "cp:contentStatus", None),
];

fn core_entry(name: &str) -> Option<&'static (&'static str, &'static str, Option<&'static str>)> {
    CORE.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(name))
}

/// The extended properties Formwork reads, writes and binds, by element name.
const EXTENDED: [&str; 2] = ["Company", "Manager"];
/// Namespace of the extended properties.
const EXTENDED_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";
/// Store id Word gives its cover page properties, a custom XML part.
pub(crate) const COVER_STORE_ID: &str = "{55AF091B-3C7A-41E3-B477-F2FDAA23CFDA}";
/// Namespace of the cover page properties.
const COVER_NAMESPACE: &str = "http://schemas.microsoft.com/office/2006/coverPageProps";
/// The cover page properties, by element name, in the order Word writes them.
const COVER: [&str; 6] = [
    "PublishDate",
    "Abstract",
    "CompanyAddress",
    "CompanyPhone",
    "CompanyFax",
    "CompanyEmail",
];

/// A standard document property: one that Word stores in a part of its own, which a
/// content control can be bound to (Insert > Quick Parts > Document Property).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standard {
    /// A core property, by its element (`dc:title`).
    Core(&'static str),
    /// An extended property, by its element name (`Company`).
    Extended(&'static str),
    /// A cover page property, by its element name (`Abstract`).
    CoverPage(&'static str),
}

impl Standard {
    /// The standard property `name` stands for, case aside (`title`, `Company`,
    /// `PublishDate`); `None` for a custom property.
    pub(crate) fn of(name: &str) -> Option<Self> {
        if let Some((_, element, _)) = core_entry(name) {
            return Some(Self::Core(element));
        }
        let find = |names: &[&'static str]| {
            (names.iter().copied()).find(|element| element.eq_ignore_ascii_case(name))
        };
        find(&EXTENDED)
            .map(Self::Extended)
            .or_else(|| find(&COVER).map(Self::CoverPage))
    }

    /// The data binding Word writes for a content control that shows this property: its
    /// store id, prefix mappings and XPath. The mappings declare every prefix the path
    /// uses (TPL-30).
    pub(crate) fn binding(self) -> (&'static str, String, String) {
        let declare = |uri: &str| format!("xmlns:ns0='{uri}' ");
        match self {
            Self::Core(element) => {
                let (prefix, local) = element.split_once(':').unwrap_or(("cp", element));
                let prefix = if prefix == "dc" { "ns0" } else { "ns1" };
                let mappings = format!(
                    "{}xmlns:ns1='{}' ",
                    declare(CORE_NAMESPACES[1].1),
                    CORE_NAMESPACES[0].1
                );
                let xpath = format!("/ns1:coreProperties[1]/{prefix}:{local}[1]");
                (CORE_STORE_ID, mappings, xpath)
            }
            Self::Extended(element) => (
                EXTENDED_STORE_ID,
                declare(EXTENDED_NAMESPACE),
                format!("/ns0:Properties[1]/ns0:{element}[1]"),
            ),
            Self::CoverPage(element) => (
                COVER_STORE_ID,
                declare(COVER_NAMESPACE),
                format!("/ns0:CoverPageProperties[1]/ns0:{element}[1]"),
            ),
        }
    }
}

/// The property a field displays: the argument of `DOCPROPERTY`, or the core property of
/// `TITLE`, `AUTHOR`… `None` for other fields.
pub(crate) fn displayed_property(instr: &str) -> Option<String> {
    let (kind, argument) = field_kind(instr);
    if kind == "DOCPROPERTY" {
        return Some(argument).filter(|a| !a.is_empty());
    }
    CORE.iter()
        .find(|(_, _, field)| *field == Some(kind.as_str()))
        .map(|(name, _, _)| capitalize(name))
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Sets a standard property (`Title`, `Company`, `Abstract`…, [`Standard`]) or a custom
/// text property, creating its part if needed.
pub(crate) fn set_property(package: &mut Package, name: &str, value: &str) -> Result<(), Error> {
    match Standard::of(name) {
        Some(Standard::Core(element)) => set_core(package, &[(element, Some(value.to_owned()))]),
        Some(Standard::Extended(element)) => {
            let part = extended_part(package)?;
            set_root_child(package, &part, element, value)
        }
        Some(Standard::CoverPage(element)) => {
            let part = cover_part(package)?;
            set_root_child(package, &part, element, value)
        }
        None => set_custom(package, name, value),
    }
}

/// Relationship type of the extended properties part.
fn rel_extended() -> String {
    format!("{REL_BASE}/extended-properties")
}

/// The extended properties part, created empty when missing.
fn extended_part(package: &mut Package) -> Result<String, Error> {
    if let Some(rel) = package.relationships_of_type("", &rel_extended())?.first() {
        return Ok(rel.target.clone());
    }
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="{EXTENDED_NAMESPACE}" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"></Properties>"#
    );
    let part = "docProps/app.xml";
    package.add_part(
        part,
        "application/vnd.openxmlformats-officedocument.extended-properties+xml",
        "",
        &rel_extended(),
        xml.into_bytes(),
    )?;
    Ok(part.to_owned())
}

/// The cover page properties part, created as Word writes it, every property empty, when
/// missing.
fn cover_part(package: &mut Package) -> Result<String, Error> {
    if let Some(part) = store_part(package, COVER_STORE_ID)? {
        return Ok(part);
    }
    let elements: String = COVER.iter().map(|name| format!("<{name}/>")).collect();
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><CoverPageProperties xmlns="{COVER_NAMESPACE}">{elements}</CoverPageProperties>"#
    );
    package.add_data_store(xml, COVER_STORE_ID, COVER_NAMESPACE)
}

/// Sets the text of the child `local` of the root element of `part`, adding the child
/// last, in the root's namespace, when missing.
fn set_root_child(
    package: &mut Package,
    part: &str,
    local: &str,
    value: &str,
) -> Result<(), Error> {
    let xml = text_part(package, part)?;
    let root = parse(&xml)?;
    let properties = root
        .children
        .first()
        .ok_or_else(|| Error::Docx(format!("{part} has no root element")))?;
    let text = esc(value);
    let edit = match root_child(properties, local) {
        Some(child) => set_content(child, &xml, &text),
        None => {
            let name = match properties.name.split_once(':') {
                Some((prefix, _)) => format!("{prefix}:{local}"),
                None => local.to_owned(),
            };
            let child = format!("<{name}>{text}</{name}>");
            if properties.inner.start == properties.span.end {
                set_content(properties, &xml, &child)
            } else {
                (properties.inner.end..properties.inner.end, child)
            }
        }
    };
    package.set_part(part, splice(&xml, vec![edit]).into_bytes());
    Ok(())
}

/// The child of `properties` whose local name is `local`.
fn root_child<'e>(properties: &'e Element, local: &str) -> Option<&'e Element> {
    (properties.children.iter()).find(|child| child.name.rsplit(':').next() == Some(local))
}

/// Edits that show `value` in every field of `xml` that displays property `name`.
pub(crate) fn refresh_fields(xml: &str, name: &str, value: &str) -> Result<Vec<Edit>, Error> {
    let root = parse(xml)?;
    let shows = |instr: &str| {
        displayed_property(instr).is_some_and(|p| {
            p.eq_ignore_ascii_case(name)
                || core_entry(&p)
                    .zip(core_entry(name))
                    .is_some_and(|(a, b)| a.1 == b.1)
        })
    };
    let mut edits = Vec::new();
    for field in fields(&root, xml) {
        if !shows(&field.instr) {
            continue;
        }
        match (field.separate, field.result.split_first()) {
            (Some(_), Some((first, rest))) => {
                let rpr = first.child("w:rPr").map_or("", |p| p.raw(xml));
                edits.push((first.span.clone(), run_with_text(rpr, value)));
                edits.extend(rest.iter().map(|run| (run.span.clone(), String::new())));
            }
            (Some(separate), None) => {
                let at = separate.span.end;
                edits.push((at..at, run_with_text("", value)));
            }
            (None, _) => {
                let at = field.end.span.start;
                let result = format!(
                    r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>{}"#,
                    run_with_text("", value)
                );
                edits.push((at..at, result));
            }
        }
    }
    for simple in root.descendants() {
        let instr = simple.attr(xml, "w:instr");
        if simple.name != "w:fldSimple" || !instr.as_deref().is_some_and(shows) {
            continue;
        }
        let rpr = simple
            .find("w:rPr")
            .map_or(String::new(), |p| p.raw(xml).to_owned());
        edits.push(set_content(simple, xml, &run_with_text(&rpr, value)));
    }
    Ok(edits)
}

/// Resets the core properties that carry the template author's identity, revision and
/// dates from the front matter and `now` (TPL-12). `date_lang` reads `date` (FMT-07).
pub(crate) fn reset_core(
    package: &mut Package,
    fm: &FrontMatter,
    authors: &str,
    date_lang: Option<&str>,
    now: SystemTime,
) -> Result<(), Error> {
    let now = w3c_date(now);
    let created = created(fm.date.as_deref(), date_lang, &now);
    let authors = Some(authors.to_owned()).filter(|a| !a.is_empty());
    set_core(
        package,
        &[
            ("dc:title", fm.title.clone()),
            ("dc:subject", fm.subtitle.clone()),
            ("dc:creator", authors.clone()),
            ("cp:lastModifiedBy", authors),
            ("cp:revision", Some("1".into())),
            ("dcterms:created", Some(created)),
            ("dcterms:modified", Some(now)),
            ("cp:lastPrinted", None),
        ],
    )
}

/// The creation time: the day `date` means, read like any front matter date (FMT-07),
/// else `now`.
fn created(date: Option<&str>, date_lang: Option<&str>, now: &str) -> String {
    match date.and_then(|date| read_date(date, "yyyy-MM-dd", date_lang)) {
        Some(day) => format!("{day}T00:00:00Z"),
        None => now.to_owned(),
    }
}

fn w3c_date(now: SystemTime) -> String {
    DateTime::<Utc>::from(now).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Sets (or removes, for `None`) core property elements, creating the part if needed.
fn set_core(package: &mut Package, values: &[(&str, Option<String>)]) -> Result<(), Error> {
    let name = match package.relationships_of_type("", REL_CORE)?.first() {
        Some(rel) => rel.target.clone(),
        None => {
            let declarations: String = CORE_NAMESPACES
                .iter()
                .map(|(prefix, uri)| format!(r#" xmlns:{prefix}="{uri}""#))
                .collect();
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties{declarations}></cp:coreProperties>"#
            );
            let name = "docProps/core.xml";
            package.add_part(
                name,
                "application/vnd.openxmlformats-package.core-properties+xml",
                "",
                REL_CORE,
                xml.into_bytes(),
            )?;
            name.to_owned()
        }
    };
    let xml = text_part(package, &name)?;
    let root = parse(&xml)?;
    let properties = root
        .children
        .first()
        .ok_or_else(|| Error::Docx(format!("{name} has no root element")))?;
    let mut edits = Vec::new();
    let mut appended = String::new();
    for (element, value) in values {
        let new = value.as_ref().map(|v| {
            let kind = if element.starts_with("dcterms:") {
                r#" xsi:type="dcterms:W3CDTF""#
            } else {
                ""
            };
            format!("<{element}{kind}>{}</{element}>", esc(v.as_str()))
        });
        match (properties.child(element), new) {
            (Some(old), new) => edits.push((old.span.clone(), new.unwrap_or_default())),
            (None, Some(new)) => appended.push_str(&new),
            (None, None) => {}
        }
    }
    edits.push((properties.inner.end..properties.inner.end, appended));
    let start_tag = &xml[properties.span.start..properties.inner.start];
    let missing: String = CORE_NAMESPACES
        .iter()
        .filter(|(prefix, _)| !start_tag.contains(&format!("xmlns:{prefix}=")))
        .map(|(prefix, uri)| format!(r#" xmlns:{prefix}="{uri}""#))
        .collect();
    let tag_end = properties.inner.start - 1;
    edits.push((tag_end..tag_end, missing));
    package.set_part(&name, splice(&xml, edits).into_bytes());
    Ok(())
}

/// The value of a standard property (`Title`, `Company`, `Abstract`…) or a custom
/// property, as the package holds it; `None` when it is not set.
pub(crate) fn property(package: &Package, name: &str) -> Result<Option<String>, Error> {
    let standard = Standard::of(name);
    let first_target = |rel_type: &str| -> Result<Option<String>, Error> {
        let rels = package.relationships_of_type("", rel_type)?;
        Ok(rels.into_iter().next().map(|rel| rel.target))
    };
    let part = match standard {
        Some(Standard::Core(_)) => first_target(REL_CORE)?,
        Some(Standard::Extended(_)) => first_target(&rel_extended())?,
        Some(Standard::CoverPage(_)) => store_part(package, COVER_STORE_ID)?,
        None => first_target(&rel_custom())?,
    };
    let Some(part) = part else {
        return Ok(None);
    };
    let xml = text_part(package, &part)?;
    let root = parse(&xml)?;
    let Some(properties) = root.children.first() else {
        return Ok(None);
    };
    let value = match standard {
        Some(Standard::Core(element)) => properties.child(element),
        Some(Standard::Extended(element) | Standard::CoverPage(element)) => {
            root_child(properties, element)
        }
        None => properties
            .children_named("property")
            .find(|p| p.attr(&xml, "name").as_deref() == Some(name))
            .and_then(|p| p.children.first()),
    };
    Ok(value.map(|v| v.text(&xml)))
}

/// Relationship type of the custom properties part.
fn rel_custom() -> String {
    format!("{REL_BASE}/custom-properties")
}

/// Sets a custom text property, creating the property or the part if needed.
fn set_custom(package: &mut Package, name: &str, value: &str) -> Result<(), Error> {
    let rel_custom = rel_custom();
    let part = match package.relationships_of_type("", &rel_custom)?.first() {
        Some(rel) => rel.target.clone(),
        None => {
            let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"></Properties>"#;
            let part = "docProps/custom.xml";
            package.add_part(
                part,
                "application/vnd.openxmlformats-officedocument.custom-properties+xml",
                "",
                &rel_custom,
                xml.as_bytes().to_vec(),
            )?;
            part.to_owned()
        }
    };
    let xml = text_part(package, &part)?;
    let root = parse(&xml)?;
    let properties = root
        .children
        .first()
        .ok_or_else(|| Error::Docx(format!("{part} has no root element")))?;
    let text = format!("<vt:lpwstr>{}</vt:lpwstr>", esc(value));
    let existing = properties
        .children_named("property")
        .find(|p| p.attr(&xml, "name").as_deref() == Some(name));
    let edit = match existing {
        Some(property) => (property.inner.clone(), text),
        None => {
            let pid = properties
                .children_named("property")
                .filter_map(|p| p.attr(&xml, "pid")?.parse::<u32>().ok())
                .max()
                .unwrap_or(1)
                + 1;
            let at = properties.inner.end;
            let property = format!(
                r#"<property fmtid="{CUSTOM_FMTID}" pid="{pid}" name="{}">{text}</property>"#,
                esc(name)
            );
            (at..at, property)
        }
    };
    package.set_part(&part, splice(&xml, vec![edit]).into_bytes());
    Ok(())
}

/// Sets the proofing language (TPL-14): `asked` (the document `lang`, else the language
/// asked for the conversion), else the `variant` language when the template proofs in
/// another one.
///
/// The template's proofing language is the `w:lang` of `Normal`, else of the document
/// defaults. The new language goes in the defaults, and replaces the template's one in
/// every style that sets it, `Normal` first: a style's language wins over the defaults.
/// A style in another language sets it on purpose and keeps it, unless the profile sets
/// `align_proofing`: then it takes the document's language too. The code styles and the
/// styles that are not proofed always keep theirs. A bare language subtag is written as a
/// full tag ([`full_tag`]); a language with no known region leaves the template's
/// language as it is, with a warning.
pub(crate) fn set_language(
    package: &mut Package,
    profile: &Profile,
    asked: Option<&str>,
    variant: &str,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    replace_proofing_language(package, profile, asked, variant, warnings)?;
    if profile.align_proofing {
        align_languages(package, profile, asked.unwrap_or(variant), Align::All)?;
    }
    Ok(())
}

/// The TPL-14 warning naming the styles of `template` that a conversion of `profile`, the
/// variant `lang`, leaves in another proofing language, and the option that aligns them;
/// `None` when they all agree or the profile aligns them already.
pub(crate) fn proofing_warning(
    template: &[u8],
    profile: &Profile,
    lang: &str,
) -> Result<Option<Warning>, Error> {
    if profile.align_proofing {
        return Ok(None);
    }
    let mut package = Package::open(template)?;
    replace_proofing_language(&mut package, profile, None, lang, &mut Vec::new())?;
    let (styles, _) = align_languages(&mut package, profile, lang, Align::Named(&[]))?;
    let Some(to) = styles.first().map(|style| style.to.clone()) else {
        return Ok(None);
    };
    let mut names: Vec<&str> = styles.iter().map(|style| style.style.as_str()).collect();
    if names.len() > LISTED_STYLES {
        names.truncate(LISTED_STYLES);
        names.push("…");
    }
    Ok(Some(Warning::new(message::tpl_14_other_languages(
        names.join(", "),
        to,
    ))))
}

/// How many styles a warning names before it cuts the list short.
const LISTED_STYLES: usize = 5;

/// The TPL-14 replacement of [`set_language`], without `align_proofing`.
fn replace_proofing_language(
    package: &mut Package,
    profile: &Profile,
    asked: Option<&str>,
    variant: &str,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    let Some((part, xml)) = related_part(package, REL_STYLES)? else {
        return Ok(());
    };
    let root = parse(&xml)?;
    let Some(styles) = root.child("w:styles") else {
        return Ok(());
    };
    let template = proofing_tags(styles, &xml);
    let proofing = template.first().cloned();
    let wanted = match asked {
        Some(lang) => lang.to_owned(),
        None => {
            let primary = primary_subtag(variant);
            let proofs_in_it = proofing
                .as_ref()
                .is_some_and(|tag| primary_subtag(tag) == primary);
            if primary == UNDETERMINED || proofs_in_it {
                return Ok(());
            }
            primary
        }
    };
    let Some(lang) = full_tag(&wanted, &template) else {
        warnings.push(Warning::new(message::tpl_14_no_region(wanted)));
        return Ok(());
    };
    let mut edits = vec![default_lang_edit(styles, &xml, &lang)];
    if let Some(proofing) = proofing.filter(|old| *old != lang) {
        let code = [StyleRole::CodeBlock, StyleRole::CodeChar]
            .into_iter()
            .map(|role| package.find_style_id(profile.style(role)))
            .collect::<Result<Vec<_>, _>>()?;
        for style in styles.children_named("w:style") {
            let id = style.attr(&xml, "w:styleId");
            if id.is_some() && code.contains(&id) {
                continue;
            }
            let Some(old) = style.child("w:rPr").and_then(|r| r.child("w:lang")) else {
                continue;
            };
            if old.attr(&xml, "w:val").as_deref() == Some(proofing.as_str()) {
                edits.push((old.span.clone(), lang_element(&xml, Some(old), &lang)));
            }
        }
    }
    package.set_part(&part, splice(&xml, edits).into_bytes());
    Ok(())
}

/// The proofing languages of the styles part `styles`: the `w:lang` of `Normal`, then of
/// the document defaults, each when set. The first one is the template's proofing language.
pub(super) fn proofing_tags(styles: &Element, xml: &str) -> Vec<String> {
    let lang_of = |rpr: Option<&Element>| rpr?.child("w:lang")?.attr(xml, "w:val");
    let normal = styles.children_named("w:style").find(|style| {
        style.attr(xml, "w:type").as_deref() == Some("paragraph")
            && matches!(
                style.attr(xml, "w:default").as_deref(),
                Some("1" | "true" | "on")
            )
    });
    let normal_lang = lang_of(normal.and_then(|n| n.child("w:rPr")));
    let default_lang = lang_of(
        styles
            .child("w:docDefaults")
            .and_then(|d| d.child("w:rPrDefault"))
            .and_then(|d| d.child("w:rPr")),
    );
    [normal_lang, default_lang].into_iter().flatten().collect()
}

/// The usual region of common languages Word proofs: the EU languages, Norwegian
/// Bokmål, Japanese, Chinese and Arabic.
const REGIONS: [(&str, &str); 28] = [
    ("ar", "ar-SA"),
    ("bg", "bg-BG"),
    ("cs", "cs-CZ"),
    ("da", "da-DK"),
    ("de", "de-DE"),
    ("el", "el-GR"),
    ("en", "en-US"),
    ("es", "es-ES"),
    ("et", "et-EE"),
    ("fi", "fi-FI"),
    ("fr", "fr-FR"),
    ("ga", "ga-IE"),
    ("hr", "hr-HR"),
    ("hu", "hu-HU"),
    ("it", "it-IT"),
    ("ja", "ja-JP"),
    ("lt", "lt-LT"),
    ("lv", "lv-LV"),
    ("mt", "mt-MT"),
    ("nb", "nb-NO"),
    ("nl", "nl-NL"),
    ("pl", "pl-PL"),
    ("pt", "pt-PT"),
    ("ro", "ro-RO"),
    ("sk", "sk-SK"),
    ("sl", "sl-SI"),
    ("sv", "sv-SE"),
    ("zh", "zh-CN"),
];

/// `lang` as Word needs it: Word proofs no text in a bare language subtag such as `de`.
/// A tag with a region stays; a bare subtag takes the first of the `template` tags in
/// that language (`en` → `en-GB`), else its usual region. `None` for a bare subtag with
/// no known region.
pub(super) fn full_tag(lang: &str, template: &[String]) -> Option<String> {
    if lang.contains(['-', '_']) {
        return Some(lang.to_owned());
    }
    let primary = primary_subtag(lang);
    template
        .iter()
        .find(|tag| primary_subtag(tag) == primary)
        .cloned()
        .or_else(|| {
            REGIONS
                .iter()
                .find(|(language, _)| *language == primary)
                .map(|(_, tag)| (*tag).to_owned())
        })
}

/// A `w:lang` element for `lang`, keeping the East Asian and complex script languages of
/// the `old` one.
pub(super) fn lang_element(xml: &str, old: Option<&Element>, lang: &str) -> String {
    let keep: String = ["w:eastAsia", "w:bidi"]
        .iter()
        .filter_map(|key| {
            let value = old?.attr(xml, key)?;
            Some(format!(r#" {key}="{}""#, esc(value.as_str())))
        })
        .collect();
    format!(r#"<w:lang w:val="{}"{keep}/>"#, esc(lang))
}

/// The edit that sets `lang` in the default run properties of the `w:styles` element.
fn default_lang_edit(styles: &Element, xml: &str, lang: &str) -> Edit {
    let new_lang = |old: Option<&Element>| lang_element(xml, old, lang);
    let defaults = styles.child("w:docDefaults");
    let rpr_default = defaults.and_then(|d| d.child("w:rPrDefault"));
    let rpr = rpr_default.and_then(|d| d.child("w:rPr"));
    match (defaults, rpr_default, rpr) {
        (None, ..) => insert_first(
            styles,
            xml,
            &format!(
                "<w:docDefaults><w:rPrDefault><w:rPr>{}</w:rPr></w:rPrDefault></w:docDefaults>",
                new_lang(None)
            ),
        ),
        (Some(defaults), None, _) => insert_first(
            defaults,
            xml,
            &format!(
                "<w:rPrDefault><w:rPr>{}</w:rPr></w:rPrDefault>",
                new_lang(None)
            ),
        ),
        (_, Some(rpr_default), None) => insert_first(
            rpr_default,
            xml,
            &format!("<w:rPr>{}</w:rPr>", new_lang(None)),
        ),
        (_, _, Some(rpr)) => match rpr.child("w:lang") {
            Some(old) => (old.span.clone(), new_lang(Some(old))),
            None => {
                // Schema order: `w:lang` comes before these three, after everything else.
                let at = rpr
                    .children
                    .iter()
                    .find(|c| {
                        matches!(
                            c.name.as_str(),
                            "w:eastAsianLayout" | "w:specVanish" | "w:oMath"
                        )
                    })
                    .map_or(rpr.inner.end, |c| c.span.start);
                if rpr.inner.start == rpr.span.end {
                    (
                        rpr.span.clone(),
                        format!("<w:rPr>{}</w:rPr>", new_lang(None)),
                    )
                } else {
                    (at..at, new_lang(None))
                }
            }
        },
    }
}

/// An edit that inserts `content` as the first child of `parent`.
fn insert_first(parent: &Element, xml: &str, content: &str) -> Edit {
    if parent.inner.start == parent.span.end {
        set_content(parent, xml, content)
    } else {
        (parent.inner.start..parent.inner.start, content.to_owned())
    }
}

/// An edit that replaces the content of `parent`, expanding `<x/>` if needed.
pub(crate) fn set_content(parent: &Element, xml: &str, content: &str) -> Edit {
    if parent.inner.start == parent.span.end {
        let tag = xml[parent.span.start..parent.span.end - 2].trim_end();
        (
            parent.span.clone(),
            format!("{tag}>{content}</{}>", parent.name),
        )
    } else {
        (parent.inner.clone(), content.to_owned())
    }
}

/// The part related to the main document by `rel_type`: its name and text, if any.
pub(crate) fn related_part(
    package: &Package,
    rel_type: &str,
) -> Result<Option<(String, String)>, Error> {
    let Some(part) = package.main_related(rel_type)? else {
        return Ok(None);
    };
    let xml = text_part(package, &part)?;
    Ok(Some((part, xml)))
}

/// A part as owned text.
pub(crate) fn text_part(package: &Package, name: &str) -> Result<String, Error> {
    package
        .part_str(name)
        .map(str::to_owned)
        .ok_or_else(|| Error::Docx(format!("{name} is missing or not UTF-8")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpl_12_created_reads_dates_as_people_write_them() {
        let now = "2026-12-03T10:00:00Z";
        let day = |date, lang| created(Some(date), lang, now);
        assert_eq!(day("2026-01-15", None), "2026-01-15T00:00:00Z");
        assert_eq!(day("15 janvier 2026", Some("fr")), "2026-01-15T00:00:00Z");
        assert_eq!(day("15/01/2026", Some("fr")), "2026-01-15T00:00:00Z");
        assert_eq!(day("fin 2026", Some("fr")), now);
        assert_eq!(created(None, None, now), now);
    }
}
