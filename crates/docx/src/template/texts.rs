//! The fixed texts of a template (SPEC §10, "Template texts", 4.7): the lines of its
//! cover, TOC title, version table header, headers and footers that no field fills,
//! listed with every item that is not plain text as a `{…}` token, and edited line by
//! line, so that fields, controls, marks, bookmarks and pictures stay (TPL-31 to TPL-34).
//! An edit that renames a place of the profile says which (TPL-35).

use std::collections::HashMap;
use std::ops::Range;

use formwork_core::message;
use formwork_core::profile::{Field, Target};
use formwork_core::template_text::{
    Piece, TemplateText, TextEdit, TextPart, check_edit, literal, pieces,
};
use formwork_core::{Error, Output, Profile, Warning};

use super::checkbox::{self, BOX, holds_boxes, same_text};
use super::fill::{find_placeholders, text_parts};
use super::props::{displayed_property, related_part, text_part};
use super::xml::{
    CONTROL_MARK, Edit, Element, Paragraph, control_mark, control_name, field_kind, fields,
    is_checkbox, paragraphs, parse, splice, split_index, text_element,
};
use super::{missing_start, start_heading_ids, start_range, toc, version_table};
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
    /// The label of the checkbox group that the `choice:` field `key` targets.
    GroupLabel { key: String, label: String },
    /// The label after a box of the checkbox group of the `choice:` field `key`: its
    /// option `old` is now `new`.
    Option {
        key: String,
        old: String,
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
    let originals = match original {
        Some(bytes) => Some(Template::read(&Package::open(bytes)?, profile)?.all_texts()),
        None => None,
    };
    Ok(listed
        .into_iter()
        .map(|line| TemplateText {
            renames: read.fields.renames(&line),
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
/// the field key it is marked with.
#[derive(PartialEq)]
struct Group {
    label: String,
    options: Vec<String>,
    mark: Option<String>,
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
                    })
                    .collect()
            })
            .collect()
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
        if let (Some(first), Some(last)) = (found.samples.first(), found.samples.last()) {
            scope.samples = Some(first.span.start..last.span.end);
        }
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

/// The field key of each `text:` occurrence of each numbered paragraph, by part and rank,
/// counted as filling counts them: over every paragraph the conversion does not replace,
/// in part order, the longest text first (TPL-32).
fn keyed(parts: &[Part], fields: &Fields) -> HashMap<(usize, usize), Vec<Option<String>>> {
    let mut counts = vec![0; fields.texts.len()];
    let mut keyed = HashMap::new();
    for (index, part) in parts.iter().enumerate() {
        let ranks: HashMap<usize, usize> = numbered(&part.root)
            .iter()
            .enumerate()
            .map(|(rank, p)| (p.span.start, rank))
            .collect();
        for paragraph in paragraphs(&part.root, &part.xml) {
            let at = paragraph.element.span.start;
            if part.scope.filled(at) {
                continue;
            }
            let keys = find_placeholders(&paragraph.text, &fields.texts)
                .into_iter()
                .map(|(_, k)| {
                    counts[k] += 1;
                    fields.text(k, counts[k])
                })
                .collect();
            if let Some(rank) = ranks.get(&at) {
                keyed.insert((index, *rank), keys);
            }
        }
    }
    keyed
}

/// Where the `text:` occurrences a field reaches (`keys`, in order) and the legacy boxes
/// of `paragraph` sit in its `w:t` elements, by element start: each a byte range of the
/// element's text, the id of its token (where it starts in the paragraph) and its name.
fn splits(paragraph: &Paragraph, texts: &[&str], keys: &[Option<String>]) -> Splits {
    let mut found: Vec<(Range<usize>, String)> = Vec::new();
    for ((at, k), key) in find_placeholders(&paragraph.text, texts)
        .into_iter()
        .zip(keys)
    {
        if let Some(key) = key {
            found.push((at..at + texts[k].len(), key.clone()));
        }
    }
    for m in BOX.find_iter(&paragraph.text) {
        let taken = found
            .iter()
            .any(|(range, _)| range.start < m.end() && m.start() < range.end);
        if !taken && !m.as_str().starts_with(CONTROL_MARK) {
            found.push((m.range(), "checkbox".into()));
        }
    }
    let mut splits: Splits = HashMap::new();
    for (range, name) in found {
        for run in &paragraph.runs {
            let start = range.start.max(run.range.start);
            let end = range.end.min(run.range.end);
            if start < end {
                let cut = start - run.range.start..end - run.range.start;
                let cuts = splits.entry(run.element.span.start).or_default();
                cuts.push((cut, range.start, name.clone()));
            }
        }
    }
    for cuts in splits.values_mut() {
        cuts.sort_by_key(|(cut, ..)| cut.start);
    }
    splits
}

/// The tokens inside the text of `w:t` elements ([`splits`]).
type Splits = HashMap<usize, Vec<(Range<usize>, usize, String)>>;

/// The fields of a variant, as the tokens of its fixed texts name them.
struct Fields<'p> {
    profile: &'p Profile,
    /// The texts of its `text:` targets, each once.
    texts: Vec<&'p str>,
}

