//! Formulas and amounts through Word (MTH-01, MTH-02).

use super::*;

/// MTH-02, MTH-05: a document converted by the built-in profile of 3.0 (synthetic
/// content, no stored formulas), whose placeholders were replaced by hand with OMML as
/// Word writes it: brackets, an integral, a square root and an accent with their
/// characters left out (`m:d`, `m:nary`, `m:rad`, `m:acc`), fractions (`m:f`) and a bold
/// heading equation. Equations sit in a heading, a paragraph, a list item, a table cell,
/// a quote, a footnote and a display paragraph of three, and the TOC entry of the
/// heading holds Word's flattened copy. Every equation comes back as LaTeX that gives
/// it again, so with no warning, a sum with its limits beside it included; the heading's
/// bold is the heading's, not the formula's.
#[test]
fn mth_02_word_equations_of_a_3x_file_come_back_as_latex() {
    let package = common::default_package();
    let docx = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/mth-03-word-equations.docx"),
    )
    .expect("test DOCX");
    let back = docx_to_markdown(&docx, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    let markdown = &back.value.markdown;
    let body = &markdown[markdown.find("# Energy").expect("body")..];
    assert_eq!(
        body,
        "# Energy $E=mc^{2}$\n\nThe roots are $x=\\frac{-b\\pm \\sqrt{\\Delta }}{2a}$ here.\n\n\
         - First item $f\\left(x\\right)+1$\n- Second item\n\n\
         $$\na^{2}+b^{2}=c^{2}\n$$\n\n$$\n\\int_{0}^{1}{f\\left(t\\right)dt}\n$$\n\n\
         $$\n\\sum\\nolimits_{i=1}^{n}i\n$$\n\n\
         | Quantity | Formula |\n| --- | --- |\n| Speed | $v=\\frac{d}{t}$ |\n\n\
         > The area is $\\pi r^{2}$.\n\nA noted line.[^1]\n\n[^1]: Holds when $\\hat{x}\\geq 0$.\n"
    );
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// Formulas in every context, written the way people write them (spaces, `\,`, `$$` on
/// lines of their own), for the MTH-02 round trips below.
const FORMULAS: &str = "# Energy $E = mc^2$\n\n\
    Mass $m_0$ and speed $v = d/t$, force $\\mathbf{F}$ then $F$.\n\n\
    - Item $\\sqrt{x}$\n  1. Nested $\\frac{a}{b}$\n\n\
    | Name | Value |\n| --- | --- |\n| Area | $\\pi r^2$ |\n\n\
    > Quoted $\\hat{x}$.\n>\n> $$a^2 + b^2 = c^2$$\n\n\
    $$\n\\int_0^1 x^2 \\, dx = \\frac{1}{3}\n$$\n\n\
    Refused $\\foo{x}$ stays.\n\nA note[^1].\n\n[^1]: Holds for $\\binom{n}{k}$.\n";

/// MTH-01: amounts such as `12 217 M$` stay text in Word, next to real formulas, and the
/// corpus comes back as written, also from a plain Word file (no metadata).
#[test]
fn mth_01_amounts_stay_text_in_word_and_come_back_as_written() {
    let package = profile_package();
    let source = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/mth/MTH-01-currencies/input.md"),
    )
    .expect("corpus");
    let docx = markdown_to_docx(&source, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let math = |warnings: &[formwork_core::Warning]| {
        warnings
            .iter()
            .any(|w| w.id.starts_with("MTH") || w.id == "INL-04")
    };
    assert!(!math(&docx.warnings), "{:?}", docx.warnings);
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(docx.value.clone()))
        .expect("zip")
        .by_name("word/document.xml")
        .expect("document")
        .read_to_string(&mut xml)
        .expect("UTF-8 part");
    let first = paragraph(&xml, "Montants en M$. Le mat");
    assert!(
        !xml[first].contains("<m:oMath"),
        "the sentence became a formula"
    );
    assert!(xml.contains("12 217 M$ sur 5 ans."));
    // C = n·p, m, x, y, x, r, ]0,1[, ]a,b] and a + b; g is in a footnote.
    assert_eq!(equations_in(&xml).len(), 9);
    for docx in [docx.value.clone(), plain(&docx.value)] {
        let back =
            docx_to_markdown(&docx, &package.profile, Path::new("back.md")).expect("DOCX → MD");
        assert_eq!(back.value.markdown, source);
        assert!(!math(&back.warnings), "{:?}", back.warnings);
    }
}

