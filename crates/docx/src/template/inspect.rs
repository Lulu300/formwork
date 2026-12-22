//! Detects the fields, version table and body start of a template (SPEC §10, `formwork inspect`).

use std::ops::Range;
use std::sync::LazyLock;

use formwork_core::front_matter::{parse_date, word_to_ldml};
use formwork_core::profile::{
    Body, BodyStart, Field, FieldDefault, HistoryColumn, HistoryOrder, Target, VersionTable,
};
use formwork_core::slug::slug;
use formwork_core::{Error, Output, Profile, Warning, message};
use regex::Regex;

use super::checkbox::holds_boxes;
use super::fill::{find_placeholders, text_parts, warn_once};
use super::learn::{Learned, learn_styles};
use super::xml::{
    ControlKind, Element, Paragraph, collapse, control_alias, control_name, fields, is_checkbox,
    is_container, marked_key, paragraphs, parse,
};
use super::{
    BODY_TAG, BODY_TEXT, body_range, checkbox, heading_1_ids, headings, is_heading_1, marker,
    props, toc, version_table,
};
use crate::package::Package;

/// Placeholder text, most specific first (SPEC §10, step 3).
pub(super) static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        \{\{[^{}]+\}\}
        | \[[^\[\]]{2,}\]
        | \b(?i:XX|JJ|DD)\s(?i:mois|month|janvier|février|mars|avril|mai|juin|juillet|août|septembre|octobre|novembre|décembre|january|february|march|april|may|june|july|august|september|october|november|december)\s(?:\d{4}|(?i:AAAA|YYYY))\b
        | \b(?:(?:JJ|DD)[/.-])?MM[/.-](?:AAAA|YYYY|AA|YY)\b
        | \b(?:AAAA|YYYY)[/.-]MM(?:[/.-](?:JJ|DD))?\b
        | \b[xX]\.[yY][zZ]?\b
        | \b(?:TITRE|TITLE)\b
        | \bX{3,}\b
        | \b(?:Prénom\sNOM|Firstname\sLASTNAME|First\s?[Nn]ame\s(?:LAST\s?NAME|Last\s?[Nn]ame))
          (?:\s(?:et\s(?:rôle|fonction|titre)|and\s(?:[Rr]ole|[Tt]itle|[Pp]osition)))?\b",
    )
    .expect("valid regex")
});

/// A text part as inspection reads it: the main document, a header or a footer, in
/// [`text_parts`] order, with the byte ranges that filling replaces, which never count.
pub(super) struct ScannedPart {
    /// The part XML.
    pub xml: String,
    /// The replaced body and the version table samples; main document only (steps 5, 6).
    pub skipped: Vec<Range<usize>>,
    /// The header row of the version table; main document only (step 6).
    pub version_header: Option<Range<usize>>,
}

impl ScannedPart {
    /// Whether byte `at` is outside the skipped ranges.
    pub(super) fn keeps(&self, at: usize) -> bool {
        !self.skipped.iter().any(|range| range.contains(&at))
    }
}

/// The paragraphs of each part outside its skipped ranges; `roots` are the parsed parts.
pub(super) fn kept_paragraphs<'a>(
    parts: &'a [ScannedPart],
    roots: &'a [Element],
) -> Vec<Vec<Paragraph<'a>>> {
    parts
        .iter()
        .zip(roots)
        .map(|(part, root)| {
            paragraphs(root, &part.xml)
                .into_iter()
                .filter(|p| part.keeps(p.element.span.start))
                .collect()
        })
        .collect()
}

/// Detects a template's fields, version table and body start, as a proposed mapping.
///
/// The profile's `id`, `name` and `template` are empty, for the caller to fill.
pub(crate) fn inspect(template: &[u8]) -> Result<Output<Profile>, Error> {
    Ok(scan(template)?.0)
}

