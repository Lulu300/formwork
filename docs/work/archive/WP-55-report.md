# WP-55: themes for the simple PDF and HTML output (spike report)

Date: 2026-11-28. Repo at `b31e351`, not modified. `samples/` was not read. All content is synthetic
(Acme, Orbis, Globex). Typst CLI 0.15.1 (prebuilt, temp folder), Chrome 158 headless for the HTML shots
(own profile in the temp folder, every host blocked with `--host-resolver-rules`).
Deliverables: `wp55-shots/` (PNGs, `overview-pdf.png` and `overview-html.png` first) and `wp55-mockups/`
(`sample.md`, `typst/`, `html/`, `pdf/`, build scripts).

## Summary

- Ship **7 themes** first: `paper`, `article`, `report`, `memo`, `spec`, `docs`, `handout`. All 7 are rendered
  as PDF; `paper`, `docs`, `report` and `handout` are also rendered as HTML.
- **PDF goes through Typst** used as a library. Typst 0.15.1 (2026-07-17) is still the latest release, so WP-51's
  costs still hold. A 3–5 page mock-up compiles in **20 ms with 15–22 MB peak** when only the shipped fonts load,
  and in 220 ms when the system fonts are scanned too.
- **HTML comes from a direct writer**, not from Typst. Typst's HTML export still sits behind `--features html` and
  prints "do not rely on this feature for production". On the sample it dropped the column alignment, the task
  boxes, every drawn shape and all spacing.
- **One self-contained `.html` file**, with CSS, images, SVG and subset fonts inline. It works offline and is
  safe to mail.
- A theme is a **built-in look plus a few settings**, held in a new profile type. The profile type decides the
  engine, so a Word profile never falls back to Typst silently (V4-D10).

## Q1. What exists

| Source | Look and purpose | Licence |
|---|---|---|
| GitHub Markdown rendering (`github-markdown-css`, Primer) | Sans text, headings with a rule under them, grey code boxes, coloured alerts. The look readers of READMEs and notes know best | MIT |
| MkDocs + Material for MkDocs | Docs site: top bar, sidebar navigation, admonitions, search | BSD-2 (MkDocs), MIT (Material) |
| Docusaurus | Docs and blog site from React: sidebar, dark code blocks, versioned docs | MIT |
| Read the Docs (`sphinx_rtd_theme`) | Dark left navigation, classic technical manual | MIT |
| mdBook | Book from Markdown chapters: sidebar, themes, print view | MPL-2.0 |
| GitBook | Hosted docs and knowledge base (the old open-source CLI is archived) | Proprietary SaaS (old CLI Apache-2.0) |
| LaTeX `article` | Computer Modern, centred title, abstract, numbered sections, wide margins: papers and course work | LPPL 1.3c |
| Eisvogel (Pandoc) | LaTeX template for reports: coloured title page, sans headings, boxed code, header and footer | BSD-3-Clause |
| KOMA-Script | European typesetting classes (`scrartcl`, `scrreprt`, `scrbook`, `scrlttr2`): sans headings, letters, books | LPPL 1.3c |
| Tufte handouts (Tufte-LaTeX, tufte-css, ET Book) | Wide margin, sidenotes, margin figures, no bold: handouts, essays | Apache-2.0 (LaTeX), MIT (CSS, ET Book) |
| Two-column papers (IEEEtran, acmart; Typst `charged-ieee`) | Conference papers with dense two-column text | LPPL (LaTeX), MIT-0 (Typst) |
| Typst Universe: 917 templates in the index fetched today | Reports (`basic-report`, `ilm`, `bubble`), papers (`arkheion`, `rubber-article`, `clean-math-paper`), memos (`tufte-memo`), letters (`letter-pro`, `fireside`), CVs (`modern-cv`, `brilliant-cv`, `basic-resume`), notes (`noteworthy`), books (`orange-book`, `min-book`), admonitions (`note-me`, `gentle-clues`), margin notes (`marginalia`) | Per package: 584 MIT, 140 MIT-0, 36 MIT AND MIT-0, 32 Unlicense, 25 Apache-2.0, 16 MPL-2.0, **43 GPL/AGPL** (to avoid) |
| Classless CSS: water.css, new.css, Pico, Simple.css (also MVP.css, sakura) | Styles plain semantic HTML with no classes: a one-file stylesheet that is a good base for HTML themes | MIT, all four |

