# FIX-32 — A .dotx template gives a .docx that Word refuses (4.0.3)

Goal: every `.docx` that Formwork writes declares its main part as a document, also when the profile's template is a `.dotx`. Today the output keeps the template's content type, so Word refuses the file as corrupt ("Word n'a pas pu lire ce document. Il est peut-être corrompu"). This breaks the Word preview and every conversion opened in Word. LibreOffice accepts the file, which is why no check caught it. The template file kept in the profile stays byte for byte the file the user gave.

Found by a colleague on 4.0.2 with a real company `.dotx`; reproduced by the coordinator with the 4.0.2 CLI: `profile new --from x.dotx`, then `convert`, gives a `.docx` whose `[Content_Types].xml` still has `PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml"`. Long-standing, not a 4.0.2 regression: the test "`.dotx`" files are `.docx` bytes under a `.dotx` name.

Read:
- AGENTS.md;
- `docs/PITFALLS.md` WRD-10 and ENC-01 (the 4.0.1 fix in `Package::open`, a similar "normalise on the way in or out" fix);
- `crates/docx/src/package.rs` (`open`, `save`, `CONTENT_TYPES`, `main_document`);
- every place that writes a DOCX from a template: conversion (MD → DOCX), the preview path (the DOCX handed to Word or LibreOffice), the DOCX → DOCX paths if any, the synthetic template paths. List them in your report.

Owns:
- `crates/docx/src/` (package and writers);
- `crates/ops/src/` only if a write path there needs it;
- tests (Rust; a synthetic `.dotx` fixture built in the test, never from `samples/` or the user's files);
- `docs/PITFALLS.md` (WRD-10 row, or a new ID if clearer);
- one line under a new `## [4.0.3] - unreleased` section of `CHANGELOG.md`.

## Deliver

1. When Formwork writes a `.docx`, the main part's content type is `application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml` whatever the template declared (`…template.main+xml`). Do it in one place that every DOCX write goes through (for example `Package::save`, or the step that turns the template into the output package), not per caller. Touch only that `Override`; keep the rest of `[Content_Types].xml` as it is.
2. The profile keeps the template exactly as given: `templates/<lang>.dotx` stays the original bytes, and inspect, places, replace and dry run still read it. Check that no path rewrites the stored template.
3. Macro-enabled types (`ms-word.template.macroEnabledTemplate.main+xml`, `ms-word.document.macroEnabled.main+xml`) are out of scope: templates are `.docx` or `.dotx`. If one of these shows up, do what the code does today and say in the report what happens.
4. Tests: a synthetic template whose main part has the template content type (build it in the test from an existing synthetic template by rewriting `[Content_Types].xml`). Check:
   - `profile new` from it, then convert: the output's main part is `document.main`;
   - the preview DOCX path gives `document.main` too;
   - the stored template keeps `template.main`, byte for byte;
   - a round trip DOCX → MD of that output works.
   Add one such `.dotx` case to the fixtures the LibreOffice and schema checks cover, if that fits `scripts/convert-fixtures.sh` simply.
5. PITFALLS: WRD-10 says that a `.dotx` template gives a `.docx` declared as a document (the template file itself is kept as is).

## Acceptance

- The "Done means" checks pass, with `cargo test --workspace`, `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- The CI pushed for your branch is green on Linux (linux, msrv, dependencies).
- Never read `samples/` or any file outside the repo. Never touch the installed app or the real Formwork folder (temporary `FORMWORK_HOME`). Never start Word or let a conversion fall back to Word. Never open a browser tab. No VMs, no `docker`, no `rustup`. Never write a real organization name (use Acme, Orbis, Globex).
- Branch `fix/32-dotx-content-type` from `release/4.0`, in its own worktree `../md2docx-fix32`. Clean up per Disk hygiene.
