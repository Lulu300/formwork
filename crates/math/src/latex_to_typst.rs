//! Formwork's own code, not derived from easydoc-math; under the crate's Apache-2.0
//! licence. See CHANGES.md.
//!
//! The parse tree of a formula → Typst math markup, for the theme PDF.
//!
//! The markup is safe inside a Typst document: each character of the formula becomes a
//! single letter or digit, a digit group, an escaped symbol (`\(`, `\#`, `\$`) or a
//! string literal, so none of them can start code (`#`), end the equation (`$`), call a
//! function or form a variable name. The only calls are the writer's own (`frac`,
//! `attach`…).

use crate::latex_to_omml::Node;
use crate::notation::{math_char, negated};

/// The Typst markup of a parsed formula, without the `$` signs.
pub(crate) fn write(node: &Node) -> String {
    render(node)
}

/// Renders a node as a sequence of Typst math items, empty for an empty node.
fn render(node: &Node) -> String {
    match node {
        Node::Run(text) => run(text),
        Node::Upright(text) => call("upright", &[run(text)]),
        Node::Operator(name) if name.is_empty() => String::new(),
        Node::Operator(name) => format!("op({})", string(name)),
        Node::Text(text) if text.is_empty() => String::new(),
        Node::Text(text) => string(text),
        Node::Row(items) => join(items.iter().map(render)),
        Node::Frac(num, den) => format!("frac({}, {})", arg(num), arg(den)),
        Node::Sup(base, sup) => attach(arg(base), &[("t", sup)]),
        Node::Sub(base, sub) => attach(arg(base), &[("b", sub)]),
        Node::SubSup(base, sub, sup) => attach(arg(base), &[("b", sub), ("t", sup)]),
        Node::Sqrt(radicand) => format!("sqrt({})", arg(radicand)),
        Node::Root(index, radicand) => format!("root({}, {})", arg(index), arg(radicand)),
        Node::Nary {
            op,
            sub,
            sup,
            body,
            over_under,
        } => {
            let scripts: Vec<(&str, &Node)> = [("b", sub), ("t", sup)]
                .into_iter()
                .filter_map(|(key, script)| script.as_deref().map(|s| (key, s)))
                .collect();
            let op = run(op);
            let operator = match (scripts.is_empty(), over_under) {
                (true, _) => op,
                // Limits above and below in a display, beside the operator inline, as
                // LaTeX sets a sum.
                (false, true) => attach(format!("limits({op}, inline: #false)"), &scripts),
                (false, false) => attach(format!("scripts({op})"), &scripts),
            };
            join([operator, render(body)])
        }
        Node::Delim { open, close, body } => match body.as_ref() {
            Node::Stack(top, bottom) if open == "(" && close == ")" => {
                format!("binom({}, {})", arg(top), arg(bottom))
            }
            _ => format!(
                "lr({})",
                join([delimiter(open), render(body), delimiter(close)])
            ),
        },
        Node::Accent { chr, base } => accent(*chr, base),
        Node::Bar { top, base } => call(if *top { "overline" } else { "underline" }, &[arg(base)]),
        Node::Matrix { rows, delim } => matrix(rows, delim.as_ref()),
        // One cell per row, its `&` marks kept as alignment points: they align across
        // the rows of a cell, right then left as in `aligned`. Rows are in display style,
        // as in LaTeX, which a matrix is not.
        Node::EqArray { rows } => {
            let rows: Vec<String> = rows
                .iter()
                .map(|cells| {
                    let row = cells.iter().map(render).collect::<Vec<_>>().join(" & ");
                    format!("display({row})")
                })
                .collect();
            format!("mat(delim: #none, row-gap: #0.5em, {})", rows.join("; "))
        }
        Node::Styled { text, .. } if text.is_empty() => String::new(),
        Node::Styled { text, .. } => format!("upright(bold({}))", run(text)),
        Node::Stack(top, bottom) => format!("mat(delim: #none, {}; {})", arg(top), arg(bottom)),
        Node::GroupChar { pos, base, .. } => call(brace(pos), &[arg(base)]),
        Node::Lim { pos, base, lim } => match base.as_ref() {
            // A brace with its label on its side.
            Node::GroupChar {
                pos: brace_pos,
                base: inner,
                ..
            } if brace_pos == pos => call(brace(pos), &[arg(inner), arg(lim)]),
            _ => {
                let key = if *pos == "top" { "t" } else { "b" };
                attach(call("limits", &[arg(base)]), &[(key, lim)])
            }
        },
        Node::BorderBox(base) => format!("#box(stroke: 0.5pt, inset: 0.2em, ${}$)", render(base)),
        Node::PreScripts { sub, sup, base } => {
            let scripts: Vec<(&str, &Node)> = [("tl", sup.as_ref()), ("bl", sub.as_ref())]
                .into_iter()
                .filter(|(_, script)| !script.is_empty())
                .collect();
            attach(arg(base), &scripts)
        }
    }
}

