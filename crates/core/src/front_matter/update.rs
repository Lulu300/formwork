//! Writes changed values into the front matter of a Markdown document, rewriting only the
//! lines of the keys that change.

use super::read::read_document;
use super::write::{EntryStyle, entry_fields, history_block, history_entry};
use super::{FrontMatter, HistoryEntry, Value, line_ending, parse};
use crate::message;
use crate::{Error, Output, Warning};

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

/// `text` with its `\n` line endings replaced by `eol`.
fn with_eol(text: &str, eol: &str) -> String {
    text.replace('\n', eol)
}

#[cfg(test)]
mod tests;