/// [`inspect`], with the parts it scanned.
pub(super) fn scan(template: &[u8]) -> Result<(Output<Profile>, Vec<ScannedPart>), Error> {
    let mut package = Package::open(template)?;
    let parts = text_parts(&package)?;
    let mut warnings = Vec::new();
    let mut profile = Profile {
        id: String::new(),
        name: String::new(),
        template: Some(String::new()),
        output_name: None,
        body: Body {
            start: BodyStart::ReplaceAll,
        },
        fields: Default::default(),
        version_table: None,
        styles: Default::default(),
        options: Default::default(),
        typography: Default::default(),
        layout: Default::default(),
        page_numbers: Default::default(),
        align_proofing: false,
        option_aliases: Default::default(),
        linked_properties: Default::default(),
    };

    let main_xml = props::text_part(&package, &parts[0])?;
    let main = parse(&main_xml)?;
    let body = main
        .find("w:body")
        .ok_or_else(|| Error::Docx("the main document has no w:body".into()))?;
    // What filling replaces never counts: the sample body and version rows (step 5, 6).
    let mut skipped: Vec<Range<usize>> = Vec::new();
    let h1 = heading_1_ids(&package, &profile)?;
    profile.body.start = if marker(body, &main_xml).is_some() {
        BodyStart::Marker
    } else if toc::block_index(body, &main_xml).is_some() {
        BodyStart::AfterToc
    } else if body
        .children
        .iter()
        .any(|block| is_heading_1(block, &main_xml, &h1))
    {
        BodyStart::FirstHeading
    } else {
        warnings.push(Warning::new(message::tpl_09_replace_all()));
        BodyStart::ReplaceAll
    };
    let body_part = body_range(&main_xml, profile.body.start, &h1)?;
    warnings.extend(learning_warning(learn_styles(
        &mut package,
        &main_xml,
        &body_part,
    )?));
    if let Some(chain) = headings::chain(&package, &profile)? {
        warnings.extend(headings::extend(&mut package, &profile, &chain, 1..=6)?);
    }
    let mut version_header = None;
    if let Some((table, header, samples)) =
        detect_version_table(&main, &main_xml, &body_part, &mut warnings)
    {
        profile.version_table = Some(table);
        version_header = Some(header);
        skipped.push(samples);
    }
    skipped.push(body_part);

    let mut scanned = vec![ScannedPart {
        xml: main_xml,
        skipped,
        version_header,
    }];
    for part in &parts[1..] {
        scanned.push(ScannedPart {
            xml: props::text_part(&package, part)?,
            skipped: Vec::new(),
            version_header: None,
        });
    }
    let roots = scanned
        .iter()
        .map(|part| parse(&part.xml))
        .collect::<Result<Vec<_>, _>>()?;
    let counted = kept_paragraphs(&scanned, &roots);
    let texts: Vec<&str> = scanned.iter().map(|part| part.xml.as_str()).collect();

    for (part, root) in scanned.iter().zip(&roots) {
        let kept = |e: &Element| part.keeps(e.span.start);
        add_controls(&mut profile, root, &part.xml, kept, &mut warnings);
    }
    for (part, root) in scanned.iter().zip(&roots) {
        add_properties(&mut profile, root, &part.xml, |e| part.keeps(e.span.start));
    }
    add_placeholders(&mut profile, &counted, &roots, &texts);
    for (paragraphs, xml) in counted.iter().zip(&texts) {
        add_choices(&mut profile, paragraphs, xml);
    }
    let inspected = Output {
        value: profile,
        warnings,
    };
    Ok((inspected, scanned))
}

/// The TPL-16 warning naming the styles that sample paragraphs change, if any.
fn learning_warning(learned: Learned) -> Option<Warning> {
    let styles = learned.styles.join(", ");
    let numbering = learned.unknown_numbering.join(", ");
    let text = match (styles.is_empty(), numbering.is_empty()) {
        (true, true) => return None,
        (false, true) => message::tpl_16_restyle(styles),
        (true, false) => message::tpl_16_unknown_numbering(numbering),
        (false, false) => message::tpl_16_restyle_and_numbering(styles, numbering),
    };
    Some(Warning::new(text))
}

fn has_target(profile: &Profile, target: &Target) -> bool {
    profile
        .fields
        .values()
        .any(|f| f.target.as_ref() == Some(target))
}

/// Step 1: content controls with a tag or title, where `kept` accepts them. A control
/// tagged `formwork:<key>` gives the key `<key>` (TPL-27), and Word's settings become the
/// field's: the title its `label` ([`own_label`]), a date control's format its `format`
/// (in LDML, FMT-07), the items of a list its `options`. A control around checkboxes
/// marks their group (step 4); a repeating section or a control holding other controls
/// is no field (TPL-24).
fn add_controls(
    profile: &mut Profile,
    root: &Element,
    xml: &str,
    kept: impl Fn(&Element) -> bool,
    warnings: &mut Vec<Warning>,
) {
    for sdt in root
        .descendants()
        .into_iter()
        .filter(|e| e.name == "w:sdt" && kept(e))
    {
        let Some(name) = control_name(sdt, xml) else {
            continue;
        };
        let target = Target::ContentControl(name.clone());
        if is_checkbox(sdt)
            || name == BODY_TAG
            || has_target(profile, &target)
            || holds_boxes(sdt, xml)
        {
            continue;
        }
        let key = marked_key(&name).unwrap_or_else(|| key_of(&name));
        if is_container(sdt, xml) {
            warn_once(warnings, Warning::new(message::tpl_24_not_proposed(&key)));
            continue;
        }
        let kind = ControlKind::of(sdt, xml);
        let format = match &kind {
            ControlKind::Date {
                format: Some(format),
                ..
            } => {
                let ldml = word_to_ldml(format);
                for warning in ldml.warnings {
                    warn_once(warnings, warning);
                }
                Some(ldml.value)
            }
            _ => None,
        };
        let field = Field {
            target: Some(target),
            format,
            options: kind.items().to_vec(),
            label: own_label(control_alias(sdt, xml), &key),
            ..Field::default()
        };
        profile.add_field(key, field);
    }
}

