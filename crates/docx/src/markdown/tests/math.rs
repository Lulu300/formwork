//! Formulas, and the amounts that are none (MTH-01, MTH-02).

use super::*;

#[test]
fn mth_01_prices_and_variables_are_not_math() {
    // Prices, shell variables and other `$` that open no formula.
    for src in [
        "It costs $5 and $10.",
        "Pay $5, then $10 more.",
        "$10-$20",
        "$100/$200",
        "US$5 and US$10",
        "$5–$10",
        "cost $5/month or $50/year",
        "The $HOME and $PATH variables",
        "a $ sign and another $ sign",
        "price $ 5 $ here",
        "$x $ y",
        "$x$5",
        "`$x$`",
        r"\$x\$",
    ] {
        let parsed = blocks(src);
        assert!(
            !format!("{parsed:?}").contains("Math("),
            "{src}: {parsed:?}"
        );
    }
}

/// The MTH-01 corpus: business text in French and English, each case with the
/// formulas it holds. `\u{a0}` and `\u{202f}` are French no-break spaces.
const AMOUNTS: &[(&str, &[&str])] = &[
    // Currencies and units: text.
    (
        "Montants en M$. Le matériel d'Acme représente 12 217 M$ sur 5 ans.",
        &[],
    ),
    (
        "Montants en M$.\u{a0}Le matériel représente 12\u{202f}217\u{a0}M$ sur 5\u{a0}ans.",
        &[],
    ),
    ("Budget 2027 : 5 k€, 3 M$, 2 k$ et 4 £ par poste.", &[]),
    ("Orbis paie US$5 et CA$7, puis 10 US$ et 12 CA$.", &[]),
    ("Globex costs $5–$10 a seat, or $50 a year.", &[]),
    ("Le prix (5 $) passe à (7 $) en 2027.", &[]),
    ("Le prix (5\u{a0}$) passe à (7\u{a0}$) en 2027.", &[]),
    ("Le prix est de 7 $, soit 0,5 M$ par an.", &[]),
    ("Le prix (7\u{a0}$), soit 5$/mois.", &[]),
    ("Coût : 7 $; total : 9 M$ ! Puis 3 $: soit 2 k$.", &[]),
    ("Abonnement à 5$/mois ou 50$/an.", &[]),
    ("Le prix est de 5 $/mois, soit 60$/an.", &[]),
    ("Prix 5\u{a0}$/mois et 3$/an.", &[]),
    ("Une hausse de 5 % à 12 M$ et de 3 % à 4 M$.", &[]),
    ("Un débit de 5 Mo/s pour 3 M$, 2 kg pour 4 k$.", &[]),
    ("the $n$th row, then $x$2", &[]),
    // Other inline Markdown around amounts stays.
    ("En **M$**, le *total* est 12 M$.", &[]),
    ("[Tarifs en M$](https://acme.example/tarifs) et 5 M$.", &[]),
    // URLs, code, link titles, tables and footnotes.
    (
        "Voir https://acme.example/prix?a=5M$&b=3M$ pour le détail.",
        &[],
    ),
    ("Voir <https://acme.example/$x$> et 5 M$.", &[]),
    (
        "[Lien](https://acme.example/a$b$c \"5 M$ et $x$\") à 3 M$.",
        &[],
    ),
    ("Code `5 M$ et $x$` et `12 M$`.", &[]),
    ("```\ntotal = 5 M$ + $x$\n```\n", &[]),
    (
        "| Poste | Montant |\n| --- | --- |\n| Matériel | 12 217 M$ ou 3 M$ |\n\
         | Services \\| conseil | 5 k$ et 2 k$ |\n",
        &[],
    ),
    ("Le coût[^1].\n\n[^1]: En M$, soit 12 M$ sur 5 ans.\n", &[]),
    (
        "Le coût[^1].\n\n[^1]: En M$, soit 12 M$.\n\nMontants en M$. Total 3 M$.\n",
        &[],
    ),
    // Formulas next to amounts.
    (r"Le coût $C = n \cdot p$ vaut 5 M$.", &[r"C = n \cdot p"]),
    ("Pour 5 M$, la marge $m$ suffit.", &["m"]),
    ("Avec $x$ et 3 M$ en plus de $y$.", &["x", "y"]),
    ("«\u{a0}$x$\u{a0}» vaut 12\u{a0}M$.", &["x"]),
    (r"Une remise de $r = 5\%$ sur 12 M$.", &[r"r = 5\%"]),
    (
        "| Formule | Montant |\n| --- | --- |\n| $a + b$ | 5 M$ |\n",
        &["a + b"],
    ),
    ("Le gain[^1].\n\n[^1]: Soit $g$ sur 12 M$.\n", &["g"]),
    ("Étape 2 $x$ et P1 $(a+b)$ pour 7 $.", &["x", "(a+b)"]),
    // French open intervals.
    ("Pour $]0,1[$ et $]a,b]$, soit 5 M$.", &["]0,1[", "]a,b]"]),
];

