# FIX-15 — Engine fixes and the built-in template (3.0.1)

Goal: the small engine defects in the backlog are fixed or proven gone, and the built-in template sets its table header row apart.

Read: AGENTS.md (with Disk hygiene) · SPEC §6.1, §6.2, §7, §10 · PITFALLS ENC-02, FMT-*, TPL-*, TBL-* · `docs/work/STATUS.md` (backlog: old WP notes and the phase 13 gate list) · `crates/docx/tests/default_profile.rs` (generator), `profiles/default/`, `scripts/default-previews.sh` · `crates/core/src/{family.rs,front_matter.rs}` · `crates/docx/src/template/inspect.rs` · the Markdown reader
Owns: `crates/core`, `crates/docx` and `crates/cli` where each item needs it; `profiles/default/` (template, profile and previews); their tests; SPEC and PITFALLS rows you change; one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.1, wave 1, in parallel with FIX-12, FIX-13 and FIX-14. Several items come from old notes. Reproduce each one first; if it is already fixed, add a test that proves it and say so.

## Deliver

1. **Table header row of the built-in template.**
   - The built-in table style sets its header row apart (bold text, and a light shading or a bottom border, in the spirit of the template's colours), in Word and in LibreOffice.
   - Change the generator, regenerate the template with `FORMWORK_REGENERATE=1`, then regenerate the shipped previews with `scripts/default-previews.sh`, through Word: the user allows it, Word only in its granted `word-export` folder, quit it only if it was not running. The FIX-11 staleness test must pass.
2. **`profile save --mapping` with a small change.** Variant settings without `body` (e.g. only `typography:`) are accepted: the missing parts keep the installed variant's values. A family mapping keeps today's rules. Same rule for MCP `save_profile`.
3. **CRLF Markdown (ENC-02).** A Markdown file with CRLF line ends gives code blocks without CR characters, and the round trip stays byte for byte on the CRLF source where the rule allows it. Add the fixture or test the old note asked for.
4. **`MM/yy` dates read back.** A date field with format `MM/yy` reads back from Word without a bad-date warning (WRD-11). It is probably fixed in V3: prove it with a test.
5. **Bracket placeholders.** `inspect` no longer takes a bracket placeholder of several words, such as `[Nom du vérificateur]`, for a date. Only date-like placeholders are dates. Add a test.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- One test per item; the fixture round trip, LibreOffice and schema checks pass in the Linux CI on push. Quote the run.
- The report lists the regenerated previews (engine, size) and, for each item, "fixed" or "already fixed, test added".
