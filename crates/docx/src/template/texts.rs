//! The fixed texts of a template (SPEC §10, "Template texts", 4.7): the lines of its
//! cover, TOC title, version table header, headers and footers that no field fills,
//! listed with every item that is not plain text as a `{…}` token, and edited line by
//! line, so that fields, controls, marks, bookmarks and pictures stay (TPL-31 to TPL-34).
//! An edit that renames a place of the profile says which (TPL-35).

mod field;
mod line;

use std::collections::HashMap;
use std::ops::Range;

use formwork_core::template_text::{TemplateText, TextEdit, TextPart, check_edit};
use formwork_core::{Error, Output, Profile, Warning, message};

use self::field::{Fields, keyed, splits};
use self::line::{Line, Walker, gaps_of};
use super::checkbox::same_text;
use super::fill::text_parts;
use super::props::{related_part, text_part};
use super::xml::{Element, Paragraph, fields, paragraphs, parse, splice};
use super::{checkbox, missing_start, start_heading_ids, start_range, toc, version_table};
use crate::package::{Package, REL_STYLES};

/// A template whose fixed texts were edited: what [`edit`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedTemplate {
    /// The template with the new texts; the same bytes when no text changed.
    pub template: Vec<u8>,
    /// The ids of the texts written, in the order given.
    pub changed: Vec<String>,
    /// The places of the profile that the new texts rename (TPL-35), for the profile to
    /// follow in the same save.
    pub renamed: Vec<RenamedPlace>,
}

/// A place of the profile that an edited fixed text names (TPL-35).
#[derive(Debug, Clone, PartialEq)]
pub enum RenamedPlace {
    /// The header row of the version table, with its new cell texts.
    VersionHeader(Vec<String>),
    /// A renamed checkbox group.
    GroupLabel {
        /// The profile field whose `choice:` target names the group.
        key: String,
        /// The group's new label in the template.
        label: String,
    },
    /// A renamed option in a checkbox group.
    Option {
        /// The profile field whose `choice:` target names the group.
        key: String,
        /// The option as spelled in the profile.
        old: String,
        /// The edited label after the checkbox in the template.
        new: String,
    },
}

/// The fixed texts of `template`, the Word template of the variant `profile`, each with
/// its text in `original`, the file as the user gave it, or in the template itself when
/// there is none (SPEC §10).
pub(crate) fn list(
    template: &[u8],
    original: Option<&[u8]>,
    profile: &Profile,
) -> Result<Vec<TemplateText>, Error> {
    let read = Template::read(&Package::open(template)?, profile)?;
    let listed = read.listed();
    let groups = read.groups();
    let originals = match original {
        Some(bytes) => Some(Template::read(&Package::open(bytes)?, profile)?.all_texts()),
        None => None,
    };
    Ok(listed
        .into_iter()
        .map(|line| TemplateText {
            renames: read.renames(&groups, &line),
            original: match &originals {
                Some(texts) => texts.get(&line.id).cloned(),
                None => Some(line.text.clone()),
            },
            id: line.id,
            part: line.kind,
            text: line.text,
            style: line.style,
        })
        .collect())
}

/// `template`, the Word template of the variant `profile`, with the fixed texts that
/// `edits` change (SPEC §10, TPL-31 to TPL-35). Every edit is checked before any is
/// written: an unknown id, a text that does not keep the tokens of its line in order, or
/// one that holds the text of a `text:` target, fails with [`Error::Usage`] naming the id.
/// A text equal to the current one writes nothing.
pub(crate) fn edit(
    template: &[u8],
    profile: &Profile,
    edits: &[TextEdit],
) -> Result<Output<EditedTemplate>, Error> {
    let mut package = Package::open(template)?;
    let mut read = Template::read(&package, profile)?;
    let listed = read.listed();
    let line_of = |id: &str| listed.iter().find(|line| line.id == id);
    for edit in edits {
        let line =
            line_of(&edit.id).ok_or_else(|| Error::Usage(message::usage_text_unknown(&edit.id)))?;
        check_edit(&line.text, &edit.text)
            .map_err(|detail| Error::Usage(message::usage_text_edit(&edit.id, detail)))?;
        read.fields
            .check_targets(&edit.id, &line.text, &edit.text)?;
    }
    let before = read.groups();
    let mut changed: Vec<String> = Vec::new();
    let mut warnings = Vec::new();
    for edit in edits {
        let line = line_of(&edit.id).expect("checked above");
        if read.rewrite(line, &edit.text, &mut warnings)? && !changed.contains(&edit.id) {
            changed.push(edit.id.clone());
        }
    }
    if changed.is_empty() {
        return Ok(Output {
            value: EditedTemplate {
                template: template.to_vec(),
                changed,
                renamed: Vec::new(),
            },
            warnings,
        });
    }
    let edited: Vec<&Listed> = changed.iter().filter_map(|id| line_of(id)).collect();
    let renamed = read.renamed(&before, &edited);
    let mut written: Vec<usize> = edited.iter().map(|line| line.part).collect();
    written.sort_unstable();
    written.dedup();
    for part in written.into_iter().map(|index| &read.parts[index]) {
        package.set_part(&part.name, part.xml.clone().into_bytes());
    }
    Ok(Output {
        value: EditedTemplate {
            template: package.save()?,
            changed,
            renamed,
        },
        warnings,
    })
}

