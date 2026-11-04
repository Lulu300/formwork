# FIX-4 — Page break after the TOC

Goal: the body starts on a new page after the table of contents, as company documents do, unless the profile turns it off.

Read: SPEC §6.1, §7, §8, §10 · PITFALLS TPL-09, TPL-10, BRK-* · `crates/docx/src/template/convert.rs` (`place_toc`, body range), `crates/docx/src/template/toc.rs`, the page break handling in `crates/docx/src/write.rs` and `crates/docx/src/read/`
Owns: `crates/docx/src/template/**`, page-break reading in `crates/docx/src/read/**`, `crates/docx/tests/**` (new tests only), SPEC §6.1 (`options` example) and §7, PITFALLS TPL rows

## Context

The user's template has its TOC, then empty paragraphs and a page break, then sample content. With `body.start: after-toc`, Formwork replaces everything after the TOC with the body (TPL-09), so the page break goes too. The first heading then shares the TOC page.

The coordinator added `Options::page_break_after_toc: Option<bool>` (unset means `true`) and its front matter key before you start.

## Deliver

- **Writing (new TPL-18).** When the option is not `false`, the body starts on a new page after the TOC:
  - **Template TOC.** When the body starts right after the template TOC (`after-toc`, or a body marker whose only content between the TOC and itself is empty paragraphs), the body starts with a page break.
  - **Body TOC.** When the TOC comes from the body (`toc: true`, or `<!-- toc -->` in the Markdown), a page break follows it.
  - **No double break.** No break is added when the next content already starts a new page: a `<!-- pagebreak -->` right after the TOC, a page break or section break in the template right after the TOC, or a first body paragraph whose style (after style learning) has `w:pageBreakBefore`.
  - With `false`, output is as today.
- **Reading.** A page break that Formwork would add with the option on (the first body block right after the TOC) is not read back as `<!-- pagebreak -->`, so MD → DOCX → MD stays identical. Other page breaks read as today.
- **Docs.** New TPL-18 row, the option in the SPEC §6.1 `options` example, and SPEC §7 if it lists page breaks.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- Synthetic templates cover each case; content is synthetic, never from `samples/`. Tests named after TPL-18:
  - a template TOC followed by sample content gets one page break before the body;
  - a body TOC (`toc: true`) gets one page break after it;
  - no double break with an explicit `<!-- pagebreak -->`, a template break after the TOC, or a `Heading 1` with `w:pageBreakBefore`;
  - `page_break_after_toc: false` in the profile or the front matter gives no added break;
  - no TOC means no added break.
- The MD → DOCX → MD round trip tests still pass, and a round trip with a TOC adds no `<!-- pagebreak -->`.
- **Real template check.** Convert a Markdown file locally with `samples/*.docx`. Report only general findings, for example "body starts on page N after the TOC". Never commit, copy or quote the template's content.

## Out of scope

- Breaks before or after the cover page, and section breaks.
- The TOC depth and TOC entry rendering.