Document kinds people write in Markdown, with the theme that serves each: technical report (`report`),
specification (`spec`), meeting notes (`memo`; `minutes` later), memo (`memo`), letter (`letter`, later),
CV (`cv`, later), handbook (`docs`; `book` later), README (`paper`), release notes (`paper`; `changelog` later),
course notes (`handout`; `notes` later), article (`article`).

**Rule kept:** the mock-ups copy no code and no asset. Every Typst and CSS line was written for this spike;
the sources only inspired the looks. Any later borrowing must be MIT/BSD/Apache/MIT-0/OFL and recorded in
THIRD_PARTY.md. The Typst templates that carry GPL/AGPL stay out.

## Q2. Catalogue

★ marks the first set: rendered here and recommended to ship first. Fonts are listed as text / headings / code.

| Theme | Purpose | Look | Title, TOC, header and footer | Out |
|---|---|---|---|---|
| ★ `paper` | READMEs, notes, release notes; the safe default | GitHub look. Inter / Inter / JetBrains Mono. Grey code boxes, zebra tables, GitHub alerts | Title with a grey line for author, date, version and status; TOC in a box; page number centred | both, dark HTML |
| ★ `article` | Papers, essays, course work | LaTeX `article`. Latin Modern Roman / Mono / Math. Justified text, indented paragraphs, booktabs tables | Centred title block with abstract; numbered sections; LaTeX TOC with dot leaders; page number centred | PDF (HTML later) |
| ★ `report` | Business and technical reports | In the spirit of Eisvogel. Source Serif 4 / Inter / JetBrains Mono. Accent colour on headings and table headers | Full cover with accent band, abstract and info grid; page 2 holds the history table and TOC; header with title and version, footer "Page x of y" | both (the cover becomes a hero band) |
| ★ `memo` | Short internal notes and decisions | IBM Plex Sans / Plex Sans / Plex Mono, compact, unnumbered | MEMO header with To, From, Date and Subject (front-matter keys `to`, `from`); TOC off by default | PDF (HTML later) |
| ★ `spec` | Specifications, procedures, standards | IBM Plex Serif / Plex Sans / Plex Mono. Headings numbered to 1.1.1 with the number in the margin, gridded tables, line-numbered code | Document-control table, revision history and TOC on page 1; DRAFT watermark while `status` says so; header and footer with version and "x / y" | PDF (HTML later) |
| ★ `docs` | Manuals and how-tos; online docs | MkDocs Material / Docusaurus. Inter / JetBrains Mono, dark code blocks, Material admonitions | HTML: top bar and sticky sidebar TOC. PDF: coloured top bar on each page, TOC card | both, dark HTML |
| ★ `handout` | Handouts, briefs, essays with notes | In the spirit of Tufte. Libertinus Serif / Math / Mono, italic headings, no bold | Footnotes become numbered sidenotes, TOC in the margin, full-width diagrams | both |
| `minutes` | Meeting minutes | `memo` plus attendees and a decisions and actions table taken from task lists | Header with meeting, date, attendees | both |
| `letter` | Formal letters | KOMA `scrlttr2` / DIN 5008 layout, window envelope position | Sender, recipient and subject keys; signature | PDF |
| `cv` | CVs | Two-column sidebar or one column, from `modern-cv` ideas | Name header with contact keys | PDF |
| `book` | Long handbooks | KOMA `scrbook`: parts, chapter openers, running heads | Title page, TOC, chapter number | PDF |
| `twocol` | Conference-style papers | Two columns, small type | Title and authors across both columns | PDF |
| `changelog` | Release notes | Version headings as badges, compact lists | Product and version header | both |
| `clear` | Accessible reading | Atkinson Hyperlegible, 13 pt, high contrast, generous spacing | Plain title, TOC | both |
| `notes` | Course notes | `handout` with theorem and definition boxes taken from alerts | Course header | both |

