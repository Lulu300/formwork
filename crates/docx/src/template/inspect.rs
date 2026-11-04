//! Detects the fields, version table and body start of a template (SPEC §10, `formwork inspect`).

use std::ops::Range;
use std::sync::LazyLock;

use formwork_core::profile::{
    Body, BodyStart, Field, HistoryColumn, HistoryOrder, Target, VersionTable,
};
use formwork_core::{Error, Output, Profile, Warning};
use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::fill::{find_placeholders, text_parts};
use super::learn::{Learned, learn_styles};
use super::xml::{
    Element, Paragraph, collapse, control_name, fields, is_checkbox, paragraphs, parse,
};
use super::{
    BODY_TAG, BODY_TEXT, body_range, checkbox, headings, marker, props, toc, version_table,
};
use crate::package::Package;

/// Placeholder text, most specific first (SPEC §10, step 3).
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        \{\{[^{}]+\}\}
        | \[[^\[\]]{2,}\]
        | \b(?:XX|JJ|DD)\s(?i:janvier|février|mars|avril|mai|juin|juillet|août|septembre|octobre|novembre|décembre|january|february|march|april|may|june|july|august|september|october|november|december)\s(?:\d{4}|AAAA|YYYY)\b
        | \b(?:(?:JJ|DD)[/.-])?MM[/.-](?:AAAA|YYYY|AA|YY)\b
        | \b[xX]\.[yY][zZ]?\b
        | \b(?:TITRE|TITLE)\b
        | \bX{3,}\b
        | \b(?:Prénom\sNOM|Firstname\sLASTNAME)
          (?:\s(?:et\s(?:rôle|fonction|titre)|and\s(?:role|title|position)))?\b",
    )
    .expect("valid regex")
});

/// Detects a template's fields, version table and body start, as a proposed mapping.
///
/// The profile's `id`, `name` and `template` are empty, for the caller to fill.
pub(crate) fn inspect(template: &[u8]) -> Result<Output<Profile>, Error> {
    let mut package = Package::open(template)?;
    let parts = text_parts(&package)?;
    let mut warnings = Vec::new();
    let mut profile = Profile {
        id: String::new(),
        name: String::new(),
        template: String::new(),
        output_name: None,
        body: Body {
            start: BodyStart::ReplaceAll,
        },
        fields: Default::default(),
        version_table: None,
        styles: Default::default(),
        options: Default::default(),
    };

    let main_xml = props::text_part(&package, &parts[0])?;
    let main = parse(&main_xml)?;
    let body = main
        .find("w:body")
        .ok_or_else(|| Error::Docx("the main document has no w:body".into()))?;
    // What filling replaces never counts: the sample body and version rows (step 5, 6).
    let mut skipped: Vec<Range<usize>> = Vec::new();
    profile.body.start = if marker(body, &main_xml).is_some() {
        BodyStart::Marker
    } else if toc::block_index(body, &main_xml).is_some() {
        BodyStart::AfterToc
    } else {
        warnings.push(Warning::new(
            "TPL-09",
            "no body marker and no table of contents; body.start replace-all proposed",
        ));
        BodyStart::ReplaceAll
    };
    let body_part = body_range(&main_xml, profile.body.start)?;
    warnings.extend(learning_warning(learn_styles(
        &mut package,
        &main_xml,
        &body_part,
    )?));
    if let Some(chain) = headings::chain(&package)? {
        warnings.extend(headings::extend(&mut package, &chain, 1..=6)?);
    }
    if let Some((table, samples)) = detect_version_table(&main, &main_xml, &body_part) {
        profile.version_table = Some(table);
        skipped.push(samples);
    }
    skipped.push(body_part);

    let mut texts = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let xml = if index == 0 {
            main_xml.clone()
        } else {
            props::text_part(&package, part)?
        };
        texts.push(xml);
    }
    let roots = texts
        .iter()
        .map(|xml| parse(xml))
        .collect::<Result<Vec<_>, _>>()?;
    // Only the main document has skipped ranges.
    let kept = |part: usize, element: &Element| {
        part > 0 || !skipped.iter().any(|r| r.contains(&element.span.start))
    };
    let counted: Vec<Vec<Paragraph>> = roots
        .iter()
        .zip(&texts)
        .enumerate()
        .map(|(part, (root, xml))| {
            paragraphs(root, xml)
                .into_iter()
                .filter(|p| kept(part, p.element))
                .collect()
        })
        .collect();

    for (part, (root, xml)) in roots.iter().zip(&texts).enumerate() {
        add_controls(&mut profile, root, xml, |e| kept(part, e));
    }
    for (part, (root, xml)) in roots.iter().zip(&texts).enumerate() {
        add_properties(&mut profile, root, xml, |e| kept(part, e));
    }
    add_placeholders(&mut profile, &counted, &roots, &texts);
    for (paragraphs, xml) in counted.iter().zip(&texts) {
        add_choices(&mut profile, paragraphs, xml);
    }
    Ok(Output {
        value: profile,
        warnings,
    })
}

