//! Tests for the defects of the WP-49r review of easydoc-math 0.1.2 (F1–F7, F10, F11).
//! Each fails on the original crate and passes on Formwork's copy, except
//! `f1_deep_latex_is_refused_without_overflow`, a guard: upstream already limited the LaTeX
//! depth, and F1 is about OMML. F12 (tables built once) has no test; it shows in the code.

use std::time::{Duration, Instant};

use formwork_math::{Display, MAX_LATEX_BYTES, MAX_OMML_BYTES, latex_to_omml, omml_to_latex};

const NS: &str = "xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"";

/// An equation holding `inner`.
fn omath(inner: &str) -> String {
    format!("<m:oMath {NS}>{inner}</m:oMath>")
}

/// A run of text, as Word writes it.
fn run(text: &str) -> String {
    format!("<m:r><m:t>{text}</m:t></m:r>")
}

fn read(inner: &str) -> String {
    omml_to_latex(&omath(inner)).unwrap_or_else(|e| panic!("{inner}: {e}"))
}

fn write(latex: &str) -> String {
    latex_to_omml(latex, Display::Inline).unwrap_or_else(|e| panic!("{latex}: {e}"))
}

fn refused(latex: &str) -> bool {
    latex_to_omml(latex, Display::Inline).is_err()
}

/// Runs `f` on a thread with a 2 MiB stack, the size of a test thread, and returns its
/// result. A stack overflow aborts the whole process, so the test fails loudly.
fn on_small_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn f1_deep_omml_is_refused_without_overflow() {
    for depth in [10_000, 100_000] {
        for (open, close) in [("<m:e>", "</m:e>"), ("<x>", "</x>")] {
            let xml = omath(&format!(
                "{}{}{}",
                open.repeat(depth),
                run("x"),
                close.repeat(depth)
            ));
            let result = on_small_stack(move || omml_to_latex(&xml));
            assert!(result.is_err(), "{depth} × {open}");
        }
    }
}

#[test]
fn f1_omml_at_the_depth_limit_converts_on_a_small_stack() {
    // m:oMath, m:r and m:t take three levels: 253 m:e reach the limit of 256.
    let xml = omath(&format!(
        "{}{}{}",
        "<m:e>".repeat(253),
        run("x"),
        "</m:e>".repeat(253)
    ));
    assert_eq!(on_small_stack(move || omml_to_latex(&xml)).unwrap(), "x");
}

#[test]
fn f1_deep_latex_is_refused_without_overflow() {
    for depth in [10_000, 100_000] {
        let latex = format!("{}x{}", "{".repeat(depth), "}".repeat(depth));
        let latex = latex[..latex.len().min(MAX_LATEX_BYTES)].to_string();
        assert!(on_small_stack(move || latex_to_omml(&latex, Display::Inline)).is_err());
    }
}

#[test]
fn f2_entities_character_references_and_cdata_are_read() {
    assert_eq!(read(&run("x &gt; 0")), "x > 0");
    assert_eq!(read(&run("a &lt; b &amp; c")), r"a < b \& c");
    assert_eq!(read(&run("&#x2212;1")), "\u{2212}1");
    assert_eq!(read(&run("&quot;&apos;")), "\"'");
    assert_eq!(read(&run("<![CDATA[x<y]]>")), "x<y");
    // In attributes too
    let sum = "<m:nary><m:naryPr><m:chr m:val=\"&#x2211;\"/></m:naryPr>\
               <m:sub/><m:sup/><m:e><m:r><m:t>i</m:t></m:r></m:e></m:nary>";
    assert_eq!(read(sum), r"\sum i");
}

#[test]
fn f2_unknown_entity_is_refused() {
    assert!(omml_to_latex(&omath(&run("&nbsp;"))).is_err());
}

