//! Front matter of a Markdown document and field value resolution (SPEC §6.2).

use serde_saphyr::granit_parser::{Event, Parser, StrInput};

use crate::profile::{Options, Profile, Target};
use crate::warning::Location;
use crate::{Error, Output, Warning};

/// The YAML block at the top of a Markdown document.
///
/// Reserved keys are typed fields. Text values stay strings exactly as written,
/// so `version: 1.10` stays `"1.10"` (FMT-01). Dates stay ISO `YYYY-MM-DD` strings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrontMatter {
    /// Document title.
    pub title: Option<String>,
    /// Document subtitle.
    pub subtitle: Option<String>,
    /// Authors. YAML accepts a single string or a list (FMT-06).
    pub author: Vec<String>,
    /// Document date, ISO `YYYY-MM-DD`.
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
    /// Every other key, in source order. Kept through the round trip (FMT-05).
    pub custom: Vec<(String, Value)>,
}

/// One entry of the `history` list, i.e. one row of the version table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HistoryEntry {
    /// Version string, e.g. `1.0`.
    pub version: String,
    /// Date of the version, ISO `YYYY-MM-DD`.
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
    /// Final text, formatted with the field's date or version format.
    pub text: String,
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
            warnings.push(
                Warning::new(
                    "FMT-08",
                    "TOML front matter (+++) is not supported; kept as body",
                )
                .at(Location::Line(1)),
            );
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
        warnings.push(
            Warning::new("FMT-03", "blank lines before the front matter were ignored")
                .at(Location::Line(1)),
        );
    }
    let front_matter = from_yaml(&rest[opening_len..yaml_end], &mut warnings)?;
    Ok(Output {
        value: (front_matter, &rest[body_start..]),
        warnings,
    })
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
            "formwork" => fm.formwork = options(value, warnings)?,
            _ => fm.custom.push((key, value)),
        }
    }
    Ok(fm)
}

fn bad(message: impl std::fmt::Display) -> Error {
    Error::FrontMatter(message.to_string())
}

/// Reads the first YAML document as a tree whose scalars keep their source text (FMT-01).
fn read_document(yaml: &str) -> Result<Option<Value>, Error> {
    let mut events = Parser::new_from_str(yaml);
    loop {
        match next_event(&mut events)? {
            Some(Event::StreamStart | Event::DocumentStart(..)) => {}
            None | Some(Event::StreamEnd) => return Ok(None),
            Some(first) => return read_node(first, &mut events).map(Some),
        }
    }
}

type Events<'a> = Parser<'a, StrInput<'a>>;

fn next_event<'a>(events: &mut Events<'a>) -> Result<Option<Event<'a>>, Error> {
    events
        .next()
        .map(|item| item.map(|(event, _)| event).map_err(bad))
        .transpose()
}

/// Like [`next_event`], but the stream must not end here.
fn expect_event<'a>(events: &mut Events<'a>) -> Result<Event<'a>, Error> {
    next_event(events)?.ok_or_else(|| bad("unexpected end of front matter"))
}