#[test]
fn mth_01_amounts_are_text_next_to_formulas() {
    for (src, expected) in AMOUNTS {
        assert_eq!(formulas(src), *expected, "{src}");
        // Text reads as with math off: nothing else changes.
        if expected.is_empty() {
            assert_eq!(blocks(src), parse_with_math(src, false).value, "{src}");
        }
        let warnings = check(src, &Default::default(), &NoRenderer).unwrap();
        assert!(warnings.is_empty(), "{src}: {warnings:?}");
    }
}

#[test]
fn mth_01_an_amount_lets_a_later_dollar_open_a_formula() {
    assert_eq!(
        blocks("En M$ (**$x$**) et 5 M$."),
        [para(vec![
            text("En M$ ("),
            Inline::Strong(vec![Inline::Math("x".into())]),
            text(") et 5 M$.")
        ])]
    );
}

#[test]
fn mth_01_text_dollars_before_a_formula_leave_it_a_formula() {
    assert_eq!(
        formulas(r#"Next to text: x$^2$ and $2$x and ($x$) and "$y$"."#),
        ["x", "y"]
    );
    assert_eq!(
        formulas("5 M$ et 3 M$, puis $a$ et 2 M$ ($b$)."),
        ["a", "b"]
    );
}

/// [`parse_tree`] as 4.0.4 ran it: one round per text formula of a block.
fn parse_tree_by_rounds<'a>(arena: &'a Arena<'a>, text: &str) -> &'a AstNode<'a> {
    let mut text = text.to_owned();
    loop {
        let root = parse_document(arena, &text, &options(true));
        let mut openers: Vec<usize> = text_formulas(root, &text)
            .into_iter()
            .map(|(open, _)| open)
            .collect();
        openers.sort_unstable();
        if openers.is_empty() {
            return root;
        }
        text = escape_at(&text, &openers);
    }
}

/// The nodes of a tree, in order, with their values.
fn tree_nodes<'a>(root: &'a AstNode<'a>) -> Vec<String> {
    root.descendants()
        .map(|node| format!("{:?}", node.data.borrow().value))
        .collect()
}

/// Asserts that [`parse_tree`] reads as the rounds do `count` texts made of `pieces`,
/// each between one of `before` and one of `after`.
fn assert_one_pass_reads_as_rounds(pieces: &[&str], before: &[&str], after: &[&str], count: usize) {
    let mut seed: u64 = 7;
    let mut next = |below: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    for _ in 0..count {
        let mut text = before[next(before.len())].to_owned();
        for _ in 0..next(16) + 4 {
            text.push_str(pieces[next(pieces.len())]);
        }
        text.push_str(after[next(after.len())]);
        let (fast, rounds) = (Arena::new(), Arena::new());
        assert_eq!(
            tree_nodes(parse_tree(&fast, &text, true)),
            tree_nodes(parse_tree_by_rounds(&rounds, &text)),
            "{text:?}"
        );
    }
}