impl<'p> Fields<'p> {
    fn new(profile: &'p Profile) -> Self {
        let mut texts: Vec<&str> = Vec::new();
        for field in profile.fields.values() {
            if let Some(Target::Text { placeholder, .. }) = &field.target
                && !texts.contains(&placeholder.as_str())
            {
                texts.push(placeholder);
            }
        }
        Self { profile, texts }
    }

    /// The key of the first field whose target `reaches` accepts.
    fn key(&self, reaches: impl Fn(&Target) -> bool) -> Option<String> {
        let mut fields = self.profile.fields.iter();
        fields
            .find(|(_, field)| field.target.as_ref().is_some_and(&reaches))
            .map(|(key, _)| key.clone())
    }

    /// The token of a content control: the key it is marked with, else the key of the
    /// field that targets it, else `control`.
    fn control(&self, sdt: &Element, xml: &str) -> String {
        if let Some(key) = control_mark(sdt, xml) {
            return key;
        }
        let name = control_name(sdt, xml);
        self.key(|target| match target {
            Target::ContentControl(tag) => Some(split_index(tag).0) == name.as_deref(),
            _ => false,
        })
        .unwrap_or_else(|| "control".into())
    }

    /// The token of a Word field with the code `instr`: the key of the field that targets
    /// the property it shows, else its type (`PAGE`).
    fn field(&self, instr: &str) -> String {
        let property = displayed_property(instr);
        let shown = property.and_then(|name| self.key(|t| *t == Target::Property(name.clone())));
        shown.unwrap_or_else(|| match field_kind(instr).0 {
            kind if kind.is_empty() => "field".into(),
            kind => kind,
        })
    }

    /// The key of the field that fills occurrence `n` (1-based) of the text `k`.
    fn text(&self, k: usize, n: usize) -> Option<String> {
        self.key(|target| match target {
            Target::Text {
                placeholder,
                occurrence,
            } => placeholder == self.texts[k] && occurrence.is_none_or(|o| o == n),
            _ => false,
        })
    }

    /// The `choice:` field of a checkbox group: the one marked on it, else the one whose
    /// label it has.
    fn group_field(&self, group: &Group) -> Option<(&'p String, &'p Field)> {
        let mut fields = self.profile.fields.iter();
        fields.find(|(key, field)| match &field.target {
            Some(Target::Choice(label)) => match &group.mark {
                Some(mark) => mark == *key,
                None => same_text(label, &group.label),
            },
            _ => false,
        })
    }

