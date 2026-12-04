# WP-51 — Typst PDF engine: spike report

Date: 2026-11-27. Base: `main` at ec9c7cc. Nothing merged, nothing committed or pushed.
Prototype: a throw-away crate (~1,000 lines) in a `formwork-wp51-` temp folder, depending on the
worktree's `formwork-core`, `formwork-docx` and `formwork-pdf`; removed after the spike.
Engines compared: Word for Mac (via `word-export`, JXA, through `formwork_pdf::export`; Word was
not running before and was quit after; `word-export` left empty) and LibreOffice (headless).
Proofs in `wp51-shots/`, one sheet per fixture: rows Word, LibreOffice, Typst prototype.

## Recommendation in one paragraph

**No-go for 4.0.** Typst itself is excellent: embedded as a library it lays out a 103-page
document in 0.53 s, offline, and a ~550-line template reader already gives a recognisable
corporate look on synthetic templates (cover, logo, header rule, "Page x of y", numbered headings,
TOC with page numbers, footnotes, formulas). But the cost is out of line with Formwork's "Light"
principle and with the users who would gain: **+35 MB per architecture** in each binary (the CLI
and the app both link `formwork-pdf`, so about +140 MB unpacked for the universal macOS package),
**+200 crates**, **~320 MB peak memory** for 100 pages, duplicate versions of `hayro`, `resvg`
and `fontdb`, and a GPL-3 font in the default Typst font set. The hard, open-ended part is not
the body but the **template frame**: real company templates use anchored shapes, text boxes,
section-specific headers, theme colours and table styles, and every one of those needs code and
gives "close" at best. The users who lack Word are well served by "install LibreOffice" (free,
"very close", 1.5–3 s). Keep the `typst` stub, fix its stale message, and revisit after V4 as an
**optional, separately shipped "draft PDF" component** if real demand shows up (split in §6).

## Q1. What the engine renders from

**From the DOCX: no-go, confirmed.** No Rust (or Typst) DOCX reader exists that lays out Word
content. Rendering a DOCX means writing a Word layout engine (styles, numbering, sections,
floating objects, fields, table auto-fit, compatibility options). LibreOffice is that engine.

**From Formwork's model: feasible, as the prototype shows.** Pipeline:
1. Markdown → front matter + `Vec<Block>` (`front_matter::parse`, `formwork_docx::parse_markdown`).
2. Template DOCX → Typst preamble (page, fonts, styles, heading numbering, headers and footers
   with fields) and cover (the part before the body marker, with content controls filled from the
   front matter and the version table filled from `history`).
3. Model → Typst markup (escaping every ASCII punctuation, so no input becomes markup).
4. `typst::compile` in an in-memory World (no package resolution, no network) → `typst_pdf::pdf`.

A DOCX input would go through the existing reader (`read_body`) to the model, so a Formwork DOCX
edited in Word renders with the template's look, not with Word's direct formatting (SPEC §3.3
"the template wins"). A plain Word file has no profile frame: it should be refused with
"use Word or LibreOffice", or rendered with the default profile and a warning.

**What "clean, not identical" can mean for a company template** (observed on the fixtures):