/// MTH-01: a French open interval is a formula, also after a plain Word round trip,
/// where `` $`]0,1[`$ `` comes back as `$]0,1[$`.
#[test]
fn mth_01_an_open_interval_stays_a_formula_after_a_plain_round_trip() {
    let package = profile_package();
    let equations = |markdown: &str| {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        assert!(docx.warnings.is_empty(), "{:?}", docx.warnings);
        let mut xml = String::new();
        zip::ZipArchive::new(Cursor::new(docx.value.clone()))
            .expect("zip")
            .by_name("word/document.xml")
            .expect("document")
            .read_to_string(&mut xml)
            .expect("UTF-8 part");
        (equations_in(&xml).len(), docx.value)
    };
    let (count, docx) = equations("Pour $`]0,1[`$ et $]a,b]$, soit 5 M$.\n");
    assert_eq!(count, 2);
    let back =
        docx_to_markdown(&plain(&docx), &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    assert_eq!(back.value.markdown, "Pour $]0,1[$ et $]a,b]$, soit 5 M$.\n");
    assert_eq!(equations(&back.value.markdown).0, 2);
}

/// MTH-02: an unchanged document comes back byte for byte, its formulas as written. A
/// plain Word file of it (no metadata) reads every equation as LaTeX that gives it
/// again: converted once more, it reads the same, with no warning.
#[test]
fn mth_02_unchanged_formulas_round_trip_with_and_without_metadata() {
    let package = profile_package();
    let docx = markdown_to_docx(FORMULAS, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, FORMULAS);
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);

    let read_plain = |markdown: &str| {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
            .expect("DOCX → MD")
    };
    let first = read_plain(FORMULAS);
    let ids: Vec<_> = first.warnings.iter().map(|w| w.id).collect();
    assert!(
        !ids.contains(&"MTH-05") && !ids.contains(&"MTH-03"),
        "{ids:?}"
    );
    assert_eq!(
        first.value.markdown,
        "# Energy $E=mc^{2}$\n\n\
         Mass $m_{0}$ and speed $v=d/t$, force $\\mathbf{F}$ then $F$.\n\n\
         - Item $\\sqrt{x}$\n  1. Nested $\\frac{a}{b}$\n\n\
         | Name | Value |\n| --- | --- |\n| Area | $\\pi r^{2}$ |\n\n\
         > Quoted $\\hat{x}$.\n>\n> $$\n> a^{2}+b^{2}=c^{2}\n> $$\n\n\
         $$\n\\int_{0}^{1}x^{2}\u{2009}dx=\\frac{1}{3}\n$$\n\n\
         Refused `\\foo{x}` stays.\n\nA note[^1].\n\n[^1]: Holds for $\\binom{n}{k}$.\n"
    );
    let second = read_plain(&first.value.markdown);
    assert_eq!(second.value.markdown, first.value.markdown);
}

/// MTH-02: equations edited in Word, as the XML of a Word save. The unchanged ones come
/// back byte for byte; an edited one as its LaTeX; a deleted `\mathbf{F}` does not give
/// its LaTeX to the plain `F` after it; a new one reads as LaTeX.
#[test]
fn mth_02_equations_edited_in_word_read_back() {
    let markdown = "Mass $m_0$ and speed $v = d/t$.\n\n\
                    Force $\\mathbf{F}$ then $F$.\n\nEnergy $E = mc^2$.\n";
    // One character changed.
    let changed = edited(markdown, |xml| {
        xml.replace("<m:t>v=d/t</m:t>", "<m:t>v=d/s</m:t>")
    });
    assert_eq!(
        changed.value.markdown,
        "Mass $m_0$ and speed $v=d/s$.\n\nForce $\\mathbf{F}$ then $F$.\n\nEnergy $E = mc^2$.\n"
    );
    assert!(changed.warnings.is_empty(), "{:?}", changed.warnings);
    // An equation deleted before others.
    let deleted = edited(markdown, |xml| {
        let start = xml.find("<m:oMath><m:r><m:rPr><m:sty").expect("bold F");
        let end = start + xml[start..].find("</m:oMath>").expect("end") + "</m:oMath>".len();
        format!("{}{}", &xml[..start], &xml[end..])
    });
    assert_eq!(
        deleted.value.markdown,
        "Mass $m_0$ and speed $v = d/t$.\n\nForce  then $F$.\n\nEnergy $E = mc^2$.\n"
    );
    // A new equation.
    let inserted = edited(markdown, |xml| {
        xml.replace(
            ">Energy </w:t></w:r>",
            ">Energy </w:t></w:r><m:oMath><m:r><m:t>W=</m:t></m:r></m:oMath>",
        )
    });
    assert_eq!(
        inserted.value.markdown,
        "Mass $m_0$ and speed $v = d/t$.\n\nForce $\\mathbf{F}$ then $F$.\n\n\
         Energy $W=$ $E = mc^2$.\n"
    );
}