Why these 7: they cover the kinds Formwork users write most (report, spec, memo), the two looks the user
named (GitHub, LaTeX article), the online docs look that HTML is for, and one "beautiful" look (`handout`)
that shows what themes can do. The `handout` sidenotes are the only costly feature (about +1 day); without them,
ship 6.

## Q3. One theme, two outputs

**Shape of a theme:** a folder `themes/<id>/` with `theme.typ` and `theme.css`, a `theme.yaml` manifest
(settings with their defaults, the front-matter keys it reads such as `abstract`, `to` and `from`, its fonts),
and UI strings for EN and FR. The two files share **design tokens**: accent, fonts, sizes, cover, numbering.
They reach Typst through `sys.inputs` and CSS through `:root` variables, so one setting changes both outputs.
The mock-ups show the split. `body.typ` and `body.html` are theme-neutral: native Typst elements, or plain
semantic HTML, plus five `fw-*` calls (`fw-alert`, `fw-tasks`, `fw-figure`, `fw-diagram`, the template).
Each theme only redefines those calls and the show rules.

**PDF through Typst (WP-51 re-checked).** The latest release is still 0.15.1 (2026-07-17); 0.15.0 came out
2026-06-15, and no 0.16 has been published. WP-51 measured that same version: **+25.7 MB per arch without
fonts**, +200 crates, duplicate `hayro`/`usvg`/`fontdb`, and ~320 MB peak memory for 103 pages. Since V4-D10
only the CLI links it. New findings: tagged PDF is on by default (`--pdf-standard ua-1` / `a-2b` give
accessible or archival PDFs); PNG export is built in, so previews need no `hayro`; with only the shipped fonts,
compiles are deterministic (fixed `--creation-timestamp`) and take 20 ms, and scanning system fonts adds
~200 ms; the prebuilt CLI is 45 MB with embedded fonts; the World must refuse `@preview` imports so nothing
ever downloads.

**HTML: two paths compared** (`typst-html-export.png`, `html/typst-html-export.html`).

| | Typst HTML export (0.15.1) | Direct writer from Formwork's model |
|---|---|---|
| Status | Experimental flag, warning on every run | Our code, stable |
| Output on the sample | Semantic HTML, MathML, `data:` images, endnotes with backlinks; but table column alignment lost, task boxes lost (empty spans), every `box`/`circle`/`align`/`h` ignored with warnings | Everything kept (`html/*.html`) |
| Styling | Show rules do not apply; each theme would need a second branch of code with `html.elem` and a `<style>` it injects itself | Theme CSS on plain HTML; classless-CSS ideas apply as is |
| Math | MathML from Typst math | MathML from `formwork-math`: the same accepted subset and refusals as the DOCX path (MTH-02) |
| Links, ids | Typst ids (`loc-1`) | Formwork slugs (`core::slug`), so `#slug` links work (LNK-01) |
| Cost | No code, but follows Typst's pace | ~700 lines plus tests |

**Recommended: the direct writer.** Typst's export may be good enough in a year; the writer is small, and both
writers walk the same `Vec<Block>`.

**Output shape: one self-contained `.html` file.** CSS goes in a `<style>`, pictures and SVG inline
(`data:` URIs), fonts as `@font-face` data URIs. No script is needed: the mock-ups use none, and `<details>`
replaces any toggles. The mock-ups embed whole WOFF2 files, so each page weighs **1.25–1.5 MB**, of which ~1.2 MB
is fonts (Libertinus Math alone is 386 KB). Subsetting to the glyphs used (Typst's own `subsetter` crate, already
in the tree) should bring a page to about 150–300 KB. A setting `html_fonts: embed | system` gives the smallest
file. A folder (`index.html` + `assets/`) only makes sense for a future multi-page docs site; Typst's new
`bundle` target is the same idea.

