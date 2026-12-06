//! Property tests on random LaTeX and random OMML, from a fixed seed: no panic, output
//! well-formed, time bounded; the Typst and MathML of random LaTeX refused as OMML is,
//! safe and within MathML Core. Replaces upstream's proptest suite without a dependency.

use crate::common;

use std::time::{Duration, Instant};

use common::{TYPST_ATTACKS, assert_mathml_core, assert_safe_typst};
use formwork_math::{Display, latex_to_mathml, latex_to_omml, latex_to_typst, omml_to_latex};

/// Cases per direction.
const CASES: usize = 5000;

/// The longest any single conversion may take (debug build, loaded runner).
const SLOW: Duration = Duration::from_millis(500);

/// A small deterministic pseudo-random generator (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const LATEX_TOKENS: &[&str] = &[
    "x",
    "y",
    "1",
    "2",
    " ",
    "+",
    "=",
    "<",
    ">",
    "&",
    "\"",
    "'",
    "(",
    ")",
    "[",
    "]",
    "|",
    "{",
    "}",
    "{",
    "}",
    "^",
    "_",
    "\\\\",
    "$",
    "%",
    "~",
    "#",
    "\\frac",
    "\\sqrt",
    "\\sqrt[3]",
    "\\text{",
    "\\text{a b}",
    "\\mathrm",
    "\\mathbf",
    "\\mathbb",
    "\\operatorname*",
    "\\left(",
    "\\right)",
    "\\left.",
    "\\right|",
    "\\left\\{",
    "\\right\\}",
    "\\left\\langle",
    "\\right\\rangle",
    "\\left\\foo",
    "\\sum",
    "\\int",
    "\\iint",
    "\\prod",
    "\\lim",
    "\\max",
    "\\limits",
    "\\nolimits",
    "\\alpha",
    "\\to",
    "\\infty",
    "\\hat",
    "\\vec",
    "\\overline",
    "\\underbrace",
    "\\overset",
    "\\binom",
    "\\boxed",
    "\\pmod",
    "\\,",
    "\\quad",
    "\\!",
    "\\{",
    "\\}",
    "\\%",
    "\\$",
    "\\begin{pmatrix}",
    "\\end{pmatrix}",
    "\\begin{aligned}",
    "\\end{aligned}",
    "\\begin{cases}",
    "\\end{cases}",
    "\\begin{array}{cc}",
    "\\end{array}",
    "\\begin{foo}",
    "\\begin",
    "\\end",
    "\\cr",
    "\\\\[2pt]",
    "\\\\ [",
    "[",
    "\\overbrace{x}^",
    "{}^{1}_{2}",
    "\\foo",
    "\\",
    "\u{1}",
    "\u{FFFE}",
    "\u{FFFF}",
    "\u{FFFD}",
    "é",
    "∑",
    "\u{1D465}",
    "\n",
];

const OMML_ELEMENTS: &[&str] = &[
    "m:e",
    "m:r",
    "m:t",
    "m:f",
    "m:num",
    "m:den",
    "m:fPr",
    "m:type",
    "m:rad",
    "m:deg",
    "m:radPr",
    "m:d",
    "m:dPr",
    "m:begChr",
    "m:endChr",
    "m:sepChr",
    "m:nary",
    "m:naryPr",
    "m:chr",
    "m:limLoc",
    "m:sub",
    "m:sup",
    "m:sSub",
    "m:sSup",
    "m:sSubSup",
    "m:sPre",
    "m:acc",
    "m:accPr",
    "m:bar",
    "m:barPr",
    "m:pos",
    "m:func",
    "m:fName",
    "m:groupChr",
    "m:limLow",
    "m:limUpp",
    "m:lim",
    "m:m",
    "m:mr",
    "m:mc",
    "m:mcPr",
    "m:mcJc",
    "m:mcs",
    "m:eqArr",
    "m:box",
    "m:boxPr",
    "m:phant",
    "m:borderBox",
    "m:rPr",
    "m:sty",
    "m:scr",
    "m:nor",
    "m:brk",
    "w:ins",
    "w:del",
    "w:t",
    "x",
];

