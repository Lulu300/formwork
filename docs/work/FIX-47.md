# FIX-47: the template text listing says what the app now guesses (Sonnet)

Goal: the text listing flags the texts that also rename a profile place (TPL-35), the app uses that flag instead of its own guess, stops guessing the language of the original, and the TPL-36 warning no longer points app users to a CLI command.

Read:
- AGENTS.md; `docs/work/STATUS.md` (phase 4.7.0, rows WP-121 and WP-122);
- SPEC §10 "Template texts" and "Copying a template from another language"; §14 "Textes du modèle"; pitfalls TPL-35, TPL-36;
- the WP-122 report's open points 7 and 8: `/private/tmp/claude-501/-Users-lulu-NAS-Lulu-Lulu-Workspace-Git-Projects-md2docx/e8b72a75-729f-41ae-88d2-4c9779a36913/scratchpad/WP-122-report.md`;
- `crates/core/src/template_text.rs`, `crates/docx/src/template/texts.rs`, the ops text functions, and the app's template texts window.

Owns: `crates/core/src/template_text.rs`, `crates/core/src/message.rs` (TPL-36 texts), `crates/docx/src/template/texts.rs`, `crates/ops/src/` (text functions), `crates/cli/src/` (text output), `crates/cli/src/mcp/guide.md`, `app/` (template texts window), SPEC §10 and §14 lines on these points, the crates' existing test binaries, a CHANGELOG Library API line.

Coordinator decision (2026-12-09), approved contract change: `TemplateText` gains one field naming what the text renames when edited (the `version_table.header` cell, or the `choice:` field key for a group label or an option label), empty or absent when it renames nothing. The app labels the original column "Original" without a language: no ops record of the copy source is added.

## Deliver

1. The flag filled by the listing as TPL-35 says, in `ops`, the CLI output and the MCP result; serialized only when set.
2. The app shows the TPL-35 explanation from the flag and drops its own detection and its language guess for the original, with no dead code left.
3. The TPL-36 warning names the way to edit the texts in words that suit every entry point (for example "edit them as template texts"), in English and French; the CLI and MCP guide keep the command name where they explain it.
4. The CLI layout report text shows `caption_style` (WP-120 report, open point 4), as it shows the other 4.7 report fields.
5. Tests: the flag on a version table header cell, a group label and an option label, and nothing on a plain text; vitest for the app logic changed.

## Acceptance

- "Done means" passes, including `cd app && npm run check` and vitest.
- Branch `fix/47-text-flags` in `../md2docx-fix47`. Report in at most 15 lines to the file the coordinator names. Clean up per Disk hygiene.