/// A part that holds fixed texts, parsed.
struct Part {
    /// Its name in the package.
    name: String,
    /// The part as text ids name it: `document`, `header1`, `footer2`.
    id: String,
    /// What its texts belong to: the cover for the main document, else a header or footer.
    kind: TextPart,
    /// What of it holds no fixed text.
    scope: Scope,
    xml: String,
    root: Element,
}

/// What of a part holds no fixed text, or texts of another kind than the part's: in the
/// main document, the body, the TOC and the version table; nothing in the others.
struct Scope {
    /// Where the body starts: nothing from there on is a fixed text.
    body: usize,
    /// The paragraphs of the template TOC's field, whose entries change at each conversion.
    toc: Option<Range<usize>>,
    /// Word's TOC control: its paragraphs before the field are the TOC title.
    toc_control: Option<Range<usize>>,
    /// The header row of the version table.
    header: Option<Range<usize>>,
    /// The version table's sample rows, which each conversion replaces.
    samples: Option<Range<usize>>,
}

impl Scope {
    /// The scope of a header or footer: all of it.
    fn whole() -> Self {
        Self {
            body: usize::MAX,
            toc: None,
            toc_control: None,
            header: None,
            samples: None,
        }
    }

    /// Whether a conversion replaces the paragraph at byte `at`: the body or a sample row
    /// of the version table, whose texts filling never counts either.
    fn filled(&self, at: usize) -> bool {
        at >= self.body || in_range(&self.samples, at)
    }

    /// What the paragraph at byte `at` of a part of `kind` belongs to, or `None` when it is
    /// no fixed text.
    fn part(&self, at: usize, kind: TextPart) -> Option<TextPart> {
        if self.filled(at) || in_range(&self.toc, at) {
            None
        } else if in_range(&self.toc_control, at) {
            Some(TextPart::Toc)
        } else if in_range(&self.header, at) {
            Some(TextPart::VersionTable)
        } else {
            Some(kind)
        }
    }
}

fn in_range(range: &Option<Range<usize>>, at: usize) -> bool {
    range.as_ref().is_some_and(|range| range.contains(&at))
}

/// A fixed text of the template as it is now.
struct Listed {
    id: String,
    /// The index of its part.
    part: usize,
    /// Its rank among the numbered paragraphs of the part ([`numbered`]).
    rank: usize,
    kind: TextPart,
    text: String,
    style: String,
}

/// A checkbox group as the profile names it: its label, the label after each box and
/// the field key it is marked with, and where its paragraphs start in the part.
#[derive(PartialEq)]
struct Group {
    label: String,
    options: Vec<String>,
    mark: Option<String>,
    at: Vec<usize>,
}

/// A template read for its fixed texts, with the variant that uses it.
struct Template<'p> {
    parts: Vec<Part>,
    fields: Fields<'p>,
    styles: Styles,
    /// For each numbered paragraph, by part and rank, the field key of each `text:`
    /// occurrence in it, in order; `None` for an occurrence no field reaches.
    keyed: HashMap<(usize, usize), Vec<Option<String>>>,
}

