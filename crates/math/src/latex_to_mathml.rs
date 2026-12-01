//! Formwork's own code, not derived from easydoc-math; under the crate's Apache-2.0
//! licence. See CHANGES.md.
//!
//! The parse tree of a formula → MathML Core, for the HTML page.
//!
//! Only MathML Core elements and attributes are written, plus `style` (a MathML Core
//! global attribute) for the box of `\boxed` and the column alignment of `aligned` and
//! `cases`, which Core has no attribute for. All text is escaped.

use crate::latex_to_omml::Node;
use crate::notation::{math_char, negated};

/// The MathML elements of a parsed formula, without the `<math>` element.
pub(crate) fn write(node: &Node) -> String {
    items(node).concat()
}

/// A thin space, as LaTeX puts after an operator name (`\sin x`).
const THIN_SPACE: &str = "<mspace width=\"0.1667em\"/>";

/// Renders a node as a list of sibling MathML elements, empty for an empty node.
fn items(node: &Node) -> Vec<String> {
    match node {
        Node::Run(text) => tokens(text, false),
        Node::Upright(text) => tokens(text, true),
        Node::Operator(name) if name.is_empty() => Vec::new(),
        Node::Operator(name) => vec![identifier(name)],
        Node::Text(text) if text.is_empty() => Vec::new(),
        Node::Text(text) => vec![element("mtext", &text.replace(' ', "\u{a0}"))],
        Node::Row(nodes) => {
            let mut out = Vec::new();
            for (i, node) in nodes.iter().enumerate() {
                out.extend(items(node));
                if is_operator(node) && nodes.get(i + 1).is_some_and(|next| !opens(next)) {
                    out.push(THIN_SPACE.to_owned());
                }
            }
            out
        }
        Node::Frac(num, den) => vec![format!("<mfrac>{}{}</mfrac>", child(num), child(den))],
        Node::Stack(top, bottom) => vec![format!(
            "<mfrac linethickness=\"0\">{}{}</mfrac>",
            child(top),
            child(bottom)
        )],
        Node::Sup(base, sup) => vec![format!("<msup>{}{}</msup>", child(base), child(sup))],
        Node::Sub(base, sub) => vec![format!("<msub>{}{}</msub>", child(base), child(sub))],
        Node::SubSup(base, sub, sup) => vec![format!(
            "<msubsup>{}{}{}</msubsup>",
            child(base),
            child(sub),
            child(sup)
        )],
        Node::Sqrt(radicand) => vec![format!("<msqrt>{}</msqrt>", items(radicand).concat())],
        Node::Root(index, radicand) => {
            vec![format!(
                "<mroot>{}{}</mroot>",
                child(radicand),
                child(index)
            )]
        }
        Node::Nary {
            op,
            sub,
            sup,
            body,
            over_under,
        } => {
            let op = element("mo", op);
            let (under, over, both) = if *over_under {
                ("munder", "mover", "munderover")
            } else {
                ("msub", "msup", "msubsup")
            };
            let operator = match (sub, sup) {
                (None, None) => op,
                (Some(sub), None) => format!("<{under}>{op}{}</{under}>", child(sub)),
                (None, Some(sup)) => format!("<{over}>{op}{}</{over}>", child(sup)),
                (Some(sub), Some(sup)) => {
                    format!("<{both}>{op}{}{}</{both}>", child(sub), child(sup))
                }
            };
            let mut out = vec![operator];
            out.extend(items(body));
            out
        }
        Node::Delim { open, close, body } => {
            let mut inner = fence(open, "prefix");
            inner.push_str(&items(body).concat());
            inner.push_str(&fence(close, "postfix"));
            vec![format!("<mrow>{inner}</mrow>")]
        }
        Node::Accent { chr, base } => vec![accent(*chr, base)],
        Node::Bar { top: true, base } => vec![format!(
            "<mover accent=\"true\">{}<mo>\u{203e}</mo></mover>",
            child(base)
        )],
        Node::Bar { top: false, base } => vec![format!(
            "<munder accentunder=\"true\">{}<mo>_</mo></munder>",
            child(base)
        )],
        Node::Matrix { rows, delim } => vec![matrix(rows, delim.as_ref())],
        Node::EqArray { rows } => vec![equation_array(rows)],
        Node::Styled { text, .. } => tokens(&text.chars().map(bold).collect::<String>(), true),
        // Without `stretchy`, Chrome may leave a brace short of its base.
        Node::GroupChar { chr, pos, base } => vec![over_under(
            pos,
            base,
            &format!("<mo stretchy=\"true\">{chr}</mo>"),
        )],
        Node::Lim { pos, base, lim } => vec![over_under(pos, base, &child(lim))],
        Node::BorderBox(base) => vec![format!(
            "<mrow style=\"border: 0.06em solid; padding: 0.2em\">{}</mrow>",
            items(base).concat()
        )],
        Node::PreScripts { sub, sup, base } => vec![format!(
            "<mmultiscripts>{}<mprescripts/>{}{}</mmultiscripts>",
            child(base),
            child(sub),
            child(sup)
        )],
    }
}

