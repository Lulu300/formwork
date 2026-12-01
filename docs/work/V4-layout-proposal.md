# Layout overrides per profile: proposal

Status: exploration, nothing implemented · 2026-11-23 · Formwork 3.0.2
Proofs: PNG renders kept outside the repo (Word for Mac 16.115, LibreOffice 26.8, synthetic files only).

## Summary

- Two of the user's three examples are cheap. **Heading 1 on a new page** is one `w:pageBreakBefore` in the output `styles.xml`, and Word and LibreOffice both honour it on open. **Page break after the TOC** already exists (`options.page_break_after_toc`, TPL-18, on by default), but the app never shows it.
- **AutoFit to contents** splits in two. Word fits the table itself once we write `w:tblW type="auto"` and `w:tcW type="auto"`. LibreOffice ignores autofit and draws `w:gridCol` as written, so Formwork has to estimate column widths from the text. That estimate is a heuristic, not a layout engine, and it can be wrong (shot 03).
- Recommendation: a new optional per-variant record `layout:` next to `typography:`, applied at conversion time to the output only, plus a detection report ("the template already does this"). Format stays 2. "Bake into the template" (R4) comes later, and only for style and settings rules. Table rules live in `document.xml` and cannot be baked.
- Two side findings deserve fixes in 3.0.x whatever we decide (section 6).

## 1. What Formwork does today

**Tables** (`crates/docx/src/write.rs`, `fn table`, lines 816-899):

```xml
<w:tblPr><w:tblStyle w:val="…"/><w:tblW w:w="5000" w:type="pct"/>   <!-- dxa + tblInd when nested -->
  <w:tblLayout w:type="autofit"/><w:tblLook …/></w:tblPr>
<w:tblGrid><w:gridCol w:w="{text_width / columns}"/>…</w:tblGrid>
<w:tc><w:tcPr><w:tcW w:w="{same, × span}" w:type="dxa"/>…
```

Why a table never fits its content today:
1. `tblW 5000 pct` asks for 100 % of the text width, so the table always spans the page.
2. Every `tcW` is a fixed preferred width, equal for all columns. Word's autofit treats preferred widths as targets. It only widens a column when a word cannot fit, so the columns stay equal.
3. LibreOffice ignores `tblLayout autofit` and uses `gridCol`, which is also equal.

Result: a `Key | Value` table spans the page, and a long `Description` column wraps while `Name` and `Unit` waste space (shot 01). `w:tblLayout autofit` is already there and does nothing useful on its own. TBL-06 (DOCX → MD drops widths) is unaffected.

**Already in Formwork, in some form:**

| Rule | Where | State |
|---|---|---|
| Page break after the TOC | `options.page_break_after_toc`, TPL-18, `template/toc_break.rs` | On by default; skipped when the template already breaks or the next style has `pageBreakBefore`. Not in the app |
| Repeat header row | `w:tblHeader` on header rows, TBL-07 | Always on |
| Keep heading with next | `w:keepNext` + `w:keepLines` in Formwork's default heading styles | Only for styles the template lacks |
| Short code block kept together | `keepNext` under N lines, COD-09 | Always on |
| Image max width | Capped to text width, IMG-02 | Always on |
| Hyphenation | `typography.hyphenation`, TYP-05, `settings.xml` | Per variant, off by default |
| Proofing language | `set_language`, TPL-14, `template/props.rs` | Only when the document sets `lang`, and only in `w:docDefaults` (see 6.2) |
| TOC depth | Body TOC `\o "1-3"` (`TOC_DEPTH`); template TOC keeps its own `\o` (TPL-10) | Fixed |
| Missing styles and table style | TPL-15 defaults | Only for styles the template lacks |
| Learn styles from samples | `styles_from_samples`, TPL-16 | Can already move a sample's `pageBreakBefore` or `widowControl` into its style (`template/learn.rs` PPR list) |

## 2. Proofs

A Markdown file with two tables and three `# H1` was converted by the installed 3.0.2 CLI with the built-in `default` profile, then patched with Python (`zipfile`). Word opened each file from `word-export` by JXA in the background, alerts off. It saved a PDF **with no field update and no re-save**, then closed the document and quit Word (Word was not running before). `word-export` is empty again. LibreOffice ran headless with a private profile. PDF → PNG at 45 dpi with `pdftoppm`.