impl<'p> Template<'p> {
    fn read(package: &Package, profile: &'p Profile) -> Result<Self, Error> {
        let mut parts = Vec::new();
        let (mut headers, mut footers) = (0, 0);
        for (index, name) in text_parts(package)?.into_iter().enumerate() {
            let xml = text_part(package, &name)?;
            let root = parse(&xml)?;
            let (id, kind) = if index == 0 {
                ("document".to_owned(), TextPart::Cover)
            } else if root.child("w:ftr").is_some() {
                footers += 1;
                (format!("footer{footers}"), TextPart::Footer)
            } else {
                headers += 1;
                (format!("header{headers}"), TextPart::Header)
            };
            let scope = match index {
                0 => main_scope(package, profile, &xml, &root)?,
                _ => Scope::whole(),
            };
            parts.push(Part {
                name,
                id,
                kind,
                scope,
                xml,
                root,
            });
        }
        let fields = Fields::new(profile);
        let keyed = keyed(&parts, &fields);
        Ok(Self {
            parts,
            fields,
            styles: Styles::read(package)?,
            keyed,
        })
    }

    /// The fixed texts, in part and document order.
    fn listed(&self) -> Vec<Listed> {
        let mut listed = Vec::new();
        for (index, part) in self.parts.iter().enumerate() {
            let (xml, root) = (&part.xml, &part.root);
            let paragraphs = paragraphs(root, xml);
            let fields = fields(root, xml);
            for (rank, element) in numbered(root).into_iter().enumerate() {
                let at = element.span.start;
                let Some(kind) = part.scope.part(at, part.kind) else {
                    continue;
                };
                // A paragraph inside a field begun before it shows the field's result.
                let in_field = fields
                    .iter()
                    .any(|f| f.begin.span.start < at && at < f.end.span.start);
                if in_field || in_control(&path(root, at)) {
                    continue;
                }
                let line = self.line(index, rank, element, &paragraphs);
                if !line.has_text() {
                    continue;
                }
                listed.push(Listed {
                    id: format!("{}:{rank}", part.id),
                    part: index,
                    rank,
                    kind,
                    text: line.text(),
                    style: self.styles.of(element, xml),
                });
            }
        }
        listed
    }

    /// The text of every numbered paragraph, listed or not, by id: what an original shows.
    fn all_texts(&self) -> HashMap<String, String> {
        let mut texts = HashMap::new();
        for (index, part) in self.parts.iter().enumerate() {
            let paragraphs = paragraphs(&part.root, &part.xml);
            for (rank, element) in numbered(&part.root).into_iter().enumerate() {
                let line = self.line(index, rank, element, &paragraphs);
                texts.insert(format!("{}:{rank}", part.id), line.text());
            }
        }
        texts
    }