    /// What editing the fixed text `line` also renames in the profile, as [`TemplateText::renames`]
    /// says (TPL-35): from its text, the label before its first box and the label after each
    /// box, as an edit reads them.
    fn renames(&self, line: &Listed) -> Option<String> {
        if line.kind == TextPart::VersionTable {
            return self
                .profile
                .version_table
                .is_some()
                .then(|| "version_table.header".to_owned());
        }
        let pieces = pieces(&line.text).ok()?;
        let is_box = |piece: &Piece| matches!(piece, Piece::Token(token) if token == "checkbox");
        let first_box = pieces.iter().position(is_box);
        let first_line = |text: &str| {
            let line = text.lines().map(str::trim).find(|line| !line.is_empty());
            line.unwrap_or_default().to_owned()
        };
        let text_of = |piece: &Piece| match piece {
            Piece::Text(text) => text.clone(),
            Piece::Token(_) => String::new(),
        };
        let label: String = pieces[..first_box.unwrap_or(pieces.len())]
            .iter()
            .map(text_of)
            .collect();
        let label = label.trim().trim_end_matches([':', ' ', '\u{a0}']);
        let options: Vec<String> = pieces
            .windows(2)
            .filter(|pair| is_box(&pair[0]))
            .map(|pair| first_line(&text_of(&pair[1])))
            .collect();
        let found = self
            .profile
            .fields
            .iter()
            .find(|(_, field)| match &field.target {
                Some(Target::Choice(target)) => {
                    (!label.is_empty() && same_text(target, label))
                        || field
                            .options
                            .iter()
                            .any(|o| options.iter().any(|label| same_text(o, label)))
                }
                _ => false,
            });
        found.map(|(key, _)| format!("choice:{key}"))
    }

    /// Fails when the `new` text of the fixed text `id`, whose text is `current`, holds
    /// the text of a `text:` target more often: it would add a place to that field
    /// (TPL-32).
    fn check_targets(&self, id: &str, current: &str, new: &str) -> Result<(), Error> {
        let plain = |text: &str| gaps_of(text).join("\n");
        let (current, new) = (plain(current), plain(new));
        let count = |text: &str, k: usize| {
            let found = find_placeholders(text, &self.texts);
            found.iter().filter(|(_, at)| *at == k).count()
        };
        for (k, text) in self.texts.iter().enumerate() {
            if count(&new, k) > count(&current, k) {
                let key = self.key(
                    |t| matches!(t, Target::Text { placeholder, .. } if placeholder.as_str() == *text),
                );
                return Err(Error::Usage(message::usage_text_target(
                    id,
                    text,
                    key.unwrap_or_default(),
                )));
            }
        }
        Ok(())
    }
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

/// The texts between the tokens of a fixed text: one more than its tokens.
fn gaps_of(text: &str) -> Vec<String> {
    let mut gaps = vec![String::new()];
    for piece in pieces(text).unwrap_or_default() {
        match piece {
            Piece::Text(text) => gaps.last_mut().expect("one gap").push_str(&text),
            Piece::Token(_) => gaps.push(String::new()),
        }
    }
    gaps
}

/// A paragraph read as a line of text and tokens.
struct Line<'a> {
    items: Vec<Item<'a>>,
    /// The name of each token, in order.
    tokens: Vec<String>,
    /// The text between the tokens: one more than the tokens.
    gaps: Vec<String>,
    /// The paragraph holds tracked changes (TPL-34).
    tracked: bool,
}

/// One piece of a paragraph's content, in document order.
struct Item<'a> {
    /// The element it comes from: a run child, or an element of the paragraph.
    element: &'a Element,
    /// The run it is a child of.
    run: Option<&'a Element>,
    /// How many tokens come before it: the gap a text item belongs to.
    gap: usize,
    what: What<'a>,
}

/// What an [`Item`] is.
enum What<'a> {
    /// Text: `\t` for a tab, `\n` for a line break.
    Text(String),
    /// A piece of the token with this index, kept as it is.
    Token(usize),
    /// A piece of the token with this index that is text in a run: a `text:` place or a
    /// legacy box.
    TokenText(usize, String),
    /// A bookmark, comment range or proofing mark, which holds no text.
    Marker(Marker),
    /// The start of an element whose content is walked (a link, the control of a
    /// checkbox group), with the element that holds that content.
    Open(&'a Element),
    /// The end of such an element.
    Close(&'a Element),
    /// The start or end of a tracked insertion, whose content stays once it is accepted.
    Unwrap,
    /// What a line does not show: deleted text, a cached page break, an empty run.
    Hidden,
}

/// Where a [`What::Marker`] goes when the text around it is replaced (TPL-31).
#[derive(Clone, Copy)]
enum Marker {
    /// The start of a range: before the new text.
    Start,
    /// A proofing mark: dropped from a paragraph that is rewritten.
    Proof,
    /// Anything else: after the new text.
    Other,
}

impl What<'_> {
    /// The token the item is a piece of.
    fn token(&self) -> Option<usize> {
        match self {
            Self::Token(t) | Self::TokenText(t, _) => Some(*t),
            _ => None,
        }
    }
}

