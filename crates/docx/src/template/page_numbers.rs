//! Page numbers in the footer (`page_numbers:`, SPEC §7.2): what the pages of the body
//! section show, and the changes a variant asks for, made on the output at conversion
//! (LAY-06 to LAY-08). The template itself never changes.

mod edit;
mod line;

pub(crate) use self::edit::jc_value;

use std::collections::BTreeMap;
use std::ops::Range;

use formwork_core::layout::{
    PageNumberFormat, PageNumberPosition, TemplatePageFormat, TemplatePageNumber,
};
use formwork_core::{Error, Profile, Warning, message};

use self::edit::{add, new_paragraph, removal, rewrite, runs, runs_text};
use self::line::{find, summary};
use super::props::text_part;
use super::toc_break::sections;
use super::xml::{Edit, Element, parse, splice};
use crate::package::{Package, REL_BASE, Relationship};
use crate::read::{Styles, on_off};

/// What a template's body section shows: [`TemplatePageNumber`], from its footer, else
/// its header. `None` when its pages show no page number, or the template has no section
/// properties.
pub(crate) fn detect(
    package: &Package,
    main: &str,
    body: &Range<usize>,
    profile: &Profile,
) -> Result<Option<TemplatePageNumber>, Error> {
    let xml = text_part(package, main)?;
    let root = parse(&xml)?;
    let Some(sections) = Sections::read(package, main, &root, &xml, body)? else {
        return Ok(None);
    };
    let styles = Styles::read(package, profile)?;
    let found = find(package, &sections, &styles)?;
    Ok(summary(&found))
}

/// Applies the `page_numbers` settings of `profile` to the output in `package`, whose main
/// document `main` gets the generated body in `body`. `lang` is the variant language, for
/// the words of `page_of_total`. `body_break`: the generated body starts on a new page.
/// Nothing changes while the layout rules are turned off.
///
/// - A template without a page number gets one when `enabled` is true: one paragraph at
///   the end of the body section's footer, never on the cover (LAY-07).
/// - A page number alone in its paragraph is rewritten for another format or position,
///   and removed for `enabled: false`; a custom text it replaces warns (LAY-08).
/// - A page number that shares its line is never changed: a setting that differs from
///   it warns instead (LAY-06).
/// - A setting equal to what the template does changes nothing (LAY-05).
pub(crate) fn apply(
    package: &mut Package,
    main: &str,
    body: &Range<usize>,
    profile: &Profile,
    lang: &str,
    body_break: bool,
) -> Result<Vec<Warning>, Error> {
    let settings = &profile.page_numbers;
    if !profile.layout.enabled || settings.is_unset() {
        return Ok(Vec::new());
    }
    let xml = text_part(package, main)?;
    let root = parse(&xml)?;
    let Some(sections) = Sections::read(package, main, &root, &xml, body)? else {
        // Without sections there is no footer: "off" already holds.
        if settings.enabled == Some(false) {
            return Ok(Vec::new());
        }
        return Ok(vec![Warning::new(message::lay_07_no_section())]);
    };
    let styles = Styles::read(package, profile)?;
    let found = find(package, &sections, &styles)?;
    let Some(template) = summary(&found) else {
        if settings.enabled == Some(true) {
            let paragraph = new_paragraph(
                package.find_style_id("footer")?.as_deref(),
                settings.format.unwrap_or(PageNumberFormat::PageOfTotal),
                settings.position.unwrap_or(PageNumberPosition::Right),
                lang,
            );
            let cover = sections.cover_on_first_page(body_break);
            add(package, main, &sections, &paragraph, cover)?;
        }
        return Ok(Vec::new());
    };

    let format = settings
        .format
        .filter(|format| template.format.known() != Some(*format));
    let position = settings
        .position
        .filter(|position| *position != template.position);
    let remove = settings.enabled == Some(false);
    if !remove && format.is_none() && position.is_none() {
        return Ok(Vec::new());
    }
    if let Some(shared) = found.iter().find(|found| !found.line.alone) {
        let text = &shared.line.text;
        return Ok(vec![Warning::new(if shared.line.text_box {
            message::lay_06_text_box(text)
        } else {
            message::lay_06_shared_line(text)
        })]);
    }

    let mut warnings = Vec::new();
    let mut edits: BTreeMap<&str, Vec<Edit>> = BTreeMap::new();
    for found in &found {
        let line = &found.line;
        let xml = text_part(package, &found.part)?;
        let part_edits = edits.entry(&found.part).or_default();
        if remove {
            part_edits.push(removal(&xml, line)?);
            continue;
        }
        if let (Some(format), TemplatePageFormat::Custom) = (format, line.format) {
            let new = runs_text(&runs(format, lang, ""));
            warnings.push(Warning::new(message::lay_08_custom_replaced(
                &line.text, &new,
            )));
        }
        part_edits.extend(rewrite(&xml, line, format, position, lang));
    }
    for (part, part_edits) in edits {
        let xml = text_part(package, part)?;
        package.set_part(part, splice(&xml, part_edits).into_bytes());
    }
    Ok(warnings)
}

