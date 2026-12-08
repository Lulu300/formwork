# FIX-27 — 4.0.2: clearer failures after a template replace

Goal: the problems a colleague met after replacing a template in 4.0.0 can no longer hide behind an unreadable dialog or a cryptic error. The root cause, XML parts with a byte order mark, is fixed in be5f604 (ENC-01), released in 4.0.1. This package fixes what made it hard to understand. It goes into the 4.0.2 patch, on the `release/4.0` branch.

Read:
- AGENTS.md;
- `docs/PITFALLS.md` (ENC-01, TPL-20, the body start rows);
- the 4.0.1 CHANGELOG entry;
- the app's `app/src/lib/ui/Modal.svelte`, `app/src/lib/screens/profiles/PreviewFailed.svelte` and `app/src/lib/components/TechnicalDetail.svelte`;
- the replace-template path in `crates/ops` and `crates/docx` (body start detection, `TemplateReport`);
- the message catalog in `crates/core/src/message.rs`.

Owns:
- `app/src/lib/ui/Modal.svelte`, `PreviewFailed.svelte`, `TechnicalDetail.svelte` and their tests;
- the replace-template path (ops, docx inspect/body start), and the conversion error for a missing TOC;
- `crates/core/src/message.rs` (new or reworded messages, EN and FR) and its tests;
- `docs/PITFALLS.md`;
- the 4.0.2 CHANGELOG entry.

## What the user saw (4.0.0, Mac)

1. **The preview-failure dialog was too small to read.** Only one line of the message showed, with a scroll bar, and the technical detail (a fold-out) was squeezed inside it. "Réessayer" failed again the same way, in a loop.
2. **Converting with the replaced EN template failed** with "Fichier DOCX non valide. Détail technique : the template has no table of contents for body.start after-toc".
3. **After the replace, every field of the profile showed as disabled.**

The first cause of 2 and 3 was the BOM shift: every lookup landed three bytes early, so the TOC and the field places were not found. That is fixed. Make the remaining paths clear anyway.

## Deliver

1. **Dialogs.**
   - The modal body must always be readable: it grows with its content up to the window height, then scrolls as a whole.
   - Never shrink the content to a one-line strip.
   - Find out why the PreviewFailed dialog was squeezed. For example, it may be shown as a non-modal dialog inside a small container, or a max-height may resolve against the wrong box.
   - Fix it in `Modal` for every dialog, not only this one.
   - The technical detail stays folded by default and opens to its full text.
   - Check at 900×600 at 100 % and 120 %, and at 1280×800, with a long message and a long detail.
2. **Retry.**
   - When a retry fails again with the same error, say so in the dialog.
   - Point to the likely fix: replace the template, or check it in Word or LibreOffice.
   - Do not reopen an identical dialog in a loop.
3. **Body start after a replace.** When the new template no longer has what the profile's `body.start` needs (a TOC for `after-toc`, a marker for `marker`…):
   - the replace reports it at once: a warning in the report and in the app, with a pitfall ID;
   - the dry run lists it;
   - the conversion error is actionable, in EN and FR, for example: "the Word template of language EN has no table of contents, but the profile starts the body after it: replace the template, or change where the body starts in the profile".
   Do not change the profile silently.
4. **Fields after a replace.** The replace already disables the fields whose places the new template lacks (TPL-20). The app must show it clearly after the replace: how many fields were disabled and which ones, with a short way to re-place them.
5. **Tests:**
   - the Modal sizing (vitest or a component test with a long body);
   - the body-start warning on replace;
   - the actionable conversion error;
   - the TPL-20 summary in the app.

## Acceptance

- The "Done means" checks pass, with `cargo test --workspace`, `scripts/libreoffice-check.sh`, `scripts/schema-check.sh`, `cd app && npm ci && npm run check` and vitest.
- Screenshots of the PreviewFailed dialog with a long detail at 900×600 and 1280×800, light and dark. Take them in your own dev app with a temp `FORMWORK_HOME`, or in headless Chrome on the vite server.
- The CI pushed for the branch is green on Linux.
- Never read `samples/` or the real Formwork folder. Never write the user's real organization name. Never let a conversion or preview fall back to Word: use `--pdf-engine libreoffice`.
- Work on the `release/4.0` branch, in your own worktree. Clean up per Disk hygiene. No VMs, no `docker` commands, no `rustup`.