#[test]
fn mth_01_text_dollars_found_without_rounds_are_those_the_rounds_find() {
    let pieces = [
        "x", "$", "$", "y", " ", ".", "2", "\\$", "*", "\n", "M$", "(", ")", ",", "\u{a0}", "-",
        "`", ">", "\n\n", "- ",
    ];
    assert_one_pass_reads_as_rounds(&pieces, &[""], &[""], 3000);
}

#[test]
fn mth_01_links_colons_and_cells_need_no_rounds_either() {
    let pieces = [
        "x",
        "$",
        "$",
        " ",
        "2",
        "\\$",
        "M$",
        ":",
        "|",
        "\\|",
        "\\\\|",
        "[",
        "]",
        "](",
        "](u$)",
        "![",
        "[a]",
        "](u \"t$\")",
        "(x$)",
        "'",
        ")",
        "\n",
        "\r\n",
        "*",
        "[[",
        "![a](u$ 't$')",
        "\u{b}",
        "\u{c}",
    ];
    let before = ["", "", "| a | b |\n|---|---|\n| ", "- ", "# ", "1. x\n   "];
    let after = ["", "", "\n\n[a]: /u\n"];
    assert_one_pass_reads_as_rounds(&pieces, &before, &after, 3000);
}

#[test]
fn mth_01_code_spans_escapes_and_tags_need_no_rounds_either() {
    let pieces = [
        "x",
        "$",
        "$",
        " ",
        "2",
        "M$",
        "$ ",
        "`",
        "``",
        "`x$`",
        "$`",
        "`$",
        "$`x`$",
        "\\",
        "\\$",
        "\\*",
        "\\`",
        "\\]",
        "\\\n",
        "\\|",
        "\\\\|",
        "<br>",
        "</u>",
        "<",
        "[",
        "](u)",
        "](u \"\\\"$\")",
        "\u{b}",
        "\u{c}",
        "*",
        ".",
        "\n",
    ];
    let before = ["", "", "| a | b |\n|---|---|\n| ", "> ", "- "];
    let after = ["", "`", "\n\n[a]: /u\n"];
    assert_one_pass_reads_as_rounds(&pieces, &before, &after, 3000);
    // comrak takes a vertical tab or a form feed for no space beside a `$`.
    let pieces = ["$", "a", "5", "\u{b}", "\u{c}", " ", "`c` "];
    assert_one_pass_reads_as_rounds(&pieces, &["", "`c` "], &[""], 1000);
    // After `\\`, a `$` opens a formula but closes none.
    assert_one_pass_reads_as_rounds(&["$\\\\$. ", "$.", "$", "a "], &[""], &[""], 1000);
}

#[test]
fn mth_01_amounts_beside_code_escapes_and_tags_take_one_round() {
    for src in [
        "`a$b` 5 M$, 3 M$, 2 M$, $x$",
        r"\* 5 M$, 3 M$, 2 M$ \_ $x$",
        r"5 M$, 3 M$, 2 M$, [\]a$](u) `c` 3 M$, $x$",
        "5 M$<br>3 M$<br/>2 M$</u> 4 M$",
        "| a |\n|---|\n| 5 M$, 3 M$<br>4 M$, `a\\|b$` 2 M$ |\n",
        "| a |\n|---|\n| 5 M$ \\\\| 3 M$ \\| 4 M$, 2 M$ |\n",
    ] {
        let text_dollars = |text: &str| {
            let arena = Arena::new();
            let root = parse_document(&arena, text, &options(true));
            let blocks = text_formulas(root, text).into_iter();
            blocks
                .flat_map(|(_, block)| block_text_openers(text, block).expect(src))
                .collect::<Vec<usize>>()
        };
        let openers = text_dollars(src);
        assert!(!openers.is_empty(), "{src}");
        let escaped = escape_at(src, &openers);
        assert_eq!(text_dollars(&escaped), [0; 0], "{src}");
    }
}