/// A node as one element: itself when it renders as one, else an `mrow` around it.
fn child(node: &Node) -> String {
    let mut parts = items(node);
    if parts.len() == 1 {
        parts.pop().unwrap_or_default()
    } else {
        format!("<mrow>{}</mrow>", parts.concat())
    }
}

/// Whether the node is an operator name, with or without scripts or limits (`\sin`,
/// `\sin^2`, `\lim_{x \to 0}`).
fn is_operator(node: &Node) -> bool {
    match node {
        Node::Operator(_) => true,
        Node::Sub(base, _) | Node::Sup(base, _) | Node::SubSup(base, _, _) => is_operator(base),
        Node::Lim { base, .. } => is_operator(base),
        _ => false,
    }
}

/// Whether the node starts with an opening delimiter, after which LaTeX puts no space
/// (`\sin(x)`).
fn opens(node: &Node) -> bool {
    match node {
        Node::Run(text) => text.starts_with(['(', '[']),
        Node::Delim { .. } => true,
        _ => false,
    }
}

/// An element holding escaped text.
fn element(name: &str, text: &str) -> String {
    format!("<{name}>{}</{name}>", escape(text))
}

/// An operator name or upright letters: one letter is marked upright, longer names are
/// upright by default.
fn identifier(text: &str) -> String {
    if text.chars().count() == 1 {
        format!("<mi mathvariant=\"normal\">{}</mi>", escape(text))
    } else {
        element("mi", text)
    }
}

/// The tokens of a math run: numbers (`3.14`), letters (one `mi` each, or the letters of
/// a word together when `upright`), white space as `mtext`, and operators.
fn tokens(text: &str, upright: bool) -> Vec<String> {
    let chars: Vec<char> = text.chars().map(math_char).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        i += 1;
        if c.is_ascii_digit() {
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            out.push(element("mn", &chars[start..i].iter().collect::<String>()));
        } else if c.is_numeric() {
            out.push(element("mn", &c.to_string()));
        } else if c.is_alphabetic() && upright {
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(identifier(&chars[start..i].iter().collect::<String>()));
        } else if c.is_alphabetic() || is_ordinary(c) {
            out.push(element("mi", &c.to_string()));
        } else if c.is_whitespace() {
            let space: String = c.to_string().replace(' ', "\u{a0}");
            out.push(element("mtext", &space));
        } else if is_fence(c) {
            // A bracket in the text keeps its size, as in LaTeX: only `\left` and
            // `\right` grow.
            out.push(format!(
                "<mo stretchy=\"false\">{}</mo>",
                escape(&c.to_string())
            ));
        } else {
            out.push(element("mo", &c.to_string()));
        }
    }
    out
}

/// Whether a symbol is an ordinary one in LaTeX (`\infty`, `\cdots`, `\%`), which
/// MathML would space as an operator if it were an `mo`.
fn is_ordinary(c: char) -> bool {
    "∞∅℘⊤∠△□♭♯…⋯⋮⋱%$#&@".contains(c)
}

/// Whether MathML would grow the character to the height of its row.
fn is_fence(c: char) -> bool {
    "()[]{}|‖⟨⟩⌈⌉⌊⌋∣".contains(c)
}

/// The delimiter of `\left` or `\right`, which grows with its content; nothing for none.
fn fence(delim: &str, form: &str) -> String {
    if delim.is_empty() {
        return String::new();
    }
    format!(
        "<mo fence=\"true\" form=\"{form}\" stretchy=\"true\">{}</mo>",
        escape(delim)
    )
}

