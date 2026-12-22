# Changes from easydoc-math 0.1.2

This crate is easydoc-math 0.1.2 as published on crates.io (SHA-256
`353927c048f29119d122b9e87e787f2971e53aa61808ee7f5981ff6be6086f5d`, the same as the
index), from upstream commit `9d09c8f14f2dbeb5b00599faeba674efbc48cd66`. The first
commit of `crates/math` in Formwork's history holds it unmodified, with the upstream
`LICENSE`; every change below is a later commit. Each modified file says so at its top.
The findings (F1–F12) are those of Formwork's review of the crate (WP-49r).

## Packaging

- The crate is `formwork-math`, a member of the Formwork workspace, not published. Its
  licence stays Apache-2.0.
- `easydoc-core` is gone: its `DocError` gives way to `Refused`, a short English reason.
- quick-xml is the workspace's, 0.42 as upstream.
- The public modules give way to two functions, `latex_to_omml` (with a `Display`
  choice: `m:oMath` or `m:oMathPara`) and `omml_to_latex`, and two size limits.
- The proptest suite and the proptest and tempfile dependencies are gone; a property
  test without dependencies replaces it (`tests/property.rs`).
- The upstream unit tests moved to `src/*/tests.rs`. Comments, error texts, tests and
  the README are in English. `Cargo.lock`, `.cargo_vcs_info.json` and the normalized
  `Cargo.toml` of the published package are not kept.
- Formwork's lints apply instead of upstream's pedantic set.

## LaTeX → OMML (`src/latex_to_omml.rs`, `src/latex_to_omml/`)

- F3: a character XML forbids (C0 controls, U+FFFE, U+FFFF) is refused, not dropped or
  written.
- F4: `\text{…}` is read as text and keeps its spaces; a second superscript or
  subscript, a stray `}` inside `\left…\right` or `\sqrt[…]`, and an unknown delimiter
  after `\left` or `\right` are refused instead of dropping content. A missing argument
  (`\frac{a}`, `x^`) is refused too, and a script with nothing before it (`^{14}`) has
  an empty base instead of a literal `^`.
- F5: an empty matrix or equation array is refused; it would be schema-invalid OMML.
- F6: sub-parses read ranges of one buffer instead of copying each body into a new
  parser; `latex_to_omml` refuses input over `MAX_LATEX_BYTES` (16 KiB).
- F10: an unknown environment is refused instead of becoming a matrix, and so is a
  missing `\end`; `&` and `\\` inside a nested environment no longer split the outer
  cell; `\operatorname*` drops its star; a run with a leading or trailing space gets
  `xml:space="preserve"` (`\pmod`).
- F11: the depth limit (64 nested atoms) is the one the error states.
- More refusals rather than added or lost text: a bare `%`, `#` or `&` outside an
  environment cell; an option after `\begin{…*}`, `array`, `aligned` or `gathered`
  (`[r]`, `[t]`); a `[` right after `\\` that holds no length, or has no `]` (a `[` after
  a blank is content, as amsmath reads it). A `~` is a no-break space, and the star of
  `\\*` is skipped (it only forbids a page break).
- Layout: scripts on an empty base before an atom are prescripts (`m:sPre`), one script
  (`{}^{14}C`, the other one empty) or two; the label
  of `\overbrace` or `\underbrace` is a limit above or below (`m:limUpp`, `m:limLow`); a
  brace above has `m:vertJc bot`, without which Word lowers its base.
- WP-49c round 2, for the forms the reader gives back:
  - `\genfrac{left}{right}{thickness}{style}{num}{den}` is read: a zero thickness gives
    `m:type noBar`, and the delimiters an `m:d` around it; another thickness or an
    unknown style is refused;
  - `\binom` is that fraction in parentheses;
  - `\limits` or `\nolimits` right after an n-ary operator sets its `m:limLoc`
    (`undOvr`, `subSup`) instead of being skipped.

- WP-61: the parser is `parse`, which every LaTeX writer reads, so all of them accept
  and refuse the same formulas; its tree tells operator names (`\sin`,
  `\operatorname`) and `\text` from other upright text, and keeps the `&` cells of an
  equation array, which the OMML writer still leaves out. A space before an argument is
  skipped, as LaTeX does (`\hat x`, `\frac{a} {b}`), where it was taken as the
  argument. The OMML of the corpus is unchanged.