#[test]
fn mth_01_escaped_pipes_before_a_dollar_leave_it_in_its_place() {
    // Each cell with its formulas and its text.
    let cases: &[(&str, &[&str], &str)] = &[
        (
            r"\| 5 M$, $x$ \| 3 M$, $y$",
            &["x", "y"],
            "| 5 M$, $x$ | 3 M$, $y$",
        ),
        (r"\|\|$x$\|\|a$b$ \| $z$", &["x", "z"], "||$x$||a$b$ | $z$"),
        (
            r"$a\|b$ \| 5$ \| $c\|d$",
            &["a|b", "c|d"],
            "$a|b$ | 5$ | $c|d$",
        ),
        (
            "é\\|€ 5\u{a0}M$ \\| 漢$x$ \\| $y$",
            &["y"],
            "é|€ 5\u{a0}M$ | 漢$x$ | $y$",
        ),
        (
            r"`a\|$b$` 5 M$ \| 3 M$ $x$",
            &["x"],
            "a|$b$ 5 M$ | 3 M$ $x$",
        ),
        (r"\$5 \| 5 M$ \| \$ $x$", &["x"], "$5 | 5 M$ | $ $x$"),
        (
            r"&amp;\|5 M$ &#36; \| 3 M$, $x$",
            &["x"],
            "&|5 M$ $ | 3 M$, $x$",
        ),
        (r"$$x$$ \| 5 M$ \| 3 M$", &["x"], "$$x$$ | 5 M$ | 3 M$"),
        (r"$x \| 5 $ \| 3 M$, $", &[], "$x | 5 $ | 3 M$, $"),
        // Backslashes pair from the left: `\\|` is a backslash, then a pipe.
        (r"q \\| 5 M$, 3 M$", &[], r"q \| 5 M$, 3 M$"),
        (
            r"\\| 5 M$, 3 M$, $x$ \\\| 2 M$, 1 M$",
            &["x"],
            r"\| 5 M$, 3 M$, $x$ \| 2 M$, 1 M$",
        ),
        (
            r"\\\\| 5 M$, 3 M$ \| 2 M$, $y$",
            &["y"],
            r"\\| 5 M$, 3 M$ | 2 M$, $y$",
        ),
        (
            r"`a\\|$b$` 5 M$, 3 M$ \\| $x$",
            &["x"],
            r"a\\|$b$ 5 M$, 3 M$ \| $x$",
        ),
    ];
    for (cell, math, plain) in cases {
        // Twice in the row: the second cell is read from its own start.
        let table = format!("| a | b |\n|---|---|\n| {cell} | {cell} |\n");
        assert_eq!(formulas(&table), [*math, *math].concat(), "{cell}");
        let arena = Arena::new();
        let cells: Vec<String> = parse_tree(&arena, &table, true)
            .descendants()
            .filter(|node| matches!(node.data.borrow().value, NodeValue::TableCell))
            .skip(2)
            .map(plain_text)
            .collect();
        assert_eq!(cells, [*plain, *plain], "{cell}");
    }
}

#[test]
fn mth_01_many_amounts_in_one_block_parse_in_linear_time() {
    // One round per amount took 15 s in a release build for the first one.
    for (amounts, last, count) in [
        ("x$y$", "", 3000),
        ("a$b", "", 2000),
        (r"5 M$, 3 M$, `a` \* <br>", "", 300),
        // Each `$5` waits for the last amount to know what it opens.
        ("US$5, ", "a$b", 8000),
    ] {
        crate::linear_time::assert_linear(count, |n| {
            let blocks = parse(&(amounts.repeat(n) + last)).value;
            assert!(!format!("{blocks:?}").contains("Math("));
        });
    }
}

