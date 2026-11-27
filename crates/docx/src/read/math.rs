//! Word equations → plain text, until Formwork reads them as LaTeX (MTH-03).
//!
//! Word keeps some glyphs outside the text of an equation's runs: brackets in `m:d`,
//! the operator of `m:nary`, the radical sign of `m:rad`, the bar of `m:f`, accents,
//! group characters and bars. They are written back here, with the OMML defaults Word
//! leaves out. Matrix cells and equation rows are set apart.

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
            // A combining accent (default circumflex) lands on the last character of its base.
            "m:acc" => {
                text.push_str(&parts(child, &["m:e"]));
                text.push_str(property(child, "m:accPr", "m:chr").unwrap_or("\u{302}"));
            }
            "m:groupChr" => {
                text.push_str(&parts(child, &["m:e"]));
                text.push_str(property(child, "m:groupChrPr", "m:chr").unwrap_or("⏟"));
            }
            // An overline or an underline (the default), as a combining character.
            "m:bar" => {
                text.push_str(&parts(child, &["m:e"]));
                let top = property(child, "m:barPr", "m:pos") == Some("top");
                text.push(if top { '\u{305}' } else { '\u{332}' });
            }
            "m:m" => {
                let rows: Vec<String> = child
                    .elements()
                    .filter(|n| n.name == "m:mr")
                    .map(|row| joined(row, " "))
                    .collect();
                text.push_str(&rows.join(ROW_BREAK));
            }
            "m:eqArr" => text.push_str(&joined(child, ROW_BREAK)),
            _ => text.push_str(&math_text(child)),
        }
    }
    text
}

/// What stands between the rows of a matrix or an equation array.
const ROW_BREAK: &str = "; ";

/// The text of the `m:e` children of a node, apart by `separator`.
fn joined(node: &Node, separator: &str) -> String {
    let parts: Vec<String> = node
        .elements()
        .filter(|n| n.name == "m:e")
        .map(math_text)
        .collect();
    parts.join(separator)
}

/// A bracketed group: the opening character, the parts apart by the separator, the
/// closing character.
fn delimited(node: &Node) -> String {
    let char_of = |name, default| property(node, "m:dPr", name).unwrap_or(default);
    format!(
        "{}{}{}",
        char_of("m:begChr", "("),
        joined(node, char_of("m:sepChr", "|")),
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