| Shot | XML in the body tables or styles | Word | LibreOffice |
|---|---|---|---|
| `00-today-toc-page-*` | Today: `<w:p><w:r><w:br w:type="page"/></w:r></w:p>` after the TOC | Body on a new page | Same |
| `01-today-tables-*` | Today (section 1) | Full width, equal columns | Same |
| `02-auto-widths-*` | `tblW w:w="0" type="auto"` + every `tcW w:w="0" type="auto"`, equal `gridCol` | **Fits the content** (Word computes it on open) | **Ignored**: full width, equal columns |
| `03-grid-estimate-*` | `tblW auto` + `gridCol` and `tcW dxa` estimated from text length | Follows the estimate (not a true fit: Description wraps) | Follows the estimate |
| `03-grid-estimate-too-narrow-libreoffice` | Same, estimate at 110 twips/char | n/a | "Key" breaks as "Ke/y", "Speed" as "Spee/d" |
| `04-hybrid-*` | `tblW auto` + `tcW auto` + estimated `gridCol` | **True fit** (ignores the grid) | Follows the estimate, close to Word |
| `05-h1-break-output-*` | `<w:pageBreakBefore/>` added to the `Heading1` style of the **output** `styles.xml` | Each H1 on a new page (5 pages) | Same (5 pages) |
| `06-h1-break-baked-*` | Same rule put into a **copy of the template**, then `profile new` + `convert` (3.0.2, isolated `FORMWORK_HOME`) | Same 5 pages | Same |

What this shows:
- Word honours style-level and table-level settings on open, autofit included. It needs no re-save and no field update.
- LibreOffice honours style-level settings and `gridCol`. It does not run autofit on DOCX import.
- In 05, the existing TOC break paragraph comes right before an H1 that now has `pageBreakBefore`. Neither engine adds a blank page.
- In 06, today's engine already does the right thing with a baked template. TPL-18 sees that the first body style starts a page and writes one page break instead of two. R4 works today for style-level rules.
- `w:cantSplit` was patched too, but the rows were too short to show anything, so I claim nothing from it.

## 3. Catalogue

Levels: **S** = style in `styles.xml` (reaches every paragraph of that style, template content included) · **D** = `settings.xml` or `w:docDefaults` (whole document) · **E** = elements Formwork writes in the body (`document.xml`, body only). Only S and D can be baked (R4).

### 3.1 The user's three examples

**A. Tables fit their content.** `layout.tables.width: content | page` (page = today).
- XML (E): `w:tblW w:w="0" w:type="auto"`, `w:tcW w:w="0" w:type="auto"` per cell, `w:tblLayout autofit`, and a `w:gridCol` estimate per column. A nested table keeps its `w:tblInd`.
- The estimate, for LibreOffice and as Word's first guess: per column, the widest of (longest word, header text, longest cell text capped at a share of the width), at about 150 twips per character plus 300 for padding and borders. Scale to the text width when the sum is larger, taking from the widest columns first. Spans (`gridSpan`) spread over their columns. With no font metrics, it is approximate. A bold header in a wide font can wrap in LibreOffice (shot 03, narrow).
- Detect: tables are written by Formwork, so the template's styles have no say. The only signal is the template's own sample tables in the replaced body. Report "content" when they use `tblW auto`, "page" when `pct`/`dxa`. TPL-16 already reads those samples.
- Honoured: Word yes, by itself. LibreOffice only through our grid.
- Where: `fn table` in `write.rs`, conversion time only. A table style cannot carry cell widths, so this cannot be baked.
- Risks: no effect on the round trip, since TBL-06 drops widths and source reuse compares models. The version table and the template's own tables are never touched. No content is lost.

**B. Page break after the TOC.** Exists (TPL-18). The gap is the UI: the app does not show `options.page_break_after_toc`. Show it in the new tab, and keep it in `options` so no migration is needed. Detection exists (`follows_toc`). Bake: a `w:br type="page"` after the template TOC, which is template content, so not a style. Skip baking it.

