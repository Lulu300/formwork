# FIX-37: 4.2 gate findings (Sonnet)

Goal: fix what the 4.2 gate review found, so that 4.2.0 can be tagged.

Read:
- AGENTS.md;
- `docs/pitfalls/SMP.md`: SMP-04, SMP-19, SMP-20;
- `docs/spec/mcp.md`, the "4.2 changes" paragraph, and the `profile variant add` part of `docs/spec/cli.md`;
- the code named below, and its tests.

Owns:
- `crates/html-writer/**`, `crates/typst-writer/**`, `crates/ops/**`, `crates/cli/**` (only for the items below) and their tests;
- `docs/spec/mcp.md` and `docs/spec/cli.md`, for the items below.

Not `CHANGELOG.md`, the README or the GUIDE: WP-90 owns them at the same time. Give the changelog lines in your report.

## Deliver

1. **Blocker: HTML injection through theme words.** At `crates/html-writer/src/writer.rs:877-888`, the `footnotes` and `back-to-text` words go into `aria-label` attributes unescaped. A profile now sets them. Escape them as the TOC title is escaped. Check every other place where a theme word or a theme text reaches HTML or Typst unescaped.
2. **Blocker: a variant's theme override saved through MCP replaces the installed one** (`VariantSettings::apply`, `crates/core/src/family.rs:461`, with `VariantTheme::over`). `save_profile {lang, mapping: {theme: {typography: null}}}` drops the variant's texts and words with no warning. Keep the replace behaviour, which the app relies on, and say it plainly:
   - in `docs/spec/mcp.md`: a variant's `theme` override replaces the installed one, except its unknown keys; to change one key, read the override with `get_profile` and send it back whole;
   - in the `save_profile` tool description and in `crates/cli/src/mcp/guide.md` where it talks about overrides.
   Do not change `crates/core`.
3. **`profile variant add --copy <lang>`** (and MCP `add_variant`) copies the source's theme texts and words into the new language, so a German document shows English words with no SMP-19. Do as the app does (`withoutTexts`): the new language gets no texts and no words of its own and follows the family. Its typography is copied as today. Update `docs/spec/cli.md` if it says otherwise.
4. **SMP-19 completeness.** The Typst writer's list of fallback words misses nested alerts and always lists Page and Of, even when no page number shows. Make the list name exactly the words the output shows in English.
5. **One SMP-19 per conversion.** `--to pdf,html` gives two SMP-19 warnings, one per writer. Merge them into one if it can be done in `crates/ops` without new public types. If it cannot, leave it and say why.

## Tests

In each crate's existing test binary:
- a word with `"`, `<` and `&` in the HTML endnotes;
- `variant add --copy` leaves the new language without texts or words;
- SMP-19 for a nested alert in a language without built-in words, and no Page or Of when no page number shows;
- one SMP-19 for `pdf,html`, if item 5 is done.

## Acceptance

- "Done means" passes.
- No real organization name; never read `samples/`.
- Branch `fix/37-gate-4-2` from `main`, in `../md2docx-fix37`.
- Report in at most 15 lines, with the changelog lines and what you cleaned up.