/// MTH-02: an equation with tracked changes counts as edited and reads as accepted; the
/// others keep their source.
#[test]
fn mth_02_tracked_changes_in_an_equation_read_as_accepted() {
    let markdown = "Speed $v = d/t$.\n\nEnergy $E = mc^2$.\n";
    let back = edited(markdown, |xml| {
        xml.replace(
            "<m:t>v=d/t</m:t></m:r>",
            "<m:t>v=d/</m:t></m:r><m:r><w:del w:id=\"91\" w:author=\"A\"><m:t>t</m:t></w:del></m:r>\
             <m:r><w:ins w:id=\"92\" w:author=\"A\"><m:t>s</m:t></w:ins></m:r>",
        )
    });
    assert_eq!(
        back.value.markdown,
        "Speed $v=d/s$.\n\nEnergy $E = mc^2$.\n"
    );
}

/// MTH-02: refused formulas, kept as code, come back as math when the code is unchanged,
/// inline and as a block.
#[test]
fn mth_02_refused_formulas_come_back_as_formulas() {
    let markdown = "Unknown $\\foo{x}$ and known $x$.\n\n$$\n\\bar{x} \\tag{1}\n$$\n";
    let package = profile_package();
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let refused = docx.warnings.iter().filter(|w| w.id == "MTH-02").count();
    assert_eq!(refused, 2);
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
    // Edited in Word, the paragraph comes back canonical, the formula still as math.
    let edited = edited(markdown, |xml| xml.replace(">Unknown <", ">Unknowns <"));
    assert_eq!(
        edited.value.markdown,
        "Unknowns $\\foo{x}$ and known $x$.\n\n$$\n\\bar{x} \\tag{1}\n$$\n"
    );
}

/// MTH-02: the code of a refused formula is marked when it is written, so that genuine
/// code with the same text stays code, and each refused formula finds its own code.
#[test]
fn mth_02_refused_formulas_keep_their_own_code() {
    let markdown = "Use `\\foo{x}` in code, and math $\\foo{x}$ here.\n\n\
                    ```latex\n\\foo{x}\n```\n\n$$\n\\foo{x}\n$$\n";
    let package = profile_package();
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
    // Rebuilt from the model, the genuine code stays code.
    let edited = edited(markdown, |xml| xml.replace(">Use <", ">Using <"));
    assert_eq!(
        edited.value.markdown,
        "Using `\\foo{x}` in code, and math $\\foo{x}$ here.\n\n\
         ```latex\n\\foo{x}\n```\n\n$$\n\\foo{x}\n$$\n"
    );
}

/// The `<m:oMath>` elements of the main document XML, in order.
fn equations_in(xml: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(start) = xml[from..].find("<m:oMath>").map(|at| from + at) {
        let end = start + xml[start..].find("</m:oMath>").expect("closed") + "</m:oMath>".len();
        out.push(start..end);
        from = end;
    }
    out
}

/// MTH-02: equations are paired with the stored formulas by longest common
/// subsequence, so that a copy and paste or a swap in Word leaves the unchanged
/// equations as written.
#[test]
fn mth_02_unchanged_equations_survive_a_paste_and_a_swap() {
    let markdown = "Intro $y = \\sqrt[3]{x}$.\n\nP1 $\\frac12 + x^2$.\n\n\
                    P2 $\\alpha_1 + \\beta^2$.\n\nP3 $E = mc^2$.\n\nP4 $y = \\sqrt[3]{x}$.\n";
    // P3's equation pasted over the intro's.
    let pasted = edited(markdown, |xml| {
        let equations = equations_in(&xml);
        let copy = &xml[equations[3].clone()];
        format!(
            "{}{copy}{}",
            &xml[..equations[0].start],
            &xml[equations[0].end..]
        )
    });
    assert_eq!(
        pasted.value.markdown,
        "Intro $E=mc^{2}$.\n\nP1 $\\frac12 + x^2$.\n\nP2 $\\alpha_1 + \\beta^2$.\n\n\
         P3 $E = mc^2$.\n\nP4 $y = \\sqrt[3]{x}$.\n"
    );
    assert!(pasted.warnings.is_empty(), "{:?}", pasted.warnings);
    // P1 and P2 swapped: one of them pairs, the other reads as converted.
    let swapped = edited(markdown, |xml| {
        let equations = equations_in(&xml);
        let (one, two) = (equations[1].clone(), equations[2].clone());
        format!(
            "{}{}{}{}{}",
            &xml[..one.start],
            &xml[two.clone()],
            &xml[one.end..two.start],
            &xml[one],
            &xml[two.end..]
        )
    });
    let back = swapped.value.markdown;
    assert!(back.starts_with("Intro $y = \\sqrt[3]{x}$.\n\n"), "{back}");
    assert!(
        back.ends_with("P3 $E = mc^2$.\n\nP4 $y = \\sqrt[3]{x}$.\n"),
        "{back}"
    );
    assert!(
        back.contains("P1 $\\alpha_1 + \\beta^2$.") || back.contains("P2 $\\frac12 + x^2$."),
        "{back}"
    );
}