    /// The line of the numbered paragraph `element`, at `rank` of the part `index`;
    /// `paragraphs` are the part's, as filling reads them.
    fn line<'a>(
        &self,
        index: usize,
        rank: usize,
        element: &'a Element,
        paragraphs: &[Paragraph],
    ) -> Line<'a> {
        let xml = &self.parts[index].xml;
        let keys = self
            .keyed
            .get(&(index, rank))
            .map_or(&[][..], Vec::as_slice);
        let splits = paragraphs
            .iter()
            .find(|p| p.element.span == element.span)
            .map(|p| splits(p, &self.fields.texts, keys))
            .unwrap_or_default();
        Walker::new(xml, &self.fields, splits).walk(element)
    }

    /// Writes `new` over the fixed text `line`, and over the text box copy that older
    /// readers show when it holds the same text (TPL-33). Returns whether it changed.
    fn rewrite(
        &mut self,
        line: &Listed,
        new: &str,
        warnings: &mut Vec<Warning>,
    ) -> Result<bool, Error> {
        let gaps = gaps_of(new);
        let xml = {
            let part = &self.parts[line.part];
            let (xml, root) = (&part.xml, &part.root);
            let paragraphs = paragraphs(root, xml);
            let element = numbered(root)[line.rank];
            let current = self.line(line.part, line.rank, element, &paragraphs);
            if current.gaps == gaps {
                return Ok(false);
            }
            let mut edits = current.rewrite(xml, element, &gaps, &line.id, warnings);
            if let Some(twin) = fallback(root, element) {
                let copy = self.line(line.part, line.rank, twin, &paragraphs);
                if copy.text() == current.text() {
                    edits.extend(copy.rewrite(xml, twin, &gaps, &line.id, &mut Vec::new()));
                } else {
                    warnings.push(Warning::new(message::tpl_33_fallback(&line.id)));
                }
            }
            splice(xml, edits)
        };
        let part = &mut self.parts[line.part];
        part.root = parse(&xml)?;
        part.xml = xml;
        Ok(true)
    }

    /// The checkbox groups of each part, in order.
    fn groups(&self) -> Vec<Vec<Group>> {
        self.parts
            .iter()
            .map(|part| {
                let kept: Vec<Paragraph> = paragraphs(&part.root, &part.xml)
                    .into_iter()
                    .filter(|p| !part.scope.filled(p.element.span.start))
                    .collect();
                checkbox::groups(&kept, &part.xml)
                    .into_iter()
                    .map(|group| Group {
                        options: group.options.iter().map(|o| o.label.clone()).collect(),
                        mark: group.mark.map(|(key, _)| key),
                        label: group.label,
                        at: group
                            .paragraphs
                            .map(|i| kept[i].element.span.start)
                            .collect(),
                    })
                    .collect()
            })
            .collect()
    }

    /// What editing the fixed text `line` also renames in the profile, as
    /// [`TemplateText::renames`] says (TPL-35): the version table's header, or the field of
    /// the checkbox group the line is in, found as an edit finds it ([`Fields::group_field`]).
    /// `groups` are the template's, as [`Template::groups`] gives them.
    fn renames(&self, groups: &[Vec<Group>], line: &Listed) -> Option<String> {
        if line.kind == TextPart::VersionTable {
            return self
                .fields
                .profile
                .version_table
                .is_some()
                .then(|| "version_table.header".to_owned());
        }
        let at = numbered(&self.parts[line.part].root)[line.rank].span.start;
        let group = groups[line.part].iter().find(|g| g.at.contains(&at))?;
        let (key, _) = self.fields.group_field(group)?;
        Some(format!("choice:{key}"))
    }

    /// The places of the profile that the `edited` texts renamed, from the checkbox groups
    /// as they were `before` and the version table's header row (TPL-35).
    fn renamed(&self, before: &[Vec<Group>], edited: &[&Listed]) -> Vec<RenamedPlace> {
        let mut renamed = Vec::new();
        let header = edited
            .iter()
            .find(|line| line.kind == TextPart::VersionTable);
        if let (Some(line), Some(_)) = (header, &self.fields.profile.version_table) {
            let part = &self.parts[line.part];
            let at = numbered(&part.root)[line.rank].span.start;
            if let Some(row) = part.root.enclosing("w:tr", at) {
                let cells = version_table::cell_texts(row, &part.xml);
                renamed.push(RenamedPlace::VersionHeader(cells));
            }
        }
        for (old_groups, new_groups) in before.iter().zip(self.groups()) {
            if old_groups.len() != new_groups.len() {
                continue;
            }
            for (old, new) in old_groups.iter().zip(&new_groups) {
                if old == new {
                    continue;
                }
                let Some((key, field)) = self.fields.group_field(old) else {
                    continue;
                };
                if !same_text(&old.label, &new.label) {
                    renamed.push(RenamedPlace::GroupLabel {
                        key: key.clone(),
                        label: new.label.clone(),
                    });
                }
                if old.options.len() != new.options.len() {
                    continue;
                }
                for (was, now) in old.options.iter().zip(&new.options) {
                    let option = field.options.iter().find(|o| same_text(o, was));
                    if let (false, Some(option)) = (same_text(was, now), option) {
                        renamed.push(RenamedPlace::Option {
                            key: key.clone(),
                            old: option.clone(),
                            new: now.clone(),
                        });
                    }
                }
            }
        }
        renamed
    }
}

/// The [`Scope`] of the main document: the body as the profile's `body.start` finds it,
/// the TOC before it and the version table as the profile names its header.
fn main_scope(
    package: &Package,
    profile: &Profile,
    xml: &str,
    root: &Element,
) -> Result<Scope, Error> {
    let h1 = start_heading_ids(package, profile)?;
    let start = profile.body.start;
    let body = start_range(xml, start, &h1, &mut Vec::new())?
        .ok_or_else(|| missing_start(start, None))?
        .start;
    let mut scope = Scope {
        body,
        ..Scope::whole()
    };
    if let Some((_, first, last)) = toc::locate(root, xml).filter(|(_, f, _)| f.span.start < body) {
        scope.toc = Some(first.span.start..last.span.end);
        scope.toc_control = path(root, first.span.start)
            .into_iter()
            .find(|e| gallery(e, xml).as_deref() == Some("Table of Contents"))
            .map(|e| e.span.clone());
    }
    let header = |row: &Element, cells: &[String]| {
        let table = profile.version_table.as_ref();
        row.span.start < body && table.is_some_and(|t| version_table::same_header(cells, &t.header))
    };
    if let Some(found) = version_table::locate(root, xml, header) {
        scope.header = Some(found.header.span.clone());
        scope.samples = found.samples_range();
    }
    Ok(scope)
}

