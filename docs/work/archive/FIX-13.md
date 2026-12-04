# FIX-13 — Settings, Profiles and French texts (3.0.1)

Goal: the Settings default-profile row matches the design, the profile file actions ask once, and the French texts read right.

Read: AGENTS.md (with Disk hygiene) · `docs/work/archive/V3.md` · SPEC §14 · `docs/work/STATUS.md` ("Backlog from the phase 13 gate") · the gate report `<scratchpad>/gate13-report.md` (D2, D7) · the design `~/Downloads/formwork-mosaique.zip` (unzip into `mktemp -d -t formwork-XXXX`; static data, never run it): README "Réglages" → Conversion, `ecrans/06-reglages/03` and `05` · `app/src/lib/screens/settings/**`, `app/src/lib/screens/profiles/**`, `app/src/lib/screens/picker/**`, `app/src/lib/components/Organization{Banner,Menu}.svelte`
Owns: the files above; their tests; their texts in `app/src/lib/i18n/{en,fr}.json`; SPEC §14 if a rule changes; one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.1, wave 1, in parallel with FIX-12 (home, history, work screen), FIX-14 and FIX-15. Shared files get additions only; the coordinator resolves conflicts at merge.

## Deliver

1. **Default profile row** (Settings › Conversion): as in the design, with the thumbnail, name, organization · kind, the language pills of the chosen profile, "Revenir au profil intégré" (shown when another profile is chosen) and "Changer…".
2. **One question per file action:** "Ouvrir dans Word" and "Exporter…" ask once when the file exists. Today the native save dialog asks, then the app asks again. Reproduce first; keep only one of the two questions. Rely on the native dialog's replace question when the user picked the name there.
3. **French texts:**
   - **Elision:** "de" before a vowel or a mute h becomes "d'", e.g. "Seuls les profils d'Acme sont affichés". Do it with one helper used wherever a French text puts "de" before a name.
   - **Punctuation:** the last line of the unsaved-changes summary ends with ".", not ";".
   - **Other cases:** check the other French texts with a name inserted after "de" or "le".
4. **Check:** reread every French text of Settings, Profiles and the picker for leftover English or wrong punctuation (French spaces before `: ; ! ?` as the rest of the UI does), and fix what you find.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run`, `cargo test -p formwork-app`.
- **Vitest** for the elision helper and the default-profile row logic.
- **Manual check on macOS** (`npm run tauri dev`, `FORMWORK_HOME` in a `mktemp -d -t formwork-XXXX` folder, synthetic profiles; never the user's real Formwork folder, never `samples/`): items 1–3. Screenshots listed in the report.
- **CI:** the Linux CI passes on push. Quote the run.