/// The TPL-16 warning naming the styles that sample paragraphs change, if any.
fn learning_warning(learned: Learned) -> Option<Warning> {
    let mut parts = Vec::new();
    if !learned.styles.is_empty() {
        parts.push(format!(
            "sample paragraphs restyle {} in generated documents (styles_from_samples)",
            learned.styles.join(", ")
        ));
    }
    if !learned.unknown_numbering.is_empty() {
        parts.push(format!(
            "sample numbering {} is not defined and is left out",
            learned.unknown_numbering.join(", ")
        ));
    }
    (!parts.is_empty()).then(|| Warning::new("TPL-16", parts.join("; ")))
}

/// Adds `field` under `key`, or under `key-2`, `key-3`… when the key is taken. A renamed
/// field still reads the front matter key `key`.
fn add(profile: &mut Profile, key: String, mut field: Field) {
    let mut unique = key.clone();
    let mut n = 1;
    while profile.fields.contains_key(&unique) {
        n += 1;
        unique = format!("{key}-{n}");
    }
    if unique != key {
        field.source = Some(key);
    }
    profile.fields.insert(unique, field);
}

fn has_target(profile: &Profile, target: &Target) -> bool {
    profile
        .fields
        .values()
        .any(|f| f.target.as_ref() == Some(target))
}

/// Step 1: content controls with a tag or title, where `kept` accepts them. Date controls
/// give their format.
fn add_controls(profile: &mut Profile, root: &Element, xml: &str, kept: impl Fn(&Element) -> bool) {
    for sdt in root
        .descendants()
        .into_iter()
        .filter(|e| e.name == "w:sdt" && kept(e))
    {
        let Some(name) = control_name(sdt, xml) else {
            continue;
        };
        let target = Target::ContentControl(name.clone());
        if is_checkbox(sdt) || name == BODY_TAG || has_target(profile, &target) {
            continue;
        }
        let format = sdt
            .child("w:sdtPr")
            .and_then(|pr| pr.child("w:date"))
            .and_then(|date| date.child_val(xml, "w:dateFormat"));
        add(
            profile,
            key_of(&name),
            Field {
                target: Some(target),
                format,
                ..Field::default()
            },
        );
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
            add(profile, key_of(&name), field);
        }
    }
}

