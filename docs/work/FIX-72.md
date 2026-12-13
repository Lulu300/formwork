# FIX-72: the Word TOC hint says what Word really asks (Sonnet)

Goal: the Layout tab hint and FLD-01 describe Word's questions for `options.toc_update_on_open` as both VM runs saw them.

Read: AGENTS.md; `docs/work/WP-154.md`; PITFALLS FLD-01; `app/src/lib/i18n/{en,fr}.json` (`layout.tocUpdateHint`, line 408); `docs/spec/app.md` and `docs/spec/md-to-docx.md` (TOC option sentences).

Owns: those two i18n strings, FLD-01 in `docs/pitfalls/FLD.md`, the TOC option sentences of `docs/spec/app.md`, `docs/spec/md-to-docx.md` and `docs/GUIDE.md`, the 4.12.0 CHANGELOG line of the option if it names two questions.

## Findings

- WP-154 (Word LTSC 2024, VM): Word asked "update the fields?", then a second dialog "Mettre à jour la table des matières" (page numbers only / entire table); Enter took the default; the numbers filled.
- WP-155b (same Word, the user's interactive session, `Documents.Open`): Word asked only "update the fields?"; Oui filled the numbers.

## User decisions

- 2026-12-13: "Option dans le profil" — "Un réglage par profil « Remplir les numéros à l'ouverture dans Word (Word posera une question) », désactivé par défaut." Keep the label as it is.

## Deliver

The hint (en, fr) and the docs say: Word asks whether to update the fields, and may then ask how to update the table of contents; after that it fills the page numbers. No other change.

## Acceptance

- `npm run check` and vitest pass; `cargo test -p formwork-app` if any Rust test reads the string.
- Branch `fix/72-toc-hint`, worktree `../md2docx-fix72`. Report (at most 8 lines) to the file the coordinator names.