| Element | Typst result | Notes |
|---|---|---|
| Page size, margins, header/footer distance | same | from `sectPr` |
| Fonts | same when the font is installed; else fallback | Calibri is not a system font on macOS (Word ships it): Typst fell back to Arial. A metric-compatible font (Carlito) must be shipped to keep line breaks close |
| Heading styles (font, size, colour, bold, spacing), numbering `1.` / `1.1.` | close | from `styles.xml` + `numbering.xml`; spacing below headings is tighter than Word's |
| Cover: logo, title with rule, subtitle, info table, filled fields | close | inline pictures, paragraph borders, cell shading, content controls |
| Headers and footers with `PAGE`, `NUMPAGES`, title field, first-page variant | same content | tab stops approximated with flexible space |
| TOC with page numbers | same entries, own page numbers | always right for its own layout (no field update needed, unlike PDF-03) |
| Tables, header row repeated across pages | close | colours from the template's version table |
| Images | same size | 96 dpi rule applied by hand (Typst's own default is 72) |
| Footnotes, lists, task boxes, quotes, alerts, code with highlighting | close | quote/alert/inline-code look is Formwork's own styles, not read yet |
| Formulas | good | Typst math is TeX-quality; font is New Computer Modern Math, not Cambria Math |
| Merged-cell (HTML) tables | missing in the prototype | `html_table.rs` already parses them; a Typst writer is easy |
| Page breaks | differ | 4/4 pages for the reports, 3 vs 3 for math, 19 vs Word 17 / LibreOffice 18 for the long fixture |

Sheets: `report-default.png`, `report-corp.png` (cover, header with logo and rule, "Page x of y",
same page count as Word), `math-default.png`, `long-corp.png` (pages 3–6 of the long fixture).

## Q2. The template gap

Derived automatically by the prototype, with no per-profile work, from both templates (the
built-in default and a synthetic corporate template: Georgia/Arial, accent rule, logo on cover and
header, info table, first-page header/footer, A4 with asymmetric margins):

- page size and margins, header and footer distances, `titlePg`;
- document defaults, `Normal`, `Title`, `Subtitle`, `Heading1–6`, `TOCHeading`, `Hyperlink`,
  `FootnoteText` through `basedOn` and theme fonts (`majorFont`/`minorFont`);
- heading numbering from the multilevel list bound to `Heading1`;
- header and footer paragraphs: text, tabs, paragraph borders, inline images, `PAGE`, `NUMPAGES`,
  content controls filled from the profile fields;
- the cover before the body marker, the version table (header + `history` rows), the TOC control,
  and the page break after the TOC.

Not derived, and what each would cost (each is code plus tests, then "close", not "same"):

| Gap | Effort | Without it |
|---|---|---|
| Anchored pictures, shapes and text boxes (`wp:anchor`, `wps:`, VML), full-page cover backgrounds | high: absolute placement, wrapping | object drawn inline or dropped with a warning |
| Section breaks with their own headers/footers, landscape sections | medium | one page style for the whole document |
| Table styles with conditional formats (`tblStylePr`), banding, border styles | medium | one Formwork table look |
| Theme colours (`w:themeColor` with tint/shade), theme fonts per script | low–medium | hex value only |
| Tab stops with leaders and alignment | low–medium | flexible space |
| Fields other than PAGE/NUMPAGES (`DOCPROPERTY`, `STYLEREF`, `DATE`), legacy checkboxes, text-target fields (`text:…#n`) | medium (reuse `template::fill`) | field dropped with a warning |
| Formwork's own added styles (code, quote, alert, inline code) | low: read the prepared template (after `add_missing_styles` and style learning) instead of the raw one | Typst defaults |
| Fonts not installed (corporate fonts, Calibri/Cambria on macOS/Linux) | fonts embedded in the DOCX can be de-obfuscated and loaded; else ship metric-compatible fonts | fallback font, different line breaks |
| Watermarks, line numbering, columns, document grid (East Asian) | high | ignored |

Manual work per profile would be none for templates like the two tested; for real templates it
grows with the gaps above. The right design is a "Typst look" report next to the layout report
(SPEC §10): each template element the engine cannot draw is listed once, with a pitfall ID, and
each conversion warns. A per-profile override file (a few Typst `set` rules) would cover the rest,
but it is a new thing for users to learn; I would not offer it in a first version.

## Q3. Prototype

`typst` 0.15.1 + `typst-pdf` 0.15.1 + `typst-kit` 0.15.1 (fonts) embedded; a World of ~80 lines
serves the main source from memory, the template media and the math scope as virtual files, and
images from the Markdown folder. Writer ~250 lines, template reader ~550 lines.
Fixtures (synthetic, made for the spike): `report` (every block and inline kind, front matter
with history, image, footnote, links, alert, code, HTML table, two formulas) with both profiles;
`math` (19 formulas, one refused) with the default profile; `long` (8 chapters, tables of 25 rows,
18 pages) with the corporate profile; `long100` (the same ×6, 103 pages) for speed and memory.

Formulas through **`mitex` 0.2.4** (Apache-2.0; LaTeX → Typst math code). Findings:
- its Rust output calls functions that exist only in the mitex Typst package (`mitex-scope`),
  so the package's `specs/*.typ` must be vendored and evaluated (`eval(…, scope: mitex-scope)`);
- that scope imports `@preview/xarrow` 0.2.0, which is **GPL-3.0-only**: it must be replaced (the
  prototype stubs it in one line);
- it does not compile with Typst 0.15 as published (`kai` symbol removed): one patch needed;
- output quality was good (`math-default.png`): fractions, roots, sums, limits, matrices, cases,
  aligned, accents, `\underbrace`, `\binom`, `\oint`, bold; `\foo{x}` refused and kept as code
  with the MTH-02 warning.

Better fit for Formwork: a Typst writer on `formwork-math`'s own LaTeX parse tree (the vendored
easydoc parser already builds a `Node` tree for OMML). Same accepted subset and same refusals as
the DOCX path, no second parser, no vendored `.typ`, no GPL item. Estimate ~400 lines + tests.

## Q4. Costs

Measured on this Mac (M-series, 18 cores), release profile of the workspace (LTO, `codegen-units
= 1`, stripped), arm64 only:

