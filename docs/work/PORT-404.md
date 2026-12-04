# PORT-404: bring 4.0.2 to 4.0.4 into main (4.1)

## Goal

`main` (4.1: themes, WP-52, WP-59, FIX-24, FIX-25, FIX-29, the WP-69 torture corpus) gets everything released on `release/4.0` since the branches split. That is:
- 4.0.2: FIX-27 (clearer failures after a replace, TPL-21) and FIX-28 (`M$` amounts);
- 4.0.3: FIX-32 (`.dotx` output declared as a document);
- 4.0.4: WP-70 (fields across languages), WP-71 (natural dates, Markdown starter), WP-72 (title and history both ways), WP-73 (CLI and MCP help in Settings), and fix/404-batch.

After the merge, `main` behaves as 4.0.4 does for all of these, and as 4.1 does for everything else.

## Context

- The coordinator's earlier notes for PORT-4.0.2 (STATUS) still apply:
  - TPL-21 also on `add_word_template` and `add_variant --template`;
  - `replaceSummary` counts `report.disabled`;
  - remove the two MTH-01 `known` lines of `tests/fixtures/torture/fw-math-dollars-known.expect`. FIX-28 fixes them, and the torture test fails until they are gone.
- A trial merge on 2026-12-04 conflicts in about 40 files: CHANGELOG, SPEC, GUIDE, PITFALLS, the app's profile editor and Settings, i18n, ops templates, variants, convert, document and previews, core family, front_matter, message and profile, the docx template code, CLI main, the MCP tools and guide, and their tests.

Read:
- AGENTS.md;
- SPEC §6, §6.1, §6.2, §10 and §14 on both branches;
- `git log origin/main..origin/release/4.0`;
- the briefs FIX-27, FIX-28, FIX-32 and WP-70 to WP-73 (on `release/4.0`);
- the 4.1 briefs WP-60 to WP-67, WP-52 and WP-59 (on `main`), enough to know what each side changed in the shared files.

## Owns

Everything the merge touches. This brief is a merge: resolve conflicts and fix the semantic overlaps. Do not add features.

## Deliver

1. **Merge, not rebase.** Run `git merge --no-ff origin/release/4.0` at tag `v4.0.4` into a branch `port/4.0.x` from `origin/main`, in worktree `../md2docx-port404`.
2. **Pitfall IDs collide.** FMT-10 is released in 4.0.4 as "`version` and the newest `history` entry disagree". On main it is "`formwork: pdf_engine: theme`", which is not released yet.
   - Give main's ID the next free FMT number.
   - Update the message keys, catalog, PITFALLS, SPEC, GUIDE, sidecars, `.expect` files and tests that use it.
   - Check every other ID added on either side for the same problem: TPL-21, TPL-22, the WRD-11 keys and the FMT-07 keys. Report the full list of IDs added on both sides.
3. **Semantic overlaps to resolve and test.**
   - **WP-70 position matching and `option_aliases` with 4.1 variants.** A variant may have a theme and no Word template (V4-D10 to D12, model B). Matching, aliases and TPL-20/22 apply only between Word templates; a theme-only variant must not be disabled or matched. Test it: add a theme-only language to a profile with a Word FR variant.
   - **WP-71's starter and `formwork new` with themes.** A variant without a Word template still gets a starter with its front matter (no cover fields): `title`, `date`, `version`, plus `history` if it has a version table. Test it.
   - **WP-72 history read-back and title.** These run only for DOCX. Check that the theme PDF and web page show the same version as the DOCX: the higher of the cover and history versions (the FMT-10 rule, renumbered or not). Check that the title from the H1 works in theme outputs.
   - **WP-73 Settings.** Merge with 4.1's Settings: section order, rail keys, i18n. Keep the six basic commands. If 4.1 added commands (themes), check that the help text and the agent instructions still describe the CLI correctly.
   - **FIX-32 (`declare_document`).** It must still run once, before `save`, for every DOCX path on main, including any path WP-52 (bake into the template) added. A baked template keeps its own content type when stored.
   - **WP-52 bake with WP-70 replace.** A replace after a bake must still report matched, disabled and TPL-21 fields.
   - **Torture corpus.** Run it. Remove the `known` lines that now pass: MTH-01 from FIX-28, plus any other the 4.0.x fixes made pass. Do not mark anything new as known: report new failures instead.
4. **CHANGELOG.** Add the 4.0.2, 4.0.3 and 4.0.4 sections with their release dates, below the unreleased 4.1 section, exactly as on `release/4.0`.
5. **Docs.** Keep both sides' SPEC, PITFALLS, GUIDE and MCP guide content. Where two texts describe the same thing, write one that is true for 4.1.

## Acceptance

- The Done-means checks pass: fmt, clippy `-D warnings` on the workspace including app/src-tauri, `cargo test --workspace` (the torture test included), `scripts/libreoffice-check.sh`, `scripts/schema-check.sh`, `npm ci && npm run check` and vitest.
- The new tests for the overlaps in 3 pass.
- `git diff origin/release/4.0 port/4.0.x -- <each 4.0.x test file>` shows that no 4.0.x test was dropped. Adapted tests are listed in the report.
- The CI pushed for the branch is green on Linux: ci.yml (linux, msrv, dependencies) and the app job of linux.yml.
- Hard rules:
  - Never read `samples/` or files outside the repo. Never touch the installed app or the real Formwork folder (use a temporary `FORMWORK_HOME`).
  - Never start Word, and never let a conversion fall back to Word.
  - Never open a browser tab.
  - No VMs, no `docker`, no `rustup`.
  - Never write a real organization name (Acme, Orbis, Globex are fine).
- Report in at most 15 lines:
  - the conflicts and how each group was resolved;
  - the ID changes;
  - the overlap tests;
  - the checks.
- Clean up per Disk hygiene.