/// Reads a paragraph into a [`Line`].
struct Walker<'a, 'f> {
    xml: &'f str,
    fields: &'f Fields<'f>,
    splits: Splits,
    line: Line<'a>,
    /// The run being read.
    run: Option<&'a Element>,
    /// The complex field being read: its token, its nesting depth and its code.
    field: Option<(usize, usize, String)>,
    /// The token of each split ([`splits`]), by its id.
    split_tokens: HashMap<usize, usize>,
}

impl<'a, 'f> Walker<'a, 'f> {
    fn new(xml: &'f str, fields: &'f Fields<'f>, splits: Splits) -> Self {
        Self {
            xml,
            fields,
            splits,
            line: Line {
                items: Vec::new(),
                tokens: Vec::new(),
                gaps: Vec::new(),
                tracked: false,
            },
            run: None,
            field: None,
            split_tokens: HashMap::new(),
        }
    }

    fn walk(mut self, paragraph: &'a Element) -> Line<'a> {
        for child in &paragraph.children {
            if child.name == "w:pPr" {
                let changed = child.child("w:pPrChange").is_some()
                    || child
                        .child("w:rPr")
                        .is_some_and(|rpr| changes(rpr).next().is_some());
                self.line.tracked |= changed;
            } else {
                self.inline(child);
            }
        }
        if let Some((t, _, instr)) = self.field.take() {
            self.line.tokens[t] = self.fields.field(&instr);
        }
        let mut gaps = vec![String::new(); self.line.tokens.len() + 1];
        for item in &self.line.items {
            if let What::Text(text) = &item.what {
                gaps[item.gap].push_str(text);
            }
        }
        self.line.gaps = gaps;
        self.line
    }

    fn push(&mut self, element: &'a Element, what: What<'a>) {
        self.line.items.push(Item {
            element,
            run: self.run,
            gap: self.line.tokens.len(),
            what,
        });
    }

    /// A new token named `name`, with its first piece `element`.
    fn token(&mut self, element: &'a Element, name: impl Into<String>) {
        self.line.tokens.push(name.into());
        let t = self.line.tokens.len() - 1;
        self.push(element, What::Token(t));
    }

    /// An element of the paragraph, or of an element whose content is walked.
    fn inline(&mut self, e: &'a Element) {
        if let Some((t, ..)) = self.field
            && e.name != "w:r"
        {
            self.push(e, What::Token(t));
            return;
        }
        match e.name.as_str() {
            "w:r" => {
                let before = self.line.items.len();
                self.run = Some(e);
                for child in &e.children {
                    self.run_child(child);
                }
                if self.line.items.len() == before {
                    self.push(e, What::Hidden);
                }
                self.run = None;
            }
            "w:ins" | "w:moveTo" => {
                self.line.tracked = true;
                self.push(e, What::Unwrap);
                for child in &e.children {
                    self.inline(child);
                }
                self.push(e, What::Unwrap);
            }
            "w:del" | "w:moveFrom" => {
                self.line.tracked = true;
                self.push(e, What::Hidden);
            }
            "w:sdt" => self.control(e),
            "w:fldSimple" => {
                let instr = e.attr(self.xml, "w:instr").unwrap_or_default();
                let name = self.fields.field(&instr);
                self.token(e, name);
            }
            "m:oMath" | "m:oMathPara" => self.token(e, "equation"),
            "w:bookmarkStart"
            | "w:commentRangeStart"
            | "w:permStart"
            | "w:moveFromRangeStart"
            | "w:moveToRangeStart" => {
                self.push(e, What::Marker(Marker::Start));
            }
            "w:proofErr" => self.push(e, What::Marker(Marker::Proof)),
            _ if e.children.is_empty() => self.push(e, What::Marker(Marker::Other)),
            _ => self.wrap(e, e),
        }
    }

    /// An element whose `content` is walked between its start and end.
    fn wrap(&mut self, e: &'a Element, content: &'a Element) {
        self.push(e, What::Open(content));
        for child in &content.children {
            self.inline(child);
        }
        self.push(e, What::Close(content));
    }

    /// An inline content control: a checkbox and any control holding text are tokens;
    /// the control of a checkbox group shows its boxes and labels (TPL-35).
    fn control(&mut self, sdt: &'a Element) {
        if is_checkbox(sdt) {
            return self.token(sdt, "checkbox");
        }
        match sdt.child("w:sdtContent") {
            Some(content) if holds_boxes(sdt, self.xml) => self.wrap(sdt, content),
            _ => {
                let name = self.fields.control(sdt, self.xml);
                self.token(sdt, name);
            }
        }
    }

    fn run_child(&mut self, c: &'a Element) {
        match c.name.as_str() {
            "w:rPr" => self.line.tracked |= c.child("w:rPrChange").is_some(),
            "w:fldChar" => self.field_char(c),
            _ if self.field.is_some() => {
                let Some((t, depth, instr)) = &mut self.field else {
                    return;
                };
                if c.name == "w:instrText" && *depth == 1 {
                    instr.push_str(&c.text(self.xml));
                }
                let t = *t;
                self.push(c, What::Token(t));
            }
            "w:t" => self.text(c),
            "w:tab" => self.push(c, What::Text("\t".into())),
            "w:cr" => self.push(c, What::Text("\n".into())),
            "w:br" => match c.attr(self.xml, "w:type").as_deref() {
                None | Some("textWrapping") => self.push(c, What::Text("\n".into())),
                Some(_) => self.token(c, "break"),
            },
            "w:lastRenderedPageBreak" | "w:softHyphen" | "w:delText" | "w:delInstrText" => {
                self.push(c, What::Hidden);
            }
            "w:drawing" | "w:pict" | "w:object" | "mc:AlternateContent" => {
                self.token(c, "picture");
            }
            "w:footnoteReference"
            | "w:endnoteReference"
            | "w:commentReference"
            | "w:footnoteRef"
            | "w:endnoteRef"
            | "w:annotationRef" => self.token(c, "note"),
            "w:ptab" => self.token(c, "tab"),
            _ => self.token(c, "symbol"),
        }
    }

    /// A `w:fldChar`: the begin, separator or end of a complex field, one token.
    fn field_char(&mut self, c: &'a Element) {
        let kind = c.attr(self.xml, "w:fldCharType");
        let Some((t, depth, instr)) = &mut self.field else {
            self.token(
                c,
                if kind.as_deref() == Some("begin") {
                    ""
                } else {
                    "field"
                },
            );
            if kind.as_deref() == Some("begin") {
                self.field = Some((self.line.tokens.len() - 1, 1, String::new()));
            }
            return;
        };
        let t = *t;
        match kind.as_deref() {
            Some("begin") => *depth += 1,
            Some("end") => {
                *depth -= 1;
                if *depth == 0 {
                    self.line.tokens[t] = self.fields.field(instr);
                    self.field = None;
                }
            }
            _ => {}
        }
        self.push(c, What::Token(t));
    }

    /// A `w:t`: text, cut where a `text:` place or a legacy box sits in it.
    fn text(&mut self, c: &'a Element) {
        let text = c.text(self.xml);
        let Some(cuts) = self.splits.remove(&c.span.start) else {
            return self.push(c, What::Text(text));
        };
        let mut at = 0;
        for (cut, id, name) in cuts {
            if cut.start > at {
                self.push(c, What::Text(text[at..cut.start].to_owned()));
            }
            let t = match self.split_tokens.get(&id) {
                Some(&t) => t,
                None => {
                    self.line.tokens.push(name);
                    let t = self.line.tokens.len() - 1;
                    self.split_tokens.insert(id, t);
                    t
                }
            };
            self.push(c, What::TokenText(t, text[cut.clone()].to_owned()));
            at = cut.end;
        }
        if at < text.len() {
            self.push(c, What::Text(text[at..].to_owned()));
        }
    }
}

/// The tracked change elements that accepting the changes of a paragraph drops from its
/// properties and from the properties of its runs (TPL-34).
const CHANGES: [&str; 6] = [
    "w:rPrChange",
    "w:pPrChange",
    "w:ins",
    "w:del",
    "w:moveFrom",
    "w:moveTo",
];

/// The tracked change children of a properties element.
fn changes(properties: &Element) -> impl Iterator<Item = &Element> {
    properties
        .children
        .iter()
        .filter(|c| CHANGES.contains(&c.name.as_str()))
}

/// The raw XML of `element` without the `removed` elements inside it.
fn strip<'e>(xml: &str, element: &Element, removed: impl Iterator<Item = &'e Element>) -> String {
    let base = element.span.start;
    let edits = removed
        .map(|e| (e.span.start - base..e.span.end - base, String::new()))
        .collect();
    splice(element.raw(xml), edits)
}