**Fit with the rest** (as done in the mock-ups):

| Feature | PDF (Typst) | HTML |
|---|---|---|
| Formulas | `formwork-math` → Typst math (new `latex_to_typst`, WP-51 T3) | `formwork-math` → MathML (new `latex_to_mathml`); Chrome, Safari and Firefox render MathML Core; math font embedded |
| Mermaid | merman SVG as an image, from the M1 module (V4-D9) | the same SVG inline; on a light card in dark mode; scrolls sideways on phones instead of shrinking text below ~7 pt |
| Footnotes | page-bottom notes (sidenotes in `handout`) | endnotes `section role=doc-endnotes` with backlinks (sidenotes in `handout`, inline on phones) |
| Code | Typst's built-in highlighter (syntect syntaxes); theme `.tmTheme` | `syntect` (already a Typst dependency) with CSS classes generated from the same `.tmTheme` |
| Tables | native `table`; merged-cell tables from `html_table.rs` | rebuilt from the parsed table, never passed through as raw HTML (no injection) |
| Task lists | drawn boxes | disabled checkboxes |
| Alerts | 5 GitHub kinds, look per theme | `div.alert.alert-<kind>` with `role="note"` |
| TOC | `outline` with page numbers, depth setting | `nav` with links; sidebar in `docs` |
| Front matter | cover or title block, history table, custom keys the theme declares | same block; the cover becomes a hero band |
| Comments | dropped, with a warning | kept as HTML comments |
| Remote images | not fetched: alt text plus link, with a warning | same (the file must work offline) |

## Q4. How users customise a theme

**A profile of a new type** (`type: theme`; existing profiles default to `template`):

```yaml
format_version: 2
id: acme-notes
name: Acme notes
organization: Acme
type: theme                 # new
theme: report               # built-in look it starts from
look:                       # every key optional; unset = the theme's default
  accent: "#5e3a8c"
  fonts: { text: Source Serif 4, headings: Inter, code: IBM Plex Mono }
  logo: assets/logo.svg     # cover and header
  cover: true
  toc: { show: auto, depth: 2 }   # auto = the document's `toc`
  numbering: true
  header: "{title}"         # field tokens, as in output_name
  footer: "{organization} · {status}"
  page: a4                  # a4 | letter
  html: { color_scheme: auto, fonts: embed }   # light | dark | auto; embed | system
  custom: { typst: custom/theme.typ, css: custom/theme.css }   # advanced path
variants:
  en: { fields: …, typography: … }   # unchanged: fields, typography, math option
```

**Advanced path:** `custom/theme.typ` is evaluated after the theme and may redefine `template` and any `fw-*`
function. `custom/theme.css` is appended after the theme CSS. Formwork documents the `fw-*` functions and tokens
as a versioned "theme API 1". Typst code stays sandboxed: no package imports, no files outside the profile. Both
files travel in the `.formwork-profile` zip.

**How a theme is chosen**, by the usual resolution order: CLI `--profile acme-notes`, or `--theme paper` for a
built-in look with no profile; front matter `profile:` or `theme:`; MCP `profile` or `theme` arguments; in the
app, the profile picker, where the built-in themes show as read-only profiles next to `default`.

With a theme profile, `--to pdf` makes the Typst PDF and `--to html` the HTML page. With a Word profile, `pdf`
stays Word or LibreOffice, and `html` is refused with a message. `formwork theme export <id>` writes a starter
`custom/` folder.

**Profiles tab:** a theme profile has the General, Fields and Typography sections, plus a new **Look** section
in place of Layout: a theme gallery (thumbnails of the sample), accent swatches and a colour picker, three font
menus (shipped fonts first), a logo drop zone, switches for cover, TOC (with depth) and numbering, header and
footer text with field tokens, page size and the HTML colour scheme.

