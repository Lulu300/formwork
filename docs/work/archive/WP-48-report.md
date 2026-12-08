# WP-48 — Formulas spike: report

Date: 2026-11-26. Base: `main` at 482b3aa. Nothing merged, nothing pushed.
Word for Mac (via `word-export`, JXA) and LibreOffice 26.8.3 rendered every proof.
Proofs: PNG renders and the test formulas are kept outside the repo (session scratchpad).
Fingerprint prototype: `wp48-fingerprint.py` (Python, evidence only).

## Recommendation in one paragraph

Go, with **`easydoc-math` 0.1.2 (Apache-2.0) for LaTeX → OMML**, pinned and called from one
Formwork module, so it can be swapped for our own writer later. It gave the best Word output of
every candidate (close to pandoc's), the smallest binary cost, and refuses what it cannot convert
instead of dropping it. For the way back, **the stored LaTeX is the truth**: each equation gets a
canonical OMML fingerprint at write time; an equation whose fingerprint still matches reads back
as its stored LaTeX, byte for byte. Only an edited or new equation goes through OMML → LaTeX,
checked by a round trip, with a warning when the check fails. Fix first, whatever else is decided:
**Formwork 3.0.3 drops Word equations silently today** (see Q3).

## Q1. Markdown syntax

comrak 0.59 `extension.math_dollars` parses `$…$` and `$$…$$` with the pandoc rules: no space
after the opening `$`, none before the closing one, no digit after the closing one.
`extension.math_code` adds GitLab's `` $`…`$ ``; a ```` ```math ```` fence stays a code block
with info `math`, so Formwork can map it to `Block::Math` itself.

| Probe | Parsed as |
|---|---|
| `It costs $5 and $10.` · `Pay $5, then $10 more.` · `$10-$20` · `$100/$200` · `US$5 and US$10` · `$5–$10` | text (MTH-01 holds) |
| `cost $5/month or $50/year` · `The $HOME and $PATH variables` · `a $ sign and another $ sign` | text |
| `price $ 5 $ here` · `$x $ y` · `$x$5` · `` `$x$` `` · `\$x\$` | text |
| `$x$ is a variable` · `$a$-$b$` · `Use $\alpha$, $\beta$.` | inline math |
| `$$x$$` inside a paragraph | display math node, inline position |
| `from $10 to 20$ more` | **math** `10 to 20`: the one false positive found |

Effect on existing documents: **0 math nodes in the 100 fixtures** (the brief said 99; there are
100 now), with or without `math_code`, and 0 in the 205 other Markdown files of the repo
(SPEC, PITFALLS, briefs, changelog; `samples/` not read).

Model mapping: a paragraph holding only a display node → `Block::Math`; any other math node →
`Inline::Math`. The prototype did this in 8 lines.

Opt-in: the evidence says the strict rules are safe for prose with prices. I recommend **on by
default, with a profile switch to turn it off** (decision D2), and a `check` hint for the one
risky shape: math whose content starts with a digit and contains a space (`$10 to 20$`).

## Q2. LaTeX → OMML

Candidates (licences read from each crate's `Cargo.toml` and its repository):

| Candidate | Licence | Age, use | Release size¹ | Converted² | Word output |
|---|---|---|---|---|---|
| `easydoc-math` 0.1.2 (+`easydoc-core`) | Apache-2.0; parts derived from MIT code (tex2word, markitdown/dwml), listed in the repo's THIRD_PARTY.md | 4 months, 783 downloads, 0 stars, one org; docs and error messages in Chinese; crate ships no LICENSE file | +165 KB | 30/33 | Best: 2 small defects |
| `tex2word-math` 2.4.0 | MIT | 4 months, 569 downloads; no deps (own XML, regex, zip) | +281 KB | 31/33 | Poor: relations and Greek as normal text (no spacing), `\lim` drawn as "l" |
| `mt-tex` + `mt-omml` 0.3.2 | MIT OR Apache-2.0 | 6 weeks, ~600 downloads, MathType editor project | +182 KB | 30/33 | Poor: accents wrong, `\mathbf`/`\mathbb`/`\mathcal` lost, n-ary gaps |
| `math-core` 0.7 / `pulldown-latex` 0.8 → MathML, then MathML → OMML | MIT | Mature (70k / 118k downloads, active) | +183 / +215 KB, plus the OMML step | 31/33 | MathML only. No Rust MathML → OMML exists; with Word's XSL as a stand-in: function names italic, `\quad` lost, `\overline`/`\underbrace` wrong |
| `MML2OMML.XSL` (in Word.app) | Office EULA, no redistribution grant, no licence header | — | XSLT engine needed (no mature pure-Rust one) | — | **No-go** |
| pandoc / texmath | GPL-2.0, external Haskell binary | — | — | 31/33 | Reference only. **No-go** to ship |
| Our own LaTeX → OMML writer | ours | — | ~+150 KB est. | — | ~1.5k lines + symbol tables (easydoc's is 1.6k + 1.1k). Fallback if D1 says no |

¹ Delta of a stripped LTO release binary over a 296 KB baseline, Formwork's release profile.
`easydoc-math` also pulls `quick-xml` 0.42 next to Formwork's 0.38 (a duplicate unless Formwork
upgrades) and `chrono` + `thiserror` (Formwork already has `chrono`).
² Of 33; formulas 32 (`\frac{a}{`) and 33 (`\foo{x}`) must fail, and all candidates refuse them.
math-core 0.9 needs rustc 1.96; 0.7 was tested (workspace MSRV is 1.92).

Coverage of the realistic subset, Word render (`wp48-shots/candidates-*-word-*.png`):

| Construct | easydoc | tex2word | mt |
|---|---|---|---|
| fractions, nested fractions, roots, n-th roots | ✓ | ✓ | ✓ |
| sub/superscripts, Greek, operators and relations | ✓ (capital Greek italic) | spacing lost around `=`, `≤`…; Greek upright | ✓ |
| sums, products, integrals (single, double, contour) | ✓ | ✓ | ✓ with large gaps |
| `\lim_{x\to0}`, `\sin`, `\log_2`, `\operatorname` | ✓ (names in text font) | `\lim` wrong | ✓ |
| matrices (`pmatrix`, `bmatrix`), `cases`, `\binom` | ✓ | ✓ | ✓ |
| `aligned` | ✓ (eqArr) | ✓ (loose) | ✓ |
| `\left( \right)`, `\{ \}`, `\| \|` | ✓; `\lVert` unsupported → refused | ✓ | ✓; `\lVert` refused |
| `\text{…}` | ✓ but `\text{if }` loses its trailing space ("ifx") | ✓ | ✓ |
| accents `\hat \bar \vec \dot \ddot \tilde`, `\overline`, `\underbrace` | ✓ | ✓ | `\hat`, `\tilde` drawn wrong |
| `\mathbf`, `\mathbb`, `\mathcal`, `\mathrm` | ✓ | ✓ | lost |

Extra probes on easydoc: `<`, `>`, `&` and accented `\text` give valid XML. Refused (so they
fall back to code, never dropped): `\tag`, `\color`, `\newcommand`, `\displaystyle`, and a
top-level `\\` in a display block. The last two are common in agent-written Markdown, so
Formwork should strip `\displaystyle`/`\textstyle` and wrap a display block with a top-level
`\\` in `gathered` before conversion.

Prototype: in a throw-away worktree, the writer called easydoc for `Block::Math`/`Inline::Math`
and the reader called its OMML → LaTeX (~70 changed lines). A synthetic document with math in a
heading, paragraphs, a list, a quote, a table and display blocks converted with the built-in
`default` profile, and opened, updated (fields, TOC) and exported cleanly in Word and LibreOffice
(`wp48-shots/prototype-*.png`). The default template's `w:document` does not declare `xmlns:m`;
a declaration on each `m:oMath` worked in both, but WP-49 should add it to the root, as Word does.

## Q3. The way back, OMML → LaTeX

**Today.** 3.0.3 reads a Word equation as nothing: `read/inline.rs` `walk()` ignores `m:oMath`
and `m:oMathPara`. Checked with `/usr/local/bin/formwork` on a DOCX of 31 equations: every one
vanished (`Inline: the root  of a sentence.`, empty table cells), and no warning came. This breaks
AGENTS principle 8 and is worth a fix before the rest.

**Word rewrites our OMML on every save**: it adds `m:ctrlPr` and Cambria Math `w:rPr`, drops
properties equal to the defaults (`m:type=bar`, `m:chr` of an integral, `m:degHide=0`…), splits
runs, rewrites `ℝ` as `R` + `m:scr`, `−` (U+2212) as `-`, and **adds `m:sty=bi` to equations in
bold paragraphs** (all headings). A byte hash of the OMML is useless.

**Fingerprint.** A canonical form, with property containers dropped, OMML defaults filled in,
on/off values unified, runs merged, math alphanumerics mapped to letter + script, and `m:sty`
ignored: **30/30** easydoc equations and **13/13** in the prototype document (heading, list,
table, quote) keep their fingerprint after a Word save (pandoc's output needs two more rules, `−`
→ `-` and empty `m:sepChr`; they are cheap). Ignoring `m:sty` means a bold/italic-only edit in
Word is not seen: the stored LaTeX wins. Note that Word's TOC update copies each heading equation
into the TOC, flattened (`E=mc2`); the reader already skips the TOC, which must stay so.

**Reverse converters are not good enough alone.** Each crate read OMML back, and the LaTeX it
gave was converted again; the result counts as good when its fingerprint equals the input's:

| Reader | Its own OMML after a Word save | pandoc's OMML after a Word save (stand-in for Word-made equations) |
|---|---|---|
| easydoc | 18/29 | 17/30 |
| tex2word | 24/31 | 19/30 |
| mt | 12/30 | 14/31 |

The failures include content loss: easydoc drops `>` (`x > 0` → `x0`) and drops an integral
whose `m:chr` Word omitted (default ∫); tex2word returns an empty string for `aligned` and drops
`\overline{AB}`. So the reverse path needs the round-trip check as a guard.

**Proposed rule (MTH-02, refined; decision D3):**
1. At MD → DOCX, store for each equation, in document order, its LaTeX and its fingerprint.
2. At DOCX → MD, pair each equation read with the next stored entry of the same fingerprint.
   A match gives the stored LaTeX: the block's model then equals the source model, and source
   reuse (SPEC §8) gives the block back byte for byte, with no new mechanism. Without this,
   the prototype's read-back at write time gave 8 of its 12 source blocks no hash (every block
   with math), so they came back canonical: `a^{2}+b^{2}`, `$$` turned into `$`.
3. No match (edited or new in Word): OMML → LaTeX, then LaTeX → OMML again. Same fingerprint:
   use it, silently, like any edited text. Different: use it anyway and warn (new ID, e.g.
   MTH-03) with the equation's plain Word text in the message, so nothing is lost silently.
4. OMML that the reader cannot convert at all: its plain text as `$…$` + warning.

Storage: `EmbeddedMetadata.equations` exists (`Vec<String>`, unused). It needs a fingerprint
next to each LaTeX: a contract change of WP-00 (decision D4). Computing the fingerprint at read
time from the stored LaTeX would avoid the schema change, but a crate upgrade that changes its
output would then make every equation look edited.

## Q4. Unsupported LaTeX

MTH-02 holds: the converter refuses a whole formula on any unknown command (no partial output), and
the prototype kept it as a `latex` code block or a code span with the MTH-02 warning. Refinements:
- The warning names the formula (first ~40 characters) and its line; today it names neither.
- The round trip breaks today: the code comes back as `` `\foo{x}` `` and ```` ```latex ````,
  not `$\foo{x}$`. Record refused formulas in the metadata too (flagged, fingerprint of the code
  run), so they come back as math.
- Pre-normalize before refusing (`\displaystyle`, top-level `\\`), see Q2.

## Q5. Typography, TOC, numbering, fields

| Pass | Finding | Rule for WP-49 |
|---|---|---|
| Typography (TYP-01) | `typography.rs` already skips `Inline::Math`; the prototype's curly quotes stopped at `$x$`; the OMML is written from LaTeX and never passes the rules | Nothing to add; add a fixture |
| Hyphenation (TYP-05) | Word does not hyphenate math zones | Nothing |
| TOC | Formwork's cached TOC writes the heading's LaTeX as text: `Energy E = mc^2 in a heading` (LibreOffice keeps it). Word's update shows the equation flattened, `E=mc2` | Write the OMML in the cached entry; Word's own flattening is a Word limit, to document |
| Slugs (LNK-01) | `write::plain_text` includes the LaTeX without `$`; anchors stay stable when math is turned on | Keep; fixture |
| Title from `# H1` (HDG-05), field values | `first_h1` takes `plain_text`: a title `Energy E = mc^2` lands as raw LaTeX in a plain-text control; front matter values are never parsed, so `$x$` stays literal | Warn (MTH-04) when math goes into a field; no OMML in fields (decision D5) |
| Numbering | Heading and list numbering are unaffected. Equation numbers (`\tag`, `equation`) are refused | Out of scope for 4.0; refused → code + warning |
| Word bold headings | Word turns heading equations bold-italic (`m:sty=bi`) on save | Fingerprint ignores `m:sty` (Q3) |

## Q6. PDF

- **Word**: faithful; Cambria Math embedded. The PDF text layer of math is garbled (`𝑎! + 𝑏!`
  for `a² + b²`): Word's export, not ours; it hurts search and accessibility only.
- **LibreOffice 26.8**: imports OMML into its own formula objects. Readable, not identical: formula
  font Liberation Serif/OpenSymbol instead of Cambria Math, integral limits above and below,
  `\mid` drawn like a slash, minus shown as a hyphen, looser spacing. With pandoc's OMML it also
  drops `\{ \}` in places, the `cases` brace, bold and `aligned` alignment; easydoc's OMML keeps
  them. This matches SPEC §11's "clean, not identical" for LibreOffice; document it.
- **Typst (phase 17)** will need its own math path from the stored LaTeX (e.g. LaTeX → Typst
  math), not from OMML. Storing the LaTeX keeps that open.

## Q7. Risks

| Risk | Weight | Mitigation |
|---|---|---|
| easydoc is young, one org, no community, Chinese docs | High | Pin `=0.1.2`; one seam (`math.rs`); a corpus test of ~60 formulas rendered and fingerprinted in CI; report bugs upstream; fallback: our own writer behind the same seam |
| Converter output changes on upgrade | Medium | Fingerprint stored at write time; corpus test catches changes |
| Reverse conversion loses content | High | Round-trip guard + warning (Q3); stored LaTeX for unchanged equations |
| Licence notices | Low | Apache-2.0 text and the MIT notices of tex2word/markitdown/dwml in Formwork's third-party notices (the crate ships none) |
| `$10 to 20$` false positive | Low | `check` hint; profile switch |

## Decisions for the user

| # | Decision | Recommended answer |
|---|---|---|
| D1 | Converter: depend on `easydoc-math` (pinned, behind a seam) or write our own LaTeX → OMML for a subset | `easydoc-math` now; own writer only if the corpus shows it cannot be fixed upstream |
| D2 | Math on by default, or opt-in per profile as MTH-01 says | On by default, profile switch `math: false`; MTH-01 updated with the probe evidence |
| D3 | Edited equations: reverse-convert with guard + warning, or always keep the stored LaTeX and warn | Reverse-convert with guard; stored LaTeX only for unchanged equations |
| D4 | Change `EmbeddedMetadata.equations` to `{ latex, fingerprint, refused }` entries (WP-00 contract) | Yes; files from 3.x have none and read as today |
| D5 | Math in a title or field value | Write the LaTeX text and warn (MTH-04); no equation in fields |

## WP-49 split

| WP | Content | Owns (main paths) | Estimate |
|---|---|---|---|
| 49a Read equations | `m:oMath`/`m:oMathPara` → `Inline`/`Block::Math` via the guarded reverse path; MTH-03; skip TOC copies; fixes the silent drop even with math off | `crates/docx/src/read/`, new `crates/docx/src/math.rs`, `core` messages | 1 d |
| 49b Write equations | comrak `math_dollars`, ```` ```math ```` fence, profile switch, `math.rs` seam over easydoc, pre-normalization, `xmlns:m` on the root, MTH-02 message with formula and line, TOC cached entries, MTH-04 | `markdown.rs`, `write.rs`, `template/toc.rs`, `core` profile | 2 d |
| 49c Round trip | fingerprint canonicalizer (Rust port of the prototype), metadata entries (D4), pairing in the reader, refused formulas restored as `$…$`, source-reuse tests | `core/metadata.rs`, `docx/src/reuse.rs`, `math.rs` | 1.5 d |
| 49d Corpus, docs, app | ~60-formula corpus test, Word/LibreOffice render script, PITFALLS (MTH-01…04), SPEC §5/§7/§8, MCP guide "Math" section, `check` hint, app profile switch | `tests/fixtures/mth/`, `docs/`, `crates/ops`, `app/` | 1.5 d |

Total about 6 days. 49a can ship first, in a 3.0.x patch. 49b and 49c depend on D1, D2, D4.

## Cleanup

Removed: the temp folder `formwork-wp48.*` (throw-away worktree with its `target/`, eval crates,
size crates, LibreOffice profile, intermediate DOCX/PDF) and its `git worktree` entry; `word-export`
left empty; Word was already running, so it stayed open, with no document of ours open.
Kept in the scratchpad: this report, `wp48-shots/` (24 PNG, 2.0 MB), `wp48-formulas.txt`,
`wp48-fingerprint.py`. Downloaded crates stay in the shared `~/.cargo` cache.