/// Step 2: document properties shown by a field (`DOCPROPERTY`, `TITLE`…) that `kept` accepts.
fn add_properties(
    profile: &mut Profile,
    root: &Element,
    xml: &str,
    kept: impl Fn(&Element) -> bool,
) {
    let mut instructions: Vec<String> = fields(root, xml)
        .into_iter()
        .filter(|f| kept(f.begin))
        .map(|f| f.instr)
        .collect();
    instructions.extend(
        root.descendants()
            .into_iter()
            .filter(|e| e.name == "w:fldSimple" && kept(e))
            .filter_map(|e| e.attr(xml, "w:instr")),
    );
    for name in instructions
        .iter()
        .filter_map(|i| props::displayed_property(i))
    {
        let target = Target::Property(name.clone());
        if !has_target(profile, &target) {
            let field = Field {
                target: Some(target),
                ..Field::default()
            };
            profile.add_field(key_of(&name), field);
        }
    }
}

/// The standard document properties a new profile gets a field for (SPEC §6.1): the
/// `prop:` name, the field key and the front matter key it reads.
const PROPERTY_FIELDS: [(&str, &str, &str); 15] = [
    ("Title", "title", "title"),
    ("Subject", "subject", "subtitle"),
    ("Author", "author", "author"),
    ("Keywords", "keywords", "keywords"),
    ("Description", "description", "description"),
    ("Category", "category", "category"),
    ("Status", "status", "status"),
    ("Company", "company", "company"),
    ("Manager", "manager", "manager"),
    ("Abstract", "abstract", "abstract"),
    ("PublishDate", "publish-date", "publish-date"),
    ("CompanyAddress", "company-address", "company-address"),
    ("CompanyPhone", "company-phone", "company-phone"),
    ("CompanyFax", "company-fax", "company-fax"),
    ("CompanyEmail", "company-email", "company-email"),
];

/// The properties every conversion resets from the document (TPL-12): what a template
/// sets there describes the template, so it is no field default.
const RESET_PROPERTIES: [&str; 3] = ["Title", "Subject", "Author"];

/// Adds to `profile`, a new profile with the Word template `template`, one optional field
/// per standard document property that no field targets yet, under its key, or `key-2`…
/// reading that key when the key is taken ([`Profile::add_field`]). Then each `prop:`
/// field without a default takes the value the template sets for its property, unless
/// every conversion resets that property (TPL-12).
pub(crate) fn add_property_fields(profile: &mut Profile, template: &[u8]) -> Result<(), Error> {
    for (name, key, source) in PROPERTY_FIELDS {
        let standard = props::Standard::of(name);
        let targeted = (profile.fields.values()).any(|field| {
            matches!(&field.target, Some(Target::Property(p)) if props::Standard::of(p) == standard)
        });
        if targeted {
            continue;
        }
        let field = Field {
            target: Some(Target::Property(name.to_owned())),
            source: (source != key).then(|| source.to_owned()),
            format: (name == "PublishDate").then(|| "yyyy-MM-dd".to_owned()),
            ..Field::default()
        };
        profile.add_field(key.to_owned(), field);
    }
    let package = Package::open(template)?;
    for field in profile.fields.values_mut() {
        let Some(Target::Property(name)) = &field.target else {
            continue;
        };
        let standard = props::Standard::of(name);
        let reset = standard.is_some()
            && RESET_PROPERTIES
                .map(props::Standard::of)
                .contains(&standard);
        if field.default.is_some() || reset {
            continue;
        }
        let value = props::property(&package, name)?;
        if let Some(value) = value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty()) {
            field.default = Some(FieldDefault::Fixed(value));
        }
    }
    Ok(())
}

/// One placeholder found by [`PLACEHOLDER`].
struct Found {
    placeholder: String,
    key: String,
    format: Option<String>,
    /// The label the key comes from, when there is one.
    label: Option<String>,
    /// Part, paragraph and byte offset, to number the occurrence.
    at: (usize, usize, usize),
}