const OMML_ATTRIBUTES: &[&str] = &[
    "m:val=\"1\"",
    "m:val=\"bar\"",
    "m:val=\"noBar\"",
    "m:val=\"top\"",
    "m:val=\"$\"",
    "m:val=\"\\\"",
    "m:val=\"&lt;\"",
    "m:val=\"&#x2211;\"",
    "m:val=\"\"",
    "m:val=\"(\"",
    "m:val=\"[\"",
    "m:val=\"b\"",
    "m:val=\"ds\"",
    "m:chr=\"∫\"",
    "m:begChr=\"{\"",
    "m:sepChr=\",\"",
    "m:limLoc=\"undOvr\"",
    "m:val=\"&bogus;\"",
    "m:val='x\"y'",
];

const OMML_TEXT: &[&str] = &[
    "x",
    "a b",
    "$",
    "\\",
    "{",
    "}",
    "_",
    "^",
    "%",
    "&amp;",
    "&lt;",
    "&gt;",
    "&quot;",
    "&#x2212;",
    "&#1;",
    "&nbsp;",
    "<![CDATA[x<y]]>",
    "\u{1D465}",
    "→",
    "∞",
    "\n\n",
    "\t",
    "\u{FFFF}",
    "{den}",
];

fn random_latex(rng: &mut Rng) -> String {
    (0..rng.below(14)).map(|_| rng.pick(LATEX_TOKENS)).collect()
}

fn random_omml(rng: &mut Rng, depth: usize, out: &mut String) {
    for _ in 0..rng.below(4) {
        if depth > 6 || rng.below(3) == 0 {
            out.push_str(rng.pick(OMML_TEXT));
            continue;
        }
        let name = rng.pick(OMML_ELEMENTS);
        let attributes = if rng.below(2) == 0 {
            format!(" {}", rng.pick(OMML_ATTRIBUTES))
        } else {
            String::new()
        };
        if rng.below(4) == 0 {
            out.push_str(&format!("<{name}{attributes}/>"));
        } else {
            out.push_str(&format!("<{name}{attributes}>"));
            random_omml(rng, depth + 1, out);
            // Now and then an end tag goes missing or comes twice.
            match rng.below(40) {
                0 => {}
                1 => out.push_str(&format!("</{name}></{name}>")),
                _ => out.push_str(&format!("</{name}>")),
            }
        }
    }
}

/// Asserts that OMML parses as XML, with every end tag matching its start tag.
fn assert_well_formed(omml: &str, input: &str) {
    let xml = format!(
        "<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{omml}</w:p>"
    );
    let mut reader = quick_xml::Reader::from_str(&xml);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(quick_xml::events::Event::Text(t)) => {
                let text: &str = &t;
                assert!(
                    !text.contains(['\u{FFFE}', '\u{FFFF}', '\u{1}']),
                    "{input:?} gave a character XML forbids"
                );
            }
            Ok(_) => {}
            Err(e) => panic!("{input:?} gave malformed OMML ({e}): {omml}"),
        }
    }
}

/// Asserts that LaTeX can sit between `$` signs in Markdown: no line break, no
/// unescaped `$`, and balanced braces.
fn assert_safe_latex(latex: &str, input: &str) {
    assert!(
        !latex.contains(['\n', '\r']),
        "{input:?} gave a line break: {latex:?}"
    );
    let mut depth = 0_i64;
    let mut chars = latex.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '$' => panic!("{input:?} gave an unescaped $: {latex:?}"),
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                assert!(depth >= 0, "{input:?} gave an unmatched }}: {latex:?}");
            }
            _ => {}
        }
    }
    assert_eq!(depth, 0, "{input:?} gave an unclosed {{: {latex:?}");
}

/// Runs `f`, asserting that it takes less than [`SLOW`].
fn timed<T>(input: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = f();
    assert!(
        start.elapsed() < SLOW,
        "{input:?} took {:?}",
        start.elapsed()
    );
    result
}

