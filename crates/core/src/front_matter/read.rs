//! Reads the YAML of a front matter into a [`FrontMatter`]: scalars keep their source
//! text, aliases are resolved within a node budget, and each reserved key is typed.

use std::collections::{HashMap, HashSet};

use serde_saphyr::granit_parser::{Event, Options as ParserOptions, Parser, ScalarStyle, StrInput};

use super::write::write_map;
use super::{FrontMatter, HistoryEntry, Value};
use crate::message;
use crate::profile::Options;
use crate::theme::Part;
use crate::{Error, Warning};

/// Builds a [`FrontMatter`] from the YAML between the delimiters.
pub(super) fn from_yaml(yaml: &str, warnings: &mut Vec<Warning>) -> Result<FrontMatter, Error> {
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

pub(super) fn bad(message: impl std::fmt::Display) -> Error {
    Error::FrontMatter(message.to_string())
}

/// Reads the first YAML document as a tree whose scalars keep their source text (FMT-01).
///
/// Aliases and merge keys (`<<: *base`) are resolved, and a plain null (`~`, `null` or
/// nothing) reads as an empty scalar: no value (FMT-01).
pub(super) fn read_document(yaml: &str) -> Result<Option<Value>, Error> {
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

pub(super) fn boolean(key: &str, value: Value) -> Result<bool, Error> {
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
pub(super) const OPTION_KEYS: [&str; 13] = [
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
pub(super) const THEME_KEY: &str = "theme";

/// The `formwork:` key that names the part making the PDF, beside the [`Options`].
pub(super) const PDF_KEY: &str = "pdf";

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