/// The run properties `rpr` without their tracked changes; empty without any.
fn clean_rpr(xml: &str, rpr: Option<&Element>) -> String {
    rpr.map_or_else(String::new, |rpr| strip(xml, rpr, changes(rpr)))
}

/// A run with the look `rpr` showing `text`, `\t` and `\n` as a tab and a line break.
fn run_xml(rpr: &str, text: &str) -> String {
    let mut content = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            content.push_str("<w:br/>");
        }
        for (j, piece) in line.split('\t').enumerate() {
            if j > 0 {
                content.push_str("<w:tab/>");
            }
            if !piece.is_empty() {
                content.push_str(&text_element(piece));
            }
        }
    }
    format!("<w:r>{rpr}{content}</w:r>")
}

impl Line<'_> {
    /// The line as listed: its text with `{…}` tokens, braces of the text doubled.
    fn text(&self) -> String {
        let mut out = literal(&self.gaps[0]);
        for (token, gap) in self.tokens.iter().zip(&self.gaps[1..]) {
            out.push_str(&format!("{{{token}}}{}", literal(gap)));
        }
        out
    }

    /// Whether the line holds text other than spaces: only such lines are listed.
    fn has_text(&self) -> bool {
        self.gaps.iter().any(|gap| !gap.trim().is_empty())
    }

    /// The edits of `xml` that write the texts `gaps` between the tokens of `paragraph`,
    /// this line: the runs of each changed text are replaced by one run in the look of the
    /// first, else of the nearest text before it, else of the paragraph mark (TPL-31), and
    /// the paragraph's tracked changes are accepted (TPL-34). Warnings name `id`.
    fn rewrite(
        &self,
        xml: &str,
        paragraph: &Element,
        gaps: &[String],
        id: &str,
        warnings: &mut Vec<Warning>,
    ) -> Vec<Edit> {
        let changed: Vec<bool> = gaps.iter().zip(&self.gaps).map(|(a, b)| a != b).collect();
        let mark = paragraph.child("w:pPr").and_then(|pr| pr.child("w:rPr"));
        let mut plan = Plan {
            gaps,
            changed: &changed,
            emit_at: vec![None; self.items.len()],
            at_end: Vec::new(),
            skipped: vec![false; self.items.len()],
            before: vec![Vec::new(); gaps.len()],
            after: vec![Vec::new(); gaps.len()],
            looks: vec![String::new(); gaps.len()],
        };
        let mut mixed = false;
        for g in (0..gaps.len()).filter(|&g| changed[g]) {
            let texts: Vec<usize> = (0..self.items.len())
                .filter(|&k| self.items[k].gap == g && matches!(self.items[k].what, What::Text(_)))
                .collect();
            let look = |k: usize| clean_rpr(xml, self.items[k].run.and_then(|r| r.child("w:rPr")));
            if let (Some(&first), Some(&last)) = (texts.first(), texts.last()) {
                plan.emit_at[first] = Some(g);
                plan.looks[g] = look(first);
                mixed |= texts.iter().any(|&k| look(k) != plan.looks[g]);
                for k in first..=last {
                    match self.items[k].what {
                        What::Marker(Marker::Start) => plan.before[g].push(k),
                        What::Marker(Marker::Other) => plan.after[g].push(k),
                        _ => continue,
                    }
                    plan.skipped[k] = true;
                }
                continue;
            }
            // A text where there was none goes just before the token that ends it.
            let at = self
                .items
                .iter()
                .position(|item| item.what.token() == Some(g));
            match at {
                Some(k) => plan.emit_at[k] = Some(g),
                None => plan.at_end.push(g),
            }
            let end = at.unwrap_or(self.items.len());
            let nearest = (0..end)
                .rev()
                .find(|&k| matches!(self.items[k].what, What::Text(_)));
            plan.looks[g] = match nearest {
                Some(k) => look(k),
                None => clean_rpr(xml, mark),
            };
        }
        if mixed {
            warnings.push(Warning::new(message::tpl_31_look(id)));
        }
        if self.tracked {
            warnings.push(Warning::new(message::tpl_34_accepted(id)));
        }
        let mut out = String::new();
        let mut k = 0;
        while k < self.items.len() {
            let Some(run) = self.items[k].run else {
                self.piece(xml, &plan, k, &mut out);
                k += 1;
                continue;
            };
            let end = k + self.items[k..]
                .iter()
                .take_while(|item| item.run.is_some_and(|r| std::ptr::eq(r, run)))
                .count();
            let touched = (k..end).any(|i| {
                plan.emit_at[i].is_some()
                    || matches!(self.items[i].what, What::Text(_) if changed[self.items[i].gap])
            });
            if touched {
                for i in k..end {
                    self.piece(xml, &plan, i, &mut out);
                }
            } else {
                let rpr = run.child("w:rPr").into_iter();
                out.push_str(&strip(xml, run, rpr.flat_map(changes)));
            }
            k = end;
        }
        for &g in &plan.at_end {
            self.emit(xml, &plan, g, &mut out);
        }
        let properties = paragraph.child("w:pPr");
        let start = properties.map_or(paragraph.inner.start, |pr| pr.span.end);
        let mut edits = vec![(start..paragraph.inner.end, out)];
        if let (true, Some(pr)) = (self.tracked, properties) {
            let inner = pr.child("w:rPr").into_iter().flat_map(changes);
            edits.push((pr.span.clone(), strip(xml, pr, changes(pr).chain(inner))));
        }
        edits
    }

    /// Writes the item `k` of a paragraph being rewritten as `plan` says.
    fn piece(&self, xml: &str, plan: &Plan, k: usize, out: &mut String) {
        if let Some(g) = plan.emit_at[k] {
            self.emit(xml, plan, g, out);
        }
        let item = &self.items[k];
        let look = || clean_rpr(xml, item.run.and_then(|r| r.child("w:rPr")));
        match &item.what {
            What::Text(_) if plan.changed[item.gap] => {}
            What::Text(text) | What::TokenText(_, text) => out.push_str(&run_xml(&look(), text)),
            What::Token(_) => match item.run {
                Some(_) => out.push_str(&format!("<w:r>{}{}</w:r>", look(), item.element.raw(xml))),
                None => out.push_str(item.element.raw(xml)),
            },
            // Proofing marks name errors in the old text; Word finds them again.
            What::Marker(Marker::Proof) => {}
            What::Marker(_) if plan.skipped[k] => {}
            What::Marker(_) => out.push_str(item.element.raw(xml)),
            What::Open(content) => out.push_str(&xml[item.element.span.start..content.inner.start]),
            What::Close(content) => out.push_str(&xml[content.inner.end..item.element.span.end]),
            What::Unwrap | What::Hidden => {}
        }
    }

    /// Writes the new text of gap `g`, with the markers that were inside the old one.
    fn emit(&self, xml: &str, plan: &Plan, g: usize, out: &mut String) {
        for &k in &plan.before[g] {
            out.push_str(self.items[k].element.raw(xml));
        }
        if !plan.gaps[g].is_empty() {
            out.push_str(&run_xml(&plan.looks[g], &plan.gaps[g]));
        }
        for &k in &plan.after[g] {
            out.push_str(self.items[k].element.raw(xml));
        }
    }
}

/// How [`Line::rewrite`] writes a paragraph.
struct Plan<'g> {
    /// The new text of each gap.
    gaps: &'g [String],
    /// Whether each gap changes.
    changed: &'g [bool],
    /// The gap whose new text is written just before each item.
    emit_at: Vec<Option<usize>>,
    /// The gaps whose new text ends the paragraph.
    at_end: Vec<usize>,
    /// The markers written with the new text instead of where they are.
    skipped: Vec<bool>,
    /// The markers written before the new text of each gap.
    before: Vec<Vec<usize>>,
    /// The markers written after it.
    after: Vec<Vec<usize>>,
    /// The run properties of the new text of each gap.
    looks: Vec<String>,
}
