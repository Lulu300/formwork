# FIX-36: Word PDF on Windows through COM from Rust (4.1.1)

Goal: on Windows, `--pdf-engine word` exports through Word reliably. Once it does, `auto` tries Word first again on Windows, as on macOS.

User decision (2026-12-05): ship 4.1.0 with the workaround of PDF-09, and fix the Word engine in 4.1.1.

Read:
- AGENTS.md;
- `docs/pitfalls/PDF.md`, PDF-03, PDF-05 and PDF-09;
- `crates/pdf/src/{lib,word_windows,process,workspace}.rs`;
- the PDF engine lines of README and `docs/GUIDE.md`.

Owns:
- `crates/pdf`;
- the `windows` dependency in `crates/pdf/Cargo.toml` (the workspace already locks `windows` 0.62, so add no other version);
- the PDF-09 row of `docs/pitfalls/PDF.md` and `docs/spec/pdf.md`;
- the README and GUIDE lines about the Word PDF on Windows;
- one `CHANGELOG.md` entry `[4.1.1] - unreleased` (Fixed).

## Facts from the coordinator's checks on the Windows VM (Word LTSC 2024, fr-fr)

- Today `word_windows.rs` runs `powershell.exe` (Windows PowerShell 5.1) with a script that opens a copy, updates the fields and the TOCs, then calls `ExportAsFixedFormat(path, 17)`. Under 5.1 it always hangs and leaves an empty PDF, and so do `SaveAs2` with format 17, `-MTA`, and every argument passed. The same script works under PowerShell 7 in a user session.
- In session 0 (no user logged in), `Documents.Open` returns null unless both `systemprofile\Desktop` folders exist, and the export hangs even then. Word export is only supported in a user session. The CI runner runs in session 0, so CI cannot export through Word.
- `pwsh` is not installed on Windows by default, so do not depend on it.

## Deliver

1. **Drive Word from Rust.** Replace the PowerShell script with COM calls through the `windows` crate (late binding through `IDispatch`, `CLSIDFromProgID("Word.Application")`, `CLSCTX_LOCAL_SERVER`) on a dedicated STA thread. Keep the behaviour the script had:
   - a hidden Word instance of its own, never the user's;
   - alerts off;
   - the copy opened read-only;
   - fields and TOCs updated (PDF-03);
   - `ExportAsFixedFormat` to PDF;
   - close without saving, then quit, even on failure.
2. **Never hang.** Keep the 120 s timeout (`process::TIMEOUT`). On timeout, kill only the Word process this export started: find it as the script did, comparing the `WINWORD` ids before and after the start. Report the PDF-05 error. Map COM errors to a clear PDF error that names the step that failed.
3. **Order.** Put Word back first in `auto` on Windows (`AUTO_ORDER`), so it matches macOS. Update PDF-09 to describe the fix ("fixed in 4.1.1"), and update the spec, README, GUIDE and CHANGELOG to match.
4. **Tests.**
   - Unit-test what does not need Word: building the arguments, the process-id diff, and mapping errors to messages.
   - Add a `#[ignore]`d Windows-only test that exports a fixture through Word. The coordinator runs it on the VM in a user session.
   - `windows.yml` `lint` and `tests` must pass. The engine must compile and lint on Windows.

## Acceptance

- "Done means" passes on the Mac, and `windows.yml` (`jobs: tests`) is green on the branch.
- Your report gives the exact command for the ignored test, so the coordinator can run it on the VM.
- Hard rules:
  - never read `samples/`;
  - never touch the installed app or the real Formwork folder;
  - never start Word yourself;
  - never log into the Windows VM;
  - no window or browser tab;
  - no VMs, no `docker`, no `rustup`;
  - never write a real organization name.
- Branch `wp/fix-36-word-com` from `main`, in `../md2docx-fix36`. Report in at most 15 lines. Clean up per Disk hygiene.
