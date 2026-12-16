//! Front matter of a Markdown document and field value resolution (SPEC §6.2).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_saphyr::granit_parser::{Event, Options as ParserOptions, Parser, ScalarStyle, StrInput};

use crate::message;
use crate::profile::{DefaultDates, Field, FieldDefault, Options, Profile, Target};
use crate::theme::Part;
use crate::warning::Location;
use crate::{Error, Output, Warning};

/// The YAML block at the top of a Markdown document.
///
/// Reserved keys are typed fields. Text values stay strings exactly as written,
/// so `version: 1.10` stays `"1.10"` (FMT-01). Dates stay as written: ISO `YYYY-MM-DD`,
/// or a form [`read_date`] accepts (FMT-07).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrontMatter {
    /// Document title.
    pub title: Option<String>,
    /// Document subtitle.
    pub subtitle: Option<String>,
    /// Authors. YAML accepts a single string or a list (FMT-06).
    pub author: Vec<String>,
    /// Document date, as written: ISO `YYYY-MM-DD` or a form [`read_date`] accepts.
    pub date: Option<String>,
    /// Document version, e.g. `1.2`. Always emitted quoted (FMT-01).
    pub version: Option<String>,
    /// Document status, e.g. `Validé`.
    pub status: Option<String>,
    /// Language tag for Word proofing and month names, e.g. `fr-FR`.
    pub lang: Option<String>,
    /// Id of the profile to convert with.
    pub profile: Option<String>,
    /// Insert a table of contents.
    pub toc: Option<bool>,
    /// Version history, in the order written.
    pub history: Vec<HistoryEntry>,
    /// Per-document tool options; they override the profile options.
    pub formwork: Options,
    /// The built-in theme `formwork: theme` names, to convert without a profile (V4-D12),
    /// as written: an id Formwork does not ship fails at conversion. A document option
    /// only, so it is not one of the profile [`Options`].
    pub theme: Option<String>,
    /// The part that makes the PDF, `formwork: pdf: word | theme` (V4-D12): `theme` asks
    /// for the PDF of the theme, `word` for the one of the Word template. A document option
    /// only; Formwork 4.0 drops the key with FMT-05, where `pdf_engine: theme` would fail.
    pub pdf: Option<Part>,
    /// Every other key, in source order. Kept through the round trip (FMT-05).
    pub custom: Vec<(String, Value)>,
}

/// One entry of the `history` list, i.e. one row of the version table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryEntry {
    /// Version string, e.g. `1.0`.
    pub version: String,
    /// Date of the version, as written: ISO `YYYY-MM-DD` or a form [`read_date`] accepts.
    pub date: String,
    /// Author of the change.
    pub author: Option<String>,
    /// Description of the change.
    pub changes: Option<String>,
}

/// A custom front matter value. Scalars keep their source text (FMT-01).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Any scalar: string, number, boolean or date, as written.
    Scalar(String),
    /// A YAML sequence.
    List(Vec<Value>),
    /// A YAML mapping, in source order.
    Map(Vec<(String, Value)>),
}

/// A profile field resolved to the text to put into the template.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedField {
    /// Field key in the profile, e.g. `title`.
    pub key: String,
    /// Where the text goes in the template.
    pub target: Target,
    /// Final text, formatted with the field's date or version format. The values of a
    /// `multiple` field are joined as its `join` says: one per line (`\n`) or with `, `.
    pub text: String,
    /// The values of the field, each formatted, in order, before typography: the one
    /// value of a field (none when it is empty), or each value of a `multiple` field. A
    /// `choice:` group checks a box for each (TPL-41).
    pub values: Vec<String>,
}

/// Splits a Markdown document into its front matter and the body that follows.
///
/// Only a block at the very top counts (FMT-04). Strips a BOM (ENC-01), tolerates
/// leading blank lines (FMT-03) and ignores TOML front matter (FMT-08), with warnings.
/// A document without front matter gives an empty [`FrontMatter`] and the whole text as body.
pub fn parse(markdown: &str) -> Result<Output<(FrontMatter, &str)>, Error> {
    let mut warnings = Vec::new();
    let text = markdown.strip_prefix('\u{feff}').unwrap_or(markdown);
    let blank_len = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty())
        .map(str::len)
        .sum();
    let rest = &text[blank_len..];
    let without_front_matter = |warnings| {
        Ok(Output {
            value: (FrontMatter::default(), text),
            warnings,
        })
    };

    let mut lines = rest.split_inclusive('\n');
    match lines.next().map(str::trim_end) {
        Some("---") => {}
        Some("+++") => {
            warnings.push(Warning::new(message::fmt_08_toml()).at(Location::Line(1)));
            return without_front_matter(warnings);
        }
        _ => return without_front_matter(warnings),
    }

    let opening_len = rest.find('\n').map_or(rest.len(), |i| i + 1);
    let mut offset = opening_len;
    let mut closing = None;
    for line in lines {
        if matches!(line.trim_end(), "---" | "...") {
            closing = Some((offset, offset + line.len()));
            break;
        }
        offset += line.len();
    }
    // An unclosed block is a thematic break, not front matter.
    let Some((yaml_end, body_start)) = closing else {
        return without_front_matter(warnings);
    };

    if blank_len > 0 {
        warnings.push(Warning::new(message::fmt_03_blank_lines()).at(Location::Line(1)));
    }
    let front_matter = from_yaml(&rest[opening_len..yaml_end], &mut warnings)?;
    Ok(Output {
        value: (front_matter, &rest[body_start..]),
        warnings,
    })
}

/// Writes `front_matter` into `markdown` in place of its current front matter (SPEC §6.2).
///
/// Only the top-level keys whose value changes are rewritten. A changed key gets new value
/// lines, keeping its end-of-line comment when the old and new values fit on one line. A
/// new key goes at the end. New `history` entries follow the last one, in its flow
/// (`- { … }`) or block style, an edited one is rewritten in that style, a removed one
/// loses its lines, and a new `history` is written in flow style. Every other
/// line, comments and line endings included, stays byte for byte, and so does the body.
/// When the layout cannot be patched safely, e.g. a `history` written as a flow sequence,
/// the whole front matter is rendered again with an FMT-09 warning.
pub fn update(markdown: &str, front_matter: &FrontMatter) -> Result<Output<String>, Error> {
    let (old, body) = parse(markdown)?.value;
    let head = &markdown[..markdown.len() - body.len()];
    // A document without front matter has a head without line breaks: use the body's.
    let source = if head.contains('\n') { head } else { markdown };
    let eol = line_ending(source);
    let patched = patch(head, &old, front_matter, eol).map(|head| head + body);
    if let Some(text) = patched.filter(|text| reads_as(text, front_matter, body)) {
        return Ok(Output {
            value: text,
            warnings: Vec::new(),
        });
    }
    Ok(Output {
        value: with_eol(&front_matter.render(), eol) + body,
        warnings: vec![Warning::new(message::fmt_09_rewritten())],
    })
}

/// Whether `text` parses to `front_matter` followed by `body`.
fn reads_as(text: &str, front_matter: &FrontMatter, body: &str) -> bool {
    parse(text).is_ok_and(|out| out.value.0 == *front_matter && out.value.1 == body)
}

/// `head`, the document up to and with the closing delimiter of its front matter (or its
/// BOM when it has none), rewritten from `old` to `new` as [`update`] describes. `None`
/// when its layout cannot be patched safely.
fn patch(head: &str, old: &FrontMatter, new: &FrontMatter, eol: &str) -> Option<String> {
    let (opening, yaml, closing) = match delimiters(head) {
        Some((open, close)) => (
            head[..open].to_string(),
            &head[open..close],
            head[close..].to_string(),
        ),
        None if *new == FrontMatter::default() => return Some(head.to_string()),
        None => (format!("{head}---{eol}"), "", format!("---{eol}")),
    };
    let lines: Vec<&str> = yaml.split_inclusive('\n').collect();
    let mut starts: Vec<(String, usize)> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let content = line.trim_end();
        let continues = content.is_empty()
            || content.starts_with([' ', '\t', '#'])
            || content == "-"
            || content.starts_with("- ");
        if !continues {
            starts.push((top_level_key(content)?, index));
        }
    }
    // Patch only when every key was found on its own line, as the parser reads them.
    let parsed: Vec<String> = match read_document(yaml).ok()? {
        None => Vec::new(),
        Some(Value::Map(entries)) => entries.into_iter().map(|(key, _)| key).collect(),
        Some(_) => return None,
    };
    if !starts.iter().map(|(key, _)| key).eq(parsed.iter()) {
        return None;
    }

    let old_blocks = old.blocks();
    let new_blocks = new.blocks();
    let yaml_of = |blocks: &[(String, String)], key: &str| {
        blocks
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, yaml)| yaml.clone())
    };
    let mut out = opening;
    out.push_str(&lines[..starts.first().map_or(lines.len(), |s| s.1)].concat());
    for (n, (key, start)) in starts.iter().enumerate() {
        let next = starts.get(n + 1).map_or(lines.len(), |s| s.1);
        // Blank lines and comments after a value belong to what follows.
        let end = (start + 1..next)
            .rev()
            .find(|&i| !is_gap(lines[i]))
            .map_or(start + 1, |i| i + 1);
        let value = &lines[*start..end];
        let new_yaml = yaml_of(&new_blocks, key);
        if key == "history" && old.history != new.history {
            out.push_str(&history_patch(value, &old.history, &new.history, eol)?);
        } else if new_yaml == yaml_of(&old_blocks, key) {
            out.push_str(&value.concat());
        } else {
            out.push_str(&replaced(value, &new_yaml.unwrap_or_default(), eol));
        }
        out.push_str(&lines[end..next].concat());
    }
    for (key, yaml) in &new_blocks {
        if !starts.iter().any(|(name, _)| name == key) {
            let yaml = match key.as_str() {
                "history" => history_block(&new.history, true),
                _ => yaml.clone(),
            };
            out.push_str(&with_eol(&yaml, eol));
        }
    }
    out.push_str(&closing);
    Some(out)
}

/// The end of the opening `---` line and the start of the closing line in `head`, the
/// document up to and with its closing delimiter. `None` when `head` holds no block.
fn delimiters(head: &str) -> Option<(usize, usize)> {
    let blank = |c: char| c == '\u{feff}' || c.is_whitespace();
    let start = head.len() - head.trim_start_matches(blank).len();
    let open = start + head[start..].find('\n')? + 1;
    let close = head.strip_suffix('\n').unwrap_or(head).rfind('\n')? + 1;
    (close >= open).then_some((open, close))
}

/// The key of a `key: value` line that starts at column 0, without its quotes.
fn top_level_key(line: &str) -> Option<String> {
    let (key, rest) = match line.chars().next()? {
        quote @ ('"' | '\'') => {
            let end = 1 + line[1..].find(quote)?;
            (&line[1..end], line[end + 1..].trim_start())
        }
        _ => {
            let (colon, _) = line.char_indices().find(|&(i, c)| {
                c == ':' && (line[i + 1..].is_empty() || line[i + 1..].starts_with([' ', '\t']))
            })?;
            (line[..colon].trim_end(), &line[colon..])
        }
    };
    let after = rest.strip_prefix(':')?;
    (after.is_empty() || after.starts_with([' ', '\t'])).then(|| key.to_string())
}

/// A blank line or a comment line.
fn is_gap(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with('#')
}

/// The new value lines of a key whose old value lines are `old`. A one-line value keeps
/// the comment that ended the old one.
fn replaced(old: &[&str], yaml: &str, eol: &str) -> String {
    let yaml = with_eol(yaml, eol);
    match (old, old.first().and_then(|line| trailing_comment(line))) {
        ([_], Some(comment)) if yaml.lines().count() == 1 => {
            format!("{}{comment}{eol}", yaml.trim_end())
        }
        _ => yaml,
    }
}

/// The comment that ends a one-line `key: value`, with the spaces before it.
fn trailing_comment(line: &str) -> Option<&str> {
    let line = line.trim_end();
    let value = read_document(line).ok()?;
    let at = line
        .match_indices('#')
        .map(|(i, _)| i)
        .filter(|&i| line[..i].ends_with([' ', '\t']))
        .find(|&i| read_document(&line[..i]).ok().as_ref() == Some(&value))?;
    Some(&line[line[..at].trim_end().len()..])
}

/// The `history` value lines `lines` rewritten from `old` to `new` entries (FMT-09).
///
/// Blank and comment lines above an entry go with it. An entry of `old` that `new` keeps
/// keeps its lines. An entry with the version of one that `new` drops, else in its place
/// between the same kept neighbours, is that entry edited: only its changed keys are
/// rewritten, and its comments and blank lines stay. A dropped entry leaves its comment
/// lines. Any other entry is written in the style and indentation of the last one
/// (entries added or moved, e.g. from the version table, WRD-11). `None` when the entries
/// are not a block sequence.
fn history_patch(
    lines: &[&str],
    old: &[HistoryEntry],
    new: &[HistoryEntry],
    eol: &str,
) -> Option<String> {
    if old.is_empty() {
        return Some(with_eol(&history_block(new, true), eol));
    }
    let (key_line, rest) = lines.split_first()?;
    if new.is_empty() {
        // The key goes, its comment lines stay.
        return Some(
            rest.iter()
                .filter(|line| is_comment(line))
                .copied()
                .collect(),
        );
    }
    let inline = key_line.trim_end().split_once(':')?.1.trim_start();
    if !(inline.is_empty() || inline.starts_with('#')) {
        return None;
    }
    let dash = indent(rest.iter().find(|line| !is_gap(line))?);
    let starts: Vec<usize> = (0..rest.len())
        .filter(|&i| indent(rest[i]) == dash && rest[i][dash..].starts_with('-'))
        .collect();
    if starts.len() != old.len() {
        return None;
    }
    let style = EntryStyle::of(rest[*starts.last()?], dash);
    // The lines of each old entry, and the blank and comment lines above it.
    let ends: Vec<usize> = (0..old.len())
        .map(|n| {
            let next = starts.get(n + 1).map_or(rest.len(), |&e| e);
            (starts[n]..next)
                .rev()
                .find(|&i| !is_gap(rest[i]))
                .map_or(starts[n] + 1, |i| i + 1)
        })
        .collect();
    let above = |n: usize| &rest[if n == 0 { starts[0] } else { ends[n - 1] }..starts[n]];
    let span = |n: usize| &rest[starts[n]..ends[n]];

    // The old entry each new one keeps, then the one it edits.
    let mut used = vec![false; old.len()];
    let mut kept = vec![None; new.len()];
    for (k, entry) in new.iter().enumerate() {
        kept[k] = (0..old.len()).find(|&n| !used[n] && old[n] == *entry);
        if let Some(n) = kept[k] {
            used[n] = true;
        }
    }
    let mut source = kept.clone();
    for k in 0..new.len() {
        if source[k].is_some() {
            continue;
        }
        let after = kept[..k].iter().rev().find_map(|n| *n);
        let before = kept[k + 1..].iter().find_map(|n| *n);
        let same_version = (0..old.len()).find(|&n| !used[n] && old[n].version == new[k].version);
        source[k] = same_version.or_else(|| {
            (0..old.len())
                .find(|&n| !used[n] && after.is_none_or(|a| n > a) && before.is_none_or(|b| n < b))
        });
        if let Some(n) = source[k] {
            used[n] = true;
        }
    }

    let mut out = format!("{key_line}{}", rest[..starts[0]].concat());
    let mut dropped: Vec<usize> = (0..old.len()).filter(|&n| !used[n]).collect();
    let mut drop_before = |n: usize, out: &mut String| {
        for d in dropped.extract_if(.., |d| *d < n) {
            let lines = above(d).iter().chain(span(d));
            out.extend(lines.filter(|line| is_comment(line)).copied());
        }
    };
    for (k, entry) in new.iter().enumerate() {
        match (kept[k], source[k]) {
            (Some(n), _) => {
                drop_before(n, &mut out);
                out.push_str(&above(n).concat());
                out.push_str(&span(n).concat());
            }
            (None, Some(n)) => {
                drop_before(n, &mut out);
                out.push_str(&above(n).concat());
                let own = EntryStyle::of(rest[starts[n]], dash);
                out.push_str(&edited_entry(span(n), entry, &own, eol));
            }
            (None, None) => out.push_str(&with_eol(&history_entry(entry, &style), eol)),
        }
    }
    drop_before(old.len(), &mut out);
    Some(out)
}

/// How the entries of a `history` list are written: flow (`- { … }`) or block, with the
/// dash at `dash` spaces and the keys of a block entry at `keys` spaces.
struct EntryStyle {
    flow: bool,
    dash: usize,
    keys: usize,
}

impl EntryStyle {
    /// The style of the entry whose first line, with its dash at `dash` spaces, is `line`.
    fn of(line: &str, dash: usize) -> Self {
        let after_dash = line[dash + 1..].trim_end();
        EntryStyle {
            flow: after_dash.trim_start().starts_with('{'),
            dash,
            keys: dash + 1 + after_dash.len() - after_dash.trim_start_matches(' ').len(),
        }
    }
}