The preview is live: the CLI renders the sample to PNG through Typst in ~50 ms, and an HTML tab shows the page
in a sandboxed iframe. No Word or LibreOffice is needed. "Advanced" shows the imported Typst and CSS files with
Replace, Remove and Export.

## Q5. Fonts

Measured from the upstream releases (OTF/TTF for Typst; WOFF2 sizes for the HTML embed before subsetting):

| Family (faces) | Role | Licence | OTF/TTF | WOFF2 |
|---|---|---|---|---|
| Inter 4.1 (4: R, I, SemiBold, Bold) | sans text and headings | OFL-1.1 | 1.6 MB | 0.57 MB |
| Source Serif 4 4.005 (4) | serif text | OFL-1.1 | 0.9 MB | 0.40 MB |
| IBM Plex Sans / Serif / Mono (4 / 4 / 3) | `memo`, `spec`; Plex Mono as the code font | OFL-1.1 | 0.57 / 0.58 / 0.27 MB | 0.26 / 0.21 / 0.10 MB |
| Libertinus Serif, Math, Mono 7.051 (4 + 1 + 1) | `handout` text; **Libertinus Math is the default math font** | OFL-1.1 | 1.2 + 0.58 + 0.06 MB | 0.92 + 0.39 + 0.05 MB |
| Latin Modern Roman, Mono, Math (5 + 2 + 1) | `article` | GUST Font License (free, LPPL-based; not GPL) | 0.68 + 0.72 MB | – |
| JetBrains Mono 2.304 (3) | code in the mock-ups | OFL-1.1 | 0.8 MB | 0.28 MB |

**Recommended set: about 7 MB of font files** (Inter, Source Serif 4, IBM Plex Sans/Serif/Mono, Libertinus
Serif/Math/Mono, Latin Modern), shipped beside the CLI in each installer as WP-51 planned. Use **IBM Plex Mono as
the only code font** (replaces JetBrains Mono, saves 0.8 MB). Liberation Sans already ships for Mermaid (V4-D9).
No GPL font: Typst's embedded `NewCM10` stays out, and the World loads only the shipped directory plus, on
request, system fonts. STIX Two (OFL) is the alternative math font. Every licence text goes into the third-party
notices file (WP-53).

## Q6. Mock-ups

- **Sample:** `wp55-mockups/sample.md` holds front matter with history and custom keys, three heading levels, a
  long paragraph, nested lists, a task list, an aligned table, YAML code, a quote, two alerts, a picture, a
  footnote, inline and display formulas, a Mermaid diagram and `toc: true`. The diagram is a hand-drawn SVG
  placeholder in Mermaid's default style (building merman would have written to `~/.cargo`); the picture is
  drawn by `assets/site-image.typ`.
