# FIX-1 — Template look and field detection

Goal: documents generated from a template whose look comes from direct formatting must look like the template, and `inspect` must propose better fields for signature tables.

Read: SPEC §6.1, §7, §10 · PITFALLS TPL-01…17, HDG-04 · `crates/docx/src/template/`, `write.rs` (`toc_entries_xml`, `toc_paragraphs`), `crates/core/src/profile.rs` (`Options`)
Owns: `crates/docx/src/template/**`, `toc_entries_xml` and `toc_paragraphs` in `crates/docx/src/write.rs`, `Options::styles_from_samples` in `crates/core/src/profile.rs`, `crates/docx/tests/**` (new tests only), SPEC §6.1 and §10, PITFALLS TPL rows

## Context

The user's real template takes its look from direct formatting on its sample paragraphs:

- **Heading styles.** The `Heading 1`…`4` styles use one font, the theme color and no numbering. The sample headings in the body override all of this: another font, their own colors, underline, indents, and a `w:numPr` that numbers them `1.`, `1.1.`, `1.1.1.`.
- **`Normal`.** The style uses a serif font. The sample "normal text" paragraph overrides it with a sans font at 11 pt.
- **TOC entries.** The `TOC 1`…`3` styles differ from the template's sample TOC entries, which also show the heading numbers.

Formwork applies styles only. The output therefore has unnumbered headings in the wrong fonts, and a TOC with no numbers.

## Deliver

- **Style learning (new TPL-16).** Option `options.styles_from_samples`, default `true`. The coordinator adds the field before you start.
  - **Sample paragraphs.** Read them from the template before the body is replaced: the body range that `body_range` removes, plus the entries of the template TOC.
  - **Source paragraph.** For each paragraph style used there (`Normal` when a paragraph has no `w:pStyle`), the first paragraph with text gives:
    - its direct paragraph properties: every `w:pPr` child except `w:pStyle`, `w:rPr`, `w:sectPr` and revision marks;
    - the run properties of its first run with text, except `w:rStyle`, `w:noProof` and `w:webHidden`.
  - **Merging into the style.** Each direct property replaces the style property with the same element name. All other style properties are kept.
  - **Scope.** Only the output document changes. The template stored in the profile is never modified.
  - **Numbering.** A `w:numPr` is copied only if its `numId` exists in `numbering.xml`.
  - **Reporting.** `inspect` emits one TPL-16 warning that names the styles it would change. Conversion stays silent.
- **TOC numbers.** When a heading style is numbered after learning, the TOC entries built by `toc_entries_xml` show the heading number, a tab, then the text, as Word does after an update. Compute the number from the level's `w:lvlText` with decimal counters. For other number formats, leave the number out (an F9 update in Word fills it). The contract signature is unchanged.
- **Row height (new TPL-17).** A table row where Formwork writes a field value or a version table row:
  - if its height rule is `exact`, it becomes `atLeast` with the same value, so text on two lines no longer touches the border;
  - every other row keeps its height.
- **`inspect` fields:**
  - **Name placeholders.** A name placeholder also takes the words right after it when they are `et rôle`, `et fonction`, `et titre`, `and role`, `and title` or `and position`. Example: `Prénom NOM et rôle` is one placeholder. The SPEC §6.1 example already uses this form.
  - **Labels from the cell above.** A placeholder that is the whole text of its table cell takes its label from the cell above it in the same grid column, when all of these hold:
    - that cell is not empty and has no placeholder;
    - the row above has no placeholder;
    - that cell does not span the full table width.
    Otherwise the current rule applies (same line, then the cell on the left). This gives signature columns keys such as `document-owner` and `approvers`, instead of `field` and the label of the next column.
  - **Fallback key.** A name placeholder with no label gets the key `name`, not `field`.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- A synthetic template reproduces each case. Its content is synthetic, never from `samples/`.
  - **Template structure:**
    - heading styles with plain formatting, and numbered sample headings carrying direct formatting;
    - a `Normal` sample with direct font and size;
    - TOC sample entries with direct formatting;
    - a signatures table with a header row (`Document owner | Approvers`) above `Firstname LASTNAME and role` cells in `exact` rows, beside a `Visa` column;
    - a version table with `exact` rows.
  - **Tests**, one per TPL ID and named after it:
    - learned style properties, numbering included;
    - an unknown `numId` is skipped;
    - the template bytes in the profile are unchanged;
    - TOC numbers;
    - rows changed to `atLeast` only where Formwork wrote;
    - placeholder and labels proposed by `inspect`.
  - With `styles_from_samples: false`, the output styles equal the template's.
- The MD → DOCX → MD round trip test still passes.
- **Real template check.** Run `inspect` and a conversion locally on `samples/*.docx`. Report only general findings, for example "headings numbered, 4 styles learned". Never commit, copy or quote the template's content.

## Out of scope

- Character styles, table styles, and learning from the cover page.
- Changing the template inside the profile file.
- Paragraph and run formatting in the generated body.