/// The lines of a `history` entry rewritten as `entry`: each key line whose value changed
/// is replaced, keeping its end-of-line comment, a key now empty goes, and a new key is
/// added after the others. Comment and blank lines stay. An entry whose keys cannot be
/// told apart line by line is written again whole, followed by its comment lines.
fn edited_entry(lines: &[&str], entry: &HistoryEntry, style: &EntryStyle, eol: &str) -> String {
    let patched = if style.flow {
        (lines.len() == 1).then(|| replaced(lines, &history_entry(entry, style), eol))
    } else {
        patched_block_entry(lines, entry, style, eol)
    };
    patched.unwrap_or_else(|| {
        let comments = lines[1..].iter().filter(|line| is_comment(line)).copied();
        with_eol(&history_entry(entry, style), eol) + &comments.collect::<String>()
    })
}

/// The block entry `lines` patched to `entry` key by key, as [`edited_entry`] says.
/// `None` when a value spans several lines or the first key would go.
fn patched_block_entry(
    lines: &[&str],
    entry: &HistoryEntry,
    style: &EntryStyle,
    eol: &str,
) -> Option<String> {
    let mut fields = entry_fields(entry, false);
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if is_gap(line) {
            out.push_str(line);
            continue;
        }
        let start = if i == 0 {
            let after = &line[style.dash + 1..];
            style.dash + 1 + after.len() - after.trim_start().len()
        } else if indent(line) == style.keys {
            style.keys
        } else {
            return None;
        };
        let content = line[start..].trim_end();
        let key = top_level_key(content)?;
        match fields.iter().position(|(name, _)| *name == key) {
            Some(at) => {
                let (_, field) = fields.remove(at);
                if read_document(&field).ok() == read_document(content).ok() {
                    out.push_str(line);
                } else {
                    out.push_str(&line[..start]);
                    out.push_str(&replaced(&[content], &format!("{field}\n"), eol));
                }
            }
            // Gone from the entry: its line goes, unless it carries the dash.
            None if ["version", "date", "author", "changes"].contains(&key.as_str()) => {
                if i == 0 {
                    return None;
                }
            }
            None => out.push_str(line),
        }
    }
    for (_, field) in fields {
        out.push_str(&format!("{}{field}{eol}", " ".repeat(style.keys)));
    }
    Some(out)
}

/// The number of spaces that start `line`.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A comment line.
fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// `text` with each lone CR, the line ending of classic Mac OS, as LF; CRLF stays
/// (ENC-02). CommonMark reads a lone CR as a line ending, but the front matter and the
/// source blocks are found by LF, so a Markdown file is read through this.
pub fn lone_cr_as_lf(text: String) -> String {
    if !text.contains('\r') {
        return text;
    }
    let mut lines = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() != Some(&'\n') => lines.push('\n'),
            c => lines.push(c),
        }
    }
    lines
}

/// The line ending `text` uses: `\r\n` when it holds one, else `\n` (ENC-02).
pub fn line_ending(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// `text` with its `\n` line endings replaced by `eol`.
fn with_eol(text: &str, eol: &str) -> String {
    text.replace('\n', eol)
}

/// Builds a [`FrontMatter`] from the YAML between the delimiters.
fn from_yaml(yaml: &str, warnings: &mut Vec<Warning>) -> Result<FrontMatter, Error> {
    let entries = match read_document(yaml)? {
        None => return Ok(FrontMatter::default()),
        Some(Value::Map(entries)) => entries,
        Some(_) => return Err(bad("front matter must be a mapping")),
    };
    let mut fm = FrontMatter::default();
    for (key, value) in entries {
        match key.as_str() {
            "title" => fm.title = Some(scalar(&key, value)?),
            "subtitle" => fm.subtitle = Some(scalar(&key, value)?),
            "author" => fm.author = authors(value)?,
            "date" => fm.date = Some(scalar(&key, value)?),
            "version" => fm.version = Some(scalar(&key, value)?),
            "status" => fm.status = Some(scalar(&key, value)?),
            "lang" => fm.lang = Some(scalar(&key, value)?),
            "profile" => fm.profile = Some(scalar(&key, value)?),
            "toc" => fm.toc = Some(boolean(&key, value)?),
            "history" => fm.history = history(value, warnings)?,
            "formwork" => {
                let block = formwork_block(value, warnings)?;
                (fm.formwork, fm.theme, fm.pdf) = (block.options, block.theme, block.pdf);
            }
            _ => fm.custom.push((key, value)),
        }
    }
    Ok(fm)
}

fn bad(message: impl std::fmt::Display) -> Error {
    Error::FrontMatter(message.to_string())
}

/// Reads the first YAML document as a tree whose scalars keep their source text (FMT-01).
///
/// Aliases and merge keys (`<<: *base`) are resolved, and a plain null (`~`, `null` or
/// nothing) reads as an empty scalar: no value (FMT-01).
fn read_document(yaml: &str) -> Result<Option<Value>, Error> {
    // serde-saphyr's default features turn comment events on; front matter has no use for them.
    let mut options = ParserOptions::default();
    options.set_emit_comments(false);
    let mut reader = Reader {
        events: Parser::new_from_str_with_options(yaml, options),
        anchors: HashMap::new(),
        nodes: 0,
    };
    loop {
        match reader.next()? {
            Some(Event::StreamStart | Event::DocumentStart(..)) => {}
            None | Some(Event::StreamEnd) => return Ok(None),
            Some(first) => return reader.node(first).map(Some),
        }
    }
}

/// The most nodes a front matter may hold once its aliases are expanded. A real one holds a
/// few dozen; the budget stops nested aliases from growing exponentially (FMT-01).
const MAX_NODES: usize = 10_000;

/// The YAML events of a front matter, with the values of the anchors met so far.
struct Reader<'a> {
    events: Parser<'a, StrInput<'a>>,
    /// Each anchor's value and its number of nodes.
    anchors: HashMap<usize, (Value, usize)>,
    /// The nodes built so far, each alias counting as many as its value holds.
    nodes: usize,
}

impl<'a> Reader<'a> {
    fn next(&mut self) -> Result<Option<Event<'a>>, Error> {
        self.events
            .next()
            .map(|item| item.map(|(event, _)| event).map_err(bad))
            .transpose()
    }

    /// Like [`Reader::next`], but the stream must not end here.
    fn expect(&mut self) -> Result<Event<'a>, Error> {
        self.next()?
            .ok_or_else(|| bad("unexpected end of front matter"))
    }

    /// Counts `nodes` more nodes against [`MAX_NODES`].
    fn count(&mut self, nodes: usize) -> Result<(), Error> {
        self.nodes += nodes;
        if self.nodes > MAX_NODES {
            return Err(bad(format!(
                "FMT-01: the YAML aliases expand to more than {MAX_NODES} values"
            )));
        }
        Ok(())
    }

    /// The node `first` starts, an alias replaced by the value of its anchor.
    fn node(&mut self, first: Event<'a>) -> Result<Value, Error> {
        let start = self.nodes;
        if let Event::Alias(anchor) = first {
            let size = self
                .anchors
                .get(&anchor)
                .map(|(_, size)| *size)
                .ok_or_else(|| bad("a YAML alias names no anchor"))?;
            // Count before cloning, so the budget bounds the expansion.
            self.count(size)?;
            return Ok(self.anchors[&anchor].0.clone());
        }
        self.count(1)?;
        let (value, anchor) = match first {
            Event::Scalar(text, style, anchor, tag) => {
                let null = style == ScalarStyle::Plain
                    && tag.is_none()
                    && matches!(text.as_ref(), "" | "~" | "null" | "Null" | "NULL");
                let text = if null {
                    String::new()
                } else {
                    text.into_owned()
                };
                (Value::Scalar(text), anchor)
            }
            Event::SequenceStart(_, anchor, _) => {
                let mut items = Vec::new();
                loop {
                    match self.expect()? {
                        Event::SequenceEnd => break,
                        event => items.push(self.node(event)?),
                    }
                }
                (Value::List(items), anchor)
            }
            Event::MappingStart(_, anchor, _) => (self.mapping()?, anchor),
            other => return Err(bad(format!("unsupported YAML construct: {other:?}"))),
        };
        if anchor != 0 {
            self.anchors
                .insert(anchor, (value.clone(), self.nodes - start));
        }
        Ok(value)
    }

    /// The entries of a mapping, up to its end. A merge key `<<` brings in, at its place,
    /// the entries of the mapping it names, or of each mapping of a list, the first one
    /// winning, unless the mapping sets them itself.
    fn mapping(&mut self) -> Result<Value, Error> {
        let mut entries = Vec::new();
        loop {
            let key = match self.expect()? {
                Event::MappingEnd => break,
                Event::Scalar(text, ScalarStyle::Plain, 0, None) if text == "<<" => {
                    let first = self.expect()?;
                    let merged = match self.node(first)? {
                        Value::Map(merged) => merged,
                        Value::List(maps) => maps
                            .into_iter()
                            .map(|map| match map {
                                Value::Map(merged) => Ok(merged),
                                _ => Err(bad("a merge key `<<` takes mappings")),
                            })
                            .collect::<Result<Vec<_>, _>>()?
                            .concat(),
                        Value::Scalar(_) => return Err(bad("a merge key `<<` takes mappings")),
                    };
                    entries.extend(merged.into_iter().map(|(key, value)| (key, value, true)));
                    continue;
                }
                event => match self.node(event)? {
                    Value::Scalar(key) => key,
                    _ => return Err(bad("mapping keys must be scalars")),
                },
            };
            let first = self.expect()?;
            entries.push((key, self.node(first)?, false));
        }
        let own: HashSet<String> = entries
            .iter()
            .filter(|(_, _, merged)| !merged)
            .map(|(key, _, _)| key.clone())
            .collect();
        let mut taken = HashSet::new();
        Ok(Value::Map(
            entries
                .into_iter()
                .filter(|(key, _, merged)| {
                    !merged || (!own.contains(key) && taken.insert(key.clone()))
                })
                .map(|(key, value, _)| (key, value))
                .collect(),
        ))
    }
}

fn scalar(key: &str, value: Value) -> Result<String, Error> {
    match value {
        Value::Scalar(text) => Ok(text),
        _ => Err(bad(format!("`{key}` must be a single value"))),
    }
}

fn boolean(key: &str, value: Value) -> Result<bool, Error> {
    match scalar(key, value)?.to_ascii_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(bad(format!("`{key}` must be true or false"))),
    }
}

/// `author` is a string or a list of strings (FMT-06).
fn authors(value: Value) -> Result<Vec<String>, Error> {
    match value {
        Value::List(items) => items
            .into_iter()
            .map(|item| scalar("author", item))
            .collect(),
        single => Ok(vec![scalar("author", single)?]),
    }
}

fn history(value: Value, warnings: &mut Vec<Warning>) -> Result<Vec<HistoryEntry>, Error> {
    let Value::List(items) = value else {
        return Err(bad("`history` must be a list"));
    };
    let mut entries = Vec::new();
    for item in items {
        let Value::Map(fields) = item else {
            return Err(bad("each `history` entry must be a mapping"));
        };
        let mut entry = HistoryEntry::default();
        let mut has_version = false;
        for (key, value) in fields {
            match key.as_str() {
                "version" => {
                    entry.version = scalar("history.version", value)?;
                    has_version = true;
                }
                "date" => entry.date = scalar("history.date", value)?,
                "author" => entry.author = Some(scalar("history.author", value)?),
                "changes" => entry.changes = Some(scalar("history.changes", value)?),
                _ => warnings.push(Warning::new(message::fmt_05_history_key(key))),
            }
        }
        if !has_version {
            return Err(bad("each `history` entry needs a `version`"));
        }
        entries.push(entry);
    }
    Ok(entries)
}

/// The keys of [`Options`], used to report unknown keys under `formwork:`.
const OPTION_KEYS: [&str; 13] = [
    "first_h1",
    "strip_heading_numbers",
    "date_format",
    "code_theme",
    "pdf_engine",
    "author_separator",
    "styles_from_samples",
    "thematic_break",
    "page_break_after_toc",
    "toc_update_on_open",
    "clean_file_names",
    "math",
    "mermaid",
];

/// The `formwork:` key that names a built-in theme, beside the [`Options`].
const THEME_KEY: &str = "theme";
/// The `formwork:` key that names the part making the PDF, beside the [`Options`].
const PDF_KEY: &str = "pdf";

/// The `formwork:` block of a front matter.
struct FormworkBlock {
    options: Options,
    theme: Option<String>,
    pdf: Option<Part>,
}

/// Reads `formwork:`: the typed [`Options`], through YAML written back, the theme and the
/// PDF part. Unknown keys are dropped with a warning (FMT-05). A `pdf_engine` that asks for
/// the theme (`theme`, or `typst` as 4.0 spelled it) is dropped with a warning (FMT-12):
/// Formwork 4.0 cannot read `theme` there, and the document asks with `pdf: theme`. So is
/// `onlyoffice`, which 4.9 cannot read there: the conversion chooses that engine.
fn formwork_block(value: Value, warnings: &mut Vec<Warning>) -> Result<FormworkBlock, Error> {
    let Value::Map(mut entries) = value else {
        return Err(bad("`formwork` must be a mapping"));
    };
    let mut take = |key: &str| match entries.iter().position(|(name, _)| name == key) {
        Some(index) => scalar(key, entries.remove(index).1).map(Some),
        None => Ok(None),
    };
    let theme = take(THEME_KEY)?;
    let pdf = match take(PDF_KEY)?.as_deref() {
        None => None,
        Some("word") => Some(Part::Word),
        Some("theme") => Some(Part::Theme),
        Some(other) => {
            return Err(bad(format!(
                "`formwork: pdf` is word or theme, not {other:?}"
            )));
        }
    };
    entries.retain(|(key, value)| match value {
        Value::Scalar(engine)
            if key == "pdf_engine"
                && ["theme", "typst", "onlyoffice"].contains(&engine.as_str()) =>
        {
            let text = if engine == "onlyoffice" {
                message::fmt_12_onlyoffice_engine()
            } else {
                message::fmt_12_theme_engine(engine)
            };
            warnings.push(Warning::new(text));
            false
        }
        _ => true,
    });
    for (key, _) in entries
        .iter()
        .filter(|(key, _)| !OPTION_KEYS.contains(&key.as_str()))
    {
        warnings.push(Warning::new(message::fmt_05_formwork_key(key)));
    }
    let mut yaml = String::new();
    write_map(&entries, 0, &mut yaml);
    Ok(FormworkBlock {
        options: serde_saphyr::from_str(&yaml).map_err(bad)?,
        theme,
        pdf,
    })
}

impl FrontMatter {
    /// Renders the front matter block with its `---` delimiters, or `""` when it is empty.
    ///
    /// Reserved keys come first, then custom keys. Values are quoted when needed (FMT-02).
    pub fn render(&self) -> String {
        let out: String = self.blocks().into_iter().map(|(_, yaml)| yaml).collect();
        if out.is_empty() {
            out
        } else {
            format!("---\n{out}---\n")
        }
    }

    /// Each top-level key with its YAML lines, in [`render`](Self::render) order.
    fn blocks(&self) -> Vec<(String, String)> {
        let line = |key: &str, value: String| (key.to_string(), format!("{key}: {value}\n"));
        let text = |key: &str, value: &Option<String>| {
            value
                .as_deref()
                .map(|value| line(key, quote_if_needed(value)))
        };
        let author = match self.author.as_slice() {
            [] => None,
            [one] => Some(line("author", quote_if_needed(one))),
            many => {
                let mut yaml = "author:\n".to_string();
                for author in many {
                    yaml.push_str(&format!("  - {}\n", quote_if_needed(author)));
                }
                Some(("author".to_string(), yaml))
            }
        };
        let options = (self.formwork != Options::default()).then(|| {
            serde_saphyr::to_string(&self.formwork)
                .expect("options hold only strings, bools and enums")
        });
        let theme = self
            .theme
            .as_deref()
            .map(|theme| format!("{THEME_KEY}: {}\n", quote_if_needed(theme)));
        let pdf = self.pdf.map(|part| {
            let part = match part {
                Part::Word => "word",
                Part::Theme => "theme",
            };
            format!("{PDF_KEY}: {part}\n")
        });
        let extra: Vec<String> = theme.into_iter().chain(pdf).collect();
        let formwork = (options.is_some() || !extra.is_empty()).then(|| {
            let mut yaml = "formwork:\n".to_string();
            for option in options.iter().chain(&extra).flat_map(|text| text.lines()) {
                yaml.push_str(&format!("  {option}\n"));
            }
            ("formwork".to_string(), yaml)
        });
        let history = (!self.history.is_empty())
            .then(|| ("history".to_string(), history_block(&self.history, false)));
        let mut blocks: Vec<(String, String)> = [
            text("title", &self.title),
            text("subtitle", &self.subtitle),
            author,
            text("date", &self.date),
            self.version.as_deref().map(|v| line("version", quote(v))),
            text("status", &self.status),
            text("lang", &self.lang),
            text("profile", &self.profile),
            self.toc.map(|toc| line("toc", toc.to_string())),
            history,
            formwork,
        ]
        .into_iter()
        .flatten()
        .collect();
        for entry in &self.custom {
            let mut yaml = String::new();
            write_map(std::slice::from_ref(entry), 0, &mut yaml);
            blocks.push((entry.0.clone(), yaml));
        }
        blocks
    }

