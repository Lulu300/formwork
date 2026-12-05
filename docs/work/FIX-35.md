# FIX-35: Windows before 4.1.0

Goal: `windows.yml` is green on main, and a PDF asked with the `auto` engine on Windows never waits for the Word engine, which hangs there.

Read:
- AGENTS.md;
- `docs/pitfalls/PDF.md`;
- `crates/pdf/src/{lib,word_windows,process}.rs`;
- the failing tests below and the code they test;
- README and `docs/GUIDE.md`, the lines on PDF engines and Windows.

Owns:
- `crates/pdf`;
- the code and tests behind the four failures;
- `docs/pitfalls/PDF.md` and the spec PDF section (`docs/spec/pdf.md`);
- README and GUIDE lines about the PDF through Word on Windows;
- one `CHANGELOG.md` line under `[4.1.0]`.

## Facts from the coordinator's check on the Windows VM (2026-12-05)

The VM runs Word LTSC 2024 in a user session.
- Word itself exports Formwork 4.1 outputs to PDF when PowerShell 7 drives it.
- Through `powershell.exe` (Windows PowerShell 5.1), the export in `word_windows.rs` hangs every time and leaves an empty PDF. These variants were tried: the engine's own script, `SaveAs2` with format 17, `-MTA`, and `ExportAsFixedFormat` with every argument.
- `auto` picks Word first, so a PDF on Windows with Word installed waits for the 120 s timeout and then fails.
- The real fix (driving Word through COM from Rust) is 4.1.1, not this package.

## Deliver

1. **`auto` on Windows tries LibreOffice before Word.** macOS keeps Word first. Add a PDF pitfall row with a new ID for "the Word engine on Windows hangs under Windows PowerShell 5.1": what happens, and what Formwork does. Asking for `--pdf-engine word` on Windows still runs the Word engine. README and GUIDE say plainly that the PDF through Word on Windows does not work yet: use LibreOffice or a theme. Test the order with the existing `choose` tests (`#[cfg]` per OS, or a function that takes the OS).
2. **The four `windows.yml` failures on main 8f2861d** (run 3133). For each one, find the cause. Fix the product when the bug is real. Fix the test only when the test is wrong on Windows, and say which case applies.
   - `crates/cli/tests/cli.rs:2080`, `theme_files_export_set_preview_and_a_first_word_template`: the expected preview `…\cache\previews\acme\theme\en\<hash>\1.png` is missing.
   - `crates/cli/tests/torture.rs:108`: `formwork convert ns-very-deep.md --theme paper --to pdf` fails with "Typst could not export the PDF: the theme helper stopped early". A stack overflow in the helper on Windows (1 MB main-thread stack) is likely. If so, run the deep work on a thread with a larger stack, or bound the depth with a warning. Never let it crash.
   - `crates/core/src/family/tests.rs:1197`, `a_profile_without_theme_files_keeps_the_hash_it_had_before_4_1`: the hash differs on Windows. Check whether the cause is line endings in a checked-out fixture (`.gitattributes`) or a hash that depends on the OS (path separators). The latter would make previews stale on Windows and is a product bug.
   - `crates/ops/tests/ops.rs:453`, `img_01_check_markdown_skips_local_images_and_check_file_checks_each`: Windows gives `IMG-01` where `IMG-04` is expected, probably a path or URL read differently there.
3. **CI.** Dispatch `windows.yml` on your branch. It runs on the Windows runner. Get it green, and ci.yml on Linux green too.

## Acceptance

- Each fix has a test, or a Windows-only test that `windows.yml` runs. "Done means" passes on the Mac.
- `windows.yml` and ci.yml are green on the branch.
- Hard rules:
  - never read `samples/`;
  - never touch the installed app or the real Formwork folder;
  - never start Word;
  - no window or browser tab;
  - no VMs, `docker` or `rustup`;
  - never write a real organization name.
  - Do not log into the Windows VM; read the CI logs instead.
- Branch `wp/fix-35-windows` from `main`, in `../md2docx-fix35`. Report in at most 15 lines. Clean up per Disk hygiene.
