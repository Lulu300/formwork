# CHECK-106b: release and Word checks on the Mac (Opus)

Goal: do the RELEASE.md and app checks never done since 4.3.0 that need this Mac's screen, Word or the installer, on 4.4.1 as released. Report only; if a check fails because of a product bug, describe it so that the coordinator can write FIX-45. Runs only after the user said the screen is free; do every screen step in one block.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/work/STATUS.md`: "User decisions" and "Release and Word checks (CHECK-106)";
- `docs/RELEASE.md` §3 and §5 macOS;
- `docs/work/V4.md` line 108 (WP-58 review item).

Owns: nothing in the repository.

User decisions (2026-12-08, word for word): "Le premier, c'est pas possible parce que j'ai pas d'autres machines avec des comptes vierges, donc on peut juste refaire un test d'installation en supprimant le plus possible ce qui a été fait, l'agent peut le faire automatiquement pour voir si ça marche ou pas. PDF via Word, l'agent peut le faire sur Windows et sur Mac vu qu'il y a Word sur les deux." STATUS reads it as: the reinstall test may remove the installed Formwork on this Mac, an exception to AGENTS.md "Never delete" for this check only; back up the Formwork config folder first, put it back after, leave 4.4.1 installed.

The 4.4.1 package is an asset of Forgejo release 57 (token: `security find-generic-password -s formwork-forgejo-api -w`, never printed); check its `.sha256`.

## Deliver

A table: check, result (pass, fail, blocked), evidence, and for each fail the steps to reproduce.

1. **Reinstall**: back up the Formwork config folder (copy, with its size), remove the app, `/usr/local/bin/formwork` and the receipt (RELEASE.md §5 "To start again from scratch"), install the 4.4.1 package, then the §5 macOS checks: `formwork --version` through the link, the app opens from `/Applications` with its icon, a Markdown file with a Mermaid diagram to DOCX and back, `pkgutil --pkg-info`. Then put the config back and check `formwork profile list` matches the backup. If `sudo` needs a password or "Open Anyway" needs a click you cannot make, stop and say exactly what the user must do.
2. **PDF through Word**: `formwork convert report.md --to pdf --pdf-engine word` from Terminal with the installed CLI; compare page count and headings with Word's layout.
3. **App items**: the native file and folder dialogs (open a file, pick a folder) and drag and drop of a Markdown file onto the app; launch and quit the app 10 times, noting any blank window; WP-58: a first Word export to a folder with no access grant, then whether Word is left running after the CLI's error.

Use the `orca-computer-use` skill (or `osascript`) for clicks and keys; screenshots only where a step needs a look, resized (`sips -Z 1000`). Use a temporary `FORMWORK_HOME` for the app steps of item 3 when the app allows it.

## Acceptance

- Every check has a result with evidence, or the exact reason it is blocked.
- The config folder is back as it was (same file list and sizes); 4.4.1 is installed at the end; the backup is removed once checked.
- Start Word only if it is not running; quit it after.
- Synthetic files only. Never write names or content from `samples/`, nor the real organization name.
- Report: the table, then at most 15 lines (open points, what you removed and kept). Do not wait more than 4 minutes for anything.