fn read_node<'a>(first: Event<'a>, events: &mut Events<'a>) -> Result<Value, Error> {
    match first {
        Event::Scalar(text, ..) => Ok(Value::Scalar(text.into_owned())),
        Event::SequenceStart(..) => {
            let mut items = Vec::new();
            loop {
                match expect_event(events)? {
                    Event::SequenceEnd => return Ok(Value::List(items)),
                    event => items.push(read_node(event, events)?),
                }
            }
        }
        Event::MappingStart(..) => {
            let mut entries = Vec::new();
            loop {
                let key = match expect_event(events)? {
                    Event::MappingEnd => return Ok(Value::Map(entries)),
                    event => read_node(event, events)?,
                };
                let Value::Scalar(key) = key else {
                    return Err(bad("mapping keys must be scalars"));
                };
                let first = expect_event(events)?;
                entries.push((key, read_node(first, events)?));
            }
        }
        other => Err(bad(format!("unsupported YAML construct: {other:?}"))),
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
                _ => warnings.push(Warning::new(
                    "FMT-05",
                    format!("unknown key `{key}` in a history entry was dropped"),
                )),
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
const OPTION_KEYS: [&str; 9] = [
    "first_h1",
    "strip_heading_numbers",
    "date_format",
    "code_theme",
    "pdf_engine",
    "author_separator",
    "styles_from_samples",
    "thematic_break",
    "page_break_after_toc",
];

/// Reads `formwork:` by writing it back as YAML for the typed [`Options`].
/// Unknown keys are dropped with a warning (FMT-05).
fn options(value: Value, warnings: &mut Vec<Warning>) -> Result<Options, Error> {
    let Value::Map(entries) = value else {
        return Err(bad("`formwork` must be a mapping"));
    };
    for (key, _) in entries
        .iter()
        .filter(|(key, _)| !OPTION_KEYS.contains(&key.as_str()))
    {
        warnings.push(Warning::new(
            "FMT-05",
            format!("unknown key `{key}` under `formwork` was dropped"),
        ));
    }
    let mut yaml = String::new();
    write_map(&entries, 0, &mut yaml);
    serde_saphyr::from_str(&yaml).map_err(bad)
}

impl FrontMatter {
    /// Renders the front matter block with its `---` delimiters, or `""` when it is empty.
    ///
    /// Reserved keys come first, then custom keys. Values are quoted when needed (FMT-02).
    pub fn render(&self) -> String {
        let mut out = String::new();
        push_text(&mut out, "title", self.title.as_deref());
        push_text(&mut out, "subtitle", self.subtitle.as_deref());
        match self.author.as_slice() {
            [] => {}
            [one] => push_text(&mut out, "author", Some(one)),
            many => {
                out.push_str("author:\n");
                for author in many {
                    out.push_str(&format!("  - {}\n", quote_if_needed(author)));
                }
            }
        }
        push_text(&mut out, "date", self.date.as_deref());
        if let Some(version) = &self.version {
            out.push_str(&format!("version: {}\n", quote(version)));
        }
        push_text(&mut out, "status", self.status.as_deref());
        push_text(&mut out, "lang", self.lang.as_deref());
        push_text(&mut out, "profile", self.profile.as_deref());
        if let Some(toc) = self.toc {
            out.push_str(&format!("toc: {toc}\n"));
        }
        self.render_history(&mut out);
        if self.formwork != Options::default() {
            out.push_str("formwork:\n");
            let yaml = serde_saphyr::to_string(&self.formwork)
                .expect("options hold only strings, bools and enums");
            for line in yaml.lines() {
                out.push_str(&format!("  {line}\n"));
            }
        }
        write_map(&self.custom, 0, &mut out);
        if out.is_empty() {
            out
        } else {
            format!("---\n{out}---\n")
        }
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

    /// Applies explicit values (`--set`, app form, MCP argument), which win over the front
    /// matter (SPEC §6.2). A value keyed by a profile field sets the key the field reads
    /// (its `source`); any other key is set as written, e.g. a custom key.
    ///
    /// Empty values and values equal to the current text are skipped, so an unchanged
    /// author list stays a list. Returns whether anything changed.
    pub fn apply_values(
        &mut self,
        profile: &Profile,
        values: &[(String, String)],
    ) -> Result<bool, Error> {
        let mut changed = false;
        for (key, value) in values {
            let key = profile
                .fields
                .get(key)
                .and_then(|field| field.source.as_deref())
                .unwrap_or(key);
            if value.trim().is_empty() || self.text(key, profile).as_deref() == Some(value) {
                continue;
            }
            self.set(key, value)?;
            changed = true;
        }
        Ok(changed)
    }

    /// The text a profile field reads from `key`, or `None` when it is empty.
    ///
    /// Lists are joined with the author separator of the document, else of the profile (FMT-06).
    pub fn text(&self, key: &str, profile: &Profile) -> Option<String> {
        text_of(self, key, author_separator(profile, self))
    }

    fn render_history(&self, out: &mut String) {
        if self.history.is_empty() {
            return;
        }
        out.push_str("history:\n");
        for entry in &self.history {
            out.push_str(&format!(
                "  - version: {}\n    date: {}\n",
                quote(&entry.version),
                quote_if_needed(&entry.date)
            ));
            if let Some(author) = &entry.author {
                out.push_str(&format!("    author: {}\n", quote_if_needed(author)));
            }
            if let Some(changes) = &entry.changes {
                out.push_str(&format!("    changes: {}\n", quote_if_needed(changes)));
            }
        }
    }
}

/// Writes `key: value` when there is a value.
fn push_text(out: &mut String, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        out.push_str(&format!("{key}: {}\n", quote_if_needed(value)));
    }
}

/// Writes `entries` as a YAML block mapping indented by `indent` spaces.
fn write_map(entries: &[(String, Value)], indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    for (key, value) in entries {
        let key = quote_if_needed(key);
        match value {
            Value::Scalar(text) => {
                out.push_str(&format!("{pad}{key}: {}\n", quote_if_needed(text)));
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
            Value::Scalar(text) => out.push_str(&format!("{pad}- {}\n", quote_if_needed(text))),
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

/// Resolves every enabled profile field to its display text.
///
/// Order: `explicit` value (`--set`, app form, MCP argument), then front matter,
/// then profile default, then empty (SPEC §6.2). Dates are formatted with the field
/// format and `lang` (FMT-07, TPL-05); versions are shown as written. Fails with
/// [`Error::MissingFields`] when a required field is empty, unless `allow_missing`.
pub fn resolve_fields(
    profile: &Profile,
    front_matter: &FrontMatter,
    explicit: &[(String, String)],
    allow_missing: bool,
) -> Result<Output<Vec<ResolvedField>>, Error> {
    let separator = author_separator(profile, front_matter);
    let date_format = front_matter
        .formwork
        .date_format
        .as_deref()
        .or(profile.options.date_format.as_deref());

    let mut resolved = Vec::new();
    let mut warnings = Vec::new();
    let mut missing = Vec::new();
    for (key, field) in &profile.fields {
        let (false, Some(target)) = (field.disabled, &field.target) else {
            continue;
        };
        let source = field.source.as_deref().unwrap_or(key);
        let value = explicit
            .iter()
            .find(|(explicit_key, _)| explicit_key == key)
            .map(|(_, value)| value.clone())
            .filter(|value| !value.trim().is_empty())
            .or_else(|| text_of(front_matter, source, separator))
            .or_else(|| field.default.clone())
            .unwrap_or_default();
        if value.trim().is_empty() && field.required {
            missing.push(key.clone());
        }
        let format = field.format.as_deref();
        let text = match source {
            "date" => {
                format_date_value(&value, format.or(date_format), front_matter, &mut warnings)
            }
            _ if format.is_some_and(is_date_format) => {
                format_date_value(&value, format, front_matter, &mut warnings)
            }
            _ => value,
        };
        resolved.push(ResolvedField {
            key: key.clone(),
            target: target.clone(),
            text,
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

/// Joins list values: the document `formwork.author_separator`, else the profile one, else `, `.
fn author_separator<'a>(profile: &'a Profile, fm: &'a FrontMatter) -> &'a str {
    fm.formwork
        .author_separator
        .as_deref()
        .or(profile.options.author_separator.as_deref())
        .unwrap_or(", ")
}

/// The non-empty text of a front matter key, lists joined with `separator` (FMT-06).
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
                        Value::Scalar(text) => Some(text.as_str()),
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
fn is_date_format(format: &str) -> bool {
    format.contains(['d', 'M'])
}

fn format_date_value(
    value: &str,
    format: Option<&str>,
    fm: &FrontMatter,
    warnings: &mut Vec<Warning>,
) -> String {
    let Some(format) = format.filter(|_| !value.is_empty()) else {
        return value.to_string();
    };
    let date = format_date(value, format, fm.lang.as_deref());
    warnings.extend(date.warnings);
    date.value
}

/// Formats an ISO `YYYY-MM-DD` date with a format such as `dd/MM/yyyy` or `dd MMMM yyyy`,
/// month names following the language tag `lang` (FMT-07, TPL-05).
///
/// A language without month names falls back to English, and a date or format that
/// cannot be used gives the date as written; both raise an FMT-07 warning.
pub fn format_date(iso: &str, format: &str, lang: Option<&str>) -> Output<String> {
    let mut warnings = Vec::new();
    let months = month_names(lang);
    if months.is_none() && format.contains("MMMM") {
        warnings.push(Warning::new(
            "FMT-07",
            format!("no month names for language {lang:?}; English used"),
        ));
    }
    let value = match apply_date_format(iso, format, months.unwrap_or(&MONTHS_EN)) {
        Some(date) => date,
        None => {
            warnings.push(Warning::new(
                "FMT-07",
                format!("date {iso:?} cannot be shown as {format:?}; kept as written"),
            ));
            iso.to_string()
        }
    };
    Output { value, warnings }
}

const MONTHS_EN: [&str; 12] = [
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
];

const MONTHS_FR: [&str; 12] = [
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
];

/// Month names for a language tag such as `fr-FR`; `None` when the language is unknown.
/// A missing tag means English.
fn month_names(lang: Option<&str>) -> Option<&'static [&'static str; 12]> {
    let primary = lang.map_or("en", |tag| tag.split(['-', '_']).next().unwrap_or(""));
    match primary.to_ascii_lowercase().as_str() {
        "en" => Some(&MONTHS_EN),
        "fr" => Some(&MONTHS_FR),
        _ => None,
    }
}

/// Formats an ISO `YYYY-MM-DD` date with `dd`, `MM`, `MMMM`, `yy` and `yyyy`.
/// Other characters are copied. `None` when the date is not ISO or the format has an
/// unsupported letter run.
fn apply_date_format(iso: &str, format: &str, months: &[&str; 12]) -> Option<String> {
    let mut parts = iso.split('-');
    let year: u32 = parts.next()?.parse().ok().filter(|_| iso.len() == 10)?;
    let month: usize = parts
        .next()?
        .parse()
        .ok()
        .filter(|m| (1..=12).contains(m))?;
    let day: u32 = parts
        .next()?
        .parse()
        .ok()
        .filter(|d| (1..=31).contains(d))?;

    let mut out = String::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if !matches!(c, 'd' | 'M' | 'y') {
            out.push(c);
            continue;
        }
        let mut run = 1;
        while chars.next_if_eq(&c).is_some() {
            run += 1;
        }
        match (c, run) {
            ('d', 2) => out.push_str(&format!("{day:02}")),
            ('M', 2) => out.push_str(&format!("{month:02}")),
            ('M', 4) => out.push_str(months[month - 1]),
            ('y', 2) => out.push_str(&format!("{:02}", year % 100)),
            ('y', 4) => out.push_str(&format!("{year:04}")),
            _ => return None,
        }
    }
    Some(out)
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
                ("empty".to_string(), text("")),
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
        assert!(rendered.contains("empty: \"\"\n"));
        assert_eq!(parsed(&format!("{rendered}body")).value.0, fm);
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
            template: "t.docx".to_string(),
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
        resolve_fields(profile, fm, &explicit, false)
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
        let allowed = resolve_fields(&profile, &fm, &[], true).unwrap();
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
            lang: Some("de-DE".into()),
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
        let out = format_date("2026-10-20", "MMMM yy", Some("de-DE"));
        assert_eq!(out.value, "October 26");
        assert_eq!(out.warnings[0].id, "FMT-07");
        let out = format_date("soon", "dd/MM/yyyy", None);
        assert_eq!(out.value, "soon");
        assert_eq!(out.warnings[0].id, "FMT-07");
    }
}