/// One placeholder found by [`PLACEHOLDER`].
struct Found {
    placeholder: String,
    key: String,
    format: Option<String>,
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
    texts: &[String],
) {
    let mut found: Vec<Found> = Vec::new();
    for (part, paragraphs) in parts.iter().enumerate() {
        for (index, paragraph) in paragraphs.iter().enumerate() {
            if paragraph.scope.control {
                continue;
            }
            for m in PLACEHOLDER.find_iter(&paragraph.text) {
                let placeholder = m.as_str();
                if placeholder == BODY_TEXT {
                    continue;
                }
                let (key, format) = classify(placeholder, || {
                    label_above(&roots[part], &texts[part], paragraph, placeholder)
                        .unwrap_or_else(|| label(paragraphs, index, m.start()))
                });
                found.push(Found {
                    placeholder: placeholder.to_owned(),
                    key,
                    format,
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
                ..Field::default()
            };
            add(profile, f.key.clone(), field);
            if shared {
                break;
            }
        }
    }
}

/// Key and format of a placeholder. `label` gives the text next to it, when needed.
fn classify(placeholder: &str, label: impl FnOnce() -> String) -> (String, Option<String>) {
    if let Some(inner) = placeholder
        .strip_prefix("{{")
        .and_then(|p| p.strip_suffix("}}"))
    {
        return (key_of(inner), None);
    }
    if matches!(placeholder, "TITRE" | "TITLE") {
        return ("title".into(), None);
    }
    if placeholder.len() <= 4 && placeholder.to_lowercase().starts_with("x.y") {
        return ("version".into(), Some(placeholder.to_lowercase()));
    }
    let label = label();
    let format = date_format_of(placeholder);
    let fallback = match (&format, placeholder.strip_prefix('[')) {
        (Some(_), _) => "date",
        (None, Some(inner)) => inner.trim_end_matches(']'),
        _ if is_name(placeholder) => "name",
        (None, None) => "field",
    };
    let key = if label.is_empty() {
        key_of(fallback)
    } else {
        key_of(&label)
    };
    (key, format)
}

/// Whether a placeholder stands for a person's name (`Prénom NOM et rôle`).
fn is_name(placeholder: &str) -> bool {
    placeholder.starts_with("Prénom") || placeholder.starts_with("Firstname")
}

/// The label of a placeholder that is the whole text of its table cell, taken from the
/// cell above it in the same grid column, as in signature columns. The row above must
/// hold no placeholder, and that cell must have text and not span the table width.
fn label_above(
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
    let free = !version_table::cell_texts(above, xml)
        .iter()
        .any(|t| PLACEHOLDER.is_match(t));
    (!text.is_empty() && free && span.len() < width).then(|| clean_label(&text))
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
            column += span;
            (column - span..column, cell)
        })
        .collect()
}