    /// Sets a key to a single value, as an explicit value entered by the user (SPEC §6.2).
    ///
    /// Reserved keys get their typed field (`author` becomes a one-item list, `toc`
    /// must be `true` or `false`). Other keys replace a custom key in place or are
    /// appended. `history` and `formwork` hold structures, so they cannot be set.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), Error> {
        let text = Some(value.to_string());
        match key {
            "title" => self.title = text,
            "subtitle" => self.subtitle = text,
            "author" => self.author = vec![value.to_string()],
            "date" => self.date = text,
            "version" => self.version = text,
            "status" => self.status = text,
            "lang" => self.lang = text,
            "profile" => self.profile = text,
            "toc" => self.toc = Some(boolean(key, Value::Scalar(value.to_string()))?),
            "history" | "formwork" => return Err(bad(format!("`{key}` cannot be set to a value"))),
            _ => match self.custom.iter_mut().find(|(name, _)| name == key) {
                Some((_, existing)) => *existing = Value::Scalar(value.to_string()),
                None => self
                    .custom
                    .push((key.to_string(), Value::Scalar(value.to_string()))),
            },
        }
        Ok(())
    }

    /// Sets a key to a list, e.g. authors read back from Word (FMT-06). `author` takes the
    /// list and a custom key becomes a YAML list. `title`, `subtitle` and `status` hold one
    /// text, which takes the items one per line, so they stay apart (TPL-41). Several items
    /// for a key that [cannot hold them](holds_several) are an error.
    pub fn set_list(&mut self, key: &str, items: Vec<String>) -> Result<(), Error> {
        check_value_count(key, items.len())?;
        match key {
            "author" => {
                self.author = items;
                return Ok(());
            }
            "title" | "subtitle" | "status" => return self.set(key, &items.join("\n")),
            _ => {}
        }
        self.set(key, &items.join(", "))?;
        if let Some((_, value)) = self.custom.iter_mut().find(|(name, _)| name == key) {
            *value = Value::List(items.into_iter().map(Value::Scalar).collect());
        }
        Ok(())
    }

    /// Removes a key, e.g. a field emptied in Word. A missing key is fine.
    pub fn remove(&mut self, key: &str) {
        match key {
            "title" => self.title = None,
            "subtitle" => self.subtitle = None,
            "author" => self.author.clear(),
            "date" => self.date = None,
            "version" => self.version = None,
            "status" => self.status = None,
            "lang" => self.lang = None,
            "profile" => self.profile = None,
            "toc" => self.toc = None,
            "history" => self.history.clear(),
            "formwork" => {
                self.formwork = Options::default();
                self.theme = None;
                self.pdf = None;
            }
            _ => self.custom.retain(|(name, _)| name != key),
        }
    }

    /// Applies explicit values (`--set`, app form, MCP argument), which win over the front
    /// matter (SPEC §6.2). A value keyed by a profile field sets the key the field reads
    /// (its `source`); any other key is set as written, e.g. a custom key. The value of a
    /// `multiple` field holds one value per line and sets them as
    /// [`set_list`](Self::set_list) does, which fails for a key that holds one value (TPL-41).
    /// So does a value of several lines for `author`, with or without a field: one author
    /// per line becomes a list (FMT-06).
    ///
    /// An empty value of a profile field is skipped: the field falls back to its default.
    /// An empty value of any other key removes the key (an author cleared in the app), as
    /// nothing else would stand in for it; `history` and `formwork` take no value. Values
    /// equal to the current text are skipped, so an unchanged author list stays a list.
    /// Returns whether anything changed.
    pub fn apply_values(
        &mut self,
        profile: &Profile,
        values: &[(String, String)],
    ) -> Result<bool, Error> {
        let mut changed = false;
        for (field, value) in values {
            let key = profile.source_of(field);
            if value.trim().is_empty() {
                if profile.fields.contains_key(field) {
                    continue;
                }
                if matches!(key, "history" | "formwork") {
                    return Err(bad(format!("`{key}` cannot be set to a value")));
                }
                let before = self.clone();
                self.remove(key);
                changed |= *self != before;
                continue;
            }
            let authors = key == "author" && value_lines(value).len() > 1;
            if authors || profile.fields.get(field).is_some_and(|f| f.multiple) {
                let items = value_lines(value);
                if self.items(key) == items {
                    continue;
                }
                self.set_list(key, items)?;
            } else if self.text(key, profile).as_deref() == Some(value) {
                continue;
            } else {
                self.set(key, value)?;
            }
            changed = true;
        }
        Ok(changed)
    }

    /// The values `key` holds: the items of a list without the empty ones, the lines of
    /// `title`, `subtitle` or `status`, else its text as one value; none when it is empty.
    /// A field with several values reads them (TPL-41).
    pub fn items(&self, key: &str) -> Vec<String> {
        let one = || text_of(self, key, "").into_iter().collect();
        let list: Vec<String> = match key {
            "author" => self.author.clone(),
            "title" | "subtitle" | "status" => {
                return value_lines(&text_of(self, key, "").unwrap_or_default());
            }
            _ => match self.custom.iter().find(|(name, _)| name == key) {
                Some((_, Value::List(items))) => items
                    .iter()
                    .filter_map(|item| match item {
                        Value::Scalar(text) => Some(text.clone()),
                        _ => None,
                    })
                    .collect(),
                _ => return one(),
            },
        };
        list.into_iter()
            .filter(|item| !item.trim().is_empty())
            .collect()
    }

    /// The text a profile field reads from `key`, or `None` when it is empty.
    ///
    /// Lists are joined with the author separator of the document, else of the profile (FMT-06).
    pub fn text(&self, key: &str, profile: &Profile) -> Option<String> {
        text_of(self, key, author_separator(profile, self))
    }

    /// Every key that holds a text, with that text, as a document summary lists them:
    /// the reserved text keys first, then the custom keys in source order. Lists are
    /// joined with the document's author separator, else `, `; `toc`, `history`,
    /// `formwork` and mappings are left out.
    pub fn values(&self) -> Vec<(String, String)> {
        const TEXT_KEYS: [&str; 8] = [
            "title", "subtitle", "author", "date", "version", "status", "lang", "profile",
        ];
        let separator = self.formwork.author_separator.as_deref().unwrap_or(", ");
        let custom = self.custom.iter().map(|(key, _)| key.as_str());
        TEXT_KEYS
            .into_iter()
            .chain(custom)
            .filter_map(|key| Some((key.to_owned(), text_of(self, key, separator)?)))
            .collect()
    }
}

/// `history:` with its entries, in flow style (`- { … }`) or block style.
fn history_block(entries: &[HistoryEntry], flow: bool) -> String {
    let style = EntryStyle {
        flow,
        dash: 2,
        keys: 4,
    };
    let mut yaml = "history:\n".to_string();
    for entry in entries {
        yaml.push_str(&history_entry(entry, &style));
    }
    yaml
}

/// One `history` entry in `style`: a flow mapping on one line, or a block mapping.
fn history_entry(entry: &HistoryEntry, style: &EntryStyle) -> String {
    let fields: Vec<String> = entry_fields(entry, style.flow)
        .into_iter()
        .map(|(_, field)| field)
        .collect();
    let pad = " ".repeat(style.dash);
    if style.flow {
        return format!("{pad}- {{ {} }}\n", fields.join(", "));
    }
    let gap = " ".repeat(style.keys.saturating_sub(style.dash + 1).max(1));
    let mut yaml = format!("{pad}-{gap}{}\n", fields[0]);
    for field in &fields[1..] {
        yaml.push_str(&format!("{}{field}\n", " ".repeat(style.keys)));
    }
    yaml
}

/// The `key: value` text of each key an entry has, in order, quoted for a flow mapping
/// when `flow`.
fn entry_fields(entry: &HistoryEntry, flow: bool) -> Vec<(&'static str, String)> {
    // Commas and brackets end a plain scalar inside a flow mapping.
    let value = |text: &str| {
        if flow && text.contains([',', '[', ']', '{', '}']) {
            quote(text)
        } else {
            quote_if_needed(text)
        }
    };
    let mut fields = vec![
        ("version", format!("version: {}", quote(&entry.version))),
        ("date", format!("date: {}", value(&entry.date))),
    ];
    if let Some(author) = &entry.author {
        fields.push(("author", format!("author: {}", value(author))));
    }
    if let Some(changes) = &entry.changes {
        fields.push(("changes", format!("changes: {}", value(changes))));
    }
    fields
}

/// Writes `entries` as a YAML block mapping indented by `indent` spaces.
fn write_map(entries: &[(String, Value)], indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    for (key, value) in entries {
        let key = quote_if_needed(key);
        match value {
            Value::Scalar(text) => {
                out.push_str(&format!("{pad}{key}:{}\n", spaced(text)));
            }
            Value::List(items) if items.is_empty() => out.push_str(&format!("{pad}{key}: []\n")),
            Value::Map(items) if items.is_empty() => out.push_str(&format!("{pad}{key}: {{}}\n")),
            Value::List(items) => {
                out.push_str(&format!("{pad}{key}:\n"));
                write_list(items, indent + 2, out);
            }
            Value::Map(items) => {
                out.push_str(&format!("{pad}{key}:\n"));
                write_map(items, indent + 2, out);
            }
        }
    }
}

/// Writes `items` as a YAML block sequence indented by `indent` spaces.
fn write_list(items: &[Value], indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    for item in items {
        match item {
            Value::Scalar(text) => out.push_str(&format!("{pad}-{}\n", spaced(text))),
            Value::List(inner) if inner.is_empty() => out.push_str(&format!("{pad}- []\n")),
            Value::Map(inner) if inner.is_empty() => out.push_str(&format!("{pad}- {{}}\n")),
            nested => {
                // Render the item one level deeper, then put the dash on its first line.
                let mut block = String::new();
                match nested {
                    Value::List(inner) => write_list(inner, indent + 2, &mut block),
                    Value::Map(inner) => write_map(inner, indent + 2, &mut block),
                    Value::Scalar(_) => unreachable!("scalars are handled above"),
                }
                out.push_str(&format!("{pad}- {}", &block[indent + 2..]));
            }
        }
    }
}

/// A custom scalar after its `key:` or `-`: a space and the value, or nothing for no
/// value, so that a YAML null comes back as a null, not as a string (FMT-01).
fn spaced(text: &str) -> String {
    match text {
        "" => String::new(),
        text => format!(" {}", quote_if_needed(text)),
    }
}

/// Always writes `text` as a double-quoted YAML string.
fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Quotes `text` only when plain YAML would change its meaning or break the syntax (FMT-02).
fn quote_if_needed(text: &str) -> String {
    const INDICATORS: &str = "-?:,[]{}#&*!|>'\"%@`";
    let lower = text.to_ascii_lowercase();
    let needs_quotes = text.is_empty()
        || text != text.trim()
        || text.contains(": ")
        || text.contains(" #")
        || text.ends_with(':')
        || text.contains(['\n', '\r', '\t'])
        // YAML 1.1 readers turn these into booleans or null.
        || matches!(
            lower.as_str(),
            "y" | "n" | "yes" | "no" | "on" | "off" | "null" | "~"
        )
        || text.starts_with(|c| INDICATORS.contains(c));
    if needs_quotes {
        quote(text)
    } else {
        text.to_string()
    }
}

/// Whether the front matter key `key` can hold the several values of a field (TPL-41):
/// `author` and the custom keys as a list, `title`, `subtitle` and `status` as lines of
/// their text. The other reserved keys hold one value: a date, a version, a switch or a
/// name Formwork reads.
pub fn holds_several(key: &str) -> bool {
    !matches!(
        key,
        "date" | "version" | "lang" | "profile" | "toc" | "history" | "formwork"
    )
}

/// Reject extra values before either storing them or joining them for display (TPL-41).
fn check_value_count(key: &str, count: usize) -> Result<(), Error> {
    if count > 1 && !holds_several(key) {
        return Err(Error::Usage(message::usage_single_value(key)));
    }
    Ok(())
}

/// The values an explicit value or a default gives a field with several values: one per
/// line, trimmed, without the empty lines (TPL-41).
pub fn value_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Resolves every enabled profile field to its display text.
///
/// Order: `explicit` value (`--set`, app form, MCP argument), then front matter,
/// then profile default, then empty (SPEC §6.2): the document's value always wins (D8).
/// A `multiple` field takes the lines of an explicit value or default and the items of a
/// front matter list, each formatted, joined as its `join` says (TPL-41). Several values
/// for a source that holds one fail with [`Error::Usage`].
/// A date default counts only once [`settle_date_defaults`] has replaced it with its day.
/// Dates are formatted with the field format, month and day names following the
/// document `lang`, else `variant_lang`, the language of the profile variant ([`date_lang`],
/// FMT-07, TPL-05); versions are shown as written. Fails with [`Error::MissingFields`]
/// when a required field is empty, unless `allow_missing`.
pub fn resolve_fields(
    profile: &Profile,
    front_matter: &FrontMatter,
    explicit: &[(String, String)],
    allow_missing: bool,
    variant_lang: &str,
) -> Result<Output<Vec<ResolvedField>>, Error> {
    let separator = author_separator(profile, front_matter);
    let lang = date_lang(front_matter.lang.as_deref(), variant_lang);
    let mut resolved = Vec::new();
    let mut warnings = Vec::new();
    let mut missing = Vec::new();
    for (key, field) in &profile.fields {
        let (false, Some(target)) = (field.disabled, &field.target) else {
            continue;
        };
        let source = field.source_or(key);
        let explicit = explicit
            .iter()
            .find(|(explicit_key, _)| explicit_key == key)
            .map(|(_, value)| value.clone())
            .filter(|value| !value.trim().is_empty());
        let default = || field.default.as_ref()?.fixed().map(str::to_owned);
        let date_format = field_date_format(profile, front_matter, field, source);
        let mut format = |value: String| match date_format {
            Some(format) => format_date_value(&value, format, lang, &mut warnings),
            None => value,
        };
        let (text, values) = if field.multiple {
            let mut values = explicit.as_deref().map(value_lines).unwrap_or_default();
            if values.is_empty() {
                values = front_matter.items(source);
            }
            if values.is_empty() {
                values = default().as_deref().map(value_lines).unwrap_or_default();
            }
            check_value_count(source, values.len())?;
            let values: Vec<String> = values.into_iter().map(&mut format).collect();
            (values.join(field.separator()), values)
        } else {
            // Several authors, one per line, show joined as a list of them is (FMT-06).
            let explicit = match explicit {
                Some(value) if source == "author" => Some(value_lines(&value).join(separator)),
                other => other,
            };
            let value = explicit
                .or_else(|| text_of(front_matter, source, separator))
                .or_else(default)
                .unwrap_or_default();
            let text = format(value);
            let values = (!text.trim().is_empty()).then(|| text.clone());
            (text, values.into_iter().collect())
        };
        if text.trim().is_empty() && field.required {
            missing.push(key.clone());
        }
        resolved.push(ResolvedField {
            key: key.clone(),
            target: target.clone(),
            text,
            values,
        });
    }

    if !missing.is_empty() && !allow_missing {
        return Err(Error::MissingFields(missing));
    }
    Ok(Output {
        value: resolved,
        warnings,
    })
}

/// Replaces each date default of `profile` (`{date: conversion}`, `{date: file}`) with
/// its day, ISO `YYYY-MM-DD`, so that [`resolve_fields`] can use it. A file date that is
/// unknown leaves the field without a default.
pub fn settle_date_defaults(profile: &mut Profile, dates: &DefaultDates) {
    for field in profile.fields.values_mut() {
        if let Some(default @ FieldDefault::Date { .. }) = &field.default {
            field.default = default.value(dates).map(FieldDefault::Fixed);
        }
    }
}

/// Joins list values: the document `formwork.author_separator`, else the profile one, else `, `.
fn author_separator<'a>(profile: &'a Profile, fm: &'a FrontMatter) -> &'a str {
    fm.formwork
        .author_separator
        .as_deref()
        .or(profile.options.author_separator.as_deref())
        .unwrap_or(", ")
}

