# FIX-68: linked document properties that look synced but are not (Opus)

Goal: the profile editor never shows a document property as linked when it is not, says per property why a link cannot be made, and a link that is shown does sync in Word.

Read:
- AGENTS.md (Done means, principles, Disk hygiene, Private files);
- `docs/work/V4.12.md` point 6 (the 2026-12-12 findings);
- `docs/spec/profile.md` (`linked_properties`), `docs/spec/template-fields.md` (document property fields), `docs/spec/app.md` (Fields tab);
- PITFALLS TPL-40, FLD-04;
- `crates/docx/src/template/link.rs`, `app/src/lib/screens/profiles/FieldsTab.svelte`, `FieldEditor.svelte`, `profile-editor.svelte.ts`, `app/src/lib/profiles.ts` (save path of `linked_properties`).

Owns: `crates/docx/src/template/link.rs` and whatever ops/Tauri command must expose the TPL-40 reasons, the files above in `app/src/lib/`, the app strings (fr, en), their tests (docx, ops, app test binaries; vitest), `docs/spec/app.md` and `docs/pitfalls/TPL.md` (TPL-40) sentences, a CHANGELOG `[Unreleased]` line.

## User decisions

- 2026-12-12: "Dans le profil <company>, le champ auteur ne se synchronise pas avec la propriété du document malgré que ce soit activé dans le profil, et il y a surement d'autres champs dans ce cas."
- 2026-12-12: "c'est traitre parce que moi j'avais l'impression que c'etait synchro il faut le fqire verifier et le tester"

## Deliver

1. Reproduce, with a synthetic profile shaped like the findings (no `prop:` field for the author, no control that shows it, a title control that can be bound): what in the app made the user believe the author was linked. Check at least: a switch shown on while the key is not saved, a switch offered for a property no field targets, the save dropping `linked_properties`, a profile made before 4.10 opened in the editor. Write what you found in the report.
2. Fix each cause found. A property switch is enabled only when a link can be made; otherwise it is off and disabled, with the TPL-40 reason in plain words (no field reads that property; no control shows that field) and what to do about it.
3. A link that is shown on is saved, written into the DOCX, and syncs in Word.

## Acceptance

- "Done means" passes, with `npm run check`, vitest and `cargo test -p formwork-app`.
- Tests: one per cause found; the reason shown for each TPL-40 case; the saved profile keeps `linked_properties`.
- End to end in the app on vm-agents (Xvfb, `GDK_BACKEND=x11`, as in WP-146) or the Windows VM: link the title in a synthetic profile, convert, open in Word on the VM, edit the property, see the control follow. Then open a copy of the user's installed profile in a temp folder, read-only, and check that the editor shows the author as not linkable with its reason. Never write to the user's profile folder; never copy its content into the repo.
- Branch `fix/68-linked-properties`, worktree `../md2docx-fix68`. Report (at most 15 lines) to the file the coordinator names. Keep the worktree for the verifier.

Out of scope: adding author controls to the user's template; the editor's other field settings (WP-149).