#[test]
fn random_latex_gives_well_formed_omml_that_reads_back() {
    let mut rng = Rng(0x5EED_F4A7);
    let mut accepted = 0;
    for _ in 0..CASES {
        let latex = random_latex(&mut rng);
        let Ok(omml) = timed(&latex, || latex_to_omml(&latex, Display::Block)) else {
            continue;
        };
        accepted += 1;
        assert_well_formed(&omml, &latex);
        let back = timed(&latex, || omml_to_latex(&omml))
            .unwrap_or_else(|e| panic!("{latex:?}: its OMML does not read back: {e}"));
        assert_safe_latex(&back, &latex);
    }
    // The generator must reach the writer, not only its refusals.
    assert!(accepted > CASES / 20, "only {accepted} accepted");
}

/// Converts `latex` to all three outputs: each accepts or refuses alike (MTH-02), the
/// Typst is safe and the MathML is MathML Core. Returns whether it was accepted.
fn check_theme_outputs(latex: &str) -> bool {
    let display = if latex.len().is_multiple_of(2) {
        Display::Inline
    } else {
        Display::Block
    };
    let omml = timed(latex, || latex_to_omml(latex, display)).is_ok();
    let typst = timed(latex, || latex_to_typst(latex, display));
    let mathml = timed(latex, || latex_to_mathml(latex, display));
    assert_eq!(typst.is_ok(), omml, "{latex:?}: Typst and OMML disagree");
    assert_eq!(mathml.is_ok(), omml, "{latex:?}: MathML and OMML disagree");
    if let (Ok(typst), Ok(mathml)) = (typst, mathml) {
        assert_safe_typst(&typst, latex);
        assert_mathml_core(&mathml, latex);
    }
    omml
}

#[test]
fn random_latex_gives_the_same_refusals_and_safe_theme_outputs() {
    let mut rng = Rng(0x7E5E_F00D);
    let mut accepted = 0;
    for _ in 0..CASES {
        accepted += usize::from(check_theme_outputs(&random_latex(&mut rng)));
    }
    assert!(accepted > CASES / 20, "only {accepted} accepted");
    // The injection attempts, with random LaTeX around them.
    for attack in TYPST_ATTACKS {
        for _ in 0..200 {
            let latex = format!(
                "{}{attack}{}",
                random_latex(&mut rng),
                random_latex(&mut rng)
            );
            check_theme_outputs(&latex);
        }
    }
}

#[test]
fn random_omml_gives_safe_latex() {
    let mut rng = Rng(0x0DD5_EED5);
    let mut accepted = 0;
    for _ in 0..CASES {
        let mut omml = String::from(
            "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
             xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        );
        random_omml(&mut rng, 0, &mut omml);
        omml.push_str("</m:oMath>");
        let Ok(latex) = timed(&omml, || omml_to_latex(&omml)) else {
            continue;
        };
        accepted += 1;
        assert_safe_latex(&latex, &omml);
        // The writer takes whatever the reader gives, without a panic.
        let _ = timed(&latex, || latex_to_omml(&latex, Display::Inline));
    }
    assert!(accepted > CASES / 20, "only {accepted} accepted");
}

#[test]
fn garbage_never_panics() {
    let mut rng = Rng(0x0BAD_C0DE);
    for _ in 0..CASES {
        let bytes: Vec<u8> = (0..rng.below(64)).map(|_| rng.next() as u8).collect();
        let text = String::from_utf8_lossy(&bytes);
        check_theme_outputs(&text);
        let _ = timed(&text, || omml_to_latex(&text));
    }
}

#[test]
fn many_attributes_stay_fast() {
    // quick-xml before 0.41 checked duplicate attributes in quadratic time (RUSTSEC-2026-0194).
    let attributes: String = (0..60_000).map(|i| format!(" a{i}=\"\"")).collect();
    let omml = format!("<m:oMath><m:r{attributes}><m:t>x</m:t></m:r></m:oMath>");
    assert!(omml.len() < formwork_math::MAX_OMML_BYTES);
    assert_eq!(
        timed("many attributes", || omml_to_latex(&omml)).unwrap(),
        "x"
    );
}
