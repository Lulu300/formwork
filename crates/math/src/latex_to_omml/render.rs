//! Writes the math tree as OMML, the XML of Word equations.
//! Derived from tex2word-math, like the module above it; its header lists the changes.

use std::fmt::Write;

use super::{Node, PResult, refuse};

/// Merges adjacent runs and drops empty ones.
pub(super) fn push_merge(items: &mut Vec<Node>, atom: Node) {
    if let Node::Run(s) = &atom {
        if s.is_empty() {
            return;
        }
        if let Some(Node::Run(prev)) = items.last_mut() {
            prev.push_str(s);
            return;
        }
    }
    items.push(atom);
}

/// Flattens a node to plain text (for `\mathrm` and the like).
///
/// A math structure (fraction, root, script…) is refused: flattening would lose it.
pub(super) fn flatten_text(node: &Node) -> PResult<String> {
    match node {
        Node::Run(s) | Node::Upright(s) | Node::Operator(s) | Node::Text(s) => Ok(s.clone()),
        Node::Row(items) => {
            let mut out = String::new();
            for item in items {
                out.push_str(&flatten_text(item)?);
            }
            Ok(out)
        }
        _ => refuse("math structure inside \\mathrm or a similar command"),
    }
}

/// Escapes XML text or an attribute value; `"` too, for attributes. The input holds
/// only characters XML allows (checked by [`convert`](super::convert)).
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// A math italic run; `xml:space` keeps a leading or trailing space.
fn run(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let space = if s.starts_with(' ') || s.ends_with(' ') {
        " xml:space=\"preserve\""
    } else {
        ""
    };
    format!("<m:r><m:t{space}>{}</m:t></m:r>", escape(s))
}

/// An upright run (`<m:nor/>` turns off the math italic).
fn upright(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    format!(
        "<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>",
        escape(s)
    )
}

/// Renders a node as the content of a container (`m:e`, `m:num`…), at least one run.
fn cell(node: &Node) -> String {
    let r = render(node);
    if r.is_empty() {
        "<m:r><m:t></m:t></m:r>".to_string()
    } else {
        r
    }
}