**C. Page break before heading levels.** `layout.headings.page_break_before: [1]`.
- XML (S): `<w:pageBreakBefore/>` in the heading style's `w:pPr`, in schema order after `w:keepLines` (`PPR_ORDER` in `template/learn.rs`). A level the profile turns **off** gets `<w:pageBreakBefore w:val="0"/>`.
- Why style-level and not on each paragraph: the reader turns a paragraph-level `pageBreakBefore` into `Block::PageBreak` (`read/inline.rs:234`). Every H1 would come back with a `<!-- pagebreak -->`. A style-level break produces no block. TPL-18's `remove_breaks` already reads it from the styles, so the round trip stays clean.
- Detect: `read::Styles` resolves the `basedOn` chain (`starts_page` in `toc_break.rs` does this already). Run it after style learning, since TPL-16 can move a sample's break into the style.
- Honoured: Word and LibreOffice, no layout needed (shots 05, 06).
- Where: after `learn_styles` and `headings::extend`, before `toc_break::add_breaks`, so TPL-18 sees the new style and skips its own break. Can be baked.
- Risks: (1) `basedOn`. A template whose `Heading 2` is based on `Heading 1` would inherit the break, so write `w:val="0"` on derived heading styles not chosen. (2) HDG-08: deeper levels copy `Heading k`. Apply after `extend`, so a break on level k does not spread to k+1…6. (3) A style used outside the body (a cover title in `Heading 1`) gets the break too. Detection lists those paragraphs, and the editor warns.

### 3.2 Other candidates

| Rule | XML | Lvl | Detect | Word / LO alone | Bake | Cost, risk | Verdict |
|---|---|---|---|---|---|---|---|
| Rows do not split across pages | `<w:trPr><w:cantSplit/>` on body rows | E | Sample tables | Yes / yes (known; not shown here). A row taller than a page: check both | No | Cheap, safe | **V4** |
| Keep heading with next | `<w:keepNext/>` (+ `keepLines`) on heading styles | S | Style chain | Yes / yes | Yes | Cheap, safe | **V4** |
| Widow and orphan control | `<w:widowControl/>` in `pPrDefault`, `w:val="0"` for off | D | `docDefaults` + Normal chain | Yes / yes (LO maps it to 2-line widows and orphans) | Yes | Cheap. Write it explicitly: Word and the spec disagree on a missing value | **V4** |
| TOC levels | `\o "1-N"` in the TOC instruction + pre-filled entries to N | E (template TOC field) | Parse `\o` | Pre-fill shows N levels; Word updates on F9 / PDF | Yes (field code) | Cheap. Replaces `TOC_DEPTH`; the template TOC keeps its own depth unless set (TPL-10) | **V4** |
| Repeat header row | `w:tblHeader` | E | n/a | Yes / yes | n/a | Exists, always on | Nothing to do |
| Proofing language | `w:lang` in `docDefaults` **and** Normal | S/D | Normal chain, `docDefaults` | Yes / yes | Yes | Exists with a gap (6.2) | **Fix, not an override** |
| Hyphenation | `w:autoHyphenation` | D | settings | Yes / yes | Yes | Exists in `typography` | Keep there |
| Image max width, alignment | `wp:extent` cap at a % of the text width; `w:jc center` on image-only paragraphs | E | None (template has no images in the body) | Yes / yes | No | Cheap. Alignment is not read back, so it is harmless | Later |
| Table cell padding | `w:tblCellMar` in `w:tblPr` or the table style | E or S | Table style `tblCellMar` | Yes / yes | Yes (style) | Cheap | Later |
| Default borders when the table style has none | `w:tblBorders` on the profile table style | S | Style has `tblBorders` | Yes / yes | Yes | Medium: TBL-11 reads those borders | Later |
| Body first-line indent, justify, line spacing | `w:ind w:firstLine`, `w:jc both`, `w:spacing w:line` on the body style | S | Style chain | Yes / yes | Yes | **Risky**: the body role is often `Normal`, which the cover and tables inherit. Needs a separate body style | Later |
| Heading numbering on or off | Remove the heading style's `w:numPr` (or `numId 0`) | S | HDG-08 chain | Yes / yes | Yes | **Risky**: changes HDG-04, HDG-08 and TOC number display (TPL-16) | Later |
| Space before and after tables | No table property for inline tables; spacing on neighbour paragraphs or an empty paragraph | E | n/a | Yes / yes | No | Medium: empty paragraphs vs TXT-11 and TBL-10 | Later |
| Caption | `Caption` paragraph + `SEQ Figure` field from the image title | E | Caption style exists | Yes / yes | No | **Risky**: adds content; the reader must drop it via metadata, or it comes back as text | Later, with a pitfall |
| Update fields on open | `<w:updateFields w:val="true"/>` | D | settings | Word asks a question on every open (FLD-01); LO ignores it | Yes | Would block background Word. Not tested on purpose | **Never** |
| "Break only if less than X cm left", keep a table on one page, fit an image in the space left | No OOXML | n/a | n/a | No | n/a | Needs a layout engine | **Never** |

