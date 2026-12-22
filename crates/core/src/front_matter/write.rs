//! Renders a [`FrontMatter`] as YAML: reserved keys, the version history, custom values
//! and the quoting each value needs.

use super::read::{PDF_KEY, THEME_KEY};
use super::{FrontMatter, HistoryEntry, Value};
use crate::profile::Options;
use crate::theme::Part;

/// How the entries of a `history` list are written: flow (`- { … }`) or block, with the
/// dash at `dash` spaces and the keys of a block entry at `keys` spaces.
pub(super) struct EntryStyle {
    pub(super) flow: bool,
    pub(super) dash: usize,
    pub(super) keys: usize,
}

impl EntryStyle {
    /// The style of the entry whose first line, with its dash at `dash` spaces, is `line`.
    pub(super) fn of(line: &str, dash: usize) -> Self {
        let after_dash = line[dash + 1..].trim_end();
        EntryStyle {
            flow: after_dash.trim_start().starts_with('{'),
            dash,
            keys: dash + 1 + after_dash.len() - after_dash.trim_start_matches(' ').len(),
        }
    }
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
    pub(super) fn blocks(&self) -> Vec<(String, String)> {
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
}

/// `history:` with its entries, in flow style (`- { … }`) or block style.
pub(super) fn history_block(entries: &[HistoryEntry], flow: bool) -> String {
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
pub(super) fn history_entry(entry: &HistoryEntry, style: &EntryStyle) -> String {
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
pub(super) fn entry_fields(entry: &HistoryEntry, flow: bool) -> Vec<(&'static str, String)> {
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
pub(super) fn write_map(entries: &[(String, Value)], indent: usize, out: &mut String) {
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