#[test]
fn mth_01_math_follows_the_pandoc_rules() {
    let math = |latex: &str| Inline::Math(latex.into());
    assert_eq!(
        blocks("$x$ is a variable"),
        [para(vec![math("x"), text(" is a variable")])]
    );
    assert_eq!(
        blocks("$a$-$b$"),
        [para(vec![math("a"), text("-"), math("b")])]
    );
    assert_eq!(
        blocks(r"Use $\alpha$, $\beta$."),
        [para(vec![
            text("Use "),
            math(r"\alpha"),
            text(", "),
            math(r"\beta"),
            text(".")
        ])]
    );
    assert_eq!(blocks("$`a+b`$"), [para(vec![math("a+b")])]);
    // The false positives: a `$` before one amount and after the next, and a spaced `$`
    // before a suffix amount. `\$` forces text.
    assert_eq!(
        blocks("from $10 to 20$ more"),
        [para(vec![text("from "), math("10 to 20"), text(" more")])]
    );
    assert_eq!(formulas("$5, or 3 M$ a seat"), ["5, or 3 M"]);
    assert_eq!(formulas("5 $US, soit 12 M$."), ["US, soit 12 M"]);
    assert_eq!(formulas("$5–$10 et 10 k$."), ["10 et 10 k"]);
    assert!(formulas(r"from \$10 to 20$, \$5, or 3 M$, 5 \$US, \$5–\$10").is_empty());
}

#[test]
fn mth_02_display_math_alone_in_its_paragraph_is_a_block() {
    let display = |latex: &str| vec![Block::Math(latex.into())];
    assert_eq!(blocks("$$x^2$$"), display("x^2"));
    assert_eq!(blocks("$$\nx^2\n$$\n"), display("x^2"));
    assert_eq!(blocks("```math\na \\\\ b\n```\n"), display(r"a \\ b"));
    // Display math among other content is inline.
    assert_eq!(
        blocks("a $$x$$ b"),
        [para(vec![text("a "), Inline::Math("x".into()), text(" b")])]
    );
    assert_eq!(
        blocks("$$a$$ $$b$$"),
        [para(vec![
            Inline::Math("a".into()),
            text(" "),
            Inline::Math("b".into())
        ])]
    );
}

#[test]
fn enc_02_crlf_math_reads_as_lf() {
    // A multi-line display block: its LaTeX keeps no `\r`.
    let crlf = "$$\r\na \\\\\r\nb\r\n$$\r\n";
    assert_eq!(blocks(crlf), blocks("$$\na \\\\\nb\n$$\n"));
    assert_eq!(blocks(crlf), [Block::Math("a \\\\\nb".into())]);
    assert_eq!(blocks("x $a\r\nb$"), blocks("x $a\nb$"));
}

#[test]
fn mth_01_math_off_keeps_dollars_as_text() {
    let src = "$x$ and $$y$$\n\n```math\nz\n```\n";
    assert_eq!(
        parse_with_math(src, false).value,
        [
            para(vec![text("$x$ and $$y$$")]),
            Block::CodeBlock {
                language: Some("math".into()),
                code: "z".into()
            }
        ]
    );
}

#[test]
fn mth_02_a_refused_formula_warns_with_its_line() {
    let out = parse("a\n\nb $\\foo{x}$\n\n$$\n\\bar\n$$\n\n$x$\n");
    let refused: Vec<_> = out
        .warnings
        .iter()
        .map(|w| (w.id, w.location.clone(), w.message.clone()))
        .collect();
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert_eq!(refused[0].0, "MTH-02");
    assert_eq!(refused[0].1, Some(Location::Line(3)));
    assert!(refused[0].2.contains(r"`\foo{x}`"), "{}", refused[0].2);
    assert_eq!(refused[1].1, Some(Location::Line(5)));
    // `formwork check` reports them too, unless math is off.
    assert_eq!(
        check("$\\foo$\n", &Default::default(), &NoRenderer).unwrap()[0].id,
        "MTH-02"
    );
    assert!(
        check(
            "---\nformwork:\n  math: false\n---\n$\\foo$\n",
            &Default::default(),
            &NoRenderer
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn mth_04_formulas_of_a_value() {
    assert_eq!(formulas("Energy $E=mc^2$ and $x$"), ["E=mc^2", "x"]);
    assert!(formulas("It costs $5 and $10").is_empty());
}