- WP-61 round 2: the preparation that Formwork's DOCX writer applied before
  `latex_to_omml` moved here (`src/prepare.rs`, Formwork's own code): `parse` drops
  `\displaystyle` and `\textstyle` and wraps a display block with a top-level `\\` in
  `gathered`, so every output does it; `MAX_LATEX_BYTES` applies to the prepared
  formula, as before. `\operatorname *{…}` is starred, and a line separator (U+0085,
  U+2028, U+2029) in an operator name is a space, as in `\text`. The corpus line that showed a
  style command refused is now `\scriptstyle \frac{a}{b}`, still refused, so that every
  golden output stays the same.

## LaTeX → Typst and MathML (`src/latex_to_typst.rs`, `src/latex_to_mathml.rs`, `src/notation.rs`, added)

Formwork's own code (WP-61), not derived from easydoc-math, under the crate's
Apache-2.0 licence.

- `latex_to_typst` writes Typst math, `$x$` inline and `$ x $` as a display block, for
  the theme PDF. Each character of the formula becomes a letter or digit, a digit group,
  an escaped symbol or a string literal, so none can become Typst code, end the equation
  or name a variable; the only calls are the writer's own. Operator names are `op`,
  limits `limits` and `scripts`, an equation array a matrix of display-style rows with
  its `&` marks as alignment points, `\boxed` a `box`.
- `latex_to_mathml` writes a MathML Core `<math>` element, `display="block"` for a
  display block, with all text escaped. Besides MathML Core attributes, it writes
  `style` (a Core global attribute) for the box of `\boxed` and the column alignment of
  `aligned` and `cases`. Accents are their spacing forms (`ˆ`), braces are stretchy,
  ordinary symbols (`\infty`, `\%`, `\cdots`) are `mi`, and a thin space follows an
  operator name.
- Both show `-` as a minus, `*` as an asterisk operator and `'` as a prime, and `\not`
  on a relation as its negated symbol (`≠`).

## OMML → LaTeX (`src/omml_to_latex.rs`, `src/omml_to_latex/`, `src/latex_dict.rs`)

- F1: a first pass without recursion refuses elements nested deeper than 256, an
  element left open, more than one `m:oMath` and an attribute named twice; the
  recursive descent never overflows the stack. `omml_to_latex` refuses input over
  `MAX_OMML_BYTES` (1 MiB). quick-xml's own duplicate-attribute check was quadratic
  before 0.41 (RUSTSEC-2026-0194: a tag with 60,000 attributes took 23 s), so it is off
  and the first pass checks duplicates in linear time.
- F2: entity and character references and CDATA sections are read, in text and in
  attributes; an unknown entity is refused.
- F7: the LaTeX is safe between `$` signs: a text backslash becomes `\backslash`, text
  `$`, `{`, `}` are escaped, attribute values are mapped (delimiters through a table,
  refused when LaTeX has none; operators as text), an empty element no longer prints its
  `m:val`, and line breaks and tabs become spaces.
- F12: the symbol tables are built once (`LazyLock`), not on every call.
- Content no longer lost or added:
  - an element that holds content but is not understood, or that comes where its
    structure does not expect it, is refused, not dropped; so is a repeated child (two
    `m:num`), and text or an element outside the `m:oMath`;
  - an unknown accent or group character is refused instead of becoming `\hat` or
    `\underbrace`; a group character follows its position (`→` above is
    `\overrightarrow`);
  - `m:sPre` is read (upstream matched `spre`);
  - `w:ins` revisions are read, `w:del` ones skipped;
  - an `m:nary` without `m:chr` is an integral and an `m:bar` without `m:pos` is an
    underline, the OMML defaults that Word leaves out;
  - several `m:e` in an `m:d` sit side by side with their separator (`m:sepChr`, `|` by
    default), not stacked in a matrix without it;
  - `\sin` and the other function templates add no parentheses; Word's upright function
    and limit names (`m:sty p`) are read as `\sin`, `\log`, `\lim_{…}`; the function
    placeholder is U+0000, which no output can hold, instead of `{fe}`;
  - a script base that already ends with a script is braced (`{x^{2}}^{3}`), found by
    a scan back over the bytes that copies nothing (a deep nesting of scripts copied
    the whole base at each level);
  - an `m:mcs` that is a child of `m:m` is not read as a row: Word writes it inside
    `m:mPr` only, as column properties, so content there is refused;
  - templates are filled in one pass, so that a value holding `{den}` or `{text}` is not
    filled again;
  - `\genfrac` for a fraction without bar has its arguments right (`{}{0pt}{}`), and an
    n-ary operator leaves out an empty script;
  - `∬`, `∭` and `∮` are big operators.
- Read back in the forms Formwork's writer gives back (WP-49c), so that the LaTeX of an
  equation converts to the same equation again:
  - text between the children of a structure, and text in `m:r` outside `m:t`, is
    refused rather than dropped; a tracked deletion inside a run is left out;
  - a normal-text run (`m:nor`) or an upright one (`m:sty p`) reads as a function
    command (`\sin x`, also as a script base: `\sin^{2}\theta`), `\mathrm{…}` for
    letters and digits, or `\text{…}` for other text of a normal-text run or text with a
    space; a space in a plain run reads as `\text{ }`;
  - an n-ary operator without `m:limLoc` has its limits where Word's document defaults
    put them (beside an integral, above and below any other operator), and a base of
    more than one atom is braced (`latex_to_omml::is_one_operand` tells);
  - an equation array reads as `gathered`, or `aligned` with Word's `&` marks kept; its
    `baseJc` (a vertical alignment) no longer becomes a column format;
  - a fraction without bar is a six-argument `\genfrac`, and alone in parentheses a
    `\binom`; a limit under a base that is no limit function is `\underset`;
  - the Greek variant letters read as the commands that write them (`ε` `\varepsilon`,
    `ϵ` `\epsilon`, `φ` `\varphi`, `ϕ` `\phi`, `ϑ`, `ϖ`, `ϱ`, and the math italic ones);
  - `omml_to_latex` trims the LaTeX: `$x $` would not be math in Markdown;
  - a `w:sym` in a run reads as its character; one of a symbol font's private codes is
    refused (WP-49c round 2).

## Fingerprint (`src/fingerprint.rs`, added)

- `fingerprint` gives the canonical form of a Word equation, which a Word save keeps:
  property containers dropped except the properties that change what is shown, OMML
  defaults filled in, on/off values unified, runs merged, math alphanumeric characters
  and run alphabets (`m:scr`) as letter + alphabet, `m:sty` ignored, `−` as `-`, an
  empty `m:sepChr` as the default. Formwork stores it with each equation it writes, so
  that an equation left unchanged in Word reads back as its LaTeX.
- Forms that show the same give one fingerprint (WP-49c): a function (`m:func`) is its
  name and argument side by side; a delimiter of several parts is one part with their
  separator between them; an n-ary operator without `m:limLoc` has Word's default
  limits; a run in plain style without an alphabet (`m:sty p`) is upright, as `m:nor`
  is; a tracked deletion (`w:del`, `w:moveFrom`) is left out and a tracked insertion
  (`w:ins`, `w:moveTo`) counts as content.
- WP-49c round 2: a structure whose control properties Word marks deleted
  (`m:ctrlPr/w:del`) is left out; the content of any other element outside the `m`
  namespace counts (a wrapper such as `w:customXml` shows its content), and `w:t` and
  `w:sym` are text, so that nothing in an equation goes unseen.

## Tests

- `tests/findings.rs`: tests for F1–F7, F10 and F11; each fails on the original crate
  except the LaTeX depth guard, which upstream already passed. F12 has no test.
- `tests/corpus.rs`: 64 synthetic formulas against golden OMML (`tests/corpus/`),
  well-formed and readable back, and valid against ECMA-376 `wml.xsd` when the schemas
  of `scripts/schema-check.sh` are in `target/ecma-376`.
- `tests/property.rs`: random LaTeX, random OMML and random bytes: no panic, well-formed
  output, bounded time.
- WP-61: `tests/corpus.rs` compares the Typst and MathML of the corpus with
  `golden-typst.txt` and `golden-mathml.txt`, checks that all three outputs refuse the
  same formulas, and, with `FORMWORK_TYPST` or `FORMWORK_RENDER_DIR`, compiles the corpus
  and the injection attempts with the Typst CLI and writes an HTML page of their MathML.
  `tests/theme_outputs.rs` covers the other constructs and the injection attempts;
  `tests/property.rs` checks random LaTeX in all three outputs, with the safety checks
  of `tests/common`.
- WP-49c: `tests/corpus.rs` also checks that the whole corpus, as Word saved it, reads
  back with no stored LaTeX into LaTeX that gives the same equation again, and reports
  how much of it gives the source byte for byte. The expectations of
  `tests/roundtrip_test.rs`, `tests/findings.rs` and
  `tests/omml_to_latex_integration_test.rs` follow the new read-back forms.