/// Step 3: placeholder text in body, headers and footers. A placeholder whose occurrences
/// all get the same key maps once; otherwise each occurrence maps with `#n` (TPL-02).
/// `roots` and `texts` are the parts the paragraphs come from.
fn add_placeholders(
    profile: &mut Profile,
    parts: &[Vec<Paragraph>],
    roots: &[Element],
    texts: &[&str],
) {
    let mut found: Vec<Found> = Vec::new();
    for (part, paragraphs) in parts.iter().enumerate() {
        for (index, paragraph) in paragraphs.iter().enumerate() {
            for m in PLACEHOLDER.find_iter(&paragraph.text) {
                let placeholder = m.as_str();
                // Text inside a tagged control is the control's sample (TPL-27).
                if placeholder == BODY_TEXT || paragraph.control_at(m.start()).is_some() {
                    continue;
                }
                let (key, format, name) = classify(placeholder, || {
                    label_above(&roots[part], texts[part], paragraph, placeholder)
                        .unwrap_or_else(|| label(paragraphs, index, m.start()))
                });
                found.push(Found {
                    placeholder: placeholder.to_owned(),
                    key,
                    format,
                    label: name,
                    at: (part, index, m.start()),
                });
            }
        }
    }
    let mut placeholders: Vec<&str> = Vec::new();
    for f in &found {
        if !placeholders.contains(&f.placeholder.as_str()) {
            placeholders.push(&f.placeholder);
        }
    }
    // Every match, numbered as filling numbers them.
    let mut all: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); placeholders.len()];
    for (part, paragraphs) in parts.iter().enumerate() {
        for (index, paragraph) in paragraphs.iter().enumerate() {
            for (at, k) in find_placeholders(&paragraph.text, &placeholders) {
                all[k].push((part, index, at));
            }
        }
    }
    for (k, placeholder) in placeholders.iter().enumerate() {
        let group: Vec<(&Found, usize)> = found
            .iter()
            .filter(|f| f.placeholder == *placeholder)
            .filter_map(|f| Some((f, all[k].iter().position(|at| *at == f.at)? + 1)))
            .collect();
        let Some((first, _)) = group.first() else {
            continue;
        };
        let shared = group.len() == all[k].len() && group.iter().all(|(f, _)| f.key == first.key);
        for (f, occurrence) in &group {
            let field = Field {
                target: Some(Target::Text {
                    placeholder: f.placeholder.clone(),
                    occurrence: (!shared).then_some(*occurrence),
                }),
                format: f.format.clone(),
                label: f.label.clone(),
                ..Field::default()
            };
            profile.add_field(f.key.clone(), field);
            if shared {
                break;
            }
        }
    }
}

/// Key, format and label of a placeholder. `label` gives the text next to it, when
/// needed; it is kept as the field's label when the key comes from it ([`label_of`]).
fn classify(
    placeholder: &str,
    label: impl FnOnce() -> String,
) -> (String, Option<String>, Option<String>) {
    if let Some(inner) = placeholder
        .strip_prefix("{{")
        .and_then(|p| p.strip_suffix("}}"))
    {
        return (
            marked_key(inner).unwrap_or_else(|| key_of(inner)),
            None,
            None,
        );
    }
    if matches!(placeholder, "TITRE" | "TITLE") {
        return ("title".into(), None, None);
    }
    if placeholder.len() <= 4 && placeholder.to_lowercase().starts_with("x.y") {
        return ("version".into(), Some(placeholder.to_lowercase()), None);
    }
    let label = label();
    let format = date_format_of(placeholder);
    let fallback = match (&format, placeholder.strip_prefix('[')) {
        (Some(_), _) => "date",
        (None, Some(inner)) => inner.trim_end_matches(']'),
        _ if is_name(placeholder) => "name",
        (None, None) => "field",
    };
    if label.is_empty() {
        return (key_of(fallback), format, None);
    }
    (key_of(&label), format, label_of(&label))
}

/// The label a field keeps from the template text `label` its key comes from, with its
/// accents and spelling (`Date d'applicabilité`). `None` for a reserved key, which has
/// its own name, and for a fragment whose key drops words (`est la propriété d'` gives
/// `propriete`).
fn label_of(label: &str) -> Option<String> {
    let key = key_of(label);
    let whole = key == slug(label) && key.split('-').count() >= label.split_whitespace().count();
    (whole && reserved_key(&key).is_none()).then(|| label.to_owned())
}

/// A control's title (`w:alias`) as the label of the field `key`, unless it only names a
/// key the app has its own name for: `Title` or `Titre` on `title` gives no label, so the
/// app shows that name in the user's language (TPL-27). Any other title says more than
/// the key and is kept, with its accents and spelling.
fn own_label(alias: Option<String>, key: &str) -> Option<String> {
    alias.filter(|alias| key_of(alias) != key || reserved_key(key).is_none())
}

