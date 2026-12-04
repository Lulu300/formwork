# FIX-10 — Phase 12 gate defects

Goal: the defects found at the phase 12 gate are fixed, and three defaults change as the user decided, before phase 13.

Read: AGENTS.md (with Disk hygiene) · `docs/work/archive/V3.md` · SPEC §6.1, §7.1, §10, §12, §13 · PITFALLS PRF-*, TPL-*, TYP-* · the gate report `<scratchpad>/gate12-report.md` (defects D1–D5, observations O1–O5, with reproduction steps) · the code each item names
Owns: `crates/core`, `crates/docx`, `crates/ops`, `crates/cli` where each item needs it; their tests; SPEC, PITFALLS and `crates/cli/src/mcp/guide.md` where a rule changes; one line under `[Unreleased]` in `CHANGELOG.md` per user-visible change

## Context

The gate tests ran the phase 12 build with the CLI and the MCP server on a copy of the user's company profile and on synthetic files. Nine of ten tests passed. The user approved the fixes and the defaults below on 2026-11-16.

## Deliver

1. **D1, variant language of a template (important).** A template's language comes from the `w:lang` of its `Normal` style (the paragraph style with `w:default="1"`, its run properties). If that is missing, it comes from the default run properties (`w:docDefaults`), else `und`. Many company templates set the proofing language on Normal only and leave English in `docDefaults`; today they become `en` variants. This changes `template_lang`, so format 1 profiles, `profile new` and `formwork info` on a plain DOCX all follow it. Update SPEC §6.1. Test with a synthetic template that has `en-US` in `docDefaults` and `fr-FR` on Normal.
2. **Hyphenation off by default.** The language defaults set `hyphenation: false` for every language. A profile turns it on explicitly. Word hyphenates the whole document, the template's cover included, and breaks its labels in narrow cells. Update SPEC §7.1 and the CHANGELOG line. The em dash default stays `semicolon` in French (user decision).
3. **A preview does not touch `modified`.** Rendering or storing previews leaves the family's `modified` unchanged, since the profile itself did not change. Everything else that saves still stamps it.
4. **D2, saving one variant.** `profile save <id> --mapping <file> --lang <l>` with a single-variant mapping accepts the variant settings alone, without `id`, `name` or `template`, as MCP `save_profile` documents. Family fields in such a file never rename the family: a variant mapping changes only that variant. The CLI and MCP share one rule. Test both.
5. **D3.** The `profile preview -o` error for an existing file names only `--force`; `profile preview` has no `--on-existing`.
6. **D4, overlapping placeholders in the replace report.** When one target's text is part of another's (`JJ/MM/AA` within `JJ/MM/AAAA`), the report counts only what remains after the longer targets are taken, the way filling does. A field whose text is only found inside a longer one is "lost", not "found". Test it.
7. **D5.** `profile dir --set` on a path it cannot create or write gives an error that names the path, in the catalog style of the other folder errors.
8. **O2, preview sample.** When several fields share one source key, the sample value of that key comes from the first field reading it, not from the last one.
9. **O3, labels of places.** Template places in a version-table header row are labelled by their own cell text, not by the cell on their left. Suggestions whose key is already used by a field say so, or take the next free key (`date-2`), as the key rule of SPEC §10 does.
10. **O4, empty clean name.** A cleaned name that has no letter or digit left falls back to the input name with the PRF-02 warning, as an empty one already does. `-V.docx` is no longer possible.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `cargo test -p formwork-app`.
- One test per item, as each item says.
- The Linux CI passes on push (fixtures, LibreOffice and schema checks). Quote the run.
- Repeat by hand reproductions D1 to D5 from the gate report, using `FORMWORK_HOME` in a `mktemp -d -t formwork-XXXX` folder and synthetic files only. Write each result in the report.

## Out of scope

- App screens (phase 13).
- The other observations in the gate report.