/// A header or a footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Header,
    Footer,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Footer => "footer",
        }
    }

    /// The `w:sectPr` child that references a part of this kind.
    fn reference(self) -> String {
        format!("w:{}Reference", self.word())
    }

    fn rel_type(self) -> String {
        format!("{REL_BASE}/{}", self.word())
    }

    fn content_type(self) -> String {
        format!(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.{}+xml",
            self.word()
        )
    }
}

/// The sections of a main document as the output keeps them, and the one the generated
/// body goes into.
struct Sections<'a> {
    xml: &'a str,
    /// The `w:sectPr` of each section, in order; those in the replaced body are left out.
    list: Vec<&'a Element>,
    /// Index of the body's section in `list`.
    body: usize,
    /// Where the generated body starts.
    body_start: usize,
    /// The relationships of the main document.
    rels: Vec<Relationship>,
    /// Whether even pages have their own header and footer (`w:evenAndOddHeaders`).
    even_pages: bool,
}

/// A header or footer part a section shows.
struct Shown {
    part: String,
    /// The relationship id of the reference.
    id: String,
    /// Whether the body's section references it itself, rather than through a section
    /// before it.
    own: bool,
}

impl<'a> Sections<'a> {
    /// The sections of the main document `xml`, parsed as `root`, whose body is replaced
    /// in `body`; `None` without section properties after the body.
    fn read(
        package: &Package,
        main: &str,
        root: &'a Element,
        xml: &'a str,
        body: &Range<usize>,
    ) -> Result<Option<Self>, Error> {
        let list: Vec<&Element> = sections(root)
            .into_iter()
            .filter(|section| !body.contains(&section.span.start))
            .collect();
        let Some(index) = list.iter().position(|s| s.span.start >= body.end) else {
            return Ok(None);
        };
        Ok(Some(Self {
            xml,
            list,
            body: index,
            body_start: body.start,
            rels: package.relationships(main)?,
            even_pages: even_pages(package)?,
        }))
    }