/// The non-empty text of a front matter key, lists joined with `separator` without their
/// empty items (FMT-06).
fn text_of(fm: &FrontMatter, key: &str, separator: &str) -> Option<String> {
    let text = match key {
        "title" => fm.title.clone(),
        "subtitle" => fm.subtitle.clone(),
        "author" => Some(fm.author.join(separator)),
        "date" => fm.date.clone(),
        "version" => fm.version.clone(),
        "status" => fm.status.clone(),
        "lang" => fm.lang.clone(),
        "profile" => fm.profile.clone(),
        "toc" => fm.toc.map(|toc| toc.to_string()),
        _ => match &fm.custom.iter().find(|(name, _)| name == key)?.1 {
            Value::Scalar(text) => Some(text.clone()),
            Value::List(items) => Some(
                items
                    .iter()
                    .filter_map(|item| match item {
                        Value::Scalar(text) if !text.trim().is_empty() => Some(text.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(separator),
            ),
            Value::Map(_) => None,
        },
    };
    text.filter(|text| !text.trim().is_empty())
}

/// Date formats contain `d` or `M`; version formats (`x.yz`) do not.
pub fn is_date_format(format: &str) -> bool {
    format.contains(['d', 'M'])
}

/// The date format a field shows its `source` key with, or `None` when it shows no date:
/// its own date `format`, else for the `date` key the document or profile `date_format`.
/// A free-text field ([`is_free_text`]) shows none: its value is shown as written.
pub fn field_date_format<'a>(
    profile: &'a Profile,
    front_matter: &'a FrontMatter,
    field: &'a Field,
    source: &str,
) -> Option<&'a str> {
    match (field.format.as_deref(), source) {
        (Some(format), _) => Some(format).filter(|f| is_date_format(f)),
        (None, "date") => front_matter
            .formwork
            .date_format
            .as_deref()
            .or(profile.options.date_format.as_deref()),
        (None, _) => None,
    }
}

/// A free-text field: its `format` is empty (`format: ""`), so its value is shown exactly
/// as written, never read as a date, even for the `date` key (FMT-07).
pub fn is_free_text(field: &Field) -> bool {
    field.format.as_deref().is_some_and(|f| f.trim().is_empty())
}

fn format_date_value(
    value: &str,
    format: &str,
    lang: Option<&str>,
    warnings: &mut Vec<Warning>,
) -> String {
    if value.is_empty() {
        return value.to_string();
    }
    let date = format_date(value, format, lang);
    warnings.extend(date.warnings);
    date.value
}

/// The language month and day names follow: the document's `lang`, else the language of
/// the profile variant when Formwork has names for it (D9). `None` means English.
pub fn date_lang<'a>(document: Option<&'a str>, variant: &'a str) -> Option<&'a str> {
    document.or_else(|| date_names(Some(variant)).map(|_| variant))
}

/// Formats a date with a format such as `dd/MM/yyyy` or `EEEE d MMMM yyyy`, month and day
/// names following the language tag `lang` (FMT-07, TPL-05, D9). The date may be written
/// in any form [`read_date`] accepts, ISO `YYYY-MM-DD` among them.
///
/// A language without names falls back to English, and a date or format that cannot be
/// used gives the date as written; both raise an FMT-07 warning, the second one naming
/// the forms that work ([`date_forms`]).
pub fn format_date(date: &str, format: &str, lang: Option<&str>) -> Output<String> {
    let mut warnings = Vec::new();
    let names = date_names(lang);
    let uses_names = date_parts(format)
        .iter()
        .any(|part| matches!(part, DatePart::Run('M', 3 | 4) | DatePart::Run('E', _)));
    if names.is_none() && uses_names {
        warnings.push(Warning::new(message::fmt_07_no_months(format!("{lang:?}"))));
    }
    let names = names.unwrap_or(&NAMES[0].1);
    let shown =
        read_date(date, format, lang).and_then(|iso| apply_date_format(&iso, format, names, lang));
    let value = match shown {
        Some(shown) => shown,
        None => {
            let forms = date_forms(format, lang).join(", ");
            warnings.push(Warning::new(if is_ambiguous(date, lang) {
                message::fmt_07_ambiguous_date(format!("{date:?}"), forms)
            } else {
                message::fmt_07_bad_date(format!("{date:?}"), format!("{format:?}"), forms)
            }));
            date.to_string()
        }
    };
    Output { value, warnings }
}

/// Reads a date as people write it to ISO `YYYY-MM-DD` (FMT-07): ISO, the display `format`
/// of its field, or a form usual in the language `lang` (the document `lang`, else the
/// variant language; `None` is English): `03/12/2026`, `3/12/2026`, `03.12.2026`,
/// `3 décembre 2026` and `1er décembre 2026` in French; `3 December 2026`,
/// `December 3, 2026`, `December 3 2026` and `3 Dec 2026` in English; `03.12.2026` and
/// `3. Dezember 2026` in German; `3 de diciembre de 2026` in Spanish; `d MMMM yyyy` in
/// every language with month names. English reads a numeric date only when day and
/// month cannot be swapped: `15/01/2026` is the 15th of January, `03/12/2026` could be
/// either day. `None` when `text` is none of these or not a real date, such as
/// `31/02/2026`.
pub fn read_date(text: &str, format: &str, lang: Option<&str>) -> Option<String> {
    let text = match lang.map(primary_subtag) {
        Some(primary) if primary.eq_ignore_ascii_case("fr") => first_of_month(text),
        _ => text.to_owned(),
    };
    input_formats(format, lang)
        .into_iter()
        .find_map(|form| parse_date(&text, form, lang))
        .or_else(|| unambiguous_numeric(&text, lang))
}

/// An English `dd/MM/yyyy` date whose day is above 12, so that it cannot be read the
/// other way round, as ISO.
fn unambiguous_numeric(date: &str, lang: Option<&str>) -> Option<String> {
    let english = lang.map_or("en", primary_subtag).eq_ignore_ascii_case("en");
    if !english || parse_date(date, "MM/dd/yyyy", lang).is_some() {
        return None;
    }
    parse_date(date, "dd/MM/yyyy", lang)
}

/// `text` with the French ordinal `1er` (the first of the month) written `1`.
fn first_of_month(text: &str) -> String {
    text.split_whitespace()
        .map(|word| if word == "1er" { "1" } else { word })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `date` is an English numeric date that reads with day and month either way,
/// both 12 or less.
fn is_ambiguous(date: &str, lang: Option<&str>) -> bool {
    lang.map_or("en", primary_subtag).eq_ignore_ascii_case("en")
        && ["dd/MM/yyyy", "MM/dd/yyyy"]
            .iter()
            .all(|form| parse_date(date, form, lang).is_some())
}

/// The forms [`read_date`] accepts for a field shown as `format`, each written with the
/// same day, e.g. `2026-12-31`, `31/12/2026`, `31 décembre 2026`; for messages and help.
pub fn date_forms(format: &str, lang: Option<&str>) -> Vec<String> {
    /// A day whose day and month cannot be swapped.
    const EXAMPLE: &str = "2026-12-31";
    let names = date_names(lang).unwrap_or(&NAMES[0].1);
    let mut forms: Vec<String> = Vec::new();
    for form in input_formats(format, lang) {
        if let Some(example) = apply_date_format(EXAMPLE, form, names, lang)
            && !forms.contains(&example)
        {
            forms.push(example);
        }
    }
    forms
}

/// The formats [`read_date`] tries, in order: ISO, the field `format`, then the usual
/// forms of the language `lang`.
fn input_formats<'a>(format: &'a str, lang: Option<&str>) -> Vec<&'a str> {
    let usual: &[&str] = match lang.map_or("en", primary_subtag) {
        primary if primary.eq_ignore_ascii_case("fr") => {
            &["dd/MM/yyyy", "dd.MM.yyyy", "d MMMM yyyy"]
        }
        primary if primary.eq_ignore_ascii_case("en") => {
            &["d MMMM yyyy", "MMMM d, yyyy", "MMMM d yyyy", "d MMM yyyy"]
        }
        primary if primary.eq_ignore_ascii_case("de") => {
            &["dd.MM.yyyy", "d. MMMM yyyy", "d MMMM yyyy"]
        }
        primary if primary.eq_ignore_ascii_case("es") => &["d 'de' MMMM 'de' yyyy", "d MMMM yyyy"],
        _ if date_names(lang).is_some() => &["d MMMM yyyy"],
        _ => &[],
    };
    let mut formats = vec!["yyyy-MM-dd", format.trim()];
    formats.extend(usual);
    formats
}

/// The primary subtag of a language tag: `fr` for `fr-FR`.
fn primary_subtag(tag: &str) -> &str {
    tag.split(['-', '_']).next().unwrap_or("")
}

/// Month and weekday names of one language, as written in dates.
struct DateNames {
    /// `MMMM`: January first.
    months: [&'static str; 12],
    /// `MMM`: January first.
    short_months: [&'static str; 12],
    /// `EEEE`: Monday first.
    weekdays: [&'static str; 7],
    /// `EEE`: Monday first.
    short_weekdays: [&'static str; 7],
}

/// The names of each language Formwork writes dates in, by primary subtag; English first.
const NAMES: [(&str, DateNames); 7] = [
    (
        "en",
        DateNames {
            months: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
            short_months: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            weekdays: [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ],
            short_weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        },
    ),
    (
        "fr",
        DateNames {
            months: [
                "janvier",
                "février",
                "mars",
                "avril",
                "mai",
                "juin",
                "juillet",
                "août",
                "septembre",
                "octobre",
                "novembre",
                "décembre",
            ],
            short_months: [
                "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
                "nov.", "déc.",
            ],
            weekdays: [
                "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
            ],
            short_weekdays: ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."],
        },
    ),
    (
        "de",
        DateNames {
            months: [
                "Januar",
                "Februar",
                "März",
                "April",
                "Mai",
                "Juni",
                "Juli",
                "August",
                "September",
                "Oktober",
                "November",
                "Dezember",
            ],
            short_months: [
                "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.",
                "Nov.", "Dez.",
            ],
            weekdays: [
                "Montag",
                "Dienstag",
                "Mittwoch",
                "Donnerstag",
                "Freitag",
                "Samstag",
                "Sonntag",
            ],
            short_weekdays: ["Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa.", "So."],
        },
    ),
    (
        "es",
        DateNames {
            months: [
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre",
            ],
            short_months: [
                "ene.", "feb.", "mar.", "abr.", "may.", "jun.", "jul.", "ago.", "sept.", "oct.",
                "nov.", "dic.",
            ],
            weekdays: [
                "lunes",
                "martes",
                "miércoles",
                "jueves",
                "viernes",
                "sábado",
                "domingo",
            ],
            short_weekdays: ["lun.", "mar.", "mié.", "jue.", "vie.", "sáb.", "dom."],
        },
    ),
    (
        "it",
        DateNames {
            months: [
                "gennaio",
                "febbraio",
                "marzo",
                "aprile",
                "maggio",
                "giugno",
                "luglio",
                "agosto",
                "settembre",
                "ottobre",
                "novembre",
                "dicembre",
            ],
            short_months: [
                "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
            ],
            weekdays: [
                "lunedì",
                "martedì",
                "mercoledì",
                "giovedì",
                "venerdì",
                "sabato",
                "domenica",
            ],
            short_weekdays: ["lun", "mar", "mer", "gio", "ven", "sab", "dom"],
        },
    ),
    (
        "nl",
        DateNames {
            months: [
                "januari",
                "februari",
                "maart",
                "april",
                "mei",
                "juni",
                "juli",
                "augustus",
                "september",
                "oktober",
                "november",
                "december",
            ],
            short_months: [
                "jan.", "feb.", "mrt.", "apr.", "mei", "jun.", "jul.", "aug.", "sep.", "okt.",
                "nov.", "dec.",
            ],
            weekdays: [
                "maandag",
                "dinsdag",
                "woensdag",
                "donderdag",
                "vrijdag",
                "zaterdag",
                "zondag",
            ],
            short_weekdays: ["ma", "di", "wo", "do", "vr", "za", "zo"],
        },
    ),
    (
        "pt",
        DateNames {
            months: [
                "janeiro",
                "fevereiro",
                "março",
                "abril",
                "maio",
                "junho",
                "julho",
                "agosto",
                "setembro",
                "outubro",
                "novembro",
                "dezembro",
            ],
            short_months: [
                "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.",
                "nov.", "dez.",
            ],
            weekdays: [
                "segunda-feira",
                "terça-feira",
                "quarta-feira",
                "quinta-feira",
                "sexta-feira",
                "sábado",
                "domingo",
            ],
            short_weekdays: ["seg.", "ter.", "qua.", "qui.", "sex.", "sáb.", "dom."],
        },
    ),
];

/// Month and day names for a language tag such as `fr-FR`; `None` when Formwork has no
/// names for it. A missing tag means English.
fn date_names(lang: Option<&str>) -> Option<&'static DateNames> {
    let primary = lang.map_or("en", primary_subtag);
    NAMES
        .iter()
        .find(|(code, _)| code.eq_ignore_ascii_case(primary))
        .map(|(_, names)| names)
}

/// Formats an ISO `YYYY-MM-DD` date with `d`, `dd`, `M`, `MM`, `MMM`, `MMMM`, `yy`, `yyyy`,
/// `EEE` and `EEEE` ([`date_parts`]). Other characters are copied. `None` when the date is
/// not a real ISO date or the format has an unsupported letter run.
///
/// In French, a one-letter day of the 1st shown with a month name is `1er`, as French Word
/// writes it (`1er septembre 2026`); `dd` and numeric dates keep the digits.
fn apply_date_format(
    iso: &str,
    format: &str,
    names: &DateNames,
    lang: Option<&str>,
) -> Option<String> {
    let mut parts = iso.split('-');
    let year: u32 = parts.next()?.parse().ok().filter(|_| iso.len() == 10)?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let weekday = weekday(year, month, day)?;
    let month_index = month as usize - 1;
    let parts = date_parts(format);
    let french = lang.is_some_and(|tag| primary_subtag(tag).eq_ignore_ascii_case("fr"));
    let ordinal = french && day == 1 && parts.contains(&DatePart::Run('M', 4));

    let mut out = String::new();
    for part in parts {
        match part {
            DatePart::Literal(c) => out.push(c),
            DatePart::Run('d', 1) if ordinal => out.push_str("1er"),
            DatePart::Run('d', 1) => out.push_str(&day.to_string()),
            DatePart::Run('d', 2) => out.push_str(&format!("{day:02}")),
            DatePart::Run('M', 1) => out.push_str(&month.to_string()),
            DatePart::Run('M', 2) => out.push_str(&format!("{month:02}")),
            DatePart::Run('M', 3) => out.push_str(names.short_months[month_index]),
            DatePart::Run('M', 4) => out.push_str(names.months[month_index]),
            DatePart::Run('y', 2) => out.push_str(&format!("{:02}", year % 100)),
            DatePart::Run('y', 4) => out.push_str(&format!("{year:04}")),
            DatePart::Run('E', 1..=3) => out.push_str(names.short_weekdays[weekday]),
            DatePart::Run('E', 4) => out.push_str(names.weekdays[weekday]),
            DatePart::Run(..) => return None,
        }
    }
    Some(out)
}

/// Reads a date shown with a format such as `EEEE d MMMM yyyy` back to ISO `YYYY-MM-DD`,
/// as [`format_date`] wrote it (SPEC §8, WRD-11).
///
/// Names follow `lang` (English when it has none), then every other language Formwork
/// writes, and ignore case. A space matches any whitespace, and a day or month may have
/// one digit. A weekday must be the weekday of the date: it is checked, never trusted.
/// A format without a day (`MM/yy`, `MMMM yyyy`) reads as the first of the month, one
/// without a month as January. `None` when `text` does not fit the format, has no year
/// or is not a real date.
pub fn parse_date(text: &str, format: &str, lang: Option<&str>) -> Option<String> {
    let first = date_names(lang).unwrap_or(&NAMES[0].1);
    std::iter::once(first)
        .chain(NAMES.iter().map(|(_, names)| names))
        .find_map(|names| parse_with(text, format, names))
}

/// [`parse_date`] with the names of one language.
fn parse_with(text: &str, format: &str, names: &DateNames) -> Option<String> {
    let mut rest = text.trim();
    let (mut year, mut month, mut day, mut weekday_read) = (None, None, None, None);
    for part in date_parts(format.trim()) {
        match part {
            DatePart::Literal(c) if c.is_whitespace() => rest = rest.trim_start(),
            DatePart::Literal(c) => rest = rest.strip_prefix(c)?,
            DatePart::Run('d', 1 | 2) => day = Some(digits(&mut rest, 1, 2)?),
            DatePart::Run('M', 1 | 2) => month = Some(digits(&mut rest, 1, 2)?),
            DatePart::Run('M', 3) => month = Some(name(&mut rest, &names.short_months)? + 1),
            DatePart::Run('M', 4) => month = Some(name(&mut rest, &names.months)? + 1),
            DatePart::Run('E', 1..=3) => {
                weekday_read = Some(name(&mut rest, &names.short_weekdays)?);
            }
            DatePart::Run('E', 4) => weekday_read = Some(name(&mut rest, &names.weekdays)?),
            DatePart::Run('y', 2) => year = Some(2000 + digits(&mut rest, 2, 2)?),
            DatePart::Run('y', 4) => year = Some(digits(&mut rest, 4, 4)?),
            DatePart::Run(..) => return None,
        }
    }
    // A format without a day (`MM/yy`) or a month shows their first one.
    let (year, month, day) = (year?, month.unwrap_or(1), day.unwrap_or(1));
    let weekday = weekday(year, month, day)?;
    let weekday_fits = weekday_read.is_none_or(|read| read as usize == weekday);
    (rest.is_empty() && weekday_fits).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// The weekday of a date, Monday = 0; `None` when the date does not exist.
fn weekday(year: u32, month: u32, day: u32) -> Option<usize> {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days_in_month = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=days_in_month).contains(&day) {
        return None;
    }
    // Days since 1970-01-01, a Thursday (Howard Hinnant's `days_from_civil`).
    let (month, day) = (i64::from(month), i64::from(day));
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    usize::try_from((days + 3).rem_euclid(7)).ok()
}

/// Takes the longest of `names` that starts `rest`, ignoring case, and returns its index.
fn name(rest: &mut &str, names: &[&str]) -> Option<u32> {
    let (index, len) = names
        .iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let len = rest
                .char_indices()
                .nth(name.chars().count())
                .map_or(rest.len(), |(at, _)| at);
            (rest[..len].to_lowercase() == name.to_lowercase()).then_some((i, len))
        })
        .max_by_key(|&(_, len)| len)?;
    *rest = &rest[len..];
    u32::try_from(index).ok()
}

/// One piece of a date format: a run of a format letter such as `MMMM`, or another character.
#[derive(Clone, Copy, PartialEq)]
enum DatePart {
    Run(char, usize),
    Literal(char),
}

/// The LDML date format of a Word date picker format (`w:dateFormat`), as a field takes it
/// from a template's date control (TPL-05): `ddd` and `dddd` (weekday names) become `EEE`
/// and `EEEE`, `y` and `yy` become `yy`, a longer year `yyyy`; `d`, `M`, `MMM`, `MMMM` and
/// literal text are the same in both. `M/d/yyyy` stays `M/d/yyyy`, `dddd d MMMM yyyy`
/// gives `EEEE d MMMM yyyy`. Formwork writes no times: Word's time letters (`H`, `h`,
/// `m`, `s`) are kept as text, with a warning (FMT-07).
pub fn word_to_ldml(format: &str) -> Output<String> {
    let value = write_date_format(date_parts(format).into_iter().map(|part| match part {
        DatePart::Run('y', 1 | 2) => DatePart::Run('y', 2),
        DatePart::Run('y', _) => DatePart::Run('y', 4),
        other => other,
    }));
    // Text between single quotes is literal: every other piece is outside them.
    let shows_time = format
        .split('\'')
        .step_by(2)
        .any(|unquoted| unquoted.contains(['H', 'h', 'm', 's']));
    let warnings = shows_time
        .then(|| Warning::new(message::fmt_07_time(format!("{format:?}"))))
        .into_iter()
        .collect();
    Output { value, warnings }
}

/// The Word date picker format (`w:dateFormat`) of an LDML date format, the reverse of
/// [`word_to_ldml`]: `EEEE` gives `dddd`, a shorter weekday `ddd`.
pub fn ldml_to_word(format: &str) -> String {
    write_date_format(date_parts(format).into_iter().map(|part| match part {
        DatePart::Run('E', 4..) => DatePart::Run('d', 4),
        DatePart::Run('E', _) => DatePart::Run('d', 3),
        other => other,
    }))
}

/// A date format written from its pieces: letter text between single quotes, so that it
/// reads back as the same pieces.
fn write_date_format(parts: impl Iterator<Item = DatePart>) -> String {
    let mut out = String::new();
    let mut quoted = String::new();
    let flush = |out: &mut String, quoted: &mut String| {
        if !quoted.is_empty() {
            out.push_str(&format!("'{quoted}'"));
            quoted.clear();
        }
    };
    for part in parts {
        match part {
            DatePart::Literal(c) if c.is_alphabetic() => quoted.push(c),
            DatePart::Literal(c) => {
                flush(&mut out, &mut quoted);
                out.push(c);
            }
            DatePart::Run(letter, len) => {
                flush(&mut out, &mut quoted);
                out.extend(std::iter::repeat_n(letter, len));
            }
        }
    }
    flush(&mut out, &mut quoted);
    out
}

/// The pieces of a date format, in order. Format letters are `d`, `M`, `y` and `E`; text
/// between single quotes is literal, as in `d 'de' MMMM`. Word's weekday letters `ddd`
/// and `dddd`, which LDML lacks, read as `EEE` and `EEEE`, so a format copied from a Word
/// date control works too.
fn date_parts(format: &str) -> Vec<DatePart> {
    let mut parts = Vec::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            parts.extend(
                chars
                    .by_ref()
                    .take_while(|&c| c != '\'')
                    .map(DatePart::Literal),
            );
            continue;
        }
        if !matches!(c, 'd' | 'M' | 'y' | 'E') {
            parts.push(DatePart::Literal(c));
            continue;
        }
        let mut run = 1;
        while chars.next_if_eq(&c).is_some() {
            run += 1;
        }
        parts.push(match (c, run) {
            ('d', 3) => DatePart::Run('E', 3),
            ('d', 4..) => DatePart::Run('E', 4),
            _ => DatePart::Run(c, run),
        });
    }
    parts
}

