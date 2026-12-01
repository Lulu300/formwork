//! Checks shared by the tests of the theme outputs: that Typst markup holds no code of
//! the formula's own, and that MathML stays inside MathML Core.

/// Formulas that try to reach Typst code, a file, a package or the document around the
/// equation. All of them are content: string literals or escaped symbols.
pub const TYPST_ATTACKS: &[&str] = &[
    r#"\text{#import "@preview/pkg:0.1.0": *}"#,
    r#"\text{#read("/etc/passwd")}"#,
    r#"\text{"); #read("x"); ("}"#,
    r#"\operatorname{\#import}"#,
    r#"\#\{ read("x") \}"#,
    r#"\#import "x""#,
    r#"\$ x \$ \text{\$}"#,
    r"a // b /* c */",
    r"\backslash \# \backslash",
    r"\mathrm{read} \mathbf{eval}",
    r"x` raw `",
    r"\text{\} \{ \% \& \_ \# \$}",
];

/// The words the Typst writer may write: its functions, named arguments and values.
/// Any other word of two letters or more would be a Typst variable or function.
const TYPST_WORDS: &[&str] = &[
    "frac",
    "attach",
    "limits",
    "scripts",
    "op",
    "upright",
    "bold",
    "sqrt",
    "root",
    "lr",
    "binom",
    "mat",
    "cases",
    "display",
    "overline",
    "underline",
    "overbrace",
    "underbrace",
    "hat",
    "tilde",
    "macron",
    "arrow",
    "dot",
    "dot.double",
    "dot.triple",
    "caron",
    "breve",
    "acute",
    "grave",
    "circle",
    "cancel",
    "accent",
    "delim",
    "inline",
    "row-gap",
    "none",
    "false",
    "box",
    "stroke",
    "inset",
    "tl",
    "bl",
    "space",
    "space.nobreak",
    "thin",
    "med",
    "thick",
    "quad",
    "0.5em",
    "0.5pt",
    "0.2em",
];

/// The code the Typst writer may put after a `#`.
const TYPST_CODE: &[&str] = &[
    "#none",
    "#false",
    "#0.5em",
    "#box(stroke: 0.5pt, inset: 0.2em, $",
];

