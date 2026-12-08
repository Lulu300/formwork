# FIX-44: old findings and the public API note (Opus)

Goal: fix the old findings that CHECK-105 confirmed on 4.4.1, and write down the public API changes since v4.0.4.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/work/STATUS.md`: the CHECK-105 row (its verdicts, with file and line) and "Public API note (FIX-44)";
- `docs/work/archive/UI-AUDIT-303.md` N2 and N3; `docs/work/V4.md` "From the FIX-29 verification";
- pitfall SMP-04 (`docs/pitfalls/SMP.md`) and PDF-10 (`docs/pitfalls/PDF.md`);
- `git log --oneline v4.0.4..main -- crates/` and the public items it changed, for the API note.

Owns:
- `app/src/lib/screens/profiles/DeleteDialog.svelte`, `app/src/lib/screens/home/FileDetail.svelte`, `app/src/lib/screens/ConvertScreen.svelte`, `app/src/lib/convert.ts`, `app/src/lib/i18n/en.json`, `app/src/lib/i18n/fr.json`, and their existing vitest files;
- `crates/core/src/theme.rs`, `crates/core/src/family.rs` and the SMP-04 test;
- `CHANGELOG.md` (an `[Unreleased]` section) and the crate-level doc comments (`lib.rs`) of the public crates, for the API note.

User decisions (2026-12-08, word for word): "Qu'on ajoute la note de la revue de fin de phase sur les changements d'API public, [...] qu'on les traite dans le prochain lot" and "que dans le prochain lot il vérifie aussi les constats anciens dont tu ne trouves pas de la correction."

## Deliver

1. **N2**: the delete dialog's body names the profile by its name (`profile.name`), as the title does; the organization and kind may follow it. Adjust the `delete.text*` strings in both languages.
2. **N3**: a file never converted offers "Convertir" / "Convert", not "Reconvertir"; a converted one keeps "Reconvertir".
3. **Theme records in one place**: `Theme::over`, `Theme::unknown_keys` and `ThemeUnknown` take the list of nested records from one source, and a test checks that list against `known_keys::<Theme>()`, so that a new record cannot be forgotten. `record_over` no longer clones the whole installed record. No change to what is read or written (SMP-04 tests stay green, profiles byte for byte).
4. **PDF engine only with a PDF**: a request with no PDF output carries no `pdf_engine` from the app.
5. **Public API note**: say which crates are public API (the ones without `publish = false` that a library user would call; check the workspace) and list, for each, the public changes since v4.0.4, at least: `Option` templates, `PdfEngine::Theme`, `read_bundle`, `replace_template` returning `Replaced`. Put it where a library user looks: a "Library API" subsection under `[Unreleased]` in CHANGELOG, plus one line in each public crate's `lib.rs` doc saying it is public and pointing to the CHANGELOG. Check every item against the code.
6. **CHANGELOG lines** for users, under `[Unreleased]` → Fixed (items 1, 2) — items 3 and 4 change nothing a user sees.

Not in scope: a "page break after a heading level" rule and other layout settings (CHECK-105 gaps); they wait for the user.

## Acceptance

- "Done means" passes, `cd app && npm run check` and vitest included.
- A test for each of items 1 to 4 (vitest for the app items), added to existing test files.
- **Never touch** the installed app, `/usr/local/bin/formwork` or the real Formwork folder. **Never start Word.** **Never take over the Mac**: app screenshots only with `scripts/app-screenshots.sh`. No VMs, `docker` or `rustup`.
- Never write names or content from `samples/`, nor the real organization name.
- Branch `fix/44-old-findings` from `main`, in `../md2docx-fix44`. Report in at most 15 lines, with the changelog lines. Clean up per Disk hygiene.
