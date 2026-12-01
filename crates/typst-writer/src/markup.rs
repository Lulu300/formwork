//! Typst syntax for text the user wrote: escaped so that no user text becomes Typst code
//! (`#read`, `#import`, a raw block, a label, a math formula…).

/// `text` as Typst markup that shows it as written. Every ASCII punctuation character is
/// escaped with a backslash, so none starts code (`#`), math (`$`), raw text (`` ` ``), a
/// comment (`//`), a label (`<`), a reference (`@`), markup (`*`, `_`, `=`, `-`, `+`) or
/// a shorthand (`--`, `...`, `~`); line ends become spaces.
pub(crate) fn text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    for c in text.chars() {
        match c {
            // Typst also ends a line at U+2028 and a paragraph at U+2029.
            '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}' => out.push(' '),
            c if c.is_ascii_punctuation() => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// `value` as a Typst string literal, quotes included.
pub(crate) fn string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A length in points, as Typst writes it.
pub(crate) fn points(value: f64) -> String {
    format!("{:.2}pt", value.max(0.01))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_escapes_every_ascii_punctuation() {
        assert_eq!(text("a#b"), "a\\#b");
        assert_eq!(text("$x$ `y` <z> @w"), "\\$x\\$ \\`y\\` \\<z\\> \\@w");
        assert_eq!(text("// not a comment"), "\\/\\/ not a comment");
        assert_eq!(text("Acme\nOrbis"), "Acme Orbis");
        assert_eq!(text("Acme\u{2028}\u{2029}Orbis"), "Acme  Orbis");
        assert_eq!(text("€ é — …"), "€ é — …");
    }

    #[test]
    fn strings_escape_quotes_backslashes_and_controls() {
        assert_eq!(string(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(string("line\nnext\u{7}"), r#""line\nnext\u{7}""#);
    }
}