#[test]
fn f3_characters_xml_forbids_are_refused() {
    for c in ['\u{FFFE}', '\u{FFFF}', '\u{1}', '\u{1F}'] {
        assert!(refused(&format!("a{c}b")), "U+{:04X}", u32::from(c));
    }
    // A character XML allows still converts
    assert!(write("a\u{FFFD}b").contains('\u{FFFD}'));
}

#[test]
fn f4_text_keeps_its_spaces() {
    assert!(write(r"\text{for all x}").contains(">for all x<"));
    assert!(write(r"\text{if } x").contains(">if <"));
    assert!(write(r"\text{a\ \{b\}}").contains(">a {b}<"));
}

#[test]
fn f4_double_scripts_are_refused() {
    assert!(refused("x^a^b"));
    assert!(refused("x_1_2"));
    assert!(refused(r"\sum_a_b x"));
}

#[test]
fn f4_stray_brace_in_a_delimiter_or_root_index_is_refused() {
    assert!(refused(r"\left( a } b \right)"));
    assert!(refused(r"\sqrt[a}b]{x}"));
}

#[test]
fn f4_unknown_delimiter_is_refused() {
    assert!(refused(r"\left\foo x \right)"));
    assert!(refused(r"\left( x \right\foo"));
    assert!(refused(r"\left a x \right)"));
}

#[test]
fn f5_empty_environments_are_refused() {
    assert!(refused(r"\begin{pmatrix}\end{pmatrix}"));
    assert!(refused(r"\begin{matrix} \\ \end{matrix}"));
    assert!(refused(r"\begin{aligned}\end{aligned}"));
}

#[test]
fn f6_large_input_is_refused_quickly() {
    let start = Instant::now();
    let unclosed = r"\begin{matrix}".repeat(4 * 1024 * 1024 / 14);
    assert!(refused(&unclosed));
    // The largest input accepted still fails fast, without copying bodies per level.
    let at_limit = &unclosed[..MAX_LATEX_BYTES];
    assert!(refused(at_limit));
    let omml = omath(&run(&"x".repeat(MAX_OMML_BYTES)));
    assert!(omml_to_latex(&omml).is_err());
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn f7_latex_read_back_is_safe_to_embed() {
    // Text backslashes, dollars and braces are escaped
    assert_eq!(read(&run(r"\alpha")), r"\backslash alpha");
    assert_eq!(read(&run("$a{b}$")), r"\$a\{b\}\$");
    // No stray attribute text
    assert_eq!(read(&format!("<m:type m:val=\"bar\"/>{}", run("x"))), "x");
    // Attribute values are mapped, not copied
    let nary = "<m:nary><m:naryPr><m:chr m:val=\"$\"/></m:naryPr><m:sub/><m:sup/>\
                <m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>";
    assert_eq!(read(nary), r"\$ x");
    let backslash = "<m:d><m:dPr><m:begChr m:val=\"\\\"/><m:endChr m:val=\"\\\"/></m:dPr>\
                     <m:e><m:r><m:t>x</m:t></m:r></m:e></m:d>";
    assert_eq!(read(backslash), r"\left\backslash x\right\backslash ");
    let dollar = "<m:d><m:dPr><m:begChr m:val=\"$\"/></m:dPr><m:e/></m:d>";
    assert!(omml_to_latex(&omath(dollar)).is_err());
    // Never a line break
    assert_eq!(read(&run("a\n\nb")), "a  b");
}

#[test]
fn f10_unknown_environments_are_refused() {
    assert!(refused(r"\begin{equation}x\end{equation}"));
    assert!(refused(r"\begin{foo}a&b\end{foo}"));
    assert!(refused(r"\begin{matrix}a&b"));
}

#[test]
fn f11_the_depth_limit_is_the_stated_one() {
    let nested = |depth: usize| format!("{}x{}", "{".repeat(depth), "}".repeat(depth));
    assert!(latex_to_omml(&nested(63), Display::Inline).is_ok());
    let error = latex_to_omml(&nested(64), Display::Inline).unwrap_err();
    assert!(error.reason().contains("64"), "{error}");
}
