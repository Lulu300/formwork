# FIX-69: several values picked from a list in a marked profile (Opus)

Goal: a field with options and several values works in a marked profile: its Word control stays a multi-line text control, the editor offers "Plusieurs valeurs", and the edge cases the gate found warn instead of failing or changing meaning.

Read:
- AGENTS.md (Done means, principles, Disk hygiene, Private files);
- `docs/work/GATE-4.12.md` code findings 1, 4, 5 and doc finding 4; `docs/work/V4.12.md` point 2 and the 2026-12-13 decisions;
- `docs/spec/profile.md` ("Options and several values"), `docs/spec/template-fields.md` §10, PITFALLS TPL-22, TPL-29, TPL-41, WRD-11;
- `crates/docx/src/template/mark.rs` (around line 191, `Kind::List`, `retype`), `crates/ops/src/profiles.rs` (`remark`), `crates/docx/src/template/read_back.rs` (around line 432), `crates/core/src/front_matter.rs` (`set_list`, `holds_several`), `crates/cli/src/main.rs` (repeated `--set`, around line 1786), `app/src/lib/profiles.ts` (`isDropDown`, `multipleSwitch`).

Owns: the files above, their tests (docx, ops, cli, core test binaries; vitest), the app strings for the join hint (fr, en), TPL-41 in `docs/pitfalls/TPL.md`, the "Options and several values" sentences of `docs/spec/profile.md`, `docs/spec/cli.md` (repeated `--set`), a CHANGELOG `[Unreleased]` line.

## User decisions

- 2026-12-12: "Et meme que pour certains champs on puisse avoir des choix depuis un menu avec possibilité d'en mettre qu'un seul ou plusieurs. Après exemple dans le profil <company> pour le périmètres."
- 2026-12-13: "Réglage par champ (Recommandé)" — "Dans l'éditeur, chaque champ choisit : « une par ligne » ou « sur une ligne, séparées par une virgule ». Par défaut : une par ligne."

## Deliver

1. Marking (gate code 1): a field with `options` becomes a Word drop-down list only when it is not `multiple`. A `multiple` field keeps a plain text control with `w:multiLine`; `retype` turns a drop-down Formwork made earlier back into text when `multiple` is turned on (and back to a list when turned off), on save and re-mark.
2. Editor: `isDropDown` leaves out `cc:formwork:` marks (Formwork chooses their kind) and judges other tools' controls by their real kind; "Plusieurs valeurs" is enabled for a `cc:formwork:` field with options.
3. Repeated `--set` (gate code 4): several values only for a key that holds several (`holds_several` and `multiple`); a repeated single-value key is refused with a clear error (or the last value wins with a warning: pick the one consistent with FIX-412c's refusal, say which in the report).
4. Read back (gate code 5): an extra ", " part on a single-value key gives WRD-11 and keeps the old value, never a failed read.
5. Comma ambiguity (gate doc 4): TPL-41, the spec and the `join: comma` hint say that a value holding ", " comes back as two values after an edit in Word, and advise "one per line".

## Acceptance

- "Done means" passes, with `cargo clippy -p formwork-app --all-targets -- -D warnings`, `cargo test -p formwork-app`, `npm run check`, vitest.
- Tests: mark and remark keep `w:text` + `w:multiLine` for a multiple field with options, and switch kind both ways; the switch enabled for a `cc:formwork:` field with options; repeated `--set` on a single-value key; the read-back edge case warns WRD-11.
- Word check on the Windows VM: a marked profile with a two-value field picked from options shows both values on two lines, and with `join: comma` on one line.
- Branch `fix/69-multi-value-marked`, worktree `../md2docx-fix69`. Report (at most 15 lines) to the file the coordinator names. Keep the worktree for the verifier.

Out of scope: the Layout hint and UI text (FIX-70); docs owned by WP-155.
