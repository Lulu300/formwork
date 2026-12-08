# CHECK-106a: release and Word checks on the Windows VM (Opus)

Goal: do the RELEASE.md checks never done since 4.3.0 that run on Windows and Word, on 4.4.1 as released. Report only; if a check fails because of a product bug, describe it so that the coordinator can write FIX-45. CHECK-106b does the Mac part.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/work/STATUS.md`: "User decisions" and "Release and Word checks (CHECK-106)", and the Notes on Word in session 0;
- `docs/RELEASE.md` §3 and §5 Windows;
- pitfall MER-01 (`docs/pitfalls/MER.md`) and the PDF engine part of the spec only if a result needs explaining.

Owns: nothing in the repository. Scripts and files you write live in your scratchpad or a `formwork-` temp folder on the VM, removed at the end.

User decisions (2026-12-08, word for word): "PDF via Word, l'agent peut le faire sur Windows et sur Mac vu qu'il y a Word sur les deux. Et les 2 autres points, pareil, il faut qu'un agent le teste" and "on peut juste refaire un test d'installation en supprimant le plus possible ce qui a été fait, l'agent peut le faire automatiquement pour voir si ça marche ou pas."

Access: `ssh -o BatchMode=yes vm-windows` (user `agent`, PowerShell). The 4.4.1 setup file is an asset of Forgejo release 57 (`https://<forgejo-host>/Lulu300/formwork`, host from `git remote get-url origin`, token: `security find-generic-password -s formwork-forgejo-api -w`, never printed); check its `.sha256`.

## Deliver

A table: check, result (pass, fail, blocked), evidence (command and key output), and for each fail the steps to reproduce.

1. **Reinstall on the VM**: uninstall Formwork if present, remove what is left (`%LOCALAPPDATA%\Formwork`, the user `PATH` entry; keep `%APPDATA%\Formwork\config` but back it up first), install the 4.4.1 setup file silently, then every §5 Windows check that does not need a second account: `formwork --version` from a new process, the app starts (and stops), a Markdown file with a formula and a Mermaid diagram to DOCX and back, the uninstall entry's version, one `PATH` entry after a second install, uninstall removes the program and the `PATH` entry and keeps the profiles. Leave 4.4.1 installed at the end.
2. **PDF through Word on Windows**: `formwork convert report.md --to pdf --pdf-engine word`, and compare the PDF's page count and headings with Word's layout. Session 0 hangs `ExportAsFixedFormat`: find a way to run in an interactive session (for example a scheduled task tied to a logged-on user, or an auto-logon), or report precisely why it cannot run and what the user would have to do once.
3. **A diagram picture edited in Word**: convert `tests/fixtures/mer/MER-01-families/`, open the DOCX in Word through COM, change one diagram picture (resize or crop), `Save`, convert back: the picture comes back as an image with an MER-01 warning, the rest unchanged. Also one equation edited: it comes back as LaTeX.
4. **A layout-rules profile in Word**: a synthetic profile with heading page breaks, `toc_levels` and `split_rows: false`; convert a document with a long table and several heading levels; open in Word through COM and check each rule (page of each heading through `Range.Information`, TOC levels, the table rows' `AllowBreakAcrossPages`).
5. **Linux**: no run here. Find the last `linux.yml` package run on the 4.4.1 commit through the API and note its result and run number.

## Acceptance

- Every check has a result with evidence, or the exact reason it is blocked.
- Start Word only if `WINWORD.EXE` is not running; quit it after and kill only what you started. Create the session 0 Desktop folders only for the check and remove them after.
- Synthetic files only on the VM. Install nothing else on the VM.
- **Never touch the Mac's** installed app, `/usr/local/bin/formwork` or Formwork folder; never start Word on the Mac; no clicks or keys on the Mac.
- Never write names or content from `samples/`, nor the real organization name.
- Report: the table, then at most 15 lines (open points, what you removed and kept on the VM). Do not wait more than 4 minutes for anything.
