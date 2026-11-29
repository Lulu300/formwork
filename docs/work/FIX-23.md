# FIX-23 — 4.0 gate defects

Goal: fix the defects of the 4.0 gate before 4.0.0 is published. The user decided this on 2026-11-29.

Read:
- AGENTS.md;
- the gate report at <scratchpad>/gate40-report.md (D1–D3, with their evidence in `scratchpad/gate40/evidence/` and `shots/`);
- `crates/pdf/src/word_macos.rs` (the JXA script and its clean-up);
- `crates/core/src/message.rs` (the `pdf.*` messages);
- `app/src/lib/screens/profiles/TypographyTab.svelte`.

Owns:
- `crates/pdf/**`;
- `crates/core/src/message.rs` and its tests (pdf messages only);
- `app/src/lib/screens/profiles/TypographyTab.svelte` and its tests;
- `docs/PITFALLS.md` (PDF rows);
- one line per fix under `[4.0.0]` in `CHANGELOG.md`.

## Deliver

1. **D1, symlinked Formwork folder.** The defect: when the Formwork folder path goes through a symlink (for example `$TMPDIR` under `/var`, or a `FORMWORK_HOME` link), Word reports `/private/var/…`, the script's `posixFullName() === input` lookup fails, the clean-up's `startsWith(folder + "/")` does not match, the export fails with the misleading grant hint, and a Word that Formwork started stays open with the document.
   - Canonicalize the `word-export` folder and the input path (`std::fs::canonicalize`) before they go into the script.
   - Make the script's comparisons robust too, so that a path reported with or without `/private` still matches.
   - Add a test that uses no Word: run the generated script logic on a symlinked temp folder, or unit-test the path handling.
2. **D2, refused grant.** When the user refuses Word's grant dialog, the error is the raw `Error: Message incompréhensible. (-1708)`.
   - Map this case to the grant help message (`pdf.word-not-opened` or a new key, in EN and FR) that says how to allow Word to read the Formwork folder.
   - Keep the raw detail in the log or after the help, not instead of it.
3. **D3, Typography switches.** The gate saw rows that follow the language default drawn in the wrong state: Apostrophe and Points de suspension drawn off with `aria-checked` on, and Tiret cadratin drawn on with `aria-checked` off.
   - Reproduce it in a dev build with the window in front and a temp `FORMWORK_HOME` (Orca computer use: load the `orca-computer-use` skill), with a French variant.
   - If it is real, fix it so that the drawn state always equals `aria-checked` and what the sample applies, and add a test (vitest).
   - If it does not reproduce in front, say so with screenshots. If it is only an occluded-WebView transition artefact, leave it.

## Acceptance

- The "Done means" checks pass, with `cargo test --workspace`, `cd app && npm run check` and vitest.
- **D1 by hand.** With Word not running, `FORMWORK_HOME=$(mktemp -d -t formwork-XXXX)/home formwork convert x.md --to pdf --pdf-engine word`, run from your build, reaches Word's grant dialog or succeeds. Refuse the grant: the CLI gives the D2 help, Word is quit, and no document is left open.
  - Word only in this way, or through `~/Library/Application Support/Formwork/word-export`.
  - Quit Word only if it was not running before. Never close a document you did not open.
  - Tell me before you trigger a grant dialog, since it appears on the user's screen. Do it at most twice.
- The CI pushed for your branch is green on Linux.
- Never read `samples/` or the real Formwork folder. Never touch the installed app or `/usr/local/bin/formwork`. Never write the user's real organization name.
- Branch `fix/23-gate-4-0` in its own worktree. Clean up per Disk hygiene. No VMs, no `docker` commands, no `rustup`.