/// The label of the text at `at` in paragraph `index`: the end of the same line before it,
/// else the nearest non-empty cell on its left.
fn label(paragraphs: &[Paragraph], index: usize, at: usize) -> String {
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

/// Step 4: checkbox groups next to a label (TPL-06).
fn add_choices(profile: &mut Profile, paragraphs: &[Paragraph], xml: &str) {
    for group in checkbox::groups(paragraphs, xml) {
        let target = Target::Choice(group.label.clone());
        if has_target(profile, &target) {
            continue;
        }
        let mut checked = group.options.iter().filter(|o| o.checked);
        let default = match (checked.next(), checked.next()) {
            (Some(one), None) => Some(one.label.clone()),
            _ => None,
        };
        let field = Field {
            target: Some(target),
            options: group.options.iter().map(|o| o.label.clone()).collect(),
            default,
            ..Field::default()
        };
        add(profile, key_of(&group.label), field);
    }
}

/// Step 5: the version table, from a header row in English or French outside the replaced
/// `body` (TPL-07). Returns
/// the table settings and the span of its sample rows.
fn detect_version_table(
    root: &Element,
    xml: &str,
    body: &Range<usize>,
) -> Option<(VersionTable, Range<usize>)> {
    let found = version_table::locate(root, xml, |row, cells| {
        !body.contains(&row.span.start) && columns_of(cells).is_some()
    })?;
    let header = version_table::cell_texts(found.header, xml);
    let columns = columns_of(&header)?;
    let samples: Vec<Vec<String>> = found
        .samples
        .iter()
        .map(|row| version_table::cell_texts(row, xml))
        .collect();
    let column = |wanted: HistoryColumn| columns.iter().position(|c| *c == wanted);
    let date_format = column(HistoryColumn::Date)
        .and_then(|i| samples.first()?.get(i))
        .and_then(|text| date_format_of(text));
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
    let rows = match (found.samples.first(), found.samples.last()) {
        (Some(first), Some(last)) => first.span.start..last.span.end,
        _ => found.header.span.end..found.header.span.end,
    };
    let table = VersionTable {
        header,
        columns,
        date_format,
        order,
    };
    Some((table, rows))
}

/// The history column of each header cell, when the row looks like a version table:
/// a version and a date column, no repeats. One unknown cell is taken as the changes.
fn columns_of(cells: &[String]) -> Option<Vec<HistoryColumn>> {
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
/// `MM/AA` → `MM/yy`, `XX juin 2026` → `dd MMMM yyyy`, `01/26` → `MM/yy` (TPL-05).
fn date_format_of(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if let [_, month, _] = words.as_slice()
        && month.chars().all(char::is_alphabetic)
    {
        return Some("dd MMMM yyyy".into());
    }
    let parts: Vec<&str> = text.split(['/', '.', '-']).collect();
    let separators: Vec<char> = text
        .chars()
        .filter(|c| matches!(c, '/' | '.' | '-'))
        .collect();
    let units: &[char] = match (parts.len(), parts.first()?.len()) {
        (3, 4) => &['y', 'M', 'd'],
        (3, _) => &['d', 'M', 'y'],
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
    let reserved = match slug.as_str() {
        "title" | "titre" => "title",
        "subtitle" | "sous-titre" => "subtitle",
        "author" | "authors" | "auteur" | "auteurs" => "author",
        "date" => "date",
        "version" => "version",
        "status" | "statut" | "etat" => "status",
        _ if slug.is_empty() => "field",
        _ => return slug,
    };
    reserved.to_owned()
}

/// French elided articles (`d'`, `qu'`…), with a straight or curly apostrophe.
static ELISION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:qu|[dlnscjmt])['\x{2019}]").expect("valid regex"));

/// A parenthesised plural ending right after its word: `approbateur(s)`, `invité(es)`.
static PLURAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\w)\((e?s)\)").expect("valid regex"));

/// Words trimmed from both ends of a key, in French and English.
const STOP_WORDS: [&str; 20] = [
    "le", "la", "les", "l", "de", "du", "des", "d", "un", "une", "et", "est", "sont", "the", "a",
    "an", "of", "and", "is", "are",
];

/// A readable key or id for a label: lower-case ASCII words joined with `-`, without
/// accents, elided articles, or stop words at either end (SPEC §10). A parenthesised
/// plural joins its word. A label made only of stop words keeps all its words.
pub(crate) fn slug(text: &str) -> String {
    let lower: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect();
    let lower = ELISION.replace_all(&lower, " ");
    let lower = PLURAL.replace_all(&lower, "$1$2");
    let plain: String = lower
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let content = |word: &&str| !STOP_WORDS.contains(word);
    let kept = match (
        words.iter().position(content),
        words.iter().rposition(content),
    ) {
        (Some(first), Some(last)) => &words[first..=last],
        _ => &words[..],
    };
    kept.join("-")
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
        assert_eq!(date_format_of("Libre"), None);
    }

    #[test]
    fn keys_are_slugs_with_reserved_names() {
        assert_eq!(key_of("Date d'application"), "date-application");
        assert_eq!(key_of("Titre"), "title");
        assert_eq!(key_of("Statut :"), "status");
        assert_eq!(key_of("!!"), "field");
    }

    #[test]
    fn slug_drops_elisions_plurals_and_edge_stop_words() {
        for (label, expected) in [
            ("Date d'applicabilité", "date-applicabilite"),
            ("Date d\u{2019}applicabilité", "date-applicabilite"),
            ("Propriétaire du document", "proprietaire-du-document"),
            ("Approbateur(s)", "approbateurs"),
            ("Contributeur(es) :", "contributeures"),
            ("est la propriété d'", "propriete"),
            ("est la propriété d\u{2019}", "propriete"),
            ("Qu'il s'agit de l\u{2019}objet", "il-agit-de-objet"),
            ("The owner of the document", "owner-of-the-document"),
            ("Name and role", "name-and-role"),
            ("Aujourd'hui", "aujourd-hui"),
            ("de la", "de-la"),
            ("The", "the"),
            ("", ""),
        ] {
            assert_eq!(slug(label), expected, "{label}");
        }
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
