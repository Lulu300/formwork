//! Word equations as LaTeX (MTH-02, MTH-03, MTH-05).

use super::*;

// ---- Word equations (MTH-02, MTH-03, MTH-05) ----

/// An inline Word equation: `E=mc²` as Word writes it, the square in an `m:sSup`.
const EQUATION: &str = "<m:oMath><m:r><m:t>E=m</m:t></m:r><m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>";

fn display(equations: &[&str]) -> String {
    let inner: String = equations.iter().map(|e| math(e)).collect();
    format!("<m:oMathPara>{inner}</m:oMathPara>")
}

/// The messages of the warnings with this ID that a body gives.
fn messages(body: &str, metadata: Option<&EmbeddedMetadata>, id: &str) -> Vec<String> {
    read_with(body, metadata)
        .0
        .warnings
        .into_iter()
        .filter(|w| w.id == id)
        .map(|w| w.message)
        .collect()
}

/// Metadata storing formulas as MD → DOCX does: their LaTeX and the fingerprint of
/// their equation, or for a refused one no fingerprint and the mark of its code, when
/// given (none in files written before 4.0).
fn stored(formulas: &[(&str, bool)]) -> EmbeddedMetadata {
    stored_marked(
        &formulas
            .iter()
            .map(|&(l, r)| (l, r, None))
            .collect::<Vec<_>>(),
    )
}

fn stored_marked(formulas: &[(&str, bool, Option<&str>)]) -> EmbeddedMetadata {
    let equations = formulas
        .iter()
        .map(|&(latex, refused, mark)| Equation {
            latex: latex.to_owned(),
            fingerprint: if refused {
                String::new()
            } else {
                crate::math::fingerprint(&written(latex))
            },
            refused,
            code: mark.map(str::to_owned),
        })
        .collect();
    EmbeddedMetadata {
        equations,
        ..EmbeddedMetadata::default()
    }
}

/// The Markdown of a body read with metadata.
fn md_with(body: &str, metadata: &EmbeddedMetadata) -> String {
    emit_markdown(&read_with(body, Some(metadata)).0.value).value
}

#[test]
fn mth_02_inline_equations_read_as_latex() {
    let body = [
        p(&format!("{}{EQUATION}{}", r("Energy "), r(" holds."))),
        p(&format!("{}{}", r("And "), math("a+b"))),
    ]
    .concat();
    assert_eq!(md(&body), "Energy $E=mc^{2}$ holds.\n\nAnd $a+b$\n");
    assert!(ids(&body).is_empty());
}

#[test]
fn mth_02_display_equations_read_as_math_blocks() {
    let body = [p(&display(&["a=b", "c=d"])), p(&r("after"))].concat();
    assert_eq!(md(&body), "$$\na=b\n$$\n\n$$\nc=d\n$$\n\nafter\n");
}

#[test]
fn mth_02_equations_read_back_in_every_context() {
    let note = r#"<w:r><w:footnoteReference w:id="2"/></w:r>"#;
    let cell = |inner: &str| format!("<w:tc>{}</w:tc>", p(inner));
    let body = [
        ps("Titre1", &format!("{}{EQUATION}", r("Energy "))),
        li(1, 0, "item"),
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>{}</w:p>"#,
            display(&["y=2"])
        ),
        ps("Quote", &format!("{}{}", r("Quoted "), math("q=1"))),
        ps("Quote", &display(&["s=3"])),
        format!(
            r#"<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
            cell(&math("v=d")),
            cell(&r("Value")),
            cell(&r("time")),
            cell(&display(&["t=1", "u=2"]))
        ),
        p(&format!("{}{note}", r("Noted"))),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "# Energy $E=mc^{2}$\n\n- item\n- $$\n  y=2\n  $$\n\n> Quoted $q=1$\n>\n> $$\n> s=3\n> $$\n\n\
         | $v=d$ | Value |\n| --- | --- |\n| time | $t=1$ $u=2$ |\n\n\
         Noted[^1]\n\n[^1]: With $x=1$\n"
    );
    assert!(ids(&body).is_empty());
}