## 4. Design

### 4.1 Profile format

```yaml
variants:
  fr:
    typography: { … }
    layout:                      # optional; an unset rule leaves the template as it is
      tables:
        width: content           # content | page   (page = 3.0 behaviour)
        split_rows: false        # false writes w:cantSplit on body rows
      headings:
        page_break_before: [1]   # levels; [] removes breaks the template has
        keep_with_next: true
      widow_control: true
      toc_levels: 3
```

- A `Layout` struct in `formwork-core` (`layout.rs`), the same shape as `Typography`: `#[serde(default)]`, every field `Option`, `skip_serializing_if = "Layout::is_unset"`, `enabled: bool` for the bypass. It goes in both `Variant` and `Profile`, and `ProfileFamily::profile(lang)` copies it, as it does `typography`.
- **Unset means "as the template"**, the opposite of typography, where unset means "language default". Every rule has three states: as the template, on, off. Off has to exist: some templates break before every H2 and the user wants that gone.
- **No format bump.** `Variant` has no `deny_unknown_fields`, so 3.0.x reads a profile with `layout:` and converts without the rules. A bump to 3 would make 3.0.x refuse the whole profile (`family.rs:385`). Known cost: a 3.0.x app that saves the profile drops `layout:`. That goes in the CHANGELOG.
- `layout` counts in the profile hash, as it should: previews made before a change show old output. Re-render them as after a template replace.
- `page_break_after_toc` stays in `options` (no migration). The tab shows it.

### 4.2 Detection (R2)

- `formwork_docx::template_layout(template, profile) -> LayoutReport`: for each rule, `template: on | off | unset | mixed`, `source` (style name, `docDefaults`, sample table, TOC field), and `outside_body`: template paragraphs outside the body that a style-level rule would reach (cover, TOC heading, version table).
- It works on the template **after** `ensure_styles_part` and `learn_styles`, as conversion sees it. Factor out the start of `markdown_to_docx` so both paths share it (principle 3).
- Ops: `template_layout(store, id, lang)`. `inspect` / `inspect_template` gain a `layout` section next to the proposed profile. `get_profile` gains `layout_report` per variant, as it carries `suggestions`. No new MCP tool.
- At conversion, a rule equal to what the template already does is a no-op: no duplicate element, no warning.

### 4.3 Applying

**Conversion time (recommended first).** In `template/convert.rs`, after `learn_styles` and `headings::extend` and before `toc_break::add_breaks`: patch the output's `styles.xml` and `settings.xml` (S, D). The writer gets the E rules through a small `LayoutRules` passed to `write_body`, as the typographer is. The profile's template never changes. Pros: non-destructive; it survives an org template update and a "Replace template"; it is the only option for table rules. Cons: a document edited later in Word keeps the rules only in its own styles, which is fine.

**Bake into the template (R4, later).** `profile template bake <id> [--lang] [--dry-run] [-o fixed.docx]`. It writes the S and D rules into a copy of the template's `styles.xml` / `settings.xml`, then goes through the existing replace-template path (TPL-15, previews dropped, report). A styles-only change finds every field, so the report should be empty. The baked keys leave `layout:`, since detection now sees them. E rules stay in the profile, and the dialog names them. With `-o`, nothing is installed. It writes a fixed `.docx` for the template's owner, which is the "fix it at the source" path. Undo: the app keeps it a draft until Save, and offers "save a copy of the current template" first (on by default). No in-package backup: it would grow every package and complicate the hash.

**Why conversion time first:** it covers all rules, and table width, the first thing the user asked for, is table-level. It has no undo problem. Bake reuses the same patch functions later, so it adds little code.

### 4.4 Per-conversion toggle (R1)

