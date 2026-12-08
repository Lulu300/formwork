# WP-49r — Source review of easydoc-math 0.1.2: report

Date: 2026-11-26. Base: `main` at 8245504. Repo untouched; nothing committed or pushed.
Reviewed: `easydoc-math` 0.1.2 and `easydoc-core` 0.1.1 from crates.io (SHA-256 matching the
index), the upstream repository at `9d09c8f` and at `main` (`c4b60cf`). Every build, test and
fuzz run happened in throw-away crates under `$TMPDIR/formwork-wp49r.*`, since removed.

## Recommendation

**Depend on it, pinned `=0.1.2`, behind `math.rs`, with five guards, and send the four bugs below
upstream.** The code is safe: no `unsafe`, no build script, no I/O. It survives 20 million
random inputs without a panic. It is small enough to fork in a day. But it has two bugs that
lose content or crash, and Formwork must work around both from day one: the OMML reader's
unbounded recursion, and the reader dropping `<`, `>`, `&`. If upstream does not fix them before
WP-49c, **vendor the crate** (`crates/math/`, about 3.7k lines, without `easydoc-core`) and fix
them there. Vendoring also removes the zip 8 advisories. Do not write our own.

## Findings, ranked by severity

| # | Sev. | Finding | Evidence |
|---|---|---|---|
| F1 | **Critical** | `omml_to_latex` recurses once per XML element with no depth limit. Deep nesting overflows the stack, and the **process aborts** (`catch_unwind` cannot catch a stack overflow). The CLI, the MCP server or the app would die on one crafted DOCX. | 10k nested `<m:e>` or `<x>` abort on a 2 MiB thread stack; 100k abort on 8 MiB; 1k is fine (0.2 ms). Unknown elements count too. |
| F2 | **High** | `omml_to_latex` drops every entity and character reference and every CDATA section. quick-xml 0.42 reports `&lt;` as a separate `GeneralRef` event, and the crate ignores it. Word escapes `<` and `&` (and `>`) in `m:t`, so **every Word equation with `<`, `>` or `&` silently loses them**. This is the root cause of WP-48's `x > 0` → `x0`. | `x &gt; 0` → `x  0`; `a &lt; b &amp; c` → `a  b  c`; `&#x2212;1` → `1`; `<![CDATA[x<y]]>` → empty. Upstream tests have no entity case. |
| F3 | High | `latex_to_omml` lets U+FFFE and U+FFFF through its XML escaper (its range check stops at U+D7FF / U+E000.., not U+FFFD). The output is not well-formed XML, so Word would refuse the document. | `a\u{FFFF}b` → raw U+FFFF in `m:t`; about 6% of the random generator's successful outputs (all containing these code points). Formwork's own `write/xml.rs` sanitizer already handles both, but the OMML does not pass through it. |
| F4 | Medium | Silent content loss in LaTeX → OMML on input that LaTeX itself rejects or treats differently: a second script replaces the first; text after a stray `}` inside `\left…\right` or `\sqrt[…]` is dropped; an unknown `\left\foo` becomes an empty delimiter; **`\text{…}` loses all its spaces** (it is parsed as math). | `x^a^b` → `x^b`; `\left( a } b \right)` → `(a)`; `\text{for all x}` → `forallx`; `\text{if } x` → `ifx`. The last one is common in real documents. |
| F5 | Medium | Schema-invalid OMML for empty environments: `<m:m></m:m>` and `<m:eqArr></m:eqArr>` (the schema needs at least one `m:mr` / `m:e`). Not tried in Word, which may report the file as corrupt. | `\begin{pmatrix}\end{pmatrix}`, `\begin{aligned}\end{aligned}`. In 7,289 random outputs checked against ECMA-376 `wml.xsd` (xmllint), the only errors were these two (2,209 outputs). |
| F6 | Medium | Memory amplification on large input: each nested environment copies its body, up to 64 levels deep. | 4 MB of unclosed `\begin{matrix}` → 2.7 GB RSS and 1.2 s before the error; a 3.4 MB matrix → 980 MB. A 1 MB formula of flat or simple input: < 100 ms, < 130 MB. |
| F7 | Medium | The LaTeX that `omml_to_latex` returns is not safe to embed: attribute values are copied unescaped (`m:chr="$"` → `$x`), a stray `m:val` on any empty element is printed as text (`<m:type m:val="bar"/>` → `bar`), and a backslash in a run starts a command. A `$` would close Formwork's `$…$` span. | Probes O2L; unescaped `\left\` from `m:begChr="\"`. |
| F8 | Medium | Supply chain weight: `easydoc-core` 0.1.1 needs `zip` ^8.6. Formwork's lock gains **8 RUSTSEC advisories** (zip 8.6.0, patched in ≥ 9.0.0 / 9.0.5). None is reachable: the math crate uses core only for `DocError`. It also adds duplicates `quick-xml` 0.42 + 0.38, `zip` 8.6 + 9.3, `typed-path` 0.12 + 0.13. Upstream moved to zip 9 on 2026-10-31 but has not released. The math crate declares `easydoc-core = "0.1.0-alpha.2"`, a caret range, so `Cargo.lock` must pin core too. | `cargo deny check advisories` on a copy of Formwork, with and without the crate; `cargo tree -d`. |
| F9 | Low | Licence notice error upstream: THIRD_PARTY.md lists dwml as MIT, but dwml is **Apache-2.0** (its LICENSE and setup.py). THIRD_PARTY.md names licences but reproduces no copyright lines. | GitHub licence API, dwml repo. |
| F10 | Low | Lenient parsing, content kept: an unknown environment (`equation`, `foo`) becomes a matrix; a missing `\end` is accepted; `\frac{a}` gets an empty denominator; control characters are dropped without notice. `\operatorname*{…}` renders `*` as text (the README claims support). `\pmod` writes a leading space in an `m:t` without `xml:space`. | Probes L2O. |
| F11 | Info | The depth limit is 64 atoms (about 31 nested `\frac`), not 256 as its message says. Enough for real formulas; deeper ones are refused cleanly, so they fall back to MTH-02. | Probes deep. |
| F12 | Info | Speed is fine: LaTeX → OMML 0.5 µs for a small formula. OMML → LaTeX 47 µs, because it rebuilds its symbol tables on every call: 1,000 equations take 47 ms. | `percall`. |

