# FIX-34: 4.1 gate findings (replace × marks)

Goal: fix the blocker and the should-fix items of the 4.1 gate review, so that 4.1.0 can be tagged.

Read:
- AGENTS.md;
- the gate review (the coordinator pastes it in your prompt);
- TPL-20, TPL-22, TPL-23, TPL-28, TPL-29 in `docs/pitfalls/TPL.md`, and PRF-10 and PRF-11 in `docs/pitfalls/PRF.md`;
- `crates/ops/src/{profiles,template_check,marking}.rs`, and `crates/core/src/pending.rs`;
- README "Upgrading from 4.0", and the GUIDE sections on replace, marks and bake.

Owns: `crates/ops/src/{profiles,template_check,marking,templates,variants}.rs`, `crates/core/src/pending.rs`, their tests, the TPL and PRF rows above, `docs/spec/profile.md`, `docs/spec/template-fields.md`, README "Upgrading from 4.0", the GUIDE sections above, and the CHANGELOG `[4.1.0]` lines.

## Deliver

1. **Blocker: a field fix after a replace keeps the way back.**
   - Today, a save that re-marks a variant whose replace is waiting (WP-68) changes the template hash. `live_pending` then deletes `.pending/<id>/<lang>/`, and `template restore` fails.
   - After the fix, the pending record follows the re-marked template, and the first previous package is kept. Choose the simplest of:
     - rewriting the record's hash on save;
     - comparing the templates without their marks.
   - Test: replace, then fix a lost field (CLI `profile save`, and the same path the app's "Replacer le champ" uses), then restore. The template, fields and original come back byte for byte. Also: replace, fix, accept.
2. **A field marked in several places survives a replace.**
   - Today, `marks_as_text` (`marking.rs`, ~287) compares the tag `formwork:<key>` with the place targets `formwork:<key>#n`.
   - After the fix, it compares by key (`split_index`). When every place shows the same text, such a field becomes one `text:` target without `#n`.
   - Test: a field in two cells, marked, then a replace with the same template plus one paragraph. The field is found and marked in both cells.
3. **`mark` after a 4.0.x replace.**
   - Today, a variant whose template has no `formwork:` marks while an original is set gives `changed: false`, and `export --original` writes the stale file.
   - After the fix, `mark` takes the current template as the new original (PRF-11 warning, or a new ID if PRF-11 does not fit) and marks a copy. Fields whose `cc:formwork:` target is gone are listed as lost (TPL-20), so the user can place them again.
   - Test: start from a 4.1 profile, replace its template as 4.0.x does (template swapped, `original` kept), then run `mark`. Check the new original, the marks, and the lost fields.
4. **Docs.**
   - README "Upgrading from 4.0": replace the templates of 4.1 profiles with 4.1 only. A 4.0.x replace disables their text fields; then `mark` with 4.1 and place the fields again.
   - Fix README:168 and GUIDE:715 so they say what the code does.
   - GUIDE bake section: `export --original` does not carry the baked rules.
5. **Small:** a `cc:formwork:<key>#n` target saved through the CLI or MCP on an unmarked variant is refused at save with a clear error. Do this only if it takes a few lines; otherwise list it as left.

## Acceptance

- Each item has a test that fails without the fix.
- "Done means" passes, plus `cargo clippy -p formwork-app --all-targets -- -D warnings`, `cargo test -p formwork-app`, and `cd app && npm run check` and vitest if `app/` changed.
- CI on Linux is green: ci.yml, and the app job of linux.yml.
- No public signature changes without the coordinator.
- Hard rules:
  - never read `samples/`;
  - never touch the installed app or the real Formwork folder;
  - never start Word;
  - no window or browser tab;
  - no VMs, `docker` or `rustup`;
  - never write a real organization name.
- Branch `wp/fix-34-gate` from `main`, in `../md2docx-fix34`. Report in at most 15 lines. Clean up per Disk hygiene.