| Option | For | Against |
|---|---|---|
| No toggle, profile only | Same profile, same output; nothing to explain | No quick "without" check |
| CLI `--layout off`, MCP `layout: false`, `layout.enabled: false` (the typography pattern) | Precedent, a few lines in ops (`skip_layout` next to `skip_typography`), useful to debug a template | One more flag |
| Front matter `formwork: { layout: … }` | Per document | The Markdown then shapes the layout, against "the template wins"; it opens rule-by-rule overrides |
| App switch on the work screen | Visible | Clutters the Convert screen; users forget it, and outputs differ silently |

**Recommendation:** the typography pattern, with no app switch and no front matter key. The app uses the profile; anyone who wants a variant without the rules turns them off in the editor.

### 4.5 App: "Mise en page" tab

Next to Typographie in the editor (`LayoutTab.svelte`, the same draft and VariantSwitch as `TypographyTab.svelte`). One row per rule:
- a three-way choice: "Comme le modèle" (default) · Oui · Non. Table width: "Comme aujourd'hui (pleine largeur)" · "Ajuster au contenu";
- a chip from the report: "Le modèle le fait déjà · style Titre 1". When the template already does what the choice asks, the row is marked redundant ("sans effet"), not disabled, so the user can still force "Non";
- a warning line when a style-level rule reaches content outside the body ("Le titre de la page de garde utilise aussi Titre 1");
- "Saut de page après la table des matières" (`page_break_after_toc`), with its own detection;
- later: "Intégrer au modèle…" (bake dialog: the list of style and settings changes, the rules that cannot be baked, "Enregistrer une copie du modèle actuel", "Exporter le modèle corrigé…").

A live sample is not worth it here: the preview pages (D11) show the result after a re-render.

### 4.6 CLI and MCP

- CLI: `convert --layout on|off`; `profile show` prints `layout`; `profile save` accepts a `layout` settings part (the partial-save rule of §12 already covers new parts); `inspect` and `profile show --layout-report` print the report. Later: `profile template bake`.
- MCP: `convert_markdown.layout?`; `save_profile` mapping accepts `layout`; `get_profile` / `inspect_template` return the report; `guide.md` gets a line (its test checks options and keys). Later: `bake_template` (18 tools).
- SPEC: §6.1 YAML, a new §7.2 "Layout", §10 detection, §12, §13, §14 Profiles.

### 4.7 Tests and pitfalls

New section **LAY** in PITFALLS:
- LAY-01 → A break written on each paragraph comes back as `<!-- pagebreak -->`. Rule: page breaks and keep rules go on styles, never on generated paragraphs.
- LAY-02 → A style rule reaches template content (cover title in Heading 1). Rule: allowed, reported by detection and `inspect`, with no warning at conversion.
- LAY-03 → `basedOn` inheritance spreads a rule to derived styles, and HDG-08 copies it to deeper levels. Rule: apply after `extend`; write `w:val="0"` on derived heading styles not chosen.
- LAY-04 → LibreOffice ignores autofit (shot 02). Rule: `width: content` writes `tcW auto` for Word and an estimated grid for LibreOffice.
- LAY-05 → A rule the template already has. Rule: no-op, no duplicate element.
- LAY-09 (with bake) → Table rules cannot be baked. Rule: they stay in the profile, and the report names them.

Fixtures, added to `template/synthetic.rs`: H1 with `pageBreakBefore`; H2 based on H1; a cover paragraph in Heading 1; sample tables with `tblW auto`; `widowControl w:val="0"` in `docDefaults`. Round-trip tests: `layout` on, MD → DOCX → MD gives the same Markdown (no `<!-- pagebreak -->`). Schema check (CI) on the patched parts. Add a LibreOffice check of a content-width table to `scripts/libreoffice-check.sh`.

### 4.8 Size

Estimates in agent-days, including SPEC, PITFALLS and tests.