/// What a text of a template stands for, whatever its language: a translated template
/// shows `TITLE` where the other shows `TITRE`, `YYYY-MM-DD` for `JJ/MM/AAAA` (TPL-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextKind {
    /// `{{key}}`.
    Braces,
    /// `[Text in brackets]`.
    Brackets,
    /// `TITRE`, `TITLE`.
    Title,
    /// `x.yz` and its forms.
    Version,
    /// A date placeholder or a sample date.
    Date,
    /// A name placeholder, with its role.
    Name,
    /// `XXX`.
    Mask,
    /// Any other text.
    Other,
}

impl TextKind {
    /// The kind of `text`, a placeholder or a whole fixed text.
    pub(super) fn of(text: &str) -> Self {
        if text.starts_with("{{") && text.ends_with("}}") {
            Self::Braces
        } else if text.starts_with('[') && text.ends_with(']') {
            Self::Brackets
        } else if matches!(text, "TITRE" | "TITLE") {
            Self::Title
        } else if text.len() <= 5 && text.to_lowercase().starts_with("x.y") {
            Self::Version
        } else if date_format_of(text).is_some() {
            Self::Date
        } else if is_name(text) && PLACEHOLDER.is_match(text) {
            Self::Name
        } else if text.len() >= 3 && text.chars().all(|c| c == 'X') {
            Self::Mask
        } else {
            Self::Other
        }
    }
}

/// Whether a placeholder stands for a person's name (`Prénom NOM et rôle`, `First Name
/// LAST NAME and Title`).
fn is_name(placeholder: &str) -> bool {
    placeholder.starts_with("Prénom") || placeholder.starts_with("First")
}

/// The label of a placeholder that is the whole text of its table cell, taken from the
/// cell above it in the same grid column, as in signature columns. The row above must
/// hold no placeholder, and that cell must have text and not span the table width. In a
/// label/value block, where the cell on the left holds a label and the cell above is in
/// the paragraph style of the placeholder's (the value of the row above), the cell on
/// the left names it instead (`None`).
pub(super) fn label_above(
    root: &Element,
    xml: &str,
    paragraph: &Paragraph,
    placeholder: &str,
) -> Option<String> {
    let at = paragraph.element.span.start;
    let cell = root.enclosing("w:tc", at)?;
    if collapse(&cell.plain_text(xml)) != placeholder {
        return None;
    }
    let (label, row_above, cell_above) = cell_above(root, xml, at)?;
    let free = !version_table::cell_texts(row_above, xml)
        .iter()
        .any(|t| PLACEHOLDER.is_match(t));
    let value_above =
        style_of(cell_above, xml) == style_of(cell, xml) && has_left_label(root, xml, at);
    (free && !value_above).then_some(label)
}

/// The paragraph style of the first paragraph of `cell`.
fn style_of(cell: &Element, xml: &str) -> Option<String> {
    let paragraph = cell.descendants().into_iter().find(|e| e.name == "w:p")?;
    paragraph.child("w:pPr")?.child_val(xml, "w:pStyle")
}

/// Whether the table cell on the left of the one holding byte `at` has text and no
/// placeholder: a label.
fn has_left_label(root: &Element, xml: &str, at: usize) -> bool {
    let (Some(row), Some(cell)) = (root.enclosing("w:tr", at), root.enclosing("w:tc", at)) else {
        return false;
    };
    let cells: Vec<&Element> = row.children_named("w:tc").collect();
    let left = cells
        .iter()
        .position(|c| c.span == cell.span)
        .and_then(|i| i.checked_sub(1))
        .map(|i| collapse(&cells[i].plain_text(xml)));
    left.is_some_and(|text| !text.is_empty() && !PLACEHOLDER.is_match(&text))
}

/// The label in the cell above the table cell holding byte `at`, in the same grid column,
/// with the row and the cell it is in. The cell must have text and not span the table
/// width.
pub(super) fn cell_above<'a>(
    root: &'a Element,
    xml: &str,
    at: usize,
) -> Option<(String, &'a Element, &'a Element)> {
    let cell = root.enclosing("w:tc", at)?;
    let row = root.enclosing("w:tr", at)?;
    let table = root.enclosing("w:tbl", at)?;
    let rows: Vec<&Element> = table.children_named("w:tr").collect();
    let above = *rows.get(
        rows.iter()
            .position(|r| r.span == row.span)?
            .checked_sub(1)?,
    )?;
    let column = grid_cells(row, xml)
        .into_iter()
        .find(|(_, c)| c.span == cell.span)?
        .0
        .start;
    let cells = grid_cells(above, xml);
    let width = table
        .child("w:tblGrid")
        .map(|grid| grid.children_named("w:gridCol").count())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| cells.last().map_or(0, |(span, _)| span.end));
    let (span, above_cell) = cells.into_iter().find(|(span, _)| span.contains(&column))?;
    let text = collapse(&above_cell.plain_text(xml));
    (!text.is_empty() && span.len() < width).then(|| (clean_label(&text), above, above_cell))
}