/// Asserts that a Typst equation from `latex_to_typst` is safe: outside string
/// literals, every `#` starts one of the writer's own snippets, every `$` opens or
/// closes an equation the writer made, every escape is of punctuation, no bare
/// punctuation has a Typst meaning (`/`, `^`, `_`, `'`, `=`…), and every word is the
/// writer's own; no single letter is called like a function.
pub fn assert_safe_typst(typst: &str, input: &str) {
    let fail = |why: &str| panic!("{input:?} gave unsafe Typst ({why}): {typst}");
    let chars: Vec<char> = typst.chars().collect();
    let n = chars.len();
    if n < 2 || chars[0] != '$' || chars[n - 1] != '$' {
        fail("not one equation");
    }
    // Equations open: the outer one, and boxes.
    let mut open = 1;
    let mut i = 1;
    while i < n - 1 {
        let c = chars[i];
        match c {
            '"' => {
                i += 1;
                while i < n - 1 && chars[i] != '"' {
                    if chars[i] == '\n' || chars[i] == '\r' {
                        fail("line break in a string");
                    }
                    i += if chars[i] == '\\' { 2 } else { 1 };
                }
                if i >= n - 1 {
                    fail("unclosed string");
                }
                i += 1;
            }
            '\\' => {
                match chars.get(i + 1) {
                    Some(&e) if e.is_ascii_punctuation() => {}
                    _ => fail("escape of a non-punctuation character"),
                }
                i += 2;
            }
            '#' => {
                let rest: String = chars[i..].iter().collect();
                let Some(code) = TYPST_CODE.iter().find(|code| rest.starts_with(*code)) else {
                    fail("code");
                    return;
                };
                if code.ends_with('$') {
                    open += 1;
                }
                i += code.chars().count();
            }
            '$' => {
                // Only the close of a box: `$)`.
                if chars.get(i + 1) != Some(&')') || open < 2 {
                    fail("stray $");
                }
                open -= 1;
                i += 2;
            }
            c if c.is_alphanumeric() => {
                let start = i;
                while i < n - 1
                    && (chars[i].is_alphanumeric()
                        || (matches!(chars[i], '.' | '-')
                            && chars.get(i + 1).is_some_and(|c| c.is_alphanumeric())))
                {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let number = word.chars().all(|c| c.is_ascii_digit() || c == '.');
                if word.chars().count() > 1 && !number && !TYPST_WORDS.contains(&word.as_str()) {
                    fail(&format!("word {word:?}"));
                }
                if word.chars().count() == 1 && chars.get(i) == Some(&'(') {
                    fail("call of a letter");
                }
            }
            ' ' | '(' | ')' | ',' | ';' | '&' | ':' => i += 1,
            c if c.is_ascii() => fail(&format!("bare {c:?}")),
            _ => i += 1,
        }
    }
    if open != 1 {
        fail("unbalanced equations");
    }
}

/// MathML Core elements the MathML writer may write, with the attributes each may have.
const MATHML: &[(&str, &[&str])] = &[
    ("math", &["display"]),
    ("mrow", &["style"]),
    ("mi", &["mathvariant"]),
    ("mn", &[]),
    ("mo", &["stretchy", "fence", "form"]),
    ("mtext", &[]),
    ("mspace", &["width"]),
    ("mfrac", &["linethickness"]),
    ("msqrt", &[]),
    ("mroot", &[]),
    ("msub", &[]),
    ("msup", &[]),
    ("msubsup", &[]),
    ("munder", &["accentunder"]),
    ("mover", &["accent"]),
    ("munderover", &[]),
    ("mmultiscripts", &[]),
    ("mprescripts", &[]),
    ("mtable", &["displaystyle"]),
    ("mtr", &[]),
    ("mtd", &["style"]),
];

/// The only `style` values the MathML writer writes: constants, never the formula's text.
const STYLES: &[&str] = &[
    "border: 0.06em solid; padding: 0.2em",
    "text-align: left",
    "text-align: right; padding-right: 0",
    "text-align: left; padding-left: 0",
];

/// Asserts that MathML from `latex_to_mathml` is well-formed XML with one `<math>` root,
/// and holds only the MathML Core elements and attributes the writer uses, `style` only
/// with one of its constant values, and text only in token elements.
pub fn assert_mathml_core(mathml: &str, input: &str) {
    use quick_xml::events::Event;
    let fail = |why: String| panic!("{input:?} gave bad MathML ({why}): {mathml}");
    let mut reader = quick_xml::Reader::from_str(mathml);
    let mut stack: Vec<String> = Vec::new();
    let mut roots = 0;
    loop {
        let (element, empty) = match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => (e, false),
            Ok(Event::Empty(e)) => (e, true),
            Ok(Event::End(_)) => {
                stack.pop();
                continue;
            }
            Ok(Event::Text(t)) => {
                let parent = stack.last().map(String::as_str);
                if !matches!(parent, Some("mi" | "mn" | "mo" | "mtext")) {
                    fail(format!("text {:?} in {parent:?}", &*t));
                }
                continue;
            }
            Ok(Event::GeneralRef(_)) => continue,
            Ok(other) => {
                fail(format!("{other:?}"));
                continue;
            }
            Err(e) => {
                fail(e.to_string());
                continue;
            }
        };
        let name = element.name().as_ref().to_owned();
        if stack.is_empty() {
            roots += 1;
            if name != "math" {
                fail(format!("root {name}"));
            }
        }
        let Some((_, allowed)) = MATHML.iter().find(|(known, _)| *known == name) else {
            fail(format!("element {name}"));
            continue;
        };
        for attribute in element.attributes() {
            let attribute = attribute.unwrap_or_else(|e| panic!("{input:?}: {e}"));
            let key = attribute.key.as_ref().to_owned();
            if !allowed.contains(&key.as_str()) {
                fail(format!("attribute {key} on {name}"));
            }
            let value = &attribute.value;
            if key == "style" && !STYLES.contains(&value.as_ref()) {
                fail(format!("style {value:?}"));
            }
        }
        if !empty {
            stack.push(name);
        }
    }
    if roots != 1 || !stack.is_empty() {
        fail("not one closed <math> element".into());
    }
}
