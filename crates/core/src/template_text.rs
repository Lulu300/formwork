//! The fixed texts of a variant's Word template (SPEC §10, "Template texts", 4.7): the
//! lines of its cover, TOC title, version table header, headers and footers that no field
//! fills. The output format's crate lists and rewrites them (WP-121); this module holds the
//! records the ops API returns and the rule that an edit keeps every token of its line
//! (TPL-32).

use serde::{Deserialize, Serialize};

/// One fixed text of a template: a paragraph, with each field, Word field, content control,
/// mark, checkbox or picture in it as a `{…}` token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateText {
    /// Where the paragraph is: its part and its rank among the part's paragraphs
    /// (`document:12`, `header1:0`). It stays the same while the template's paragraphs do.
    pub id: String,
    /// What the paragraph belongs to, for display.
    pub part: TextPart,
    /// The text as the template shows it now, tokens included.
    pub text: String,
    /// The text of the same paragraph in the variant's original (SPEC §6.1, the file as the
    /// user gave it), else in the template; `None` when the original has no such paragraph.
    pub original: Option<String>,
    /// The paragraph style, as the template stores its name (`w:name`).
    pub style: String,
    /// What editing the text also renames in the profile (TPL-35): `version_table.header`
    /// for a cell of the version table's header row, `choice:<key>` for the group label or
    /// an option label of the `choice:` field `key`. Absent when it renames nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renames: Option<String>,
}

/// What a fixed text belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPart {
    /// The content before the body, outside the parts below.
    Cover,
    /// The title of the template's table of contents.
    Toc,
    /// The header row of the version table.
    VersionTable,
    /// A header.
    Header,
    /// A footer.
    Footer,
}

/// A new text for one fixed text, by its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextEdit {
    /// The [`TemplateText::id`] of the paragraph.
    pub id: String,
    /// Its new text, with the same tokens in the same order.
    pub text: String,
}

/// A piece of a fixed text: plain text, or a token that an edit keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Text, with `{{` and `}}` read as braces.
    Text(String),
    /// A token, without its braces: `PAGE`, a field key.
    Token(String),
}

/// The pieces of `text`, where `{name}` is a token and `{{`, `}}` are literal braces. An
/// error says what is wrong.
pub fn pieces(text: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                plain.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                plain.push('}');
            }
            '{' => {
                let mut token = String::new();
                let closed = loop {
                    match chars.next() {
                        Some('}') => break true,
                        Some('{') | None => break false,
                        Some(c) => token.push(c),
                    }
                };
                if !closed || token.is_empty() {
                    return Err(format!("`{{{token}` has no `}}`: write `{{{{` for a brace"));
                }
                if !plain.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut plain)));
                }
                pieces.push(Piece::Token(token));
            }
            '}' => return Err("a `}` without its `{`: write `}}` for a brace".into()),
            _ => plain.push(c),
        }
    }
    if !plain.is_empty() {
        pieces.push(Piece::Text(plain));
    }
    Ok(pieces)
}

/// `text` with its braces doubled, so that [`pieces`] reads it as plain text.
pub fn literal(text: &str) -> String {
    text.replace('{', "{{").replace('}', "}}")
}

/// Checks that `new` keeps the tokens of `current`, each once and in the same order
/// (TPL-32); the error lists them.
pub fn check_edit(current: &str, new: &str) -> Result<(), String> {
    let tokens = |text| -> Result<Vec<String>, String> {
        Ok(pieces(text)?
            .into_iter()
            .filter_map(|piece| match piece {
                Piece::Token(token) => Some(token),
                Piece::Text(_) => None,
            })
            .collect())
    };
    let kept = tokens(current)?;
    if tokens(new)? == kept {
        return Ok(());
    }
    let list: Vec<String> = kept.iter().map(|token| format!("{{{token}}}")).collect();
    Err(match list.as_slice() {
        [] => "the text must hold no token".into(),
        _ => format!("the text must keep {} in this order", list.join(", ")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpl_32_a_text_reads_as_text_and_tokens() {
        assert_eq!(
            pieces("Page {PAGE} of {NUMPAGES}").unwrap(),
            vec![
                Piece::Text("Page ".into()),
                Piece::Token("PAGE".into()),
                Piece::Text(" of ".into()),
                Piece::Token("NUMPAGES".into()),
            ]
        );
        assert_eq!(
            pieces(&literal("Set {x} = {y}")).unwrap(),
            vec![Piece::Text("Set {x} = {y}".into())]
        );
        assert_eq!(pieces("").unwrap(), Vec::new());
        for broken in ["Page {PAGE", "Page }", "{}", "{a{b}"] {
            assert!(pieces(broken).is_err(), "{broken}");
        }
    }

    #[test]
    fn tpl_32_an_edit_keeps_every_token_in_order() {
        let current = "Page {PAGE} sur {NUMPAGES}";
        assert!(check_edit(current, "Page {PAGE} of {NUMPAGES}").is_ok());
        assert!(check_edit(current, "{PAGE}/{NUMPAGES}").is_ok());
        for new in [
            "Page {PAGE}",
            "{NUMPAGES} pages, page {PAGE}",
            "Page {PAGE} {PAGE} of {NUMPAGES}",
        ] {
            assert_eq!(
                check_edit(current, new).unwrap_err(),
                "the text must keep {PAGE}, {NUMPAGES} in this order",
                "{new}"
            );
        }
        assert!(check_edit("Diffusion restreinte", "Restricted").is_ok());
        assert_eq!(
            check_edit("Diffusion restreinte", "Restricted {title}").unwrap_err(),
            "the text must hold no token"
        );
        assert!(check_edit("Version : {version}", "Version: {{draft}} {version}").is_ok());
    }

    #[test]
    fn a_text_reads_as_json() {
        let text = TemplateText {
            id: "footer1:0".into(),
            part: TextPart::Footer,
            text: "Page {PAGE} sur {NUMPAGES}".into(),
            original: None,
            style: "footer".into(),
            renames: None,
        };
        let json = serde_json::to_value(&text).unwrap();
        assert_eq!(json["part"], "footer");
        assert!(json.get("renames").is_none());
        assert_eq!(json["original"], serde_json::Value::Null);
        assert_eq!(serde_json::from_value::<TemplateText>(json).unwrap(), text);
        assert_eq!(
            serde_json::to_value(TextPart::VersionTable).unwrap(),
            "version_table"
        );
    }
}