/// Takes `min` to `max` ASCII digits from the start of `rest`, as a number.
fn digits(rest: &mut &str, min: usize, max: usize) -> Option<u32> {
    let len = rest
        .bytes()
        .take(max)
        .take_while(u8::is_ascii_digit)
        .count();
    let number = rest[..len].parse().ok().filter(|_| len >= min)?;
    *rest = &rest[len..];
    Some(number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{Body, BodyStart, FirstH1};
    use indexmap::IndexMap;

    fn parsed(markdown: &str) -> Output<(FrontMatter, &str)> {
        parse(markdown).unwrap()
    }

    fn text(value: &str) -> Value {
        Value::Scalar(value.to_string())
    }

    #[test]
    fn fmt_01_version_stays_string() {
        let (fm, _) = parsed("---\nversion: 1.10\nflag: no\ncount: 007\n---\n").value;
        assert_eq!(fm.version.as_deref(), Some("1.10"));
        assert_eq!(fm.custom[0], ("flag".to_string(), text("no")));
        assert_eq!(fm.custom[1], ("count".to_string(), text("007")));
    }

    #[test]
    fn fmt_01_version_is_always_rendered_quoted() {
        let fm = FrontMatter {
            version: Some("1.10".to_string()),
            history: vec![HistoryEntry {
                version: "1.0".to_string(),
                date: "2026-09-01".to_string(),
                ..HistoryEntry::default()
            }],
            ..FrontMatter::default()
        };
        let rendered = fm.render();
        assert!(rendered.contains("version: \"1.10\"\n"));
        assert!(rendered.contains("- version: \"1.0\"\n"));
    }

    #[test]
    fn fmt_02_values_are_quoted_only_when_needed() {
        let fm = FrontMatter {
            title: Some("Plain title".to_string()),
            subtitle: Some("Part 1: setup".to_string()),
            status: Some("@draft".to_string()),
            custom: vec![
                ("note".to_string(), text("# not a comment")),
                ("star".to_string(), text("*bold*")),
                ("quoted".to_string(), text("\"hi\" there")),
                ("answer".to_string(), text("no")),
            ],
            ..FrontMatter::default()
        };
        let rendered = fm.render();
        assert!(rendered.contains("title: Plain title\n"));
        assert!(rendered.contains("subtitle: \"Part 1: setup\"\n"));
        assert!(rendered.contains("status: \"@draft\"\n"));
        assert!(rendered.contains("note: \"# not a comment\"\n"));
        assert!(rendered.contains("star: \"*bold*\"\n"));
        assert!(rendered.contains("quoted: \"\\\"hi\\\" there\"\n"));
        assert!(rendered.contains("answer: \"no\"\n"));
        assert_eq!(parsed(&format!("{rendered}body")).value.0, fm);
    }

    #[test]
    fn fmt_01_no_value_is_written_as_a_yaml_null() {
        let fm = FrontMatter {
            custom: vec![
                ("empty".to_string(), text("")),
                (
                    "items".to_string(),
                    Value::List(vec![text("a"), text(""), text("b")]),
                ),
            ],
            ..FrontMatter::default()
        };
        assert_eq!(fm.render(), "---\nempty:\nitems:\n  - a\n  -\n  - b\n---\n");
    }

    #[test]
    fn fmt_03_bom_and_blank_lines_are_tolerated() {
        let out = parsed("\u{feff}\n\n---\ntitle: A\n---\nBody\n");
        assert_eq!(out.value.0.title.as_deref(), Some("A"));
        assert_eq!(out.value.1, "Body\n");
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(out.warnings[0].id, "FMT-03");
    }

    #[test]
    fn enc_02_a_lone_cr_reads_as_lf() {
        let read = lone_cr_as_lf("---\rtitle: A\r---\r\rBody\r\nCRLF\r".to_string());
        assert_eq!(read, "---\ntitle: A\n---\n\nBody\r\nCRLF\n");
        assert_eq!(parsed(&read).value.0.title.as_deref(), Some("A"));
    }

    #[test]
    fn fmt_01_anchors_aliases_and_merge_keys_are_resolved() {
        let yaml = "---\nbase: &b\n  owner: Acme\n  region: EMEA\n\
                    more: &m {tier: 1, owner: Other}\n\
                    project:\n  name: Globex\n  <<: [*b, *m]\n  region: APAC\n\
                    reviewer: &r Marie\napprover: *r\n---\n";
        let (fm, _) = parsed(yaml).value;
        let map = |entries: &[(&str, &str)]| {
            Value::Map(
                entries
                    .iter()
                    .map(|(k, v)| (k.to_string(), text(v)))
                    .collect(),
            )
        };
        assert_eq!(
            fm.custom[2].1,
            map(&[
                ("name", "Globex"),
                ("owner", "Acme"),
                ("tier", "1"),
                ("region", "APAC")
            ])
        );
        assert_eq!(fm.custom[4], ("approver".to_string(), text("Marie")));
        let quoted = parsed("---\n\"<<\": a\n---\n").value.0;
        assert_eq!(quoted.custom, [("<<".to_string(), text("a"))]);
    }

    #[test]
    fn fmt_01_nested_aliases_fail_fast_past_the_budget() {
        // "Billion laughs": eight levels of ten aliases would expand to 10^8 scalars.
        let mut yaml = String::from("---\nl0: &l0 [a, a, a, a, a, a, a, a, a, a]\n");
        for level in 1..8 {
            let items = vec![format!("*l{}", level - 1); 10].join(", ");
            yaml.push_str(&format!("l{level}: &l{level} [{items}]\n"));
        }
        yaml.push_str("---\n");
        let started = std::time::Instant::now();
        let error = parse(&yaml).expect_err("the expansion is refused");
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        assert!(error.to_string().contains("FMT-01"), "{error}");
        // A front matter within the budget still loads.
        let small = "---\nl0: &l0 [a, a]\nl1: [*l0, *l0]\n---\n";
        assert!(parse(small).is_ok());
    }

    #[test]
    fn fmt_01_plain_nulls_are_no_value() {
        let yaml = "---\nempty:\nnothing: null\ntilde: ~\nlist: [a, null]\nquoted: \"null\"\n---\n";
        let (fm, _) = parsed(yaml).value;
        let values: Vec<_> = fm.custom.iter().map(|(_, value)| value.clone()).collect();
        assert_eq!(
            values,
            [
                text(""),
                text(""),
                text(""),
                Value::List(vec![text("a"), text("")]),
                text("null")
            ]
        );
        // Only the list and the quoted string hold a text.
        let values = fm.values();
        assert_eq!(values[0], ("list".to_string(), "a".to_string()));
        assert_eq!(values[1].0, "quoted");
        assert_eq!(values.len(), 2);
    }

    #[test]
    fn enc_01_bom_is_stripped_without_warning() {
        let out = parsed("\u{feff}---\ntitle: A\n---\nBody");
        assert_eq!(out.value.0.title.as_deref(), Some("A"));
        assert!(out.warnings.is_empty());
        let plain = parsed("\u{feff}Just text");
        assert_eq!(plain.value.1, "Just text");
    }

    #[test]
    fn fmt_04_only_the_top_block_is_front_matter() {
        let out = parsed("# Title\n\n---\ntitle: A\n---\n");
        assert_eq!(out.value.0, FrontMatter::default());
        assert_eq!(out.value.1, "# Title\n\n---\ntitle: A\n---\n");

        let out = parsed("---\ntitle: A\n---\nText\n\n---\nlater: x\n---\n");
        assert_eq!(out.value.0.title.as_deref(), Some("A"));
        assert!(out.value.0.custom.is_empty());
        assert_eq!(out.value.1, "Text\n\n---\nlater: x\n---\n");
    }

    #[test]
    fn fmt_04_unclosed_block_is_body() {
        let out = parsed("---\nSome text\n");
        assert_eq!(out.value.1, "---\nSome text\n");
    }

    #[test]
    fn fmt_05_unknown_keys_keep_source_order() {
        let (fm, _) = parsed("---\nzeta: 1\ntitle: T\nalpha: [a, b]\n---\n").value;
        assert_eq!(
            fm.custom,
            vec![
                ("zeta".to_string(), text("1")),
                ("alpha".to_string(), Value::List(vec![text("a"), text("b")])),
            ]
        );
        assert!(
            fm.render()
                .ends_with("zeta: 1\nalpha:\n  - a\n  - b\n---\n")
        );
    }

    #[test]
    fn fmt_06_author_accepts_string_or_list() {
        let (one, _) = parsed("---\nauthor: Jean Dupont\n---\n").value;
        assert_eq!(one.author, ["Jean Dupont"]);
        let (many, _) = parsed("---\nauthor:\n  - Jean\n  - Marie\n---\n").value;
        assert_eq!(many.author, ["Jean", "Marie"]);
    }

    #[test]
    fn fmt_08_toml_front_matter_is_ignored_with_warning() {
        let source = "+++\ntitle = \"A\"\n+++\nBody\n";
        let out = parsed(source);
        assert_eq!(out.value.0, FrontMatter::default());
        assert_eq!(out.value.1, source);
        assert_eq!(out.warnings[0].id, "FMT-08");
    }

    #[test]
    fn comments_are_ignored() {
        let (fm, _) = parsed("---\n# Cover\ntitle: A  # shown\n---\n").value;
        assert_eq!(fm.title.as_deref(), Some("A"));
    }

    #[test]
    fn crlf_line_endings_are_understood() {
        let out = parsed("---\r\ntitle: A\r\n---\r\nBody\r\n");
        assert_eq!(out.value.0.title.as_deref(), Some("A"));
        assert_eq!(out.value.1, "Body\r\n");
    }

    #[test]
    fn empty_block_and_no_block() {
        assert_eq!(
            parsed("---\n---\nBody").value,
            (FrontMatter::default(), "Body")
        );
        assert_eq!(parsed("Body").value, (FrontMatter::default(), "Body"));
    }

    #[test]
    fn invalid_yaml_and_wrong_shapes_fail() {
        for source in [
            "---\ntitle: [unclosed\n---\n",
            "---\n- a\n- b\n---\n",
            "---\ntoc: maybe\n---\n",
            "---\ntitle:\n  - a\n---\n",
            "---\nhistory:\n  - date: 2026-01-01\n---\n",
        ] {
            assert!(
                matches!(parse(source), Err(Error::FrontMatter(_))),
                "{source}"
            );
        }
    }

    /// Fails to compile when `Options` gains a field, and fails to pass when
    /// `OPTION_KEYS` does not list it.
    #[test]
    fn option_keys_match_the_fields_of_options() {
        let every_option = Options {
            first_h1: Some(FirstH1::Keep),
            strip_heading_numbers: Some(true),
            date_format: Some("dd/MM/yyyy".to_string()),
            code_theme: Some("github".to_string()),
            pdf_engine: Some(crate::profile::PdfEngine::Auto),
            author_separator: Some(", ".to_string()),
            styles_from_samples: Some(true),
            thematic_break: Some(crate::profile::ThematicBreak::Rule),
            page_break_after_toc: Some(true),
            toc_update_on_open: Some(true),
            clean_file_names: Some(false),
            math: Some(false),
            mermaid: Some(false),
        };
        let yaml = serde_saphyr::to_string(&every_option).unwrap();
        let Some(Value::Map(entries)) = read_document(&yaml).unwrap() else {
            panic!("options must serialize to a mapping");
        };
        let mut serialized: Vec<_> = entries.iter().map(|(key, _)| key.as_str()).collect();
        let mut listed = OPTION_KEYS.to_vec();
        serialized.sort_unstable();
        listed.sort_unstable();
        assert_eq!(serialized, listed);
    }

    /// `formwork: theme` names a built-in theme beside the options; it is no option.
    #[test]
    fn the_formwork_theme_and_pdf_are_read_apart_from_the_options() {
        let out = parsed("---\nformwork:\n  theme: paper\n  pdf: theme\n  math: false\n---\n");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let fm = &out.value.0;
        assert_eq!(fm.theme.as_deref(), Some("paper"));
        assert_eq!(fm.pdf, Some(Part::Theme));
        assert_eq!(fm.formwork.math, Some(false));
        assert!(
            fm.render()
                .contains("formwork:\n  math: false\n  theme: paper\n  pdf: theme\n"),
            "{}",
            fm.render()
        );
        let alone = parsed("---\nformwork:\n  theme: memo\n---\n").value.0;
        assert_eq!(alone.formwork, Options::default());
        assert_eq!(alone.render(), "---\nformwork:\n  theme: memo\n---\n");
        let word = parsed("---\nformwork:\n  pdf: word\n---\n").value.0;
        assert_eq!(word.pdf, Some(Part::Word));
        for bad in ["  theme: [a]\n", "  pdf: typst\n"] {
            assert!(matches!(
                parse(&format!("---\nformwork:\n{bad}---\n")),
                Err(Error::FrontMatter(_))
            ));
        }
    }

    /// Formwork 4.0 cannot read `pdf_engine: theme`: a document asks with `pdf: theme`.
    #[test]
    fn fmt_12_a_theme_pdf_engine_is_dropped_with_a_warning() {
        for engine in ["theme", "typst"] {
            let markdown = format!("---\nformwork:\n  pdf_engine: {engine}\n  math: false\n---\n");
            let out = parsed(&markdown);
            assert_eq!(out.warnings.len(), 1, "{engine}");
            assert_eq!(out.warnings[0].text, message::fmt_12_theme_engine(engine));
            let fm = &out.value.0;
            assert_eq!((fm.formwork.pdf_engine, fm.pdf), (None, None));
            assert_eq!(fm.formwork.math, Some(false));
        }
    }

    /// Formwork 4.9 cannot read `pdf_engine: onlyoffice`: the conversion chooses it.
    #[test]
    fn fmt_12_an_onlyoffice_pdf_engine_is_dropped_with_a_warning() {
        let out = parsed("---\nformwork:\n  pdf_engine: onlyoffice\n  math: false\n---\n");
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(out.warnings[0].text, message::fmt_12_onlyoffice_engine());
        let fm = &out.value.0;
        assert_eq!(
            (fm.formwork.pdf_engine, fm.formwork.math),
            (None, Some(false))
        );
        assert!(!fm.render().contains("pdf_engine"));
    }

    #[test]
    fn unknown_formwork_key_warns() {
        let out = parsed("---\nformwork:\n  first_h1: keep\n  colour: red\n---\n");
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(out.warnings[0].id, "FMT-05");
        assert!(out.warnings[0].message.contains("colour"));
        assert_eq!(out.value.0.formwork.first_h1, Some(FirstH1::Keep));
    }

    #[test]
    fn unknown_history_key_warns() {
        let out =
            parsed("---\nhistory:\n  - { version: \"1.0\", date: 2026-09-01, ticket: X }\n---\n");
        assert_eq!(out.warnings[0].id, "FMT-05");
        assert_eq!(out.value.0.history.len(), 1);
    }

    fn full_front_matter() -> FrontMatter {
        FrontMatter {
            title: Some("Spécifications: v2".to_string()),
            subtitle: Some("Module facturation".to_string()),
            author: vec!["Jean Dupont".to_string(), "Marie Martin".to_string()],
            date: Some("2026-10-20".to_string()),
            version: Some("1.20".to_string()),
            status: Some("Validé".to_string()),
            lang: Some("fr-FR".to_string()),
            profile: Some("acme-report".to_string()),
            toc: Some(true),
            history: vec![
                HistoryEntry {
                    version: "1.0".to_string(),
                    date: "2026-09-01".to_string(),
                    author: Some("Jean Dupont".to_string()),
                    changes: Some("Création".to_string()),
                },
                HistoryEntry {
                    version: "1.2".to_string(),
                    date: "2026-10-20".to_string(),
                    author: None,
                    changes: None,
                },
            ],
            formwork: Options {
                first_h1: Some(FirstH1::Keep),
                strip_heading_numbers: Some(true),
                date_format: Some("dd/MM/yyyy".to_string()),
                author_separator: Some(" / ".to_string()),
                ..Options::default()
            },
            theme: Some("report".to_string()),
            pdf: Some(Part::Theme),
            custom: vec![
                ("client".to_string(), text("ACME")),
                (
                    "tags".to_string(),
                    Value::List(vec![text("a"), text("b: c")]),
                ),
                (
                    "contact".to_string(),
                    Value::Map(vec![
                        ("name".to_string(), text("Léa")),
                        (
                            "phones".to_string(),
                            Value::List(vec![text("01"), text("02")]),
                        ),
                        ("empty".to_string(), Value::Map(vec![])),
                    ]),
                ),
                (
                    "matrix".to_string(),
                    Value::List(vec![
                        Value::List(vec![text("1"), text("2")]),
                        Value::Map(vec![("k".to_string(), text("v"))]),
                        Value::List(vec![]),
                    ]),
                ),
            ],
        }
    }

    #[test]
    fn round_trip_with_every_reserved_key_and_nested_custom_values() {
        let fm = full_front_matter();
        let rendered = fm.render();
        let document = format!("{rendered}Body\n");
        let out = parsed(&document);
        assert_eq!(out.value.0, fm);
        assert_eq!(out.value.1, "Body\n");
        assert!(out.warnings.is_empty());
        assert!(rendered.starts_with("---\ntitle: \"Spécifications: v2\"\nsubtitle:"));
    }

    #[test]
    fn empty_front_matter_renders_nothing() {
        assert_eq!(FrontMatter::default().render(), "");
    }

    /// `markdown` updated in place after `change` to its front matter.
    fn updated(markdown: &str, change: impl FnOnce(&mut FrontMatter)) -> Output<String> {
        let mut fm = parsed(markdown).value.0;
        change(&mut fm);
        let out = update(markdown, &fm).unwrap();
        assert_eq!(parsed(&out.value).value.0, fm, "{}", out.value);
        out
    }

    fn entry(version: &str, changes: &str) -> HistoryEntry {
        HistoryEntry {
            version: version.into(),
            date: "2026-11-04".into(),
            author: Some("Ann".into()),
            changes: Some(changes.into()),
        }
    }

    #[test]
    fn update_changes_only_the_lines_of_changed_keys() {
        let source = "---\n# Project\nclient: ACME\ntitle: Old   # shown on the cover\n\n# Dates\ndate: 2026-01-01\ntags: [a, b]\n---\nBody\n";
        let out = updated(source, |fm| {
            fm.title = Some("New: v2".into());
            fm.set("client", "a # b").unwrap();
        });
        assert_eq!(
            out.value,
            "---\n# Project\nclient: \"a # b\"\ntitle: \"New: v2\"   # shown on the cover\n\n# Dates\ndate: 2026-01-01\ntags: [a, b]\n---\nBody\n"
        );
        assert!(out.warnings.is_empty());
        assert_eq!(updated(source, |_| {}).value, source);
    }

    /// DOCX → MD gives the front matter back as written: quotes, flow lists, block
    /// scalars and key order stay, and only the keys Word changed are patched (FMT-11).
    #[test]
    fn fmt_11_every_yaml_style_stays_when_other_keys_change() {
        let source = include_str!("../../../tests/fixtures/torture/fm-all-keys.md");
        assert_eq!(updated(source, |_| {}).value, source);
        let out = updated(source, |fm| {
            fm.status = Some("Validé".into());
            fm.title = Some("Rapport : v2".into());
            fm.history[1].changes = Some("Revu".into());
            fm.history.push(entry("1.11", "Ajout"));
        });
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let changed: Vec<_> = out
            .value
            .lines()
            .filter(|line| !source.lines().any(|s| s == *line))
            .collect();
        assert_eq!(
            changed,
            [
                "title: \"Rapport : v2\"",
                "status: Validé",
                "    changes: Revu",
                "  - version: \"1.11\"",
                "    date: 2026-11-04",
                "    author: Ann",
                "    changes: Ajout",
            ],
            "{}",
            out.value
        );
    }

    #[test]
    fn update_appends_new_keys_and_a_flow_history() {
        let out = updated("---\ntitle: T\n---\nBody", |fm| {
            fm.version = Some("1.00".into());
            fm.history.push(entry("1.00", "Création, v1"));
            fm.set("site", "Lyon").unwrap();
        });
        assert_eq!(
            out.value,
            "---\ntitle: T\nversion: \"1.00\"\nhistory:\n  - { version: \"1.00\", date: 2026-11-04, author: Ann, changes: \"Création, v1\" }\nsite: Lyon\n---\nBody"
        );
        let out = updated("Body\n", |fm| fm.title = Some("T".into()));
        assert_eq!(out.value, "---\ntitle: T\n---\nBody\n");
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn update_appends_history_entries_in_their_style() {
        let flow = "---\nhistory:\n    - { version: \"1.0\", date: 2026-09-01 }  # first\n# end\nnote: x\n---\n";
        let out = updated(flow, |fm| fm.history.push(entry("1.1", "Fix")));
        assert_eq!(
            out.value,
            "---\nhistory:\n    - { version: \"1.0\", date: 2026-09-01 }  # first\n    - { version: \"1.1\", date: 2026-11-04, author: Ann, changes: Fix }\n# end\nnote: x\n---\n"
        );
        let block = "---\nhistory:\n- version: \"1.0\"\n  date: 2026-09-01\n---\n";
        let out = updated(block, |fm| fm.history.push(entry("1.1", "Fix")));
        assert_eq!(
            out.value,
            "---\nhistory:\n- version: \"1.0\"\n  date: 2026-09-01\n- version: \"1.1\"\n  date: 2026-11-04\n  author: Ann\n  changes: Fix\n---\n"
        );
        assert!(out.warnings.is_empty());
    }

    /// History rows edited, removed or added in Word (WRD-11): each entry kept keeps its
    /// lines, comments included; the others follow the style of the last entry.
    #[test]
    fn wrd_11_update_patches_edited_and_removed_history_entries_in_their_style() {
        let flow = "---\nhistory:\n  - { version: \"1.0\", date: 2026-09-01 }  # first\n  # second\n  - { version: \"1.1\", date: 2026-10-01 }\n  - {version: \"1.2\", date: 2026-11-01}\nnote: x\n---\n";
        let out = updated(flow, |fm| {
            fm.history.remove(0);
            fm.history[0].changes = Some("Fix".into());
            fm.history.push(entry("1.3", "New"));
        });
        assert_eq!(
            out.value,
            "---\nhistory:\n  # second\n  - { version: \"1.1\", date: 2026-10-01, changes: Fix }\n  - {version: \"1.2\", date: 2026-11-01}\n  - { version: \"1.3\", date: 2026-11-04, author: Ann, changes: New }\nnote: x\n---\n"
        );
        assert!(out.warnings.is_empty());
        let block = "---\nhistory:\n- version: \"1.0\"\n  date: 2026-09-01\n- version: \"1.1\"\n  date: 2026-10-01\n---\n";
        let out = updated(block, |fm| fm.history.reverse());
        assert_eq!(
            out.value,
            "---\nhistory:\n- version: \"1.1\"\n  date: 2026-10-01\n- version: \"1.0\"\n  date: 2026-09-01\n---\n"
        );
        // Every entry removed removes the key.
        let out = updated(block, |fm| fm.history.clear());
        assert_eq!(out.value, "---\n---\n");
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn fmt_09_history_comments_stay_when_entries_are_edited_removed_or_added() {
        let source = "---\nhistory:\n  - version: \"1.0\"\n    date: 2026-09-01 # kickoff\n    # internal\n    changes: First\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n";
        // Edited: only the changed key line is rewritten, comments and blank lines stay.
        let out = updated(source, |fm| {
            fm.history[0].date = "2026-09-02".into();
            fm.history[0].changes = None;
            fm.history[0].author = Some("Ann".into());
        });
        assert_eq!(
            out.value,
            "---\nhistory:\n  - version: \"1.0\"\n    date: 2026-09-02 # kickoff\n    # internal\n    author: Ann\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n"
        );
        assert!(out.warnings.is_empty());
        // A new version in its place is the same entry edited.
        let out = updated(source, |fm| fm.history[0].version = "1.0.1".into());
        assert!(out.value.contains("  - version: \"1.0.1\"\n    date: 2026-09-01 # kickoff\n    # internal\n    changes: First\n\n  # reviewed by the client\n"), "{}", out.value);
        // Removed: its comment lines stay.
        let out = updated(source, |fm| {
            fm.history.remove(0);
        });
        assert_eq!(
            out.value,
            "---\nhistory:\n    # internal\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n"
        );
        // Added: the entries around it keep their lines, the comment above the next one too.
        let out = updated(source, |fm| fm.history.insert(1, entry("1.0.5", "Patch")));
        assert_eq!(
            out.value,
            "---\nhistory:\n  - version: \"1.0\"\n    date: 2026-09-01 # kickoff\n    # internal\n    changes: First\n  - version: \"1.0.5\"\n    date: 2026-11-04\n    author: Ann\n    changes: Patch\n\n  # reviewed by the client\n  - version: \"1.1\"\n    date: 2026-10-01\n---\n"
        );
        // Every entry removed: the comments stay without the key.
        let out = updated(source, |fm| fm.history.clear());
        assert_eq!(
            out.value,
            "---\n    # internal\n  # reviewed by the client\n---\n"
        );
    }

    #[test]
    fn update_keeps_crlf_line_endings() {
        let source = "---\r\ntitle: Old\r\nhistory:\r\n  - version: \"1.0\"\r\n    date: 2026-09-01\r\n---\r\nBody\r\n";
        let out = updated(source, |fm| {
            fm.title = Some("New".into());
            fm.history.push(entry("1.1", "Fix"));
        });
        assert_eq!(
            out.value,
            "---\r\ntitle: New\r\nhistory:\r\n  - version: \"1.0\"\r\n    date: 2026-09-01\r\n  - version: \"1.1\"\r\n    date: 2026-11-04\r\n    author: Ann\r\n    changes: Fix\r\n---\r\nBody\r\n"
        );
    }

    #[test]
    fn fmt_09_unpatchable_layout_is_rewritten_whole_with_a_warning() {
        let source = "---\nhistory: [{ version: \"1.0\", date: 2026-09-01 }]\nnote: x\n---\nBody\n";
        let out = updated(source, |fm| fm.history.push(entry("1.1", "Fix")));
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(out.warnings[0].id, "FMT-09");
        assert!(out.value.ends_with("---\nBody\n"), "{}", out.value);
        // Changing an existing entry is no append either.
        let out = updated(source, |fm| fm.history[0].version = "0.9".into());
        assert_eq!(out.warnings[0].id, "FMT-09");
    }

    fn field(
        target: &str,
        configure: impl FnOnce(&mut crate::profile::Field),
    ) -> crate::profile::Field {
        let mut field = crate::profile::Field {
            target: Some(Target::Property(target.to_string())),
            ..Default::default()
        };
        configure(&mut field);
        field
    }

    fn profile(fields: Vec<(&str, crate::profile::Field)>) -> Profile {
        Profile {
            id: "test".to_string(),
            name: "Test".to_string(),
            template: Some("t.docx".to_string()),
            output_name: None,
            body: Body {
                start: BodyStart::Marker,
            },
            fields: fields
                .into_iter()
                .map(|(key, field)| (key.to_string(), field))
                .collect::<IndexMap<_, _>>(),
            version_table: None,
            styles: Default::default(),
            options: Options::default(),
            typography: Default::default(),
            layout: Default::default(),
            page_numbers: Default::default(),
            align_proofing: false,
            option_aliases: Default::default(),
            linked_properties: Default::default(),
        }
    }

    fn resolved(
        profile: &Profile,
        fm: &FrontMatter,
        explicit: &[(&str, &str)],
    ) -> Result<Output<Vec<ResolvedField>>, Error> {
        let explicit: Vec<_> = explicit
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        resolve_fields(profile, fm, &explicit, false, "und")
    }

    fn texts(output: &Output<Vec<ResolvedField>>) -> Vec<&str> {
        output.value.iter().map(|f| f.text.as_str()).collect()
    }

    #[test]
    fn set_fills_reserved_and_custom_keys() {
        let mut fm = parsed("---\nauthor: [A, B]\nclient: Old\nteam: X\n---\n")
            .value
            .0;
        fm.set("title", "T").unwrap();
        fm.set("author", "C").unwrap();
        fm.set("toc", "true").unwrap();
        fm.set("client", "New").unwrap();
        fm.set("site", "Lyon").unwrap();
        assert_eq!(fm.title.as_deref(), Some("T"));
        assert_eq!(fm.author, ["C"]);
        assert_eq!(fm.toc, Some(true));
        let custom: Vec<_> = fm.custom.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(custom, ["client", "team", "site"]);
        assert_eq!(fm.custom[0].1, Value::Scalar("New".into()));
    }

    #[test]
    fn apply_values_follows_the_field_source_and_sets_custom_keys() {
        let profile = profile(vec![
            (
                "issued",
                field("Issued", |f| f.source = Some("date".into())),
            ),
            ("title", field("Title", |_| {})),
        ]);
        let mut fm = parsed("---\ntitle: Old\nauthor: [A, B]\n---\n").value.0;
        let values: Vec<(String, String)> = [
            ("issued", "2026-11-04"),
            ("title", "New"),
            ("client", "ACME"),
            ("author", "A, B"),
            ("subtitle", " "),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        assert!(fm.apply_values(&profile, &values).unwrap());
        assert_eq!(fm.date.as_deref(), Some("2026-11-04"));
        assert_eq!(fm.title.as_deref(), Some("New"));
        assert_eq!(fm.custom, [("client".to_string(), text("ACME"))]);
        // Unchanged and empty values are skipped: the list stays a list.
        assert_eq!(fm.author, ["A", "B"]);
        assert_eq!(fm.subtitle, None);
        assert!(!fm.apply_values(&profile, &values).unwrap());
    }

    #[test]
    fn fmt_06_an_explicit_author_of_several_lines_sets_a_list() {
        // With a field that holds one value, and without any field.
        let with_field = profile(vec![("author", field("Author", |_| {}))]);
        for profile in [&with_field, &profile(vec![])] {
            let mut fm = parsed("---\nauthor: Ann\n---\n").value.0;
            let values = vec![("author".to_string(), "Ann\n Bob \n".to_string())];
            assert!(fm.apply_values(profile, &values).unwrap());
            assert_eq!(fm.author, ["Ann", "Bob"]);
            assert_eq!(fm.render(), "---\nauthor:\n  - Ann\n  - Bob\n---\n");
            assert!(!fm.apply_values(profile, &values).unwrap());
        }
        // The field shows them joined, as it shows a list in the front matter.
        let out = resolved(
            &with_field,
            &FrontMatter::default(),
            &[("author", "Ann\nBob")],
        );
        assert_eq!(texts(&out.unwrap()), ["Ann, Bob"]);
    }

    #[test]
    fn fmt_06_an_empty_author_removes_the_key_unless_a_field_reads_it() {
        let empty = vec![("author".to_string(), " ".to_string())];
        // No field: the authors cleared in the app go.
        let mut fm = parsed("---\nauthor: [Ann, Bob]\ntoc: true\n---\n").value.0;
        assert!(fm.apply_values(&profile(vec![]), &empty).unwrap());
        assert_eq!(fm.render(), "---\ntoc: true\n---\n");
        assert!(!fm.apply_values(&profile(vec![]), &empty).unwrap());
        // A field falls back to its default: the document keeps its value.
        let with_field = profile(vec![("author", field("Author", |_| {}))]);
        let mut fm = parsed("---\nauthor: Ann\n---\n").value.0;
        assert!(!fm.apply_values(&with_field, &empty).unwrap());
        assert_eq!(fm.author, ["Ann"]);
        // `toc: false` is written, never dropped; `history` takes no value.
        let toc = vec![("toc".to_string(), "false".to_string())];
        assert!(fm.apply_values(&with_field, &toc).unwrap());
        assert_eq!(fm.toc, Some(false));
        let history = vec![("history".to_string(), String::new())];
        assert!(fm.apply_values(&with_field, &history).is_err());
    }

    #[test]
    fn tpl_41_several_values_come_from_a_list_lines_or_a_default() {
        let multiple = |join| {
            field("Related", move |f| {
                f.multiple = true;
                f.join = join;
                f.default = Some(FieldDefault::Fixed("Spec A\n\nSpec B".into()));
            })
        };
        let profile = profile(vec![
            ("related", multiple(None)),
            ("scope", multiple(Some(crate::profile::Join::Comma))),
            ("team", field("Team", |_| {})),
        ]);
        let fm = parsed("---\nrelated: [Plan, \"\", Budget]\nscope: Paris\nteam: [X, Y]\n---\n")
            .value
            .0;
        let out = resolved(&profile, &fm, &[]).unwrap();
        // A list gives its items, a scalar one value; a field without `multiple` joins (FMT-06).
        assert_eq!(texts(&out), ["Plan\nBudget", "Paris", "X, Y"]);
        assert_eq!(out.value[0].values, ["Plan", "Budget"]);
        assert_eq!(out.value[2].values, ["X, Y"]);
        // An explicit value and a default give one value per line, empty lines left out.
        let out = resolved(
            &profile,
            &FrontMatter::default(),
            &[("related", "A\r\n B \n")],
        );
        assert_eq!(texts(&out.unwrap()), ["A\nB", "Spec A, Spec B", ""]);
    }

    #[test]
    fn tpl_41_an_explicit_value_of_several_values_sets_a_list() {
        let profile = profile(vec![("related", field("Related", |f| f.multiple = true))]);
        let mut fm = parsed("---\nrelated: [A, B]\n---\n").value.0;
        let values = |text: &str| vec![("related".to_string(), text.to_string())];
        assert!(!fm.apply_values(&profile, &values("A\nB")).unwrap());
        assert!(fm.apply_values(&profile, &values("A\nC\n")).unwrap());
        assert_eq!(fm.items("related"), ["A", "C"]);
        assert_eq!(fm.render(), "---\nrelated:\n  - A\n  - C\n---\n");
    }

    #[test]
    fn tpl_41_several_values_of_a_reserved_key_stay_apart_or_are_refused() {
        let several = |name: &'static str| {
            (
                name,
                field(name, |f| {
                    f.multiple = true;
                    f.join = Some(crate::profile::Join::Comma);
                }),
            )
        };
        let profile = profile(vec![several("status"), several("date")]);
        let explicit = |key: &str| vec![(key.to_owned(), "Alpha\nBravo".to_owned())];
        let mut fm = FrontMatter::default();
        assert!(fm.apply_values(&profile, &explicit("status")).unwrap());
        // Written and read again, the two values are still two.
        let rendered = fm.render();
        assert_eq!(rendered, "---\nstatus: \"Alpha\\nBravo\"\n---\n");
        let again = parsed(&rendered).value.0;
        assert_eq!(again.items("status"), ["Alpha", "Bravo"]);
        let out = resolve_fields(&profile, &again, &[], false, "en").unwrap();
        assert_eq!(out.value[0].values, ["Alpha", "Bravo"]);
        assert!(!fm.apply_values(&profile, &explicit("status")).unwrap());
        let refused = fm.apply_values(&profile, &explicit("date")).unwrap_err();
        assert!(refused.to_string().contains("`date`"), "{refused}");
        assert_eq!(fm.date, None);
    }

    #[test]
    fn tpl_41_a_single_value_source_refuses_multiple_values_only_when_used() {
        let release = field("Release", |f| {
            f.multiple = true;
            f.source = Some("version".into());
            f.default = Some(FieldDefault::Fixed("A\nB".into()));
        });
        let profile = profile(vec![("release", release)]);
        let mut fm = FrontMatter::default();
        let error = resolved(&profile, &fm, &[]).unwrap_err();
        assert_eq!(error.text().arg("key"), Some("version"));

        // A document value wins over an invalid default, as does a single explicit value.
        fm.version = Some("1,5".into());
        assert_eq!(texts(&resolved(&profile, &fm, &[]).unwrap()), ["1,5"]);
        let explicit = |value| resolved(&profile, &fm, &[("release", value)]);
        assert_eq!(texts(&explicit("2,0").unwrap()), ["2,0"]);
        assert_eq!(explicit("A\nB").unwrap_err().text(), error.text());
    }

    #[test]
    fn set_rejects_structured_keys_and_bad_booleans() {
        let mut fm = FrontMatter::default();
        for (key, value) in [("history", "x"), ("formwork", "x"), ("toc", "maybe")] {
            assert!(
                matches!(fm.set(key, value), Err(Error::FrontMatter(_))),
                "{key}"
            );
        }
    }

    #[test]
    fn text_joins_lists_with_the_separator() {
        let fm = parsed("---\nauthor: [A, B]\nteam: [X, Y]\nempty: \"\"\n---\n")
            .value
            .0;
        let mut profile = profile(vec![]);
        assert_eq!(fm.text("author", &profile).as_deref(), Some("A, B"));
        profile.options.author_separator = Some(" & ".into());
        assert_eq!(fm.text("team", &profile).as_deref(), Some("X & Y"));
        assert_eq!(fm.text("empty", &profile), None);
        assert_eq!(fm.text("absent", &profile), None);
    }

    #[test]
    fn resolution_order_is_explicit_then_front_matter_then_default_then_empty() {
        let profile = profile(vec![
            ("title", field("t", |f| f.default = Some("Default".into()))),
            ("status", field("s", |f| f.default = Some("Draft".into()))),
            ("subtitle", field("u", |_| {})),
        ]);
        let fm = FrontMatter {
            title: Some("From front matter".into()),
            ..FrontMatter::default()
        };

        let out = resolved(&profile, &fm, &[]).unwrap();
        assert_eq!(texts(&out), ["From front matter", "Draft", ""]);

        let out = resolved(&profile, &fm, &[("title", "Explicit")]).unwrap();
        assert_eq!(texts(&out), ["Explicit", "Draft", ""]);
    }

    #[test]
    fn source_reads_another_key_including_custom_ones() {
        let profile = profile(vec![
            ("customer", field("c", |f| f.source = Some("client".into()))),
            ("tags", field("g", |_| {})),
        ]);
        let fm = FrontMatter {
            custom: vec![
                ("client".into(), text("ACME")),
                ("tags".into(), Value::List(vec![text("a"), text("b")])),
            ],
            ..FrontMatter::default()
        };
        let out = resolved(&profile, &fm, &[]).unwrap();
        assert_eq!(texts(&out), ["ACME", "a, b"]);
    }

    #[test]
    fn disabled_fields_are_skipped() {
        let profile = profile(vec![
            ("title", field("t", |f| f.disabled = true)),
            ("status", field("s", |_| {})),
        ]);
        let out = resolved(&profile, &FrontMatter::default(), &[]).unwrap();
        assert_eq!(out.value.len(), 1);
        assert_eq!(out.value[0].key, "status");
    }

    #[test]
    fn missing_required_fields_are_listed() {
        let profile = profile(vec![
            ("title", field("t", |f| f.required = true)),
            ("status", field("s", |f| f.required = true)),
            ("subtitle", field("u", |f| f.required = true)),
        ]);
        let fm = FrontMatter {
            status: Some("Ok".into()),
            ..FrontMatter::default()
        };
        match resolved(&profile, &fm, &[]) {
            Err(Error::MissingFields(keys)) => assert_eq!(keys, ["title", "subtitle"]),
            other => panic!("expected MissingFields, got {other:?}"),
        }
        let allowed = resolve_fields(&profile, &fm, &[], true, "und").unwrap();
        assert_eq!(texts(&allowed), ["", "Ok", ""]);
    }

    #[test]
    fn a_default_satisfies_a_required_field() {
        let profile = profile(vec![(
            "status",
            field("s", |f| {
                f.required = true;
                f.default = Some("Draft".into());
            }),
        )]);
        let out = resolved(&profile, &FrontMatter::default(), &[]).unwrap();
        assert_eq!(texts(&out), ["Draft"]);
    }

    #[test]
    fn fmt_06_authors_are_joined_with_the_separator() {
        let mut profile = profile(vec![("author", field("a", |_| {}))]);
        let mut fm = FrontMatter {
            author: vec!["Jean".into(), "Marie".into()],
            ..FrontMatter::default()
        };
        assert_eq!(
            texts(&resolved(&profile, &fm, &[]).unwrap()),
            ["Jean, Marie"]
        );

        profile.options.author_separator = Some(" & ".into());
        assert_eq!(
            texts(&resolved(&profile, &fm, &[]).unwrap()),
            ["Jean & Marie"]
        );

        fm.formwork.author_separator = Some("; ".into());
        assert_eq!(
            texts(&resolved(&profile, &fm, &[]).unwrap()),
            ["Jean; Marie"]
        );
    }

    fn date_text(format: &str, lang: &str, iso: &str) -> String {
        let profile = profile(vec![(
            "date",
            field("d", |f| f.format = Some(format.into())),
        )]);
        let fm = FrontMatter {
            date: Some(iso.into()),
            lang: Some(lang.into()),
            ..FrontMatter::default()
        };
        resolved(&profile, &fm, &[]).unwrap().value.remove(0).text
    }

    #[test]
    fn fmt_07_dates_in_fr_fr() {
        assert_eq!(date_text("dd/MM/yyyy", "fr-FR", "2026-06-05"), "05/06/2026");
        assert_eq!(
            date_text("dd MMMM yyyy", "fr-FR", "2026-02-20"),
            "20 février 2026"
        );
        assert_eq!(
            date_text("dd MMMM yyyy", "fr-FR", "2026-08-01"),
            "01 août 2026"
        );
    }

    #[test]
    fn tpl_05_each_field_has_its_own_date_format() {
        assert_eq!(date_text("MM/yy", "fr-FR", "2026-06-05"), "06/26");
        assert_eq!(
            date_text("dd MMMM yyyy", "en-US", "2026-10-20"),
            "20 October 2026"
        );
        assert_eq!(date_text("MMMM yy", "en-US", "2026-03-09"), "March 26");
    }

    #[test]
    fn date_format_falls_back_to_options() {
        let profile = profile(vec![("date", field("d", |_| {}))]);
        let mut fm = FrontMatter {
            date: Some("2026-10-20".into()),
            ..FrontMatter::default()
        };
        assert_eq!(
            texts(&resolved(&profile, &fm, &[]).unwrap()),
            ["2026-10-20"]
        );
        fm.formwork.date_format = Some("dd/MM/yyyy".into());
        assert_eq!(
            texts(&resolved(&profile, &fm, &[]).unwrap()),
            ["20/10/2026"]
        );
    }

    #[test]
    fn dates_that_cannot_be_formatted_are_kept_with_a_warning() {
        let with_format = |format: &str| {
            profile(vec![(
                "date",
                field("d", |f| f.format = Some(format.into())),
            )])
        };
        let fm = FrontMatter {
            date: Some("next Tuesday".into()),
            ..FrontMatter::default()
        };
        let out = resolved(&with_format("dd/MM/yyyy"), &fm, &[]).unwrap();
        assert_eq!(texts(&out), ["next Tuesday"]);
        assert_eq!(out.warnings[0].id, "FMT-07");

        let fm = FrontMatter {
            date: Some("2026-10-20".into()),
            lang: Some("ja-JP".into()),
            ..FrontMatter::default()
        };
        let out = resolved(&with_format("MMMM"), &fm, &[]).unwrap();
        assert_eq!(texts(&out), ["October"]);
        assert_eq!(out.warnings[0].id, "FMT-07");
    }

    #[test]
    fn versions_are_shown_as_written() {
        let profile = profile(vec![(
            "version",
            field("v", |f| f.format = Some("x.yz".into())),
        )]);
        for written in ["1.2", "1.10", "2.05", "draft"] {
            let fm = FrontMatter {
                version: Some(written.into()),
                ..FrontMatter::default()
            };
            let out = resolved(&profile, &fm, &[]).unwrap();
            assert_eq!(texts(&out), [written]);
            assert!(out.warnings.is_empty());
        }
    }

    #[test]
    fn fmt_07_format_date_follows_the_language() {
        let out = format_date("2026-10-20", "dd MMMM yyyy", Some("fr-FR"));
        assert_eq!(out.value, "20 octobre 2026");
        assert!(out.warnings.is_empty());
        let out = format_date("2026-10-20", "MMMM yy", Some("ja-JP"));
        assert_eq!(out.value, "October 26");
        assert_eq!(out.warnings[0].id, "FMT-07");
        let out = format_date("soon", "dd/MM/yyyy", None);
        assert_eq!(out.value, "soon");
        assert_eq!(out.warnings[0].id, "FMT-07");
    }

    #[test]
    fn fmt_07_dates_are_read_in_every_accepted_form() {
        let fr = Some("fr-FR");
        let en = Some("en");
        for (written, format, lang) in [
            ("2026-12-03", "dd/MM/yyyy", fr),
            ("03/12/2026", "d MMMM yyyy", fr),
            ("3/12/2026", "d MMMM yyyy", fr),
            ("03.12.2026", "d MMMM yyyy", fr),
            ("3 décembre 2026", "dd/MM/yyyy", fr),
            ("3 Décembre 2026", "MM/yy", fr),
            ("3 December 2026", "dd/MM/yyyy", en),
            ("December 3, 2026", "d MMMM yyyy", en),
            ("3 December 2026", "d MMMM yyyy", None),
            ("3 Dezember 2026", "dd.MM.yyyy", Some("de")),
            ("3 diciembre 2026", "dd/MM/yyyy", Some("es-ES")),
            // The field's own display format, whatever it is, English included.
            ("03/12/2026", "dd/MM/yyyy", en),
            ("12-03-2026", "MM-dd-yyyy", fr),
            ("Le 3 décembre 2026", "'Le' d MMMM yyyy", fr),
            ("jeudi 3 décembre 2026", "EEEE d MMMM yyyy", fr),
            ("December 3 2026", "dd/MM/yyyy", en),
            ("3 Dec 2026", "dd/MM/yyyy", en),
            ("03.12.2026", "d MMMM yyyy", Some("de-DE")),
            ("3. Dezember 2026", "d MMMM yyyy", Some("de")),
            ("3 de diciembre de 2026", "d MMMM yyyy", Some("es")),
        ] {
            assert_eq!(
                read_date(written, format, lang).as_deref(),
                Some("2026-12-03"),
                "{written} as {format} in {lang:?}"
            );
        }
        // The French ordinal of the first of the month.
        for written in ["1er décembre 2026", "mardi 1er décembre 2026"] {
            assert_eq!(
                read_date(written, "EEEE d MMMM yyyy", fr).as_deref(),
                Some("2026-12-01"),
                "{written}"
            );
        }
        // A month-only format reads as the first of the month.
        assert_eq!(
            read_date("12/2026", "MM/yyyy", fr).as_deref(),
            Some("2026-12-01")
        );
    }

    #[test]
    fn fmt_07_an_ambiguous_or_impossible_date_is_kept_with_the_accepted_forms() {
        // In English, 03/12/2026 could be the 3rd of December or March 12.
        let out = format_date("03/12/2026", "d MMMM yyyy", Some("en-GB"));
        assert_eq!(out.value, "03/12/2026");
        assert_eq!(out.warnings.len(), 1);
        let text = &out.warnings[0].message;
        assert!(text.contains("could be swapped"), "{text}");
        assert!(
            text.contains("2026-12-31, 31 December 2026, December 31, 2026"),
            "{text}"
        );
        // A day above 12 cannot be a month: the date reads day first.
        let out = format_date("15/01/2027", "d MMMM yyyy", Some("en"));
        assert_eq!(
            (out.value.as_str(), out.warnings),
            ("15 January 2027", vec![])
        );
        // Month first is not an English form, and not ambiguous either.
        let out = format_date("01/15/2027", "d MMMM yyyy", Some("en"));
        assert_eq!(out.value, "01/15/2027");
        let text = &out.warnings[0].message;
        assert!(!text.contains("could be swapped"), "{text}");
        // A day beyond the month is no date, in any form.
        for (written, lang) in [("31/02/2026", "fr"), ("2026-02-31", "fr")] {
            let out = format_date(written, "dd/MM/yyyy", Some(lang));
            assert_eq!(out.value, written);
            assert_eq!(out.warnings[0].id, "FMT-07");
            let text = &out.warnings[0].message;
            assert!(
                text.contains("2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026"),
                "{text}"
            );
        }
    }

    #[test]
    fn fmt_07_date_forms_name_iso_the_field_format_and_the_language_forms() {
        assert_eq!(
            date_forms("MM/yy", Some("fr")),
            [
                "2026-12-31",
                "12/26",
                "31/12/2026",
                "31.12.2026",
                "31 décembre 2026"
            ]
        );
        assert_eq!(
            date_forms("d MMMM yyyy", Some("de-DE")),
            [
                "2026-12-31",
                "31 Dezember 2026",
                "31.12.2026",
                "31. Dezember 2026"
            ]
        );
        assert_eq!(
            date_forms("dd/MM/yyyy", Some("es")),
            [
                "2026-12-31",
                "31/12/2026",
                "31 de diciembre de 2026",
                "31 diciembre 2026"
            ]
        );
        assert_eq!(
            date_forms("dd/MM/yyyy", Some("ja")),
            ["2026-12-31", "31/12/2026"]
        );
    }

    #[test]
    fn fmt_07_french_writes_the_first_of_the_month_1er_as_word_does() {
        // What French Word shows (checked in Word, 2026-12-11).
        for (format, first, second) in [
            ("d MMMM yyyy", "1er septembre 2026", "2 septembre 2026"),
            ("dd MMMM yyyy", "01 septembre 2026", "02 septembre 2026"),
            (
                "EEEE d MMMM yyyy",
                "mardi 1er septembre 2026",
                "mercredi 2 septembre 2026",
            ),
            ("d/MM/yyyy", "1/09/2026", "2/09/2026"),
            ("d MMM yyyy", "1 sept. 2026", "2 sept. 2026"),
        ] {
            for (iso, shown) in [("2026-09-01", first), ("2026-09-02", second)] {
                let out = format_date(iso, format, Some("fr-FR"));
                assert_eq!(out.value, shown, "{format}");
                assert!(out.warnings.is_empty(), "{format}");
                // The round trip: what is shown reads back as the same date.
                assert_eq!(
                    read_date(&out.value, format, Some("fr-FR")).as_deref(),
                    Some(iso),
                    "{format}"
                );
            }
        }
        // Both written forms are read; other languages keep the digit.
        assert_eq!(
            read_date("1 septembre 2026", "d MMMM yyyy", Some("fr")).as_deref(),
            Some("2026-09-01")
        );
        assert_eq!(
            format_date("2026-09-01", "d MMMM yyyy", Some("en")).value,
            "1 September 2026"
        );
        assert_eq!(
            format_date("2026-09-01", "d MMMM yyyy", Some("es")).value,
            "1 septiembre 2026"
        );
    }

    #[test]
    fn fmt_07_fields_accept_natural_dates() {
        assert_eq!(
            date_text("d MMMM yyyy", "fr-FR", "03/12/2026"),
            "3 décembre 2026"
        );
        assert_eq!(
            date_text("dd/MM/yyyy", "fr", "3 décembre 2026"),
            "03/12/2026"
        );
        assert_eq!(date_text("MM/yyyy", "en", "December 3, 2026"), "12/2026");
    }

    #[test]
    fn fmt_07_a_free_text_field_keeps_its_value_as_written() {
        let free = profile(vec![
            ("date", field("d", |f| f.format = Some(String::new()))),
            ("due", field("u", |f| f.format = Some(String::new()))),
        ]);
        let mut fm = FrontMatter {
            date: Some("fin 2026".into()),
            custom: vec![("due".into(), text("2026-12-03"))],
            ..FrontMatter::default()
        };
        fm.formwork.date_format = Some("dd/MM/yyyy".into());
        let out = resolved(&free, &fm, &[]).unwrap();
        assert_eq!(texts(&out), ["fin 2026", "2026-12-03"]);
        assert!(out.warnings.is_empty());
        assert!(is_free_text(&free.fields["due"]));
    }

    #[test]
    fn wrd_11_parse_date_reverses_format_date() {
        let fr = Some("fr-FR");
        for (text, format, lang) in [
            ("12 juin 2026", "dd MMMM yyyy", fr),
            ("12 JUIN 2026", "dd MMMM yyyy", fr),
            ("12\u{a0}juin  2026", "dd MMMM yyyy", fr),
            ("12/06/2026", "dd/MM/yyyy", None),
            ("12/6/26", "dd/MM/yy", None),
            ("June 12, 2026", "MMMM dd, yyyy", None),
        ] {
            let iso = parse_date(text, format, lang);
            assert_eq!(iso.as_deref(), Some("2026-06-12"), "{text}");
        }
        for (text, format) in [
            ("1er juin 2026", "dd MMMM yyyy"),
            ("31/02/2026", "dd/MM/yyyy"),
            ("12/06/2026 x", "dd/MM/yyyy"),
            ("12 juin 2026", "dd/MM/yyyy"),
            // No year: not a date.
            ("12/06", "dd/MM"),
        ] {
            assert_eq!(parse_date(text, format, fr), None, "{text}");
        }
        // No day: the first of the month.
        for (text, format) in [("06/26", "MM/yy"), ("juin 2026", "MMMM yyyy")] {
            let iso = parse_date(text, format, fr);
            assert_eq!(iso.as_deref(), Some("2026-06-01"), "{text}");
        }
        assert_eq!(
            parse_date("29 février 2028", "dd MMMM yyyy", fr).as_deref(),
            Some("2028-02-29")
        );
        // Every date `format_date` writes reads back.
        let date = format_date("2026-12-01", "dd MMMM yyyy", fr).value;
        assert_eq!(
            parse_date(&date, "dd MMMM yyyy", fr).as_deref(),
            Some("2026-12-01")
        );
    }

    #[test]
    fn wrd_11_set_list_and_remove() {
        let (mut fm, _) = parsed("---\nauthor: A\ntags: [x]\ntitle: T\n---\n").value;
        fm.set_list("author", vec!["A".into(), "B".into()]).unwrap();
        fm.set_list("tags", vec!["y".into(), "z".into()]).unwrap();
        fm.set_list("title", vec!["U".into(), "V".into()]).unwrap();
        assert!(fm.set_list("date", vec!["U".into(), "V".into()]).is_err());
        assert_eq!(fm.author, ["A", "B"]);
        assert_eq!(
            fm.custom[0],
            ("tags".to_string(), Value::List(vec![text("y"), text("z")]))
        );
        assert_eq!(fm.title.as_deref(), Some("U\nV"));
        fm.remove("title");
        fm.remove("tags");
        fm.remove("author");
        fm.remove("missing");
        assert_eq!(fm, FrontMatter::default());
    }

    fn date_default(date: crate::profile::DateDefault) -> FieldDefault {
        FieldDefault::Date { date }
    }

    #[test]
    fn d8_defaults_fill_only_fields_the_document_leaves_empty() {
        use crate::profile::DateDefault::{Conversion, File};
        let mut dated = profile(vec![
            ("status", field("s", |f| f.default = Some("Draft".into()))),
            (
                "date",
                field("d", |f| f.default = Some(date_default(Conversion))),
            ),
            (
                "issued",
                field("i", |f| f.default = Some(date_default(File))),
            ),
            (
                "scanned",
                field("c", |f| f.default = Some(date_default(File))),
            ),
        ]);
        // Before settling, a date default stands for no value.
        let out = resolved(&dated, &FrontMatter::default(), &[]).unwrap();
        assert_eq!(texts(&out), ["Draft", "", "", ""]);

        let dates = DefaultDates {
            conversion: "2026-11-15".into(),
            file: Some("2026-11-02".into()),
        };
        settle_date_defaults(&mut dated, &dates);
        let out = resolved(&dated, &FrontMatter::default(), &[]).unwrap();
        assert_eq!(
            texts(&out),
            ["Draft", "2026-11-15", "2026-11-02", "2026-11-02"]
        );

        // The document's value wins over every kind of default, and an explicit one wins
        // over the document.
        let fm = parsed("---\nstatus: Final\ndate: 2026-01-05\nissued: 2026-02-01\n---\n")
            .value
            .0;
        let out = resolved(&dated, &fm, &[("issued", "2026-03-01")]).unwrap();
        assert_eq!(
            texts(&out),
            ["Final", "2026-01-05", "2026-03-01", "2026-11-02"]
        );

        // An unknown file date leaves the field without a default.
        let mut unknown = profile(vec![(
            "issued",
            field("i", |f| f.default = Some(date_default(File))),
        )]);
        settle_date_defaults(
            &mut unknown,
            &DefaultDates {
                conversion: "2026-11-15".into(),
                file: None,
            },
        );
        assert_eq!(unknown.fields["issued"].default, None);
    }

    /// 2026-11-12 is a Thursday.
    const DATED: [(&str, &str, &str); 7] = [
        ("en", "Thursday 12 November 2026", "12 Nov 2026"),
        ("fr", "jeudi 12 novembre 2026", "12 nov. 2026"),
        ("de", "Donnerstag 12 November 2026", "12 Nov. 2026"),
        ("es", "jueves 12 noviembre 2026", "12 nov. 2026"),
        ("it", "giovedì 12 novembre 2026", "12 nov 2026"),
        ("nl", "donderdag 12 november 2026", "12 nov. 2026"),
        ("pt", "quinta-feira 12 novembro 2026", "12 nov. 2026"),
    ];

    #[test]
    fn d9_new_tokens_in_every_language_format_and_read_back() {
        for (lang, long, short) in DATED {
            let out = format_date("2026-11-12", "EEEE d MMMM yyyy", Some(lang));
            assert_eq!(out.value, long, "{lang}");
            assert!(out.warnings.is_empty(), "{lang}");
            assert_eq!(
                format_date("2026-11-12", "dd MMM yyyy", Some(lang)).value,
                short,
                "{lang}"
            );
            for (text, format) in [(long, "EEEE d MMMM yyyy"), (short, "dd MMM yyyy")] {
                assert_eq!(
                    parse_date(text, format, Some(lang)).as_deref(),
                    Some("2026-11-12"),
                    "{lang}: {text}"
                );
                // Names of another language read back too, e.g. a document without `lang`.
                assert_eq!(
                    parse_date(text, format, None).as_deref(),
                    Some("2026-11-12"),
                    "{lang}: {text} without a language"
                );
            }
        }
        // `d` drops the leading zero, `dd` keeps it; both read one or two digits.
        assert_eq!(format_date("2026-03-05", "d/MM/yy", None).value, "5/03/26");
        assert_eq!(
            parse_date("5/03/26", "d/MM/yy", None).as_deref(),
            Some("2026-03-05")
        );
        // Months whose short name starts another one read the right month.
        for month in 1..=12 {
            let iso = format!("2026-{month:02}-01");
            for (lang, _, _) in DATED {
                let text = format_date(&iso, "d MMM yyyy", Some(lang)).value;
                assert_eq!(
                    parse_date(&text, "d MMM yyyy", Some(lang)).as_deref(),
                    Some(iso.as_str()),
                    "{lang}: {text}"
                );
            }
        }
    }

    #[test]
    fn fmt_07_word_date_formats_format_and_parse() {
        let (en, fr) = (Some("en"), Some("fr"));
        let ldml = |word: &str| {
            let out = word_to_ldml(word);
            assert_eq!(out.warnings, [], "{word}");
            out.value
        };
        assert_eq!(ldml("M/d/yyyy"), "M/d/yyyy");
        assert_eq!(ldml("dddd d MMMM yyyy"), "EEEE d MMMM yyyy");
        assert_eq!(ldml("ddd d MMM yy"), "EEE d MMM yy");
        assert_eq!(ldml("d/M/y"), "d/M/yy");
        assert_eq!(ldml("d 'de' MMMM 'de' yyyy"), "d 'de' MMMM 'de' yyyy");
        assert_eq!(ldml("'mars' d"), "'mars' d");
        for (word, ldml_format) in [
            ("dddd d MMMM yyyy", "EEEE d MMMM yyyy"),
            ("M/d/yyyy", "M/d/yyyy"),
            ("ddd dd/MM/yyyy", "EEE dd/MM/yyyy"),
            ("d 'de' MMMM 'de' yyyy", "d 'de' MMMM 'de' yyyy"),
        ] {
            assert_eq!(ldml(word), ldml_format);
            assert_eq!(ldml_to_word(ldml_format), word);
        }
        // Times are no dates: their letters stay text, with a warning.
        let time = word_to_ldml("dd/MM/yyyy HH:mm");
        assert_eq!(time.value, "dd/MM/yyyy 'HH':'mm'");
        assert_eq!(time.warnings.len(), 1);
        assert_eq!(time.warnings[0].id, "FMT-07");
        let cases = [
            ("M/d/yyyy", en, "3/4/2026"),
            ("dddd d MMMM yyyy", fr, "mercredi 4 mars 2026"),
            ("dddd d MMMM yyyy", en, "Wednesday 4 March 2026"),
            ("ddd d MMM yyyy", fr, "mer. 4 mars 2026"),
            ("ddd, MMM d, yyyy", en, "Wed, Mar 4, 2026"),
        ];
        for (word, lang, shown) in cases {
            // As a field takes it from the control, and as the control holds it.
            for format in [ldml(word), word.to_owned()] {
                let out = format_date("2026-03-04", &format, lang);
                assert_eq!(out.value, shown, "{format}");
                assert_eq!(out.warnings, []);
                assert_eq!(
                    read_date(shown, &format, lang).as_deref(),
                    Some("2026-03-04")
                );
            }
        }
        assert_eq!(parse_date("jeu. 4 mars 2026", "EEE d MMM yyyy", fr), None);
    }

    #[test]
    fn wrd_11_a_weekday_is_checked_against_the_date() {
        let fr = Some("fr");
        let format = "EEEE d MMMM yyyy";
        assert_eq!(
            parse_date("jeudi 12 novembre 2026", format, fr).as_deref(),
            Some("2026-11-12")
        );
        assert_eq!(parse_date("vendredi 12 novembre 2026", format, fr), None);
        assert_eq!(
            parse_date("JEUDI 12 NOVEMBRE 2026", format, fr).as_deref(),
            Some("2026-11-12")
        );
        // A weekday alone is no date.
        assert_eq!(parse_date("jeudi", "EEEE", fr), None);
        // A date that does not exist is neither written nor read.
        assert_eq!(
            format_date("2026-02-30", "EEEE", fr).warnings[0].id,
            "FMT-07"
        );
        assert_eq!(parse_date("lundi 30 février 2026", format, fr), None);
    }

    #[test]
    fn d9_names_follow_the_document_else_the_variant_language() {
        assert_eq!(date_lang(Some("fr-FR"), "en"), Some("fr-FR"));
        assert_eq!(date_lang(None, "de"), Some("de"));
        assert_eq!(date_lang(None, "und"), None);
        assert_eq!(date_lang(None, "ja"), None);

        let profile = profile(vec![(
            "date",
            field("d", |f| f.format = Some("d MMMM yyyy".into())),
        )]);
        let fm = FrontMatter {
            date: Some("2026-11-12".into()),
            ..FrontMatter::default()
        };
        let text = |fm: &FrontMatter, variant: &str| {
            resolve_fields(&profile, fm, &[], false, variant)
                .unwrap()
                .value
                .remove(0)
                .text
        };
        assert_eq!(text(&fm, "es"), "12 noviembre 2026");
        assert_eq!(text(&fm, "und"), "12 November 2026");
        let french = FrontMatter {
            lang: Some("fr".into()),
            ..fm
        };
        assert_eq!(text(&french, "es"), "12 novembre 2026");
    }

    #[test]
    fn values_list_every_key_with_a_text() {
        let fm = parsed(
            "---\nclient: ACME\ntitle: T\nauthor: [A, B]\ntoc: true\nempty: \"\"\nnested: { a: 1 }\nteam: [X, Y]\nhistory:\n  - { version: \"1.0\", date: 2026-01-01 }\n---\n",
        )
        .value
        .0;
        assert_eq!(
            fm.values(),
            [
                ("title".to_string(), "T".to_string()),
                ("author".into(), "A, B".into()),
                ("client".into(), "ACME".into()),
                ("team".into(), "X, Y".into()),
            ]
        );
    }
}
