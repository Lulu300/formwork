# FIX-29 — Whole-app verification findings (4.1)

Goal: fix the five should-fix items and four nits found by the whole-app verification of the 4.1 theme work (WP-66 and WP-67), so the app is ready for the 4.1 gate.

Read:
- AGENTS.md;
- `docs/work/V4.md` (V4-D10 to V4-D12), `docs/work/archive/WP-56.md` §1, `docs/work/archive/WP-66.md`, `docs/work/archive/WP-67.md`;
- the verification report: `<scratchpad>/app41-verify.md`, with its screenshots in `scratchpad/app41v/shots/` (the report names the file for each finding). The report covers main at 33506b0; line numbers may have moved.

Owns:
- `app/src/` (screens, components, i18n) and `app/src-tauri/src/`;
- `crates/ops/src/document.rs` (`form`) and `crates/ops/src/convert.rs` (warning wording only);
- `crates/core/src/theme.rs` (unknown keys of nested records);
- tests;
- `docs/PITFALLS.md` if a row changes;
- one line per user-visible fix under `[Unreleased]` in `CHANGELOG.md`.

## Deliver

Should-fix:
1. **S1. The Apparence tab must not make the page scroll.** Give the `sr-only` spans a positioned ancestor (or label the switch another way). After the fix, every screen's `document.scrollingElement.scrollHeight` equals the viewport height at 900×600 (100 % and 120 %) and 1280×800.
2. **S2. A built-in theme follows the language the picker shows.** Send `lang` with `{ theme }`, the same way a profile conversion does (detected or chosen). Expected: French typography and French theme texts for a French document, `<html lang="fr">`, and the language in the result and history. The recent list shows a readable language label, never `UND`.
3. **S3. A theme-only profile shows its form fields.** `form` must also return fields with no `target` when the output is a theme (WP-56 §1: same form, target ignored), and their values must reach the theme PDF and page. A Word output must keep today's behaviour.
4. **S4. The new-theme preview works before a name is typed.** Use the draft id (`formwork-draft`) before any `is_installed` check, or skip that check for a draft.
5. **S5. Unknown keys in nested theme records survive a save.** `html`, `fonts`, `toc`, `custom` and any other nested record keep keys they do not know, with the same SMP-04 warning as the top level. Test each record.

Nits:
6. **N1.** The delete dialog counts only the languages that have a Word template; a theme-only profile says it has none.
7. **N2.** The pinned folder header shows only formats the pinned profile or theme can make.
8. **N3.** The PDF source switch goes back to its default when the variant's outputs change (for example a Word template added to a language), not only when the profile id or language changes. A choice the user made on this screen for the same outputs stays.
9. **N4.** Theme outputs use theme wording: no "Le modèle ne nomme pas de police…" warning when there is no DOCX (in the app and the CLI), and the D18 dialog names the web page as a page, not "Document créé".

## Acceptance

- Each item has a test where the logic allows (vitest for the screens, Rust for ops and core). S1 is checked by measuring the scroll height (headless WebKit or the existing snap tools, offscreen, with a Tauri IPC mock and synthetic data).
- Screenshots of S1, S2, S3, S4 and N3 after the fix, at 900×600 and 1280×800, light and dark, in your scratchpad folder.
- The "Done means" checks pass, with `cargo test --workspace`, `scripts/libreoffice-check.sh`, `scripts/schema-check.sh`, `npm run check` and vitest.
- The CI pushed for your branch is green on Linux (linux and app jobs).
- Never read `samples/`. Never touch the installed app or the real Formwork folder (temporary `FORMWORK_HOME`). Never start Word or let a conversion fall back to Word. Never open a browser tab on the user's screen.
- Branch `fix/29-app-verify` from main, in its own worktree `../md2docx-fix29`. Clean up per Disk hygiene. No VMs, no `docker` commands, no `rustup`.