## Q1. Supply chain

- **Publisher.** One crates.io owner, `loong10k` (Loong Wan), for both crates. Repository
  `github.com/easy-4-rust/easydoc-rust`, created 2026-07, 77 commits (72 from that account,
  2 from dependabot), 0 stars, 0 forks, no issue from anyone else. Releases: math 0.1.0 and 0.1.1
  (2026-08-25), 0.1.2 (2026-09-17), 783 downloads. Last push 2026-11-23. Docs and errors in Chinese.
  SECURITY.md gives a placeholder email address. The project runs cargo-deny, a CI matrix and its
  own math fuzz target.
- **Code surface.** No `build.rs` (`build = false`), no proc macro in either crate (core pulls
  `thiserror-impl`), `unsafe_code = "forbid"` in both. No file system, network, process, thread or
  environment access. The only `expect`s are on constant code points. One `unreachable!` sits
  behind a checked guard. Six `unwrap`s on a non-empty `Vec` cannot fail.
- **Published vs repository.** The crate does not match a 0.1.2 tag, because there is none: it was
  published from `9d09c8f`, which is tagged `v0.1.1` (the workspace version). Every file matches
  that commit byte for byte, except the Cargo-normalized `Cargo.toml`; `Cargo.toml.orig` matches.
  Since then, upstream has changed no file in either crate (only the workspace zip bump).
- **Transitive dependencies** (normal edges): easydoc-core (Apache-2.0), quick-xml 0.42 (MIT),
  chrono 0.4.45 (MIT/Apache, already in Formwork), thiserror 2 (already there), zip 8.6 (MIT) with
  flate2, zlib-rs (Zlib), zopfli (Apache-2.0), indexmap, typed-path, crc32fast, memchr, log,
  bumpalo, simd-adler32. All are permissive and compatible with Formwork's MIT OR Apache-2.0.
  MSRV 1.88 and edition 2024 are within Formwork's 1.92.

## Q2. Robustness

- **Fuzzing:** cargo-fuzz was already installed, with a nightly toolchain; I installed nothing.
  libFuzzer ran 250 s per direction: LaTeX 3.5 M executions (with a check that the output is
  well-formed XML), OMML 1.8 M. It found 0 crashes, 0 timeouts (2 s limit) and 0 OOM (2 GB limit).
- **Grammar-aware generator** (4 × 240 s): 10 M LaTeX inputs built from about 200 tokens (commands,
  environments, broken braces, control and non-characters), each output parsed back with quick-xml
  0.38 and fed to the reader. 10.7 M OMML inputs: random trees of OMML elements, attributes and
  entities, plus mutated writer outputs. Result: **0 panics**. Inputs flagged slow (> 50 ms) took
  0.2–44 µs when re-timed alone, so the flags were scheduler noise.
- The crate's own suite passes (134 tests, proptest included).
- Crash and hang risk is therefore F1 (stack) and F6 (memory) only. libFuzzer cannot reach F1
  with an 8 KB input limit.

## Q3. Output validity

- Escaping of `<`, `>`, `&` and `"` is correct in text and attributes. Attributes are always
  double-quoted, so `'` is safe.
- Character range: F3.
- Schema: the 30 accepted WP-48 formulas, wrapped in `w:p` and in `m:oMathPara`, **validate**
  against ECMA-376 Transitional `wml.xsd`, using the schemas and entry file of
  `scripts/schema-check.sh`. Of 7,289 random outputs, the only errors are F5. A negative control
  (a wrong child order) is rejected as expected.

