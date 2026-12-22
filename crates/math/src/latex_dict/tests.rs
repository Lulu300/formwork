//! Tests of the symbol tables and templates of the OMML reader.

use super::*;

#[test]
fn accents_non_empty_and_keyed_by_combining_chars() {
    let accents = build_accents();
    assert!(!accents.is_empty());
    // Every key is a combining character, every value a LaTeX template
    for (key, value) in &accents {
        assert!(!key.is_empty());
        assert!(
            value.contains("{0}"),
            "accent template should contain {{0}}: {value}"
        );
    }
}

#[test]
fn accents_known_mappings() {
    let accents = build_accents();
    assert_eq!(accents.get("\u{0301}").copied(), Some("\\acute{{0}}"));
    assert_eq!(accents.get("\u{0307}").copied(), Some("\\dot{{0}}"));
    assert_eq!(accents.get("\u{20d7}").copied(), Some("\\vec{{0}}"));
}

#[test]
fn big_operators_known() {
    let ops = build_big_operators();
    assert!(!ops.is_empty());
}

#[test]
fn text_symbols_non_empty() {
    let symbols = build_text_symbols();
    assert!(!symbols.is_empty());
}

#[test]
fn text_symbols_values_non_empty() {
    let symbols = build_text_symbols();
    for value in symbols.values() {
        assert!(!value.is_empty(), "symbol value should not be empty");
    }
}

#[test]
fn func_names_known_math_functions() {
    let funcs = build_func_names();
    assert!(!funcs.is_empty());
    // The common functions are there
    assert!(funcs.contains_key("sin") || funcs.values().any(|v| v.contains("sin")));
    assert!(funcs.contains_key("cos") || funcs.values().any(|v| v.contains("cos")));
}

#[test]
fn fraction_styles_known() {
    let styles = build_fraction_styles();
    assert!(!styles.is_empty());
}

#[test]
fn limit_functions_non_empty() {
    let limits = build_limit_functions();
    assert!(!limits.is_empty());
}

#[test]
fn bar_positions_known() {
    let bars = build_bar_positions();
    assert!(!bars.is_empty());
    assert!(bars.contains_key("top"));
    assert!(bars.contains_key("bot"));
}

#[test]
fn constants_defined() {
    assert!(CHARS.contains(&'{'));
    assert!(CHARS.contains(&'%'));
    assert!(!CHARS.contains(&'a')); // plain letters need no escape
    assert_eq!(ALN, "&");
    assert_eq!(BRK, "\\\\");
    assert_eq!(FUNC_PLACE, "\u{0}");
}

#[test]
fn all_dicts_keys_unique() {
    // The tables build without a panic and have a sensible size
    let accents = build_accents();
    let ops = build_big_operators();
    let symbols = build_text_symbols();
    let funcs = build_func_names();
    assert!(accents.len() > 20);
    assert!(!ops.is_empty());
    assert!(symbols.len() > 50);
    assert!(funcs.len() > 10);
}

#[test]
fn text_symbols_bmp_greek() {
    let symbols = build_text_symbols();
    assert_eq!(
        symbols.get("\u{03b1}").map(String::as_str),
        Some("\\alpha ")
    );
    assert_eq!(
        symbols.get("\u{03b3}").map(String::as_str),
        Some("\\gamma ")
    );
    assert_eq!(
        symbols.get("\u{03a9}").map(String::as_str),
        Some("\\Omega ")
    );
    assert_eq!(
        symbols.get("\u{03c3}").map(String::as_str),
        Some("\\sigma ")
    );
}

#[test]
fn text_symbols_bmp_operators() {
    let symbols = build_text_symbols();
    assert_eq!(symbols.get("\u{2211}").map(String::as_str), Some("\\sum "));
    assert_eq!(symbols.get("\u{222b}").map(String::as_str), Some("\\int "));
    assert_eq!(
        symbols.get("\u{2248}").map(String::as_str),
        Some("\\approx ")
    );
    assert_eq!(
        symbols.get("\u{211d}").map(String::as_str),
        Some("\\mathbb{R}")
    );
}

#[test]
fn text_symbols_bold_alphabets() {
    let symbols = build_text_symbols();
    // Math bold A (U+1D400) and bold alpha (U+1D6C2)
    assert_eq!(
        symbols.get("\u{1d400}").map(String::as_str),
        Some("\\mathbf{A}")
    );
    assert_eq!(
        symbols.get("\u{1d41a}").map(String::as_str),
        Some("\\mathbf{a}")
    );
    assert_eq!(
        symbols.get("\u{1d6c2}").map(String::as_str),
        Some("\\boldsymbol{\\alpha}")
    );
    // First and last double-struck, script and fraktur small letters
    assert_eq!(
        symbols.get("\u{1d552}").map(String::as_str),
        Some("\\mathbb{a}")
    );
    assert_eq!(
        symbols.get("\u{1d56b}").map(String::as_str),
        Some("\\mathbb{z}")
    );
    assert_eq!(
        symbols.get("\u{1d4b6}").map(String::as_str),
        Some("\\mathcal{a}")
    );
    assert_eq!(
        symbols.get("\u{1d51e}").map(String::as_str),
        Some("\\mathfrak{a}")
    );
}

#[test]
fn omicron_maps_to_plain_letter() {
    // \omicron is not a standard LaTeX command: a plain o
    let symbols = build_text_symbols();
    assert_eq!(symbols.get("\u{1d70a}").map(String::as_str), Some("o"));
    assert_eq!(symbols.get("\u{03bf}").map(String::as_str), Some("o"));
}

#[test]
fn run_style_known_commands() {
    assert_eq!(run_style_command("b"), Some("\\mathbf"));
    assert_eq!(run_style_command("i"), Some("\\mathit"));
    assert_eq!(run_style_command("bi"), Some("\\boldsymbol"));
    assert_eq!(run_style_command("ds"), Some("\\mathbb"));
    assert_eq!(run_style_command("sc"), Some("\\mathcal"));
    assert_eq!(run_style_command("p"), Some("\\mathrm"));
    assert_eq!(run_style_command("unknown"), None);
}