/// The cells of a row with the grid columns each one covers (`w:gridBefore`, `w:gridSpan`).
fn grid_cells<'a>(row: &'a Element, xml: &str) -> Vec<(Range<usize>, &'a Element)> {
    let number = |e: Option<&Element>, name: &str| {
        e.and_then(|e| e.child_val(xml, name))
            .and_then(|v| v.parse::<usize>().ok())
    };
    let mut column = number(row.child("w:trPr"), "w:gridBefore").unwrap_or(0);
    row.children_named("w:tc")
        .map(|cell| {
            let span = number(cell.child("w:tcPr"), "w:gridSpan")
                .unwrap_or(1)
                .max(1);
            let start = column;
            column = column.saturating_add(span);
            (start..column, cell)
        })
        .collect()
}

/// The label of the text at `at` in paragraph `index`: the end of the same line before it,
/// else the nearest non-empty cell on its left.
pub(super) fn label(paragraphs: &[Paragraph], index: usize, at: usize) -> String {
    let paragraph = &paragraphs[index];
    let before = clean_label(&paragraph.text[..at]);
    if !before.is_empty() {
        return before;
    }
    let (Some(row), Some(cell)) = (paragraph.scope.row, paragraph.scope.cell) else {
        return String::new();
    };
    let mut left: Vec<(usize, String)> = Vec::new();
    for p in paragraphs[..index].iter().rev() {
        if p.scope.row != Some(row) {
            break;
        }
        match (p.scope.cell, left.last_mut()) {
            (Some(c), _) if c == cell => {}
            (Some(c), Some((last, text))) if *last == c => *text = format!("{} {text}", p.text),
            (Some(c), _) => left.push((c, p.text.clone())),
            (None, _) => {}
        }
    }
    left.iter()
        .map(|(_, text)| clean_label(text))
        .find(|text| !text.is_empty())
        .unwrap_or_default()
}

/// The last few words of a label, without the trailing colon.
fn clean_label(text: &str) -> String {
    let text = text.trim_end_matches(|c: char| c == ':' || c.is_whitespace());
    let words: Vec<&str> = text.split_whitespace().collect();
    words[words.len().saturating_sub(4)..].join(" ")
}

/// Step 4: checkbox groups next to a label (TPL-06). A group marked `formwork:<key>`
/// gives the key `<key>`, and the mark's title its label ([`own_label`], TPL-27).
fn add_choices(profile: &mut Profile, paragraphs: &[Paragraph], xml: &str) {
    for group in checkbox::groups(paragraphs, xml) {
        let target = Target::Choice(group.label.clone());
        if has_target(profile, &target) {
            continue;
        }
        let key = match &group.mark {
            Some((key, _)) => key.clone(),
            None => key_of(&group.label),
        };
        let alias = group
            .mark
            .as_ref()
            .and_then(|(_, sdt)| own_label(control_alias(sdt, xml), &key));
        let mut checked = group.options.iter().filter(|o| o.checked);
        let default = match (checked.next(), checked.next()) {
            (Some(one), None) => Some(one.label.as_str().into()),
            _ => None,
        };
        let field = Field {
            target: Some(target),
            options: group.options.iter().map(|o| o.label.clone()).collect(),
            default,
            label: alias.or_else(|| label_of(&group.label)),
            ..Field::default()
        };
        profile.add_field(key, field);
    }
}