/// Word copies a heading's equation into its TOC on update: the TOC stays a TOC block,
/// and the copy uses no stored formula, even when it is the same equation.
#[test]
fn mth_02_toc_copies_of_equations_are_skipped() {
    let toc_start = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> TOC \o "1-3" \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    let energy = written("E = mc^2");
    let body = [
        p(&format!("{toc_start}{}{energy}", r("Energy "))),
        p(&format!("{}{}", r("Sum "), display(&["a+b"]))),
        p(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#),
        ps("Titre1", &format!("{}{energy}", r("Energy "))),
    ]
    .concat();
    let metadata = stored(&[("E = mc^2", false)]);
    let (out, _) = read_with(&body, Some(&metadata));
    assert_eq!(out.value[0], Block::Toc);
    assert_eq!(out.value.len(), 2);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(
        md_with(&body, &metadata),
        "<!-- toc -->\n\n# Energy $E = mc^2$\n"
    );
}

/// Word keeps brackets, operators and radical signs out of the runs' text, and leaves
/// out the default ones: the LaTeX has them.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "mostly the literal table of expected results"
)]
fn mth_02_word_structures_read_as_latex() {
    // Each helper takes the inner XML of its parts.
    let t = |text: &str| format!("<m:r><m:t>{text}</m:t></m:r>");
    let val = |name: &str, value: &str| format!(r#"<m:{name} m:val="{value}"/>"#);
    let brackets = |props: &str, parts: &[String]| {
        let parts: String = parts.iter().map(|p| format!("<m:e>{p}</m:e>")).collect();
        format!("<m:d><m:dPr>{props}<m:ctrlPr/></m:dPr>{parts}</m:d>")
    };
    let nary = |props: &str, sub: &str, sup: &str, body: &str| {
        format!(
            "<m:nary><m:naryPr>{props}</m:naryPr><m:sub>{sub}</m:sub><m:sup>{sup}</m:sup><m:e>{body}</m:e></m:nary>"
        )
    };
    let root = |degree: &str, body: &str| {
        // Word hides the degree of a square root.
        let hide = if degree.is_empty() {
            r#"<m:degHide m:val="1"/>"#
        } else {
            ""
        };
        format!("<m:rad><m:radPr>{hide}</m:radPr><m:deg>{degree}</m:deg><m:e>{body}</m:e></m:rad>")
    };
    let fraction = |props: &str, num: &str, den: &str| {
        format!("<m:f><m:fPr>{props}</m:fPr><m:num>{num}</m:num><m:den>{den}</m:den></m:f>")
    };
    let function = |name: &str, argument: &str| {
        format!(
            r#"<m:func><m:fName><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>{name}</m:t></m:r></m:fName><m:e>{argument}</m:e></m:func>"#
        )
    };
    let equations = [
        // f(x)=sin x+g(a,b): Word's default brackets, its function form, a separator.
        [
            t("f"),
            brackets("", &[t("x")]),
            t("="),
            function("sin", &t("x")),
            t("+g"),
            brackets(&val("sepChr", ","), &[t("a"), t("b")]),
        ]
        .concat(),
        // ∫_0^1 f(t)dt + ∑_(i=1)^n i: the default operator and limits left out.
        [
            nary("", &t("0"), &t("1"), &(t("f") + &brackets("", &[t("t")]))),
            t("dt+"),
            nary(&val("chr", "∑"), &t("i=1"), &t("n"), &t("i")),
        ]
        .concat(),
        // x=(-b±√Δ)/2a, then a cube root.
        [
            t("x="),
            fraction("", &(t("-b±") + &root("", &t("Δ"))), &t("2a")),
            root(&t("3"), &t("8")),
        ]
        .concat(),
        // |y|+⌊w with no closing character, then a binomial coefficient.
        [
            brackets(&(val("begChr", "|") + &val("endChr", "|")), &[t("y")]),
            t("+"),
            brackets(&(val("begChr", "⌊") + &val("endChr", "")), &[t("w")]),
            brackets("", &[fraction(&val("type", "noBar"), &t("n"), &t("k"))]),
        ]
        .concat(),
        // x̂ (the default accent left out), v⃗, an overline.
        [
            format!(
                "<m:acc><m:accPr><m:ctrlPr/></m:accPr><m:e>{}</m:e></m:acc>",
                t("x")
            ),
            format!(
                "<m:acc><m:accPr>{}</m:accPr><m:e>{}</m:e></m:acc>",
                val("chr", "\u{20D7}"),
                t("v")
            ),
            format!(
                "<m:bar><m:barPr>{}</m:barPr><m:e>{}</m:e></m:bar>",
                val("pos", "top"),
                t("AB")
            ),
        ]
        .concat(),
        // A 2×2 matrix in brackets, and the rows of an equation array.
        brackets(
            &(val("begChr", "[") + &val("endChr", "]")),
            &[format!(
                "<m:m><m:mPr/><m:mr><m:e>{}</m:e><m:e>{}</m:e></m:mr><m:mr><m:e>{}</m:e><m:e>{}</m:e></m:mr></m:m>",
                t("1"),
                t("2"),
                t("3"),
                t("4")
            )],
        ) + &format!(
            "<m:eqArr><m:e>{}</m:e><m:e>{}</m:e></m:eqArr>",
            t("y=1"),
            t("z=2")
        ),
    ];
    let body: String = equations
        .iter()
        .map(|equation| p(&format!("<m:oMath>{equation}</m:oMath>")))
        .collect();
    assert_eq!(
        md(&body),
        "$f\\left(x\\right)=\\sin x+g\\left(a,b\\right)$\n\n\
         $\\int_{0}^{1}{f\\left(t\\right)}dt+\\sum_{i=1}^{n}i$\n\n\
         $x=\\frac{-b\\pm \\sqrt{\\Delta }}{2a}\\sqrt[3]{8}$\n\n\
         $\\left|y\\right|+\\left\\lfloor w\\right.\\binom{n}{k}$\n\n\
         $\\hat{x}\\vec{v}\\overline{AB}$\n\n\
         $\\left[\\begin{matrix}1&2\\\\3&4\\end{matrix}\\right]\\begin{gathered}y=1\\\\z=2\\end{gathered}$\n"
    );
    assert!(ids(&body).is_empty(), "{:?}", read(&body).warnings);
}

/// An equation the converter refuses keeps its text, with glyphs Word leaves out of the
/// runs written back, and one warning for the document (MTH-03).
#[test]
fn mth_03_equations_that_cannot_be_read_keep_their_text() {
    let snowman = "<m:oMath><m:acc><m:accPr><m:chr m:val=\"\u{2603}\"/></m:accPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc></m:oMath>";
    let unknown =
        "<m:oMath><m:r><m:t>a</m:t></m:r><m:sth><m:r><m:t>b</m:t></m:r></m:sth></m:oMath>";
    let body = [
        p(&format!("{}{snowman}", r("Hat "))),
        p(&format!(
            "<m:oMathPara>{}{unknown}</m:oMathPara>",
            math("c=d")
        )),
        p(&format!("{}{EQUATION}", r("Fine "))),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "Hat `x\u{2603}`\n\n$$\nc=d\n$$\n\n```math\nab\n```\n\nFine $E=mc^{2}$\n"
    );
    assert_eq!(
        messages(&body, None, "MTH-03"),
        [
            "Word equations that cannot be read as LaTeX are kept as text: 2, the first one `x\u{2603}`"
        ]
    );
}

/// A heading with a display of two equations: its slug joins their LaTeX as its text does.
#[test]
fn mth_02_a_heading_slug_joins_its_equations_as_its_text() {
    let bookmark = r#"<w:bookmarkStart w:id="0" w:name="_Toc2"/><w:bookmarkEnd w:id="0"/>"#;
    let link = r#"<w:hyperlink w:anchor="_Toc2"><w:r><w:t>see</w:t></w:r></w:hyperlink>"#;
    let body = [
        ps("Titre1", &format!("{bookmark}{}", display(&["t=1", "u=2"]))),
        p(link),
    ]
    .concat();
    assert_eq!(md(&body), "# $t=1$ $u=2$\n\n[see](#t1-u2)\n");
}

/// A heading's equation is part of its slug, so links to it still lead there (LNK-01).
/// Word makes the equations of a bold paragraph bold: in a heading, that bold is the
/// heading's.
#[test]
fn mth_02_heading_equations_keep_their_links_and_lose_the_heading_bold() {
    let bold = "<m:oMath><m:r><m:rPr><m:sty m:val=\"bi\"/></m:rPr><m:t>E=m</m:t></m:r><m:sSup><m:e><m:r><m:rPr><m:sty m:val=\"bi\"/></m:rPr><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:rPr><m:sty m:val=\"b\"/></m:rPr><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>";
    let bookmark = r#"<w:bookmarkStart w:id="0" w:name="_Toc1"/><w:bookmarkEnd w:id="0"/>"#;
    let link = r#"<w:hyperlink w:anchor="_Toc1"><w:r><w:t>see</w:t></w:r></w:hyperlink>"#;
    let body = [
        ps("Titre1", &format!("{bookmark}{}{bold}", r("Energy "))),
        p(&format!("{link}{}{bold}", r(" "))),
    ]
    .concat();
    assert_eq!(
        md(&body),
        "# Energy $E=mc^{2}$\n\n[see](#energy-emc2) $\\boldsymbol{E=m}\\boldsymbol{c}^{\\mathbf{2}}$\n"
    );
}

/// Tracked changes inside an equation: it counts as edited, and reads as it would once
/// they are accepted, in Word's two forms (around a run, or inside it) (WRD-01).
#[test]
fn mth_02_tracked_changes_inside_an_equation_are_accepted() {
    let around = r#"<m:oMath><m:r><m:t>x</m:t></m:r><w:del w:id="1" w:author="A"><m:r><m:t>+y</m:t></m:r></w:del><w:ins w:id="2" w:author="A"><m:r><m:t>-z</m:t></m:r></w:ins></m:oMath>"#;
    let inside = r#"<m:oMath><m:r><m:t>t=</m:t></m:r><m:r><w:del w:id="3" w:author="A"><w:rPr/><m:t>1</m:t></w:del></m:r><m:r><w:ins w:id="4" w:author="A"><w:rPr/><m:t>5</m:t></w:ins></m:r></m:oMath>"#;
    let body = [p(around), p(inside)].concat();
    assert_eq!(md(&body), "$x-z$\n\n$t=5$\n");
    // Unchanged otherwise, `x-z` would pair with a stored `x-z`: with revisions, it
    // reads as converted, not as stored.
    let metadata = stored(&[("x - z", false), ("t = 5", false)]);
    assert_eq!(md_with(&body, &metadata), "$x-z$\n\n$t=5$\n");
}

/// An unchanged equation gives back its stored LaTeX; pairing goes by position and
/// fingerprint, so that a deleted equation does not shift the others, and bold tells
/// `\mathbf{F}` from `F` when both are ahead (MTH-02).
#[test]
fn mth_02_unchanged_equations_give_back_their_stored_latex() {
    let metadata = stored(&[
        ("a^2 + b^2", false),
        (r"\mathbf{F}", false),
        ("x", false),
        ("F", false),
        (r"\frac{1}{2}", false),
    ]);
    // `\mathbf{F}` deleted in Word, and a new equation added.
    let body = [
        p(&written("a^2 + b^2")),
        p(&written("x")),
        p(&written("F")),
        p(&math("n+1")),
        p(&written(r"\frac{1}{2}")),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "$a^2 + b^2$\n\n$x$\n\n$F$\n\n$n+1$\n\n$\\frac{1}{2}$\n"
    );
    // A stored formula is used once: a copy of `x` made in Word is converted.
    let twice = [p(&written("x")), p(&written("x"))].concat();
    assert_eq!(md_with(&twice, &metadata), "$x$\n\n$x$\n");
}

/// An edited equation whose LaTeX gives another equation is read anyway, with a
/// warning that names it (MTH-05).
#[test]
fn mth_05_an_equation_the_check_fails_is_kept_with_a_warning() {
    // A linear fraction: Formwork writes `{a}/{b}` as plain runs, not as `m:f`.
    let linear = "<m:oMath><m:f><m:fPr><m:type m:val=\"lin\"/></m:fPr><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath>";
    let body = p(&format!("{}{linear}", r("Ratio ")));
    assert_eq!(md(&body), "Ratio ${a}/{b}$\n");
    assert_eq!(
        messages(&body, None, "MTH-05"),
        [
            r"Word equation `a/b` was read as `{a}/{b}`, which gives a different equation: check the formula"
        ]
    );
    // Limits beside a sum, chosen in Word, are written back as such: no warning.
    let sum = "<m:oMath><m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"subSup\"/></m:naryPr><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:r><m:t>i</m:t></m:r></m:e></m:nary></m:oMath>";
    let body = p(&format!("{}{sum}", r("Total ")));
    assert_eq!(md(&body), "Total $\\sum\\nolimits_{i}^{n}i$\n");
    assert!(ids(&body).is_empty());
}

/// A refused formula, written as code, reads back as the formula when its code is
/// unchanged; a code span or block that is no refused formula stays code (MTH-02).
#[test]
fn mth_02_refused_formulas_come_back_as_math() {
    let metadata = stored(&[(r"\foo{x}", true), ("y", false)]);
    let code = |text: &str| {
        format!(r#"<w:r><w:rPr><w:rStyle w:val="CodeChar"/></w:rPr><w:t>{text}</w:t></w:r>"#)
    };
    let body = [
        p(&format!("{}{}", r("Use "), code(r"\foo{x}"))),
        p(&format!("{}{}", r("And "), code(r"\foo{x}"))),
        p(&written("y")),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "Use $\\foo{x}$\n\nAnd `\\foo{x}`\n\n$y$\n"
    );
}

/// A structure Word deletes under track changes is marked in its control properties,
/// and only its runs are wrapped in `w:del`: it is left out whole (WRD-01).
#[test]
fn mth_02_a_structure_deleted_in_word_is_left_out() {
    let body = p(concat!(
        "<m:oMath><m:acc><m:accPr><m:ctrlPr><w:rPr/></m:ctrlPr></m:accPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc>",
        "<w:del w:id=\"1\" w:author=\"A\"><m:r><m:t>+</m:t></m:r></w:del>",
        "<m:acc><m:accPr><m:chr m:val=\"\u{20d7}\"/><m:ctrlPr><w:del w:id=\"2\" w:author=\"A\"><w:rPr/></w:del></m:ctrlPr></m:accPr>",
        "<m:e><m:r><w:del w:id=\"3\" w:author=\"A\"><m:t>v</m:t></w:del></m:r></m:e></m:acc></m:oMath>"
    ));
    assert_eq!(md(&body), "$\\hat{x}$\n");
    assert!(ids(&body).is_empty(), "{:?}", read(&body).warnings);
}

/// Pairing goes by longest common subsequence: an equation edited to equal a later one
/// does not take that one's place, so the equations in between keep their source.
#[test]
fn mth_02_an_edit_matching_a_later_equation_shifts_nothing() {
    let metadata = stored(&[
        ("y = 1", false),
        (r"\frac12", false),
        (r"\alpha_1", false),
        ("E = mc^2", false),
    ]);
    // The first equation edited in Word into a copy of the last.
    let body = [
        p(&written("E = mc^2")),
        p(&written(r"\frac12")),
        p(&written(r"\alpha_1")),
        p(&written("E = mc^2")),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "$E=mc^{2}$\n\n$\\frac12$\n\n$\\alpha_1$\n\n$E = mc^2$\n"
    );
}

/// Files written before code marks: a refused formula's code is found again by its
/// text, in document order, and each stored formula once.
#[test]
fn mth_02_refused_formulas_without_marks_are_found_in_order() {
    let metadata = stored(&[("a", false), (r"\foo{x}", true)]);
    let code = |text: &str| {
        format!(r#"<w:r><w:rPr><w:rStyle w:val="CodeChar"/></w:rPr><w:t>{text}</w:t></w:r>"#)
    };
    let body = [p(&written("a")), p(&code(r"\foo{x}")), p(&code(r"\foo{x}"))].concat();
    assert_eq!(
        md_with(&body, &metadata),
        "$a$\n\n$\\foo{x}$\n\n`\\foo{x}`\n"
    );
}

/// A refused formula marked at MD → DOCX reads back from its own mark only: genuine
/// code with the same text stays code, and so does marked code changed in Word.
#[test]
fn mth_02_marked_refused_formulas_read_back_from_their_mark_only() {
    let metadata = stored_marked(&[(r"\foo{x}", true, Some("_FormworkMath0"))]);
    let code = |text: &str| {
        format!(r#"<w:r><w:rPr><w:rStyle w:val="CodeChar"/></w:rPr><w:t>{text}</w:t></w:r>"#)
    };
    let marked = |text: &str| {
        format!(
            r#"<w:bookmarkStart w:id="7" w:name="_FormworkMath0"/>{}<w:bookmarkEnd w:id="7"/>"#,
            code(text)
        )
    };
    let body = [
        p(&format!("{}{}", r("Code "), code(r"\foo{x}"))),
        p(&format!("{}{}", r("Math "), marked(r"\foo{x}"))),
    ]
    .concat();
    assert_eq!(
        md_with(&body, &metadata),
        "Code `\\foo{x}`\n\nMath $\\foo{x}$\n"
    );
    let changed = p(&format!("{}{}", r("Math "), marked(r"\foo{y}")));
    assert_eq!(md_with(&changed, &metadata), "Math `\\foo{y}`\n");
}

/// Content Word does not write in equations, but which a file may hold, is never lost:
/// a wrapper's text unpairs the equation and keeps it as text (MTH-03), and a `w:sym`
/// is its character.
#[test]
fn mth_02_wrappers_and_symbols_are_not_lost() {
    let metadata = stored(&[("x+1", false)]);
    let wrapped = p(
        "<m:oMath><m:r><m:t>x+1</m:t></m:r><w:customXml><m:r><m:t>Z</m:t></m:r></w:customXml></m:oMath>",
    );
    assert_eq!(md_with(&wrapped, &metadata), "`x+1Z`\n");
    let symbol =
        p("<m:oMath><m:r><m:t>x+1</m:t><w:sym w:font=\"Symbol\" w:char=\"03A9\"/></m:r></m:oMath>");
    assert_eq!(md_with(&symbol, &metadata), "$x+1\\Omega$\n");
}

/// An equation in a table with merged cells, which reads as an HTML table: its cells
/// are written once the equations are settled, so it holds the LaTeX, with or without
/// a stored formula, and never a placeholder (MTH-02, TBL-09).
#[test]
fn mth_02_equations_in_a_merged_table_are_settled() {
    let merged = |inner: &str| {
        format!(
            r#"<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>{}</w:tc></w:tr><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>"#,
            p(&r("Head")),
            p(&format!("{}{inner}", r("cell "))),
            p(&r("other"))
        )
    };
    let body = merged(&written("a + b"));
    for metadata in [EmbeddedMetadata::default(), stored(&[("a + b", false)])] {
        let (mut out, _) = read_with(&body, Some(&metadata));
        assert!(!super::super::math::holds_placeholder(&mut out.value));
        let Block::Html(html) = &out.value[0] else {
            panic!("{:?}", out.value);
        };
        let latex = if metadata.equations.is_empty() {
            "a+b"
        } else {
            "a + b"
        };
        assert!(html.contains(&format!("cell ${latex}$")), "{html}");
    }
}

/// A code line holds text only: an equation in it, inline or display, keeps its Word
/// text, with MTH-03, and no stored formula is used (MTH-03).
#[test]
fn mth_03_equations_in_code_lines_keep_their_text() {
    let body = [
        ps("CodeBlock", &format!("{}{}", r("let y = "), math("a+b"))),
        ps(
            "CodeBlock",
            &format!("{}{}", r("code line"), display(&["c=d"])),
        ),
        p(&written("x")),
    ]
    .concat();
    let metadata = stored(&[("a+b", false), ("x", false)]);
    assert_eq!(
        md_with(&body, &metadata),
        "```\nlet y = a+b\ncode linec=d\n```\n\n$x$\n"
    );
    assert_eq!(
        messages(&body, Some(&metadata), "MTH-03"),
        ["Word equations that cannot be read as LaTeX are kept as text: 2, the first one `a+b`"]
    );
}

/// When two equations differ only in bold, a swap in Word does not give each the
/// other's LaTeX: a pair with the right styles beats two crossed ones.
#[test]
fn mth_02_a_bold_swap_keeps_each_equation_s_bold() {
    let metadata = stored(&[(r"\mathbf{F} = m a", false), ("F = m a", false)]);
    let body = [p(&written("F = m a")), p(&written(r"\mathbf{F} = m a"))].concat();
    let back = md_with(&body, &metadata);
    let lines: Vec<&str> = back.split("\n\n").collect();
    assert!(!lines[0].contains("mathbf"), "{back}");
    assert!(lines[1].contains("mathbf"), "{back}");
}

/// Among copies of one equation, the one at the stored formula's relative position
/// keeps its stored LaTeX.
#[test]
fn mth_02_the_copy_in_place_keeps_the_stored_latex() {
    let metadata = stored(&[("x", false), ("p + 1", false)]);
    let body = [p(&written("x")), p(&written("p + 1")), p(&written("p + 1"))].concat();
    assert_eq!(md_with(&body, &metadata), "$x$\n\n$p+1$\n\n$p + 1$\n");
}
