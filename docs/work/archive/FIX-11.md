# FIX-11 — Previews shipped with the built-in profile; immediate saves said in the editor

Goal: the built-in `default` profile shows its pages everywhere as soon as Formwork is installed, with no render on the user's machine. The profile editor says which actions save at once.

Read: AGENTS.md (with Disk hygiene) · `docs/work/archive/V3.md` (D11) · SPEC §6.1 (previews, the built-in profile) · `crates/core/src/family.rs` (`built_in_default`, `DEFAULT_PROFILE`, `DEFAULT_TEMPLATE`, `Previews`) · `crates/docx/tests/default_profile.rs` (the generator, `FORMWORK_REGENERATE=1`) · `crates/ops/src/previews.rs` (`render_preview`, `preview_files`, the cache of an uninstalled `default`) · `profiles/default/` · the profile editor in `app/src/lib/screens/profiles/**` · the phase 13 gate report `<scratchpad>/gate13-report.md` ("Remarks")
Owns: `profiles/default/` (new `previews/` folder); the built-in loading in `crates/core/src/family.rs`; `crates/ops/src/previews.rs`; the default-profile generator test and a check that the shipped previews match the profile; a script `scripts/default-previews.sh`; the editor texts and components that need the note; `app/src/lib/i18n/{en,fr}.json`; tests; SPEC §6.1; `docs/RELEASE.md` (one step); one line under `[Unreleased]` in `CHANGELOG.md`

## Context

At the phase 13 gate, the built-in `default` showed "Pas encore d'aperçu" in every list. Rendering needs Word or LibreOffice on the user's machine. The user decided on 2026-11-18 that Formwork ships the built-in profile with its previews already rendered, made by the maintainers whenever the built-in profile changes, so a new install or an update has them at once.

## Deliver

1. **Shipped previews.**
   - **Files:** `profiles/default/previews/en/` holds `previews.yaml` and the PNG pages, in the same format the package uses (WP-36).
   - **Hash:** the record names the profile hash it was rendered from.
   - **Built into the binary:** they are embedded with `include_bytes!`, next to the template, and `built_in_default()` carries them.
   - **When users see them:** an uninstalled `default` shows them through `preview_files` with no render. An installed `default` (a user's copy) keeps today's rule: its own previews or none.
2. **Regeneration.**
   - **Script:** `scripts/default-previews.sh` renders the built-in profile with Word when present, else LibreOffice, through the existing preview code (`formwork profile preview default --pdf-engine word -o …` or the ops function), and writes `profiles/default/previews/en/`. It names the engine in the record.
   - **Run it once now**, with Word on the Mac. The user allows Word here; Word works only in the granted folder `~/Library/Application Support/Formwork/word-export`. Run with the real Formwork folder (the built-in is not installed there, so nothing of the user's is written apart from the preview cache), or symlink a temp home's `word-export` to that folder. Quit Word afterwards only if it was not running before.
   - **Keep the image size reasonable:** check the size the PNGs add to the binary and report it.
3. **Staleness check.** A test fails when the profile hash recorded in the shipped previews differs from the built-in profile's hash. Its message names the script to run. So a change to `profiles/default/` without new previews fails CI.
4. **Editor note.**
   - **Where:** adding a language, removing a language, and rendering a preview save at once, even if the user then clicks Annuler (user decision).
   - **What:** say so where these actions are: a short line in the confirm dialogs and next to the preview's "Générer"/"Réessayer", e.g. « Enregistré tout de suite, même si vous annulez ensuite. »
   - **Texts:** in EN and FR.
5. **Docs.**
   - SPEC §6.1: the built-in profile ships with its previews.
   - `docs/RELEASE.md`, "Bump the version" step: if `profiles/default/` changed, run the script.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run` and `cargo test -p formwork-app`.
- **Tests:**
  - `built_in_default()` carries previews;
  - `preview_files` returns them for an uninstalled `default` without rendering;
  - the staleness check fails on a changed hash (unit test on the comparison) and passes on the committed files.
- **Manual check:** run the app with `FORMWORK_HOME` in a `mktemp -d -t formwork-XXXX` folder: the built-in profile shows its cover in the Profiles list and the picker. Report the image paths and the binary size change.
- **CI:** the Linux CI passes on push. Quote the run.

## Out of scope

- The minor defects of the phase 13 gate (backlog in STATUS.md).