| WP | Owns | Content | Est. | When |
|---|---|---|---|---|
| L1 | `crates/core` (layout.rs), `crates/docx` (write, convert, styles patch) | `Layout` record, conversion-time rules: table width + grid estimate, split rows, heading breaks, keep with next, widows, TOC levels | 4 | V4 |
| L2 | `crates/docx` (template/), `crates/ops` | `template_layout` report, shared preparation with convert, ops function | 2 | V4 |
| L3 | `crates/cli`, `guide.md`, ops convert | `--layout`, MCP args, save part, report in inspect / get_profile | 1 | V4 |
| L4 | `app/` | Mise en page tab, chips, warnings, `page_break_after_toc` row | 3 | V4 |
| L5 | docx, ops, cli, app | Bake: patch reuse, replace-template path, export fixed template, dialog | 3 | After V4 |
| L6 | docx | Second wave: image width and alignment, cell padding, borders, body indent / justify / spacing (needs a body style), heading numbering | 4+ | Later |

L1 and L2 can run in parallel once the `Layout` type is agreed (a WP-00-style contract). L3 and L4 follow. V4 total: about 10 agent-days, plus the gate.

## 5. Order of operations in `markdown_to_docx` (for L1)

`ensure_styles_part` → `learn_styles` (TPL-16) → `headings::extend` (HDG-08) → **apply S and D layout rules** → `toc_break::add_breaks` (reads styles, TPL-18) → `write_body` (**E rules**) → fill → TOC rebuild (**TOC levels**) → metadata → hyphenation. With `layout.enabled: false` or `--layout off`, every step in bold is skipped and the template stays as it is.

## 6. Side findings (bugs in 3.0.2, outside this feature)

1. **Pre-filled TOC entries of numbered headings.** `toc_paragraphs` (`write.rs:169`) writes `1.<w:tab/>Introduction<w:tab/>PAGEREF`, but the paragraph only has the right-aligned dot-leader tab. The first tab jumps to the right margin: dots run between the number and the title, and the page number wraps to a second line. Word and LibreOffice both show this until the TOC is updated (shot `00-today-toc-page-*`). PDFs hide it because both engines update the TOC (PDF-03), but a user who opens the DOCX sees it. Fix: a left tab stop after the number (TOC level indent + about 440 twips), as Word writes.
2. **Proofing language (TPL-14).** `set_language` only sets `w:docDefaults`, and only when the document has `lang`. Word users set the language on `Normal` (SPEC §6.1 says so), and `Normal`'s `w:lang` wins over the defaults. So an English document from a French template stays French for the spell checker. Fix: set it on `Normal` too, and fall back to the variant language.

## 7. Open questions for the user

1. **Should `width: content` become the default for new profiles, or stay opt-in?** I recommend opt-in per profile: existing outputs do not change, and the LibreOffice estimate is approximate.
2. **Should the app have a per-conversion switch?** I recommend no. Use the CLI `--layout off` and MCP `layout: false` only, and turn rules off in the profile.
3. **Should a style-level rule apply when the template uses that style outside the body (cover)?** I recommend yes, with a warning in the editor and in `inspect`. A per-paragraph workaround would break the round trip (LAY-01).
4. **Bake into template in V4 or after?** I recommend after. Ship conversion-time rules and detection first, then bake, which reuses the same patch code, with "export fixed template" as its main use.
5. **Which rules belong in V4?** I recommend table width, split rows, heading page breaks, keep with next, widows, TOC levels, and the `page_break_after_toc` row. Body indent, justification, spacing and heading numbering wait: they need a separate body style and touch HDG-04 and HDG-08.
6. **Fix the two side findings (section 6) in a 3.0.3 patch, before V4?** I recommend yes. Both are small, and the TOC one shows in every numbered template.

## 8. User decisions (2026-11-23)

1. Table width `content` is the **default** for every profile, existing ones included (V4 is a major version; the CHANGELOG says so). `page` stays available per profile.
2. No per-conversion switch in the app; CLI `--layout off` and MCP `layout: false` only.
3. Style-level rules also reach template content using that style (cover), with a warning in the editor and in `inspect`.
4. "Bake into the template" is part of V4, as one of its last work packages.
5. V4 rules: table width, split rows, heading page breaks, keep with next, widows, TOC levels, and the `page_break_after_toc` row.
6. The two side findings (§6) go into 3.0.3.

Open check for L1: whether a table style can carry an automatic width (`w:tblW type="auto"` and `w:tblLayout` in the style's `w:tblPr`) that Word and LibreOffice apply to tables using it. If they do, bake (L5) writes it into the profile's table style and detection reads it from there; cell widths still come from Formwork.
