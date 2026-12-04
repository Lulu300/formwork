# WP-49d — Formulas: docs, MCP guide, app switch and check (phase 16)

Goal: users and agents know how to write formulas and what to expect. The app can turn formulas off per profile, and `formwork check` honours that switch.

Read:
- AGENTS.md (with Disk hygiene and Private files);
- `docs/work/V4.md` (V4-D8);
- `docs/work/archive/WP-48-report.md`;
- the WP-49b review notes (L-a, L-d) in <scratchpad>/wp49b-review-notes.md;
- `crates/ops/src/document.rs` (`check_markdown`);
- `crates/cli/src/mcp/guide.md` and its tests;
- `docs/GUIDE.md` and the README;
- `app/src/lib/screens/profiles/**` (the Typography and Layout tabs, for the pattern);
- the i18n files.

Owns:
- `crates/ops/src/document.rs`, and its tests (`check` with a profile);
- `crates/cli/src/mcp/guide.md`, its test and the `check_markdown` tool description;
- `docs/GUIDE.md` (a "Formulas" section);
- the README (one feature line);
- `app/src/**` (the switch);
- the app tests;
- SPEC §14 (app) and §13 (MCP);
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Context

V4 phase 16, in parallel with WP-49c (the reader). WP-49b is merged: the `math` option exists (on by default, per variant and in front matter). Do not touch `crates/docx` or `crates/math`.

## Deliver

1. **`check` honours the profile's `math` switch (L-a).**
   - `ops::check_markdown` must resolve the profile the document would convert with, as `convert` does, and pass its `math` option, so that `formwork check` and MCP `check_markdown` give no MTH-02 when math is off.
   - Add tests: off by profile, off by front matter, on by default.
2. **MCP guide "Math" section:**
   - the syntax (`$…$`, `$$…$$`, ```` ```math ````);
   - what is supported, using a short list taken from the corpus;
   - what is refused: unknown commands, `\tag`, `\color`, macros. A refused formula stays as code, with MTH-02;
   - prices are not math;
   - math in titles and fields stays LaTeX text (MTH-04);
   - the `math: false` switch.

   Keep it short: the guide is read by agents before they write. Update its test.
3. **User GUIDE "Formulas" section,** with the same content for people, plus Word's limits (L-d):
   - Word's TOC update flattens heading equations and loses some symbols, such as the integral sign and the root;
   - a formula alone in a table cell is centred by Word;
   - function names such as `\sin x` show without a space in Word;
   - the LibreOffice rendering differs (fonts, limits), as WP-48 Q6 says.
4. **README:** one line in the features list.
5. **The app switch.** In the profile editor, a "Formules" row with an on/off switch per variant ("Écrire `$…$` comme des équations Word"), mapped to the variant's `math` option, in the most fitting tab (General, Typography or Layout; say which and why). It follows the draft and partial-save pattern and the small-window conventions. Add FR and EN strings and a vitest.
6. **SPEC** §13 (`check_markdown`) and §14 (the switch).

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run` and `cargo test -p formwork-app`.
- A manual check of the switch in the app: launch the release bundle in the background with `open -g -n --env FORMWORK_HOME=<mktemp -d -t formwork-XXXX>`, and drive it with `orca computer` in the background. Take a screenshot at 900 × 600 at 120 % and at 1200 × 680. No Word.
- The CI pushed for your branch is green on Linux. Quote the run.
- Never read `samples/`. Never write the user's real organization name anywhere.

## Out of scope

- The reader (WP-49c).
- Any change in `crates/docx` or `crates/math`.