- **Typst:** `typst/common.typ` (UI strings, default `fw-*`), `typst/themes/*.typ`, `meta.typ`, `body.typ` (the
  writer's output for the sample), `docs-dark.tmTheme`. `build-pdf.sh` compiles with the shipped fonts only
  (`--ignore-system-fonts --ignore-embedded-fonts`). PDFs in `pdf/`; `memo` built with `toc=false`.
- **HTML:** `html/body.html` (the direct writer's output), `html/css/base.css` + `<theme>.css`; `build-html.py`
  inlines fonts, SVG and picture into `html/{paper,docs,report,handout}.html`.
- **Shots** (`wp55-shots/`): `<theme>-first`, `report-cover`, `report-contents`, `<theme>-body` (plus
  `-body-code` where table and code fall on different pages), `<theme>-html` at 1280 px, `docs-html-dark`,
  `paper-docs-html-phone` (390 px), `typst-html-export`, `overview-pdf`, `overview-html`.
- **Seen:** every PDF theme laid out the whole sample with no font fallback; the HTML themes reflow on a phone,
  and `paper`/`docs` follow the OS dark mode; diagrams scaled to phone width get tiny text (hence the sideways
  scroll in the design).

## Decisions for the user

1. **Starting set:** ship the 7 themes `paper`, `article`, `report`, `memo`, `spec`, `docs`, `handout`?
   **Recommended: yes**, with `paper` as the default theme. Without sidenotes, drop `handout` and ship 6.
2. **HTML path:** a direct HTML writer from Formwork's model, or Typst's experimental HTML export?
   **Recommended: the direct writer**, with MathML from `formwork-math`.
3. **How the simple output is chosen:** a new profile type `theme` (plus `--theme` / `theme:` for the built-in
   looks), where the profile type decides the PDF engine and `--to html` exists only for theme profiles?
   **Recommended: yes.** It keeps V4-D10's rule that Typst never runs instead of Word or LibreOffice.
4. **HTML file shape:** one self-contained file with subset fonts inline (default), and a `system` fonts option
   for the smallest file? **Recommended: yes.** No folder output in the first version.
5. **Fonts:** ship about 7 MB of OFL fonts plus Latin Modern (GUST licence) beside the CLI in every installer,
   with IBM Plex Mono as the only code font? **Recommended: yes.** The alternative is to drop Latin Modern
   (−1.4 MB) and set `article` in Libertinus, which is less "LaTeX".

## Work packages (whole simple PDF + HTML output)

| WP | Content | Estimate (agent-days) |
|---|---|---|
| S0 contract | `type: theme` profile and `look` record in core (serde, hash, YAML); `--theme`, `--to html`, MCP args; output kinds; pitfall IDs (`SMP-xx`: dropped comment, remote image, font fallback, unknown theme key); EN/FR messages; SPEC §6.1, §11, §12, §13 | 1.5 |
| S1 math | `latex_to_typst` and `latex_to_mathml` on `formwork-math`'s parse tree, with the same refusals; corpus tests | 3 |
| S2 Typst engine | writer model → Typst (escaping, every block and inline, merged tables, images, footnotes, warnings); in-memory World (no packages, shipped fonts, opt-in system fonts); PDF and PNG; memory release in the CLI | 3.5 |
| S3 HTML writer | model → semantic HTML with slugs, syntect classes, MathML, `data:` assets, rebuilt tables; font subsetting and inlining; page shell | 3 |
| S4 themes | 7 themes as `.typ` + `.css` + manifest; tokens → `sys.inputs` and CSS variables; EN/FR strings; fixtures and golden PNGs per theme | 6 |
| S5 Mermaid | the M1 SVG in both writers; dark-mode card, phone scroll | 0.5 (after M1) |
| S6 customisation | `look` settings, `custom/theme.typ` / `.css` in the package, resolution order, theme API 1 doc, `theme export` | 2 |
| S7 app | Look section, theme gallery, live PNG/HTML preview, Convert outputs "PDF (thème)" and "HTML" | 4.5 |
| S8 packaging | font files and licences in the 3 installers, notices, size checks, CI on 3 OS (deterministic PDFs), GUIDE | 1.5 |

Total about **25 agent-days** plus reviews. S0 first; then S1, S2 and S3 in parallel; S4 after S2 and S3;
S5 and S6 alongside S4; S7 and S8 last.

## Cleanup

- **Removed:** the temp folder `$TMPDIR/formwork-wp55-XXXX.YjmCc0Nbhv` (393 MB: Typst CLI download, font archives ~100 MB
  and their unpacked copies, Typst Universe index, build outputs, Chrome's own profile), with `rm -rf` at the end
  of the session: the shell does not persist between calls, so a `trap` could not do it.
- **Kept, in the scratchpad:** this report; `wp55-shots/` (26 PNGs, 4.5 MB); `wp55-mockups/` (6.0 MB: sources,
  scripts, 4 HTML pages of 1.25–1.5 MB each with their fonts, 7 PDFs of 67–112 KB).
- **Not touched:** the repo, `~/.cargo`, `~/.rustup`, Docker, the VMs, Word.