/// Step 5: the version table, from a header row in English or French outside the replaced
/// `body` (TPL-07). Its date format is that of the date picker in the first sample row,
/// mapped from Word (TPL-26, TPL-37), else the one its date text shows. Returns the table
/// settings, the span of its header row and that of its sample rows (their repeating
/// section included).
fn detect_version_table(
    root: &Element,
    xml: &str,
    body: &Range<usize>,
    warnings: &mut Vec<Warning>,
) -> Option<(VersionTable, Range<usize>, Range<usize>)> {
    let found = version_table::locate(root, xml, |row, cells| {
        !body.contains(&row.span.start) && columns_of(cells).is_some()
    })?;
    if found.unusable_section {
        warnings.push(Warning::new(message::tpl_37_unusable_section()));
    }
    let header = version_table::cell_texts(found.header, xml);
    let columns = columns_of(&header)?;
    let samples: Vec<Vec<String>> = found
        .samples
        .iter()
        .map(|row| version_table::cell_texts(row, xml))
        .collect();
    let column = |wanted: HistoryColumn| columns.iter().position(|c| *c == wanted);
    let picker = column(HistoryColumn::Date)
        .zip(found.samples.first())
        .and_then(|(i, row)| version_table::picker_format(row, i, xml))
        .map(|format| {
            let ldml = word_to_ldml(&format);
            for warning in ldml.warnings {
                warn_once(warnings, warning);
            }
            ldml.value
        });
    let date_format = picker.or_else(|| {
        column(HistoryColumn::Date)
            .and_then(|i| samples.first()?.get(i))
            .and_then(|text| date_format_of(text))
    });
    let versions: Vec<Vec<u32>> = column(HistoryColumn::Version)
        .map(|i| {
            samples
                .iter()
                .filter_map(|row| row.get(i))
                .map(|v| v.split('.').filter_map(|n| n.trim().parse().ok()).collect())
                .collect()
        })
        .unwrap_or_default();
    let order = match versions.as_slice() {
        [first, second, ..] if second < first => HistoryOrder::NewestFirst,
        _ => HistoryOrder::OldestFirst,
    };
    let rows = found
        .samples_range()
        .unwrap_or(found.header.span.end..found.header.span.end);
    let table = VersionTable {
        header,
        columns,
        date_format,
        order,
    };
    Some((table, found.header.span.clone(), rows))
}

/// The history column of each header cell, when the row looks like a version table:
/// a version and a date column, no repeats. One unknown cell is taken as the changes.
pub(crate) fn columns_of(cells: &[String]) -> Option<Vec<HistoryColumn>> {
    let mut columns: Vec<Option<HistoryColumn>> = cells.iter().map(|c| column_of(c)).collect();
    let unknown: Vec<usize> = (0..columns.len())
        .filter(|&i| columns[i].is_none())
        .collect();
    if let [only] = unknown.as_slice()
        && !columns.contains(&Some(HistoryColumn::Changes))
    {
        columns[*only] = Some(HistoryColumn::Changes);
    }
    let columns: Vec<HistoryColumn> = columns.into_iter().collect::<Option<_>>()?;
    let distinct = columns
        .iter()
        .enumerate()
        .all(|(i, c)| !columns[..i].contains(c));
    (columns.len() >= 2
        && distinct
        && columns.contains(&HistoryColumn::Version)
        && columns.contains(&HistoryColumn::Date))
    .then_some(columns)
}

/// The history column a header cell names, in English or French.
fn column_of(cell: &str) -> Option<HistoryColumn> {
    let words: Vec<String> = slug(cell).split('-').map(str::to_owned).collect();
    let first = words.first()?.as_str();
    let any = |stems: &[&str]| words.iter().any(|w| stems.iter().any(|s| w.starts_with(s)));
    if matches!(first, "version" | "ver" | "revision" | "rev" | "indice") {
        Some(HistoryColumn::Version)
    } else if first == "date" {
        Some(HistoryColumn::Date)
    } else if any(&["auteur", "author", "redacteur", "redige", "writer"])
        || matches!(first, "par" | "by" | "nom" | "name")
    {
        Some(HistoryColumn::Author)
    } else if any(&[
        "modif",
        "change",
        "descr",
        "suivi",
        "objet",
        "comment",
        "histor",
        "motif",
        "nature",
        "evolution",
        "summary",
        "resume",
    ]) {
        Some(HistoryColumn::Changes)
    } else {
        None
    }
}

