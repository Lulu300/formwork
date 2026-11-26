//! Word equations → plain text, until Formwork reads them as LaTeX (MTH-03).
//!
//! Word keeps some glyphs outside the text of an equation's runs: brackets in `m:d`,
//! the operator of `m:nary`, the radical sign of `m:rad`, the bar of `m:f`. They are
//! written back here, with the OMML defaults Word leaves out.

use super::xml::Node;

/// The text of each equation an `m:oMath` or `m:oMathPara` holds, trimmed, empty ones
/// left out.
pub(super) fn equation_lines(node: &Node) -> Vec<String> {
    let equations = if node.name == "m:oMathPara" {
        node.descendants("m:oMath", &[])
    } else {
        vec![node]
    };
    equations
        .into_iter()
        .map(|equation| math_text(equation).trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// The text of math content, tracked deletions left out (WRD-01).
fn math_text(node: &Node) -> String {
    let mut text = String::new();
    for child in node.elements() {
        match child.name.as_str() {
            "m:t" | "w:t" => text.push_str(&child.text()),
            "w:del" | "w:moveFrom" => {}
            "m:d" => text.push_str(&delimited(child)),
            "m:nary" => {
                let operator = property(child, "m:naryPr", "m:chr").unwrap_or("∫");
                text.push_str(operator);
                text.push_str(&parts(child, &["m:sub", "m:sup", "m:e"]));
            }
            "m:rad" => {
                text.push_str(&parts(child, &["m:deg"]));
                text.push('√');
                text.push_str(&parts(child, &["m:e"]));
            }
            "m:f" => {
                let numerator = parts(child, &["m:num"]);
                let denominator = parts(child, &["m:den"]);
                // A fraction without a bar is a stack, such as a binomial coefficient.
                let bar = property(child, "m:fPr", "m:type") != Some("noBar");
                let between = if bar { "/" } else { " " };
                text.push_str(&format!("{numerator}{between}{denominator}"));
            }
            _ => text.push_str(&math_text(child)),
        }
    }
    text
}

/// A bracketed group: the opening character, the parts apart by the separator, the
/// closing character.
fn delimited(node: &Node) -> String {
    let char_of = |name, default| property(node, "m:dPr", name).unwrap_or(default);
    let parts: Vec<String> = node
        .elements()
        .filter(|n| n.name == "m:e")
        .map(math_text)
        .collect();
    format!(
        "{}{}{}",
        char_of("m:begChr", "("),
        parts.join(char_of("m:sepChr", "|")),
        char_of("m:endChr", ")")
    )
}

/// The text of the named children of a structure, in that order.
fn parts(node: &Node, names: &[&str]) -> String {
    names
        .iter()
        .filter_map(|name| node.child(name))
        .map(math_text)
        .collect()
}

/// The `m:val` of a property of a structure; an empty value means no character.
fn property<'a>(node: &'a Node, container: &str, name: &str) -> Option<&'a str> {
    node.child(container)?.child(name)?.attr("m:val")
}
