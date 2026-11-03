# FIX-3 — Deep headings, code look, heading number default

Goal: Markdown headings deeper than the template's numbered headings look and number like the template; inline code and code blocks look clean when the template has no code styles; `strip_heading_numbers` follows the template by default.

Read: SPEC §6.1, §7, §10 · PITFALLS HDG-01…07, TPL-11, TPL-16 · `crates/docx/src/template/` (`convert.rs`, `learn.rs`, `toc.rs`), `crates/docx/src/write/styles.rs`, `crates/core/src/profile.rs` (`Options`)
Owns: `crates/docx/src/template/**`, `crates/docx/src/write/styles.rs`, the doc comment of `Options::strip_heading_numbers` in `crates/core/src/profile.rs`, `crates/docx/tests/**` (new tests only), SPEC §7 and the `options` example in §6.1, PITFALLS HDG and TPL rows

## Context

The user's real template numbers `Heading 1`…`4` from one list, after style learning (TPL-16). That list defines 9 levels (`1.`, `1.1.`, … `1.1.1.1.1.`), but `Heading 5` and `Heading 6` are not linked to it. They keep Word's leftover look: another font, a theme color, 9 pt, no number. A `#####` heading therefore looks out of place. This is common: many templates style only the first 3 or 4 heading levels.

The template has no code styles, so Formwork adds its own `Code Char` and `Code Block`. `Code Char` has a gray run shading. In Word, run shading covers the whole line height, so inline code shows as a gray block in the middle of the text. Code block lines are flush with the edge of their shading.

`strip_heading_numbers` is off unless the profile sets it. With a numbering template, a Markdown heading `## 1.2 Scope` then gives `1.2. 1.2 Scope` (HDG-04).

## Deliver

- **Numbered heading chain.** Define it once and use it for both points below. It is the run of heading styles `Heading 1`…`Heading k` in the output, after learning, that are numbered from the same `numId`, at `ilvl` 0…k−1, starting at level 1. No numbered `Heading 1` means no chain.
- **Deep headings (new HDG-08).** When the body uses a heading level N with k < N ≤ 6, the output style for `Heading N` (the template's, or a new one when the template has none) gets:
  - **Look.** The paragraph and run properties of `Heading k`, except `w:numPr`, `w:outlineLvl` and `w:ind`. Its own `w:outlineLvl` is N−1.
  - **Number.** `w:numPr` with the chain's `numId` and `ilvl` N−1, when that level exists in the list and its format is not `none`. Otherwise no number.
  - **Indent.** The left indent of `Heading k` plus one step per level beyond k, where the step goes from `Heading k−1` to `Heading k` (0 when k = 1 or the step is negative), with the hanging or first-line indent of `Heading k`.
  - **Warning.** One HDG-08 warning per extended level, at conversion and in `inspect`: the level and the template level it copies.
  - Templates without a chain, and levels ≤ k, are unchanged. Only the output changes, never the template in the profile. The TOC numbers (`heading_numbers`) cover the extended levels.
- **Code look.** In the Formwork default styles (`write/styles.rs`), used only when the template has no such style:
  - **`Code Char`.** Monospace font and size as today, no shading, a muted text color (`A33A3A`).
  - **`Code Block`.** Keep the light fill. Add inner padding with left, right, top and bottom borders in the fill color, so consecutive lines form one padded box with no line between them. Add space before and after the box, not between its lines.
  - Reading back still detects both styles. Code highlighting colors are unchanged.
- **`strip_heading_numbers` default (HDG-04).** Unset means on when the output has a numbered heading chain, off otherwise. An explicit `true` or `false` in the profile or front matter wins. Decide it after style learning, before the body is written. Update the `Options` doc comment, SPEC and HDG-04.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- A synthetic template covers each case. Its content is synthetic, never from `samples/`.
  - **Template:** `Heading 1`…`4` numbered from one 9-level list, with indents that grow by level; `Heading 5` present with an unrelated look; `Heading 6` absent.
  - **Tests**, named after their pitfall ID:
    - HDG-08: `#####` and `######` get the look of `Heading 4`, `ilvl` 4 and 5, the extrapolated indent, and one warning each; a list with only 4 levels gives unnumbered deep headings; a template without a chain is unchanged and silent;
    - HDG-04: unset strips with a chain and keeps without one; explicit values win;
    - code styles: `Code Char` has no `w:shd`; `Code Block` has the four fill-colored borders and contextual spacing.
- The MD → DOCX → MD round trip test still passes: `#####` comes back as `#####`.
- **Real template check.** Convert a Markdown file with H1…H6, inline code and a code block with `samples/*.docx` locally. Report only general findings, for example "H5 and H6 numbered at levels 5 and 6". Never commit, copy or quote the template's content.

## Out of scope

- Heading levels 7–9 (Markdown has none).
- Changing a template's own code styles, or code highlighting.
- Changing the TOC depth (`\o "1-3"`).