/// A node as a function argument: `""` when it is empty, so that no argument is blank.
fn arg(node: &Node) -> String {
    let text = render(node);
    if text.is_empty() {
        "\"\"".to_owned()
    } else {
        text
    }
}

/// A call of a Typst math function on content arguments.
fn call(function: &str, args: &[String]) -> String {
    if args.iter().all(String::is_empty) {
        return String::new();
    }
    format!("{function}({})", args.join(", "))
}

/// `attach` with the given named scripts (`t`, `b`, `tl`, `bl`) on a rendered base.
fn attach(base: String, scripts: &[(&str, &Node)]) -> String {
    if scripts.is_empty() {
        return base;
    }
    let mut out = format!("attach({base}");
    for (key, script) in scripts {
        out.push_str(&format!(", {key}: {}", arg(script)));
    }
    out.push(')');
    out
}

/// Items side by side, separated by spaces, which Typst math does not show.
fn join(items: impl IntoIterator<Item = String>) -> String {
    items
        .into_iter()
        .filter(|item| !item.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The items of a math run: digit groups (`3.14`) and one item per other character.
fn run(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut items = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            items.push(chars[start..i].iter().collect());
        } else {
            items.push(symbol(chars[i]));
            i += 1;
        }
    }
    items.join(" ")
}

/// One character as a Typst math item: a letter or digit as itself, ASCII punctuation
/// escaped (Typst gives it a meaning: `/` makes a fraction, `#` starts code), white
/// space as Typst's own spacing (it skips spaces between items).
fn symbol(c: char) -> String {
    let c = math_char(c);
    let space = match c {
        ' ' => "space",
        '\u{a0}' => "space.nobreak",
        // LaTeX's `\,`, `\:`, `\;` and `\quad`, as the parser writes them.
        '\u{2009}' => "thin",
        '\u{2005}' => "med",
        '\u{2004}' => "thick",
        '\u{2003}' => "quad",
        _ => "",
    };
    if !space.is_empty() {
        space.to_owned()
    } else if c.is_whitespace() || c.is_control() {
        string(&c.to_string())
    } else if c.is_ascii_punctuation() {
        format!("\\{c}")
    } else {
        c.to_string()
    }
}

/// A Typst string literal, shown as upright text.
fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ' ' => out.push(' '),
            c if c.is_whitespace() || c.is_control() => {
                out.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The delimiter of `\left` or `\right` as an item, empty for none (`.`).
fn delimiter(delim: &str) -> String {
    delim.chars().next().map(symbol).unwrap_or_default()
}

/// The Typst function for a brace above (`top`) or below.
fn brace(pos: &str) -> &'static str {
    if pos == "top" {
        "overbrace"
    } else {
        "underbrace"
    }
}

/// An accent over the base; `\not` gives the negated symbol, or strikes the base out.
fn accent(chr: char, base: &Node) -> String {
    let function = match chr {
        '\u{302}' => "hat",
        '\u{303}' => "tilde",
        '\u{304}' => "macron",
        '\u{20d7}' => "arrow",
        '\u{307}' => "dot",
        '\u{308}' => "dot.double",
        '\u{20db}' => "dot.triple",
        '\u{30c}' => "caron",
        '\u{306}' => "breve",
        '\u{301}' => "acute",
        '\u{300}' => "grave",
        '\u{30a}' => "circle",
        '\u{338}' => match negated(base) {
            Some(symbol_char) => return symbol(symbol_char),
            None => "cancel",
        },
        other => return format!("accent({}, \\u{{{:x}}})", arg(base), u32::from(other)),
    };
    call(function, &[arg(base)])
}

/// A matrix with its delimiters; `cases` (a left brace only) is Typst's own.
fn matrix(rows: &[Vec<Node>], delim: Option<&(String, String)>) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let cells = |separator: &str| -> Vec<String> {
        rows.iter()
            .map(|row| {
                (0..columns)
                    .map(|c| row.get(c).map_or_else(|| "\"\"".to_owned(), arg))
                    .collect::<Vec<_>>()
                    .join(separator)
            })
            .collect()
    };
    match delim {
        None => format!("mat(delim: #none, {})", cells(", ").join("; ")),
        // The columns of `cases` are alignment points, a quad apart as in LaTeX.
        Some((open, close)) if open == "{" && close.is_empty() => {
            format!("cases({})", cells(" & quad ").join(", "))
        }
        Some((open, _)) => format!("mat(delim: {}, {})", string(open), cells(", ").join("; ")),
    }
}