/// Renders the math AST as OMML.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per node type, each its own XML element"
)]
pub(super) fn render(node: &Node) -> String {
    match node {
        Node::Run(s) => run(s),
        Node::Upright(s) | Node::Operator(s) | Node::Text(s) => upright(s),
        Node::Row(items) => items.iter().map(render).collect(),
        Node::Frac(num, den) => format!(
            "<m:f><m:fPr><m:type m:val=\"bar\"/></m:fPr><m:num>{}</m:num><m:den>{}</m:den></m:f>",
            cell(num),
            cell(den)
        ),
        Node::Sup(base, sup) => format!(
            "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
            cell(base),
            cell(sup)
        ),
        Node::Sub(base, sub) => format!(
            "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
            cell(base),
            cell(sub)
        ),
        Node::SubSup(base, sub, sup) => format!(
            "<m:sSubSup><m:e>{}</m:e><m:sub>{}</m:sub><m:sup>{}</m:sup></m:sSubSup>",
            cell(base),
            cell(sub),
            cell(sup)
        ),
        Node::Sqrt(rad) => format!(
            "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>",
            cell(rad)
        ),
        Node::Root(index, rad) => format!(
            "<m:rad><m:radPr><m:degHide m:val=\"0\"/></m:radPr><m:deg>{}</m:deg><m:e>{}</m:e></m:rad>",
            cell(index),
            cell(rad)
        ),
        Node::Nary {
            op,
            sub,
            sup,
            body,
            over_under,
        } => {
            let limloc = if *over_under { "undOvr" } else { "subSup" };
            let (lower_hide, lower_xml) = match sub {
                Some(n) => ("0", render(n)),
                None => ("1", String::new()),
            };
            let (upper_hide, upper_xml) = match sup {
                Some(n) => ("0", render(n)),
                None => ("1", String::new()),
            };
            format!(
                "<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"{limloc}\"/>\
                 <m:subHide m:val=\"{lower_hide}\"/><m:supHide m:val=\"{upper_hide}\"/></m:naryPr>\
                 <m:sub>{lower_xml}</m:sub><m:sup>{upper_xml}</m:sup><m:e>{}</m:e></m:nary>",
                escape(op),
                cell(body)
            )
        }
        Node::Delim { open, close, body } => format!(
            "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{}</m:e></m:d>",
            escape(open),
            escape(close),
            cell(body)
        ),
        Node::Accent { chr, base } => format!(
            "<m:acc><m:accPr><m:chr m:val=\"{}\"/></m:accPr><m:e>{}</m:e></m:acc>",
            escape(&chr.to_string()),
            cell(base)
        ),
        Node::Bar { top, base } => format!(
            "<m:bar><m:barPr><m:pos m:val=\"{}\"/></m:barPr><m:e>{}</m:e></m:bar>",
            if *top { "top" } else { "bot" },
            cell(base)
        ),
        Node::Styled { sty, text } => {
            if text.is_empty() {
                String::new()
            } else {
                format!(
                    "<m:r><m:rPr><m:sty m:val=\"{}\"/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>",
                    sty,
                    escape(text)
                )
            }
        }
        Node::Stack(num, den) => format!(
            "<m:f><m:fPr><m:type m:val=\"noBar\"/></m:fPr><m:num>{}</m:num><m:den>{}</m:den></m:f>",
            cell(num),
            cell(den)
        ),
        Node::Matrix { rows, delim } => {
            let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
            let mut m = String::from("<m:m>");
            for row in rows {
                m.push_str("<m:mr>");
                for c in 0..ncols {
                    let content = row
                        .get(c)
                        .map_or_else(|| "<m:r><m:t></m:t></m:r>".to_string(), cell);
                    let _ = write!(m, "<m:e>{content}</m:e>");
                }
                m.push_str("</m:mr>");
            }
            m.push_str("</m:m>");
            match delim {
                Some((open, close)) => format!(
                    "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{}</m:e></m:d>",
                    escape(open),
                    escape(close),
                    m
                ),
                None => m,
            }
        }
        Node::EqArray { rows } => {
            let mut out = String::from("<m:eqArr>");
            for row in rows {
                // The cells side by side, their & marks left out.
                let mut items = Vec::new();
                for node in row {
                    match node {
                        Node::Row(nodes) => {
                            for node in nodes {
                                push_merge(&mut items, node.clone());
                            }
                        }
                        node => push_merge(&mut items, node.clone()),
                    }
                }
                let _ = write!(out, "<m:e>{}</m:e>", cell(&Node::Row(items)));
            }
            out.push_str("</m:eqArr>");
            out
        }
        // A brace above sits on the base's baseline only with `vertJc bot`: without it,
        // Word lowers and shrinks the base.
        Node::GroupChar { chr, pos, base } => format!(
            "<m:groupChr><m:groupChrPr><m:chr m:val=\"{}\"/><m:pos m:val=\"{pos}\"/>{}\
             </m:groupChrPr><m:e>{}</m:e></m:groupChr>",
            escape(&chr.to_string()),
            if *pos == "top" {
                "<m:vertJc m:val=\"bot\"/>"
            } else {
                ""
            },
            cell(base)
        ),
        Node::PreScripts { sub, sup, base } => format!(
            "<m:sPre><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:sPre>",
            cell(sub),
            cell(sup),
            cell(base)
        ),
        Node::Lim { pos, base, lim } => format!(
            "<m:lim{}><m:e>{}</m:e><m:lim>{}</m:lim></m:lim{}>",
            if *pos == "top" { "Upp" } else { "Low" },
            cell(base),
            cell(lim),
            if *pos == "top" { "Upp" } else { "Low" }
        ),
        Node::BorderBox(base) => format!("<m:borderBox><m:e>{}</m:e></m:borderBox>", cell(base)),
    }
}