    /// The body's section.
    fn section(&self) -> &'a Element {
        self.list[self.body]
    }

    /// The part a reference element points to.
    fn target(&self, reference: &Element) -> Option<String> {
        let id = reference.attr(self.xml, "r:id")?;
        self.rels
            .iter()
            .find(|rel| rel.id == id && !rel.external)
            .map(|rel| rel.target.clone())
    }

    /// The `kind` reference of `page` type (`default`, `first`, `even`) in `section`.
    fn reference(&self, section: &'a Element, kind: Kind, page: &str) -> Option<&'a Element> {
        let name = kind.reference();
        section.children.iter().find(|reference| {
            reference.name == name
                && reference
                    .attr(self.xml, "w:type")
                    .as_deref()
                    .unwrap_or("default")
                    == page
        })
    }

    /// The `kind` part the body's pages of `page` type show: the body section's own, else
    /// the one of the nearest section before it that has one.
    fn shown(&self, kind: Kind, page: &str) -> Option<Shown> {
        self.list[..=self.body]
            .iter()
            .rev()
            .find_map(|section| self.reference(section, kind, page))
            .and_then(|reference| {
                Some(Shown {
                    part: self.target(reference)?,
                    id: reference.attr(self.xml, "r:id")?,
                    own: self
                        .section()
                        .children
                        .iter()
                        .any(|c| std::ptr::eq(c, reference)),
                })
            })
    }

    /// The page types whose header and footer the body's numbered pages show: `default`,
    /// and `even` when even pages have their own.
    fn page_types(&self) -> &'static [&'static str] {
        if self.even_pages {
            &["default", "even"]
        } else {
            &["default"]
        }
    }

    /// Whether the section after the body's has a different first page (`w:titlePg`).
    fn next_title_page(&self) -> bool {
        self.list.get(self.body + 1).is_some_and(|next| {
            next.child("w:titlePg")
                .is_some_and(|title| on_off(title.attr(self.xml, "w:val").as_deref()))
        })
    }

    /// The section after the body's when it has no `kind` reference of `page` type of its
    /// own, so that it shows the body's.
    fn inheriting(&self, kind: Kind, page: &str) -> Option<&'a Element> {
        let next = *self.list.get(self.body + 1)?;
        self.reference(next, kind, page).is_none().then_some(next)
    }

    /// Whether a change to `part`, the body section's own `kind` part of `page` type,
    /// would reach other pages: another reference points to it, or the next section
    /// shows it by inheritance.
    fn shared(&self, part: &str, kind: Kind, page: &str) -> bool {
        let own = self.reference(self.section(), kind, page);
        self.inheriting(kind, page).is_some()
            || self.list.iter().any(|section| {
                [Kind::Header, Kind::Footer].iter().any(|other| {
                    section
                        .children_named(&other.reference())
                        .filter(|reference| own.is_none_or(|own| !std::ptr::eq(*reference, own)))
                        .any(|reference| self.target(reference).as_deref() == Some(part))
                })
            })
    }

    /// Whether the body's section is the first one and starts with a cover, while its first
    /// page shows the same footer as the others. A cover is content before the body, then
    /// a page break before the body: one in the template (a page break, or a paragraph that
    /// starts a page by its own properties), or `body_break`, the generated body starting
    /// on a new page (a page break after the template's TOC, TPL-18, or a first heading
    /// whose style starts a page). A title on the body's first page is none.
    fn cover_on_first_page(&self, body_break: bool) -> bool {
        let before = &self.xml[..self.body_start];
        let Some(content) = ["<w:t>", "<w:t ", "<w:drawing", "<w:pict", "<w:tbl"]
            .iter()
            .filter_map(|tag| before.find(tag))
            .min()
        else {
            return false;
        };
        let after = &before[content..];
        let template_break = after.contains(r#"w:type="page""#) || starts_page(after);
        self.body == 0
            && self
                .section()
                .child("w:titlePg")
                .is_none_or(|title| !on_off(title.attr(self.xml, "w:val").as_deref()))
            && (template_break || body_break)
    }
}

/// Whether a paragraph in `xml` starts a page by its own `w:pageBreakBefore`.
fn starts_page(xml: &str) -> bool {
    xml.match_indices("<w:pageBreakBefore").any(|(at, _)| {
        let tag = &xml[at..at + xml[at..].find('>').unwrap_or(0)];
        !["\"0\"", "\"false\"", "\"off\""]
            .iter()
            .any(|off| tag.contains(off))
    })
}

/// Whether the settings part turns on separate headers and footers for even pages.
fn even_pages(package: &Package) -> Result<bool, Error> {
    let Some(part) = package.main_related(&format!("{REL_BASE}/settings"))? else {
        return Ok(false);
    };
    let xml = text_part(package, &part)?;
    let root = parse(&xml)?;
    Ok(root
        .child("w:settings")
        .and_then(|settings| settings.child("w:evenAndOddHeaders"))
        .is_some_and(|even| on_off(even.attr(&xml, "w:val").as_deref())))
}