/// The date format a placeholder or a sample date shows: `JJ/MM/AAAA` → `dd/MM/yyyy`,
/// `MM/AA` → `MM/yy`, `YYYY-MM-DD` → `yyyy-MM-dd`, `YYYY-MM` → `yyyy-MM`, `XX juin 2026`,
/// `JJ mois AAAA` and `DD Month YYYY` → `dd MMMM yyyy`, `01/26` → `MM/yy` (TPL-05). Other text, such as
/// `[Nom du vérificateur]`, is no date.
pub(super) fn date_format_of(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if let [day, month, year] = words.as_slice() {
        let digits = |word: &str, len: usize| {
            (1..=len).contains(&word.len()) && word.chars().all(|c| c.is_ascii_digit())
        };
        let day = ["xx", "jj", "dd"].contains(&day.to_lowercase().as_str()) || digits(day, 2);
        let year = ["aaaa", "yyyy"].contains(&year.to_lowercase().as_str())
            || (year.len() == 4 && digits(year, 4));
        // A month placeholder (`mois`, `Month`), or a month name of any language Formwork
        // writes dates in.
        let month = ["mois", "month"].contains(&month.to_lowercase().as_str())
            || parse_date(&format!("1 {month} 2000"), "d MMMM yyyy", None).is_some();
        return (day && month && year).then(|| "dd MMMM yyyy".into());
    }
    let parts: Vec<&str> = text.split(['/', '.', '-']).collect();
    let separators: Vec<char> = text
        .chars()
        .filter(|c| matches!(c, '/' | '.' | '-'))
        .collect();
    let units: &[char] = match (parts.len(), parts.first()?.len()) {
        (3, 4) => &['y', 'M', 'd'],
        (3, _) => &['d', 'M', 'y'],
        (2, 4) => &['y', 'M'],
        (2, _) => &['M', 'y'],
        _ => return None,
    };
    let mut format = String::new();
    for (i, (part, unit)) in parts.iter().zip(units).enumerate() {
        let letters = part.chars().all(|c| "JjDdMmAaYyXx".contains(c));
        if part.is_empty() || !(letters || part.chars().all(|c| c.is_ascii_digit())) {
            return None;
        }
        let width = match (unit, part.len()) {
            ('y', 2 | 4) => part.len(),
            ('y', _) => return None,
            _ => 2,
        };
        format.extend(std::iter::repeat_n(*unit, width));
        if let Some(separator) = separators.get(i) {
            format.push(*separator);
        }
    }
    Some(format)
}

/// A front matter key for a label: a slug, with known labels mapped to reserved keys.
fn key_of(label: &str) -> String {
    let slug = slug(label);
    match reserved_key(&slug) {
        Some(key) => key.to_owned(),
        None if slug.is_empty() => "field".to_owned(),
        None => slug,
    }
}

/// The reserved key a known label slug stands for, in English or French: the app has its
/// own name for each, in the user's language.
fn reserved_key(slug: &str) -> Option<&'static str> {
    Some(match slug {
        "title" | "titre" => "title",
        "subtitle" | "sous-titre" => "subtitle",
        "author" | "authors" | "auteur" | "auteurs" => "author",
        "date" => "date",
        "version" => "version",
        "status" | "statut" | "etat" => "status",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpl_05_date_formats_are_guessed_from_placeholders() {
        assert_eq!(date_format_of("JJ/MM/AAAA").as_deref(), Some("dd/MM/yyyy"));
        assert_eq!(date_format_of("MM/AA").as_deref(), Some("MM/yy"));
        assert_eq!(
            date_format_of("XX juin 2026").as_deref(),
            Some("dd MMMM yyyy")
        );
        assert_eq!(date_format_of("01/26").as_deref(), Some("MM/yy"));
        assert_eq!(date_format_of("2026-01-31").as_deref(), Some("yyyy-MM-dd"));
        assert_eq!(date_format_of("YYYY-MM-DD").as_deref(), Some("yyyy-MM-dd"));
        assert_eq!(date_format_of("YYYY-MM").as_deref(), Some("yyyy-MM"));
        for text in [
            "JJ mois AAAA",
            "jj Mois aaaa",
            "Jj mois Aaaa",
            "DD Month YYYY",
            "Dd MONTH Yyyy",
        ] {
            assert_eq!(
                date_format_of(text).as_deref(),
                Some("dd MMMM yyyy"),
                "{text}"
            );
        }
        assert_eq!(date_format_of("Libre"), None);
        assert_eq!(
            date_format_of("15 March 2026").as_deref(),
            Some("dd MMMM yyyy")
        );
        // Three words are a date only with a day, a month name and a year.
        for text in ["[Nom du vérificateur]", "XX du 2026", "Le juin prochain"] {
            assert_eq!(date_format_of(text), None, "{text}");
        }
    }

    #[test]
    fn keys_are_slugs_with_reserved_names() {
        assert_eq!(key_of("Date d'application"), "date-application");
        assert_eq!(key_of("Titre"), "title");
        assert_eq!(key_of("Statut :"), "status");
        assert_eq!(key_of("!!"), "field");
    }

    #[test]
    fn version_table_headers_in_english_and_french() {
        let cells = |c: &[&str]| c.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        use HistoryColumn::*;
        assert_eq!(
            columns_of(&cells(&["Version", "Date", "Suivi des versions"])),
            Some(vec![Version, Date, Changes])
        );
        assert_eq!(
            columns_of(&cells(&["Rev.", "Date", "Author", "Description"])),
            Some(vec![Version, Date, Author, Changes])
        );
        assert_eq!(columns_of(&cells(&["Nom", "Fonction", "Visa"])), None);
    }
}