## Q4. Licence compliance

The crate ships no LICENSE file, and upstream has no NOTICE file, so Apache-2.0 §4(d) adds
nothing to propagate. Formwork must ship:
1. the Apache-2.0 text (already shipped as `LICENSE-APACHE`) and an attribution entry for
   `easydoc-math` and `easydoc-core` (Apache-2.0, easy-4-rust / Loong Wan);
2. the MIT notices of the code it derives from, which no dependency tool will find:
   tex2word-math ("Copyright (c) 2026 Yifan Yang") and markitdown ("Copyright (c) Microsoft
   Corporation"), each with the MIT permission text;
3. dwml under Apache-2.0 (author xilei), not MIT (F9). Its LICENSE leaves the copyright line blank.

**Wider gap found:** today Formwork's packages ship only its own `LICENSE-*`, with no notices for
its MIT dependencies (quick-xml, zip and others), although MIT requires them in binary
distributions as well. Suggest a `THIRD-PARTY-NOTICES` file generated with `cargo about` at
packaging time, plus a hand-written section for items 2 and 3. That needs a work package that
owns `scripts/package-*`.

## Q5. Maintainability

- **Size:** about 3.7k lines of non-test code (latex_to_omml 1.3k, omml_to_latex 1.5k,
  latex_dict 0.9k) and about 1.2k lines of tests.
- **Structure:** plain code. A recursive-descent parser builds an AST that a renderer turns into
  OMML. The reader is a hand-written event walker with one function per OMML element, and much
  copy-pasted loop boilerplate.
- **Comments:** mostly Chinese, about 270 lines.
- **Vendoring is easy.** The only link to `easydoc-core` is `DocError::Format(String)`, so a vendored
  copy drops core, zip, chrono and thiserror. The fixes are small:
  - F1: a depth counter;
  - F2: handle `GeneralRef` and `CData` in the run reader;
  - F3: one range in the escaper;
  - F4: a double-script error, an end-of-input check in `parse_with_depth`, raw text for `\text`;
  - F5: refuse an empty environment.

  This is about one day, with Formwork's corpus test as the safety net.
- **Error text.** Formwork needs **only the refusal**: an `Err` maps to the MTH-02 warning, which
  names the formula and its line. The crate's errors are Chinese, with character positions, and
  must not reach users.

## Q6. Guards Formwork must add in `math.rs`

1. **Depth limit before the OMML reader (F1):** while Formwork's reader collects the
   `m:oMath` subtree, count element depth. Above 64, do not call the crate: keep the plain text
   as `$…$` with the MTH-03 warning.
2. **Size limit on both directions (F6):** refuse a formula over 16 KB of LaTeX, or an equation
   over 256 KB of OMML, with a warning. Real formulas are under 1 KB.
3. **Input and output checks on the writer (F3, F5):** pass the LaTeX through the same character
   filter as `write/xml.rs` before conversion. Treat an output containing `<m:m></m:m>` or
   `<m:eqArr></m:eqArr>` as a refusal.
4. **Entity workaround on the reader until F2 is fixed:** before the call, Formwork rewrites the
   `m:t` text of the subtree it passes, with `<`, `>`, `&` resolved into private-use placeholders.
   After the call it maps them back to `<`, `>`, `\&`. Without this, D3's round-trip check only
   turns the loss into a warning.
5. **Treat the reader's LaTeX as untrusted (F7):** reject output with an unescaped `$` or a blank
   line, through the same path as a failed round trip (D3: warning).
6. **`catch_unwind` around both calls:** cheap insurance, though no panic was found. It does not
   replace guard 1.
7. **Pre-normalize the writer's input (F4):** WP-48 already plans this for `\displaystyle` and a
   top-level `\\`. Add: refuse double scripts, and write `\text{…}` spaces as `\ ` (or fix F4 in
   the fork). The corpus test should cover `\text{if } x`.

No timeout is needed once guards 1–2 are in place: the worst case measured within those limits
is under a millisecond.

## Report upstream

F1, F2, F3, F4/F5 as four issues with minimal reproducers (synthetic formulas only), plus F9 and a
request for a release with zip 9.

## Cleanup

- **Removed:** `$TMPDIR/formwork-wp49r.9md9MrD0VU`, 481 MB: the downloaded `.crate` files and
  their unpacked sources, the upstream clone, the probe and fuzz crates with their `target/`, the
  fuzz corpora, a `git archive` copy of Formwork used for `cargo tree`/`cargo deny`, the copy of
  the ECMA schemas, and the logs. libFuzzer left no temporary folder.
- **Kept:** this report only. Crates fetched for the builds (libfuzzer-sys, proptest) stay in the
  shared `~/.cargo` cache. Nothing was installed.
