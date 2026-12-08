# FIX-43: gate 4.4 notes and the undeclared XPath prefix (Opus)

Goal: close the eight small notes left by the 4.4 gate review, so that 4.4.1 ships them.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/work/STATUS.md`, "Gate 4.4 notes" and the XPath item under "Later": they are the source of this brief;
- `docs/pitfalls/TPL.md`: TPL-14, TPL-23, TPL-27, TPL-28; `docs/pitfalls/LST.md` and `docs/pitfalls/TXT.md` TXT-11, for item 2 only;
- `docs/spec/mcp.md` (`check_template`, `document_info`, `add_variant`) and `docs/spec/cli.md` (`variant add`, `template check`);
- only the code each item names.

Owns:
- `crates/core`, `crates/docx`, `crates/ops`, `crates/cli` (including `src/mcp/`), only for the items below, with their tests;
- the message catalog entries a new warning needs;
- `docs/spec/cli.md`, `mcp.md`, `docs/pitfalls/TPL.md`, `docs/pitfalls/LST.md`, `crates/cli/src/mcp/guide.md`, for the items below.

Not `app/`, README, GUIDE or CHANGELOG: WP-104 writes the user docs from your changelog lines.

User decisions:
- 2026-12-08, the phase: "Peux-tu s'il te plaît lancer la prochaine phase, qui normalement doit mener une version 4.4.1".
- 2026-12-08, on the XPath prefix item, the user picked "Avertir à l'inspection (Recommandé)": warn at template inspection; the user's file is not changed.
- 2026-12-08: 4.4.1 may be published as soon as FIX-43 and WP-104 are merged and CI on three systems and the installers are green.

## Deliver

1. **TPL-14 at `variant add --template`.** `crates/ops/src/variants.rs`: a variant added with its own template (CLI `variant add --template`, MCP `add_variant`, the app's add language with a file) runs the same proofing-language check as `profile new` and a replace, and returns `TPL-14.other-languages` in its warnings. Reuse the existing check; do not write a second one.
2. **Stray empty bullet.** In a Formwork DOCX, an empty bullet typed in Word just before a sub-item comes back as an empty `-` item (`crates/docx/src/read/inline.rs`). Read it as Markdown would show the Word list: the sub-item under the previous item, or at the empty item's level when there is none. Nothing with text is ever dropped (TXT-11). Keep FIX-40's rule for an empty numbered paragraph whose content follows inside it (LST-04).
3. **`PreparedMarkdown::check`** (`crates/docx/src/template/convert.rs`) panics unless built with `prepare_markdown_for_check`. Return an error instead, or make the wrong use impossible by the type; pick the simpler.
4. **"sets nothing" error** (`crates/core/src/family.rs`): list every variant setting key, `align_proofing` included. Derive the list from one place if that stays simple, so the next key cannot be forgotten.
5. **MCP `check_template` description**: name the TPL-14 problem (styles in another proofing language, fixed by `align_proofing`). Check `add_variant`, `save_profile` and the replace tool descriptions say the same where they return it.
6. **One `MEGABYTE` constant** in `formwork-core`, used by `core/archive.rs`, `core/family.rs`, `docx/package.rs`, `ops/bundles.rs` and the test modules that define or write out `1024 * 1024`.
7. **Language with region.** `info` and MCP `document_info` give `fr-FR` for a Formwork DOCX; variant keys are `fr`. Say in the `document_info` description, `docs/spec/mcp.md` and `crates/cli/src/mcp/guide.md` that clients compare the primary subtag with variant keys. No output change.
8. **Undeclared XPath prefix.** A content control binding (`w:dataBinding`) whose `w:xpath` uses a prefix that `w:prefixMappings` does not declare gives documents that LibreOffice before 24.2 cannot open (found in FIX-38). Template inspection (`inspect`, `profile new`, `check_template`, replace, `variant add` with a template) warns once per template, naming the control (title or tag) and the prefix. Formwork does not change the binding. New pitfall ID `TPL-30` in `docs/pitfalls/TPL.md`, unless an existing ID fits better; say which in the report.

## Tests

In the existing test binaries:
- `variant add` with a template whose heading style is in English for a French variant returns TPL-14;
- a Formwork DOCX with an empty bullet before a sub-item reads back without an empty item, and its text is all there;
- `check` without the right preparation returns an error, no panic;
- the "sets nothing" message names `align_proofing`;
- a template with an undeclared XPath prefix warns TPL-30 at inspect; the SharePoint fixture (prefixes declared) stays silent.

## Acceptance

- "Done means" passes.
- No real organization name; never read `samples/`.
- Branch `fix/43-gate-notes` from `main`, in `../md2docx-fix43`.
- Report in at most 15 lines: what changed per item, the changelog lines (Added, Changed, Fixed; written for users), test results and what you cleaned up.