/// A limit, brace or label above (`top`) or below the base.
fn over_under(pos: &str, base: &Node, script: &str) -> String {
    let name = if pos == "top" { "mover" } else { "munder" };
    format!("<{name}>{}{script}</{name}>", child(base))
}

/// An accent over the base, as its spacing form (`ˆ` for U+0302), which Chrome places
/// over the base, where it sets a combining character too far left; `\not` gives the
/// negated symbol, or a slash after the base.
fn accent(chr: char, base: &Node) -> String {
    let mark = match chr {
        '\u{302}' => '\u{2c6}',
        '\u{303}' => '\u{2dc}',
        '\u{304}' => '\u{2c9}',
        '\u{20d7}' => '\u{2192}',
        '\u{307}' => '\u{2d9}',
        '\u{308}' => '\u{a8}',
        '\u{30c}' => '\u{2c7}',
        '\u{306}' => '\u{2d8}',
        '\u{301}' => '\u{b4}',
        '\u{300}' => '`',
        '\u{30a}' => '\u{2da}',
        '\u{338}' => {
            return match negated(base) {
                Some(symbol) => element("mo", &symbol.to_string()),
                None => format!("<mrow>{}<mo>\u{338}</mo></mrow>", items(base).concat()),
            };
        }
        // `\dddot` (U+20DB) has no spacing form.
        other => other,
    };
    format!(
        "<mover accent=\"true\">{}{}</mover>",
        child(base),
        element("mo", &mark.to_string())
    )
}

/// A table cell, with an optional style.
fn cell(content: &str, style: &str) -> String {
    if style.is_empty() {
        format!("<mtd>{content}</mtd>")
    } else {
        format!("<mtd style=\"{style}\">{content}</mtd>")
    }
}

/// A table of rows of cells, short rows filled with empty cells; `style` gives each
/// column's cell style.
fn table(rows: &[Vec<Node>], attributes: &str, style: impl Fn(usize) -> &'static str) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = format!("<mtable{attributes}>");
    for row in rows {
        out.push_str("<mtr>");
        for c in 0..columns {
            let content = row
                .get(c)
                .map(|node| items(node).concat())
                .unwrap_or_default();
            out.push_str(&cell(&content, style(c)));
        }
        out.push_str("</mtr>");
    }
    out.push_str("</mtable>");
    out
}

/// A matrix between the delimiters of its environment; `cases` cells are left-aligned.
fn matrix(rows: &[Vec<Node>], delim: Option<&(String, String)>) -> String {
    let Some((open, close)) = delim else {
        return table(rows, "", |_| "");
    };
    let style = if close.is_empty() {
        "text-align: left"
    } else {
        ""
    };
    let table = table(rows, "", |_| style);
    format!(
        "<mrow>{}{table}{}</mrow>",
        fence(open, "prefix"),
        fence(close, "postfix")
    )
}

/// An equation array in display style: rows centred (`gathered`), or columns aligned
/// right then left from each `&` (`aligned`).
fn equation_array(rows: &[Vec<Node>]) -> String {
    let aligned = rows.iter().any(|row| row.len() > 1);
    table(rows, " displaystyle=\"true\"", |c| match (aligned, c % 2) {
        (false, _) => "",
        (true, 0) => "text-align: right; padding-right: 0",
        (true, _) => "text-align: left; padding-left: 0",
    })
}

/// The mathematical bold form of a letter or digit (`\mathbf`), which MathML Core shows
/// without a `mathvariant`; other characters stay as they are.
fn bold(c: char) -> char {
    let offset = |first: char, base: u32| char::from_u32(base + (u32::from(c) - u32::from(first)));
    match c {
        'A'..='Z' => offset('A', 0x1d400),
        'a'..='z' => offset('a', 0x1d41a),
        '0'..='9' => offset('0', 0x1d7ce),
        'Α'..='Ω' => offset('Α', 0x1d6a8),
        'α'..='ω' => offset('α', 0x1d6c2),
        _ => None,
    }
    .unwrap_or(c)
}

/// Escapes XML text or an attribute value. The input holds only characters XML allows
/// (checked by the parser).
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