| | Size |
|---|---|
| Baseline: `formwork-core` + `formwork-docx` + `formwork-pdf` | 3.2 MB |
| + Typst engine, mitex, no embedded fonts | 28.9 MB (**+25.7 MB**) |
| + Typst's embedded fonts (`typst-assets/fonts`, 9.6 MB of files) | 38.6 MB (**+35.4 MB**) |
| For scale: Formwork CLI today (one architecture) / installed universal CLI | 15.7 MB / 33.7 MB |

- **Compile time:** clean release build 169 s with Typst vs 48 s without (18 cores, 610 s CPU).
  Incremental builds that relink pay the LTO link of the larger binary.
- **Crates:** 200 more in the tree (221 → 420 packages). Typst has no cargo features to drop its
  bibliography (`hayagriva`, `biblatex`, `citationberg`), HTML export, SVG export or WASM plugins
  (`wasmi`). Version clashes with Formwork: `hayro` 0.7 (Typst) vs 0.9 (Formwork, pinned for
  previews), `resvg`/`usvg` 0.47 vs 0.49, `fontdb` 0.23 vs 0.24: duplicated unless Formwork follows
  Typst's pins.
- **Speed:** 0.06–0.18 s for the small fixtures (about 45 ms of that is scanning system fonts);
  **103 pages in 0.53 s**, single-threaded. Word took 2.8–8.8 s per fixture, LibreOffice 1.5–3.0 s
  (3.0 s for the 103-page DOCX). The DOCX step itself is 1.7 s for 100 pages in a debug build.
- **Memory (peak footprint):** 27 MB for the report without system fonts, 92–258 MB with them
  (font fallback for `☐`/`☑` loads more system faces), **~320 MB for 103 pages** (Typst's
  memoization caches; same without system fonts). In the app this must run in a child process or
  be followed by `comemo::evict(0)`; the app's idle target is 100 MB.

**Fonts.** Typst needs font files; it finds none on its own.
- Embedded by `typst-assets` (`fonts` feature): Libertinus Serif (OFL-1.1), New Computer Modern
  and NewCM Math (GUST Font License), **NewCM10-Regular (GPL-3.0-or-later with font exception)**,
  DejaVu Sans Mono (Bitstream Vera licence, public-domain changes). The Foxit PDF standard fonts
  (BSD-3-Clause, PDFium) are always included. Do not take the set wholesale: the GPL font sits
  badly in an MIT/Apache binary even with the exception.
- System fonts through `fontdb` (pure Rust): macOS `/System/Library/Fonts`, `/Library/Fonts`,
  `~/Library/Fonts`; Windows `C:\Windows\Fonts`; Linux fontconfig directories. Office fonts
  (Calibri, Cambria, Aptos) are present on Windows with Office and inside Word.app on macOS, not
  on Linux or on a Mac without Office.
- To ship, as files next to the binary (not inside it): Carlito (Calibri metrics, OFL), Caladea
  (Cambria, OFL), Liberation Sans/Serif/Mono (Arial/Times/Courier metrics, OFL), one math font
  (NewCM Math, GUST, or Libertinus Math, OFL): about 6–8 MB. Plus fonts embedded in the DOCX
  template (`word/fonts/*.odttf`, de-obfuscated with the font key), when the company embeds them.

**Licences of the added crates** (`cargo tree --target all`, 200 packages): MIT OR Apache-2.0 and
variants (≈145), MIT (27), Apache-2.0 (25, including all `typst-*` and `mitex-*`), Unicode-3.0 (23,
ICU data), BSD-2-Clause (`kamadak-exif`, `mutate_once`), 0BSD OR CC0-1.0 (`roman-numerals-rs`),
Apache-2.0 OR BSL-1.0 (`ryu`). All are compatible with Formwork's licence and with the third-party
notices file planned in WP-53 (`cargo about`). Data files carry more: CC0 ICC profiles, W3C and
CC-BY data in `typst-assets` (HTML/MathML tables), the fonts above. Not shippable as is: the mitex
scope's `xarrow` (GPL-3.0-only).

## Q5. Product fit

| User | Has today | Would a Typst PDF help? |
|---|---|---|
| Colleague on Mac/Windows with Office | Word engine, identical | No |
| User without Office | LibreOffice, if installed: free, "very close", all OSes | Only saves one install; the PDF looks less like the template than LibreOffice's |
| Linux server, CI | LibreOffice headless (`apt install libreoffice-writer`), already tested in Formwork's CI | Faster and smaller than a 300 MB LibreOffice, but CI users want the real look |
| MCP agent | the engines of the machine it runs on | A quick "draft PDF" to check a result; agents can also read the DOCX |
| Formwork itself | previews need Word or LibreOffice (SPEC §6.1) | Profile previews and an in-app document preview without any engine: the most concrete gain |