/// The paragraphs of a part that text ids number, in document order: every `w:p`, those
/// of tables, controls and text boxes included, but the VML fallback copy of a text box
/// (TPL-33).
fn numbered(root: &Element) -> Vec<&Element> {
    fn collect<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
        for child in &element.children {
            if child.name == "mc:Fallback" {
                continue;
            }
            if child.name == "w:p" {
                out.push(child);
            }
            collect(child, out);
        }
    }
    let mut out = Vec::new();
    collect(root, &mut out);
    out
}

/// The elements from `root` down to the deepest one that holds byte `at`.
fn path(root: &Element, at: usize) -> Vec<&Element> {
    let mut path = Vec::new();
    let mut element = root;
    while let Some(child) = element.children.iter().find(|c| c.span.contains(&at)) {
        path.push(child);
        element = child;
    }
    path
}

/// The building block gallery of a content control (`Table of Contents`, `Cover Pages`):
/// such a control wraps Word's own blocks and is no field's place.
fn gallery(sdt: &Element, xml: &str) -> Option<String> {
    sdt.child("w:sdtPr")?
        .child("w:docPartObj")?
        .child_val(xml, "w:docPartGallery")
}

/// Whether a content control that is not a building block wrapper ([`gallery`]) is on
/// `path`.
fn in_control(path: &[&Element]) -> bool {
    path.iter().any(|e| {
        e.name == "w:sdt"
            && e.child("w:sdtPr")
                .is_none_or(|pr| pr.child("w:docPartObj").is_none())
    })
}

/// The paragraph at the same rank in the VML fallback copy of the text box that holds
/// `paragraph`, when it is in a text box with one (TPL-33).
fn fallback<'a>(root: &'a Element, paragraph: &Element) -> Option<&'a Element> {
    let path = path(root, paragraph.span.start);
    let at = path.iter().rposition(|e| e.name == "mc:AlternateContent")?;
    let content = path[at..].iter().find(|e| e.name == "w:txbxContent")?;
    let rank = numbered(content)
        .iter()
        .position(|p| p.span == paragraph.span)?;
    let copy = path[at].child("mc:Fallback")?.find("w:txbxContent")?;
    numbered(copy).get(rank).copied()
}

/// The names of the paragraph styles of a template, by id, and the default one's.
#[derive(Default)]
struct Styles {
    names: HashMap<String, String>,
    default: Option<String>,
}

impl Styles {
    fn read(package: &Package) -> Result<Self, Error> {
        let mut styles = Self::default();
        let Some((_, xml)) = related_part(package, REL_STYLES)? else {
            return Ok(styles);
        };
        let root = parse(&xml)?;
        let all = root.child("w:styles").into_iter();
        for style in all.flat_map(|styles| styles.children_named("w:style")) {
            let (Some(id), Some(name)) = (
                style.attr(&xml, "w:styleId"),
                style.child_val(&xml, "w:name"),
            ) else {
                continue;
            };
            let default = matches!(style.attr(&xml, "w:default").as_deref(), Some("1" | "true"));
            if default && style.attr(&xml, "w:type").as_deref() == Some("paragraph") {
                styles.default = Some(name.clone());
            }
            styles.names.insert(id, name);
        }
        Ok(styles)
    }

    /// The style name of a paragraph, as the template stores it.
    fn of(&self, paragraph: &Element, xml: &str) -> String {
        match paragraph
            .child("w:pPr")
            .and_then(|pr| pr.child_val(xml, "w:pStyle"))
        {
            Some(id) => self.names.get(&id).cloned().unwrap_or(id),
            None => self.default.clone().unwrap_or_else(|| "Normal".into()),
        }
    }
}
