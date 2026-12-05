# FIX-33: the rest of the 4.1 polish

Goal: close the small 4.1 items left from earlier reviews, or show they are already closed.

Read:
- AGENTS.md;
- `docs/work/V4.md`, sections "Backlog for 4.1 (from 4.0 reviews)", "4.1 plan" (the WP-60 and WP-62 review nits, the pre-existing field `options` save prompt) and "From the FIX-29 verification";
- `docs/work/STATUS.md`, section "Open after WP-77 and WP-78";
- only the code and pitfall rows each item points to.

Owns: the code and tests each item needs, its pitfall rows in `docs/pitfalls/`, the matching spec lines, and one `CHANGELOG.md` line per user-visible fix under `[Unreleased]`. Not the version, README, GUIDE or RELEASE.md (WP-80 runs in parallel and owns them).

## Deliver

1. **Triage first.** For every item in the sections above, write in the report one line: `done` (with the commit or test that closed it), `fixed` (in this package), or `left` (why: needs Word on the Mac, needs a user decision, or too large; at most 3 lines each).
2. **Fix these, unless already done:**
   - WP-57: a package inside a `.formwork-profiles` bundle is read whole with no size cap: cap it like a single package (PRF-07 bound) with a warning; the dry-run `read_bundle` warns for packages left out (MCP `dry_run`, the app's import dialog).
   - WP-53 review: `scripts/notices.mjs` fails when cargo-about warns that a clarification could not be fetched or validated.
   - WP-78 verifier: `remark` in `crates/docx/src/template/mark.rs` counts `cc:formwork:<key>#n` over the same controls as the places listing (`template/places.rs`), so the two always agree. Reuse the places filter; do not copy it. Add a test with one key on a text control and a checkbox.
   - The pre-existing prompt: leaving the profile editor without edits asks to save a field with `options` and `default`.
   - `profile import` accepts an enabled field without a target in a variant with a Word template, after which every save fails: refuse or disable it on import, with a warning.
   - The WP-60, WP-62 and FIX-29 nits, where each is a few lines.
3. **Leave** what needs Word on the Mac (the WP-58 grant-dialog item) or a design choice, and list it as `left`.

## Acceptance

- One test per fixed item; "Done means" passes, `cd app && npm run check` and vitest if `app/` changed, `scripts/schema-check.sh`.
- CI on Linux is green (ci.yml, and the app job of linux.yml if `app/` changed).
- Hard rules: never read `samples/`; never touch the installed app or the real Formwork folder; never start Word; no browser tab or window on screen; no VMs, `docker` or `rustup`; never write a real organization name.
- Branch `wp/fix-33-polish` from `main`, in `../md2docx-fix33`. Report in at most 15 lines plus the triage table. Clean up per Disk hygiene.