Is a PDF that does not match the company template acceptable? For a draft, a preview or an
agent's check, yes. For anything sent outside, no: a company PDF with the wrong font or a cover
without its background is worse than no PDF, because it looks finished. So the engine must never
be chosen silently: with `auto` and no Word or LibreOffice, the result would carry a warning
(`PDF-08`: "simplified PDF made by Formwork, the layout differs from Word"), the CLI line would read
`report.pdf (typst, simplified)`, and the app would name it "PDF simplifié (aperçu)" with the
LibreOffice link beside it. Compared with "install LibreOffice": one download of ~300 MB, once,
for a PDF that matches the template; Typst gives an instant, smaller, less faithful one.
For 4.0, a better "no engine" message (with the LibreOffice download page and the command per
OS) gives most of the benefit for a day of work.

## Q6. Recommendation

**No-go for 4.0.** Reasons, in order: +35 MB per architecture and ~320 MB transient memory
against the "Light" principle; the template frame is open-ended work whose quality on real
templates cannot be judged on synthetic files; the target users have a free, closer alternative.
Keep `PdfEngine::Typst` as a stub (fix its message: it still says "comes in V3").

**If the user says go (now or after V4)**, the scope that keeps risk low:
- Markdown and Formwork DOCX inputs only; a plain Word file is refused for this engine.
- `auto` never picks it silently (warning `PDF-08`); named `typst` works without warning.
- Shipped as a separate binary or optional component (a sidecar the CLI and app call), so the
  main binaries keep their size and the app's memory stays low.
- Fonts shipped as OFL files beside it; no GPL font; math through `formwork-math`.
- A "Typst look" report per variant (what the engine cannot draw), with pitfall IDs.

Work packages (agent-days, rough):

| WP | Content | Estimate |
|---|---|---|
| T0 contract | `Engine::Typst`, `export_typst(model, prepared template, profile)`, sidecar protocol, messages EN/FR, `PDF-08…` pitfalls, SPEC §11 | 1 |
| T1 writer | model → Typst: every `Block`/`Inline`, HTML tables from `html_table.rs`, image sizing and slugs reused from `write`, typography already applied, warnings for every drop | 3–4 |
| T2 frame | template → Typst: page and sections, styles with `basedOn`/theme, numbering, table styles, headers/footers with fields reusing `template::fill`, cover with inline and anchored images, TOC; "Typst look" report | 6–8 |
| T3 math | Typst writer on `formwork-math`'s parse tree, same refusals (MTH-02) | 2–3 |
| T4 engine | World, font store (shipped files, system, DOCX-embedded), sidecar, memory release, `auto` rules, CLI/MCP/app, previews through Typst when no engine | 3–4 |
| T5 packaging | fonts and notices in the three installers, `cargo deny`, size and perf checks in CI | 1–2 |

Total about 16–22 agent-days plus reviews, and a Word/LibreOffice comparison on the user's real
templates (only the user can run it, as `samples/` is private) before any release.

## Decisions for the user

1. **Typst engine in 4.0?** Recommended: **no**; revisit after V4, driven by demand.
2. **Instead, for 4.0:** improve the "no PDF engine" error and the app's PDF settings with the
   LibreOffice download page and per-OS command? Recommended: **yes** (fold into WP-53).
3. **If built later, how is it shipped?** Recommended: **a separate optional component**
   (sidecar binary + font files), not linked into the CLI and app.
4. **If built later, may `auto` fall back to it?** Recommended: **yes, with a warning and the
   label "simplified"**; never silently.
5. **If built later, which math path?** Recommended: **a Typst writer on `formwork-math`**,
   not `mitex` (second parser, vendored Typst scope, GPL dependency to strip).

## Clean-up

Removed: the temp folder (worktree, prototype and baseline crates with their `target/`, the
evaluation downloads of the mitex and xarrow packages, the Python venv, fixtures, DOCX and PDFs),
the worktree reference (`git worktree prune`), the temp Formwork home: 5.3 GB in all. The
engines' empty lock files (`formwork-pdf-word.lock`, `formwork-pdf-libreoffice.lock` in the temp
folder) stay: the WP-50 spike may hold them, and the engine reuses them. `word-export` is empty;
Word was not running before and is not running after. Kept: this report and `wp51-shots/` (4
PNGs, 1.6 MB), the scripts in `wp51-scripts/` (template generator, montage; 12 KB). Crates
downloaded into `~/.cargo/registry` (shared cache) stay.
