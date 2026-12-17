# WP-192 report: version 4.14.0

Base `b8c85758592b201444b18542c385719a480197c9`, branch `wp/192-release-4-14`, release commit `ce25fcf8` (tree `108a17d8`). Nothing was tagged, pushed, published or dispatched. Word was never started; LibreOffice 26.8.3.1 headless only. Every run used a temporary `FORMWORK_HOME`; the user's Formwork folder and `/Applications/Formwork.app` were not touched. Mac: Apple M5 Pro, 18 cores, macOS 27.2.

## What changed (acceptance 1 to 4)

1. Version 4.14.0 in `Cargo.toml` and `Cargo.lock` (`cargo update --workspace`, only workspace crates), commit `release: 4.14.0`. The profile format is unchanged (format 3): no new profile key in the phase.
2. `CHANGELOG.md` `## [4.14.0] - unreleased`: Added (parity across surfaces, field editor, conversion form copies, Advanced tab, document tools, per-conversion options, template tools, CLI, the eight MCP tools, starter, plain-mode read, read-back warnings, release preflight and shared corpus), Changed (WP-177 with its figures, MCP cancel, empty-value rule, math and Mermaid override, PRF-02, `values` order, macOS heap trim), Fixed (FIX-79, FIX-84, FIX-85, FIX-81), Compatibility, Library API.
3. What's new, English and French, five lines each, nothing technical, no "Finder tags":
   - EN: the app, the command line and the AI assistant do the same things; "New version" button and history editor; options of one conversion on the work screen; check or inspect a Word template any time, reorder fields and share a value; a Word file saved by another program such as Google Docs gives its fields back.
   - FR: the same five lines in French (`app/src/lib/whats-new/fr.md`).
4. Docs: README (intro, "Upgrading from 4.13", comma at the MCP line, write-back limits, 4.9 settings note under 4.10 and 4.9), GUIDE (write-back rows and known limitation for FIX-79 and FIX-84, plain-mode paragraph, conflict and deleted-TOC reading, `convert_markdown` row with `theme` and `formats: ["html"]`, the cancel line, the app's CLI dependency, MER-02, empty value rule, comma limitation with the WRD-11 warning, new "warnings of 4.14" table, "Reference for Formwork 4.14."), spec README (status, section 15 figures), app.md, pdf.md, md-to-docx.md, mcp.md (4.14 paragraphs, alphabetical order of new `values` keys, cancel), MCP guide (empty values, plain mode), RELEASE.md (figures, 4.13.0 to 4.14.0 upgrade check). Commands and flags of README, GUIDE and cli.md were compared with `--help` of all 46 commands: no flag or command missing. The MCP guide and the two tool tables are held to the 35 tools by the registry test.
   - LibreOffice 26.8.3.1 keeps Formwork's custom XML part on a DOCX save (checked: part present after `soffice --convert-to docx`, and the way back reads the record, no plain mode). The GUIDE now says Google Docs drops it and older LibreOffice may.

## Checks (acceptance 5)

- `fw check WP-192`: scope OK, 14 paths. `fw verify WP-192 --base b8c85758` with fw archived from the base, 3 test threads, at tip `ce25fcf8` (load 5.9 at start, 9.4 at end), complete in 209 s: fmt and clippy ok; cargo test 1972 passed, 0 failed, 9 unavailable (Word, ONLYOFFICE, Typst, ECMA schemas); tooling 74; CLI build; npm test 578 (including the 4.14.0 what's-new check); `clippy -p formwork-app` and `cargo test -p formwork-app` 142 passed, 2 unavailable (Word). A first run at `46ac9b19` (docs only differ) gave the same counts in 450 s at load 10 to 31.
- `scripts/libreoffice-check.sh` (load 12 to 4.9): 292 of 292 documents opened, 0 failures, 436 s.
- `scripts/samples-check.sh` on the private samples (counts only): 1 template, 0 failed commands; plain DOCX to MD exit 2 with INL-11, TBL-04 and WRD-09; round trip of the demo 90 lines in, 90 back, 0 differ.
- CLI round trips on synthetic files: `profile set`, `profile template styles`, `new` converts with no warning, `--math off` recorded in the DOCX and shown back in the Markdown, PDF-10 for a DOCX input, `--set foo= --write-back` leaves the front matter as it was.
- `perf --full` (release, 3 runs, 1-minute load 26 at the time, above the 18 cores, so a busy machine): MD to DOCX 0.108, 0.094, 0.093 s; DOCX to MD 0.083, 0.080, 0.078 s; peak memory 98.8, 94.3, 94.8 MiB; max RSS 118, 114, 114 MB; peak footprint 57.4, 58.3, 57.2 MB. 4.13.0 read 0.091 s, 0.076 s, 95.0 MiB, 114 MB, 57 MB: no change. Rich document with theme PDF and HTML: 1.18 s cold, 0.14 s warm.
- `app-memory.sh` on the release bundle built here (`npm run tauri build -- --bundles app`, release profile, CLI copied in and both re-signed ad hoc), empty folder, three runs each:
  - idle total footprint 98.7, 91.6, 91.0 MB (load 12.1, 10.6, 9.6); app process 37.3, 30.0, 30.3 MB; RSS 212.7, 196.4, 200.1 MB.
  - `--tour convert,profiles,settings`: before the tour 91.5, 91.7, 91.5 MB; after it 115.6, 114.6, 114.5 MB (load 8.9, 6.1, 22.3 at the start; the third ran at 22.3, above the core count, and read the same). App process 32 MB.
  - Against the figures in RELEASE.md: 4.13.0 read 101.6, 102.9, 102.3 MB idle and 128.0, 126.6, 136.5 after the tour; CHECK-176 read 104.4, 103.7, 101.8 and 132.7, 130.9, 125.2. 4.14.0 sits 8 to 11 MB lower idle and 10 to 20 MB lower after the tour, on lower load; the WP-177 same-machine pair (96.0 against 99.9 MB idle, 46.2 against 47.9 MB after a conversion and a preview, app binary 25.4 against 29.5 MB) is the controlled comparison. The app binary here is 25.46 MB.
- `node scripts/mcp-measure.mjs` once (load 11.4): idle 6.9 MB footprint, 28.6 MB after one conversion, 31.9 after five, 46.1 MB after the PDF export and 46.1 MB after 25 s idle (no longer drops: the macOS heap trim was removed by FIX-80); ping 0 ms during a 3.6 s export; a cancel at 1 s stopped the engine 78 ms later, no PDF. 4.13.0 read 6.7, 28.2, 45.4 and 41.4 MB (the idle release was irregular, 24 to 43 MB).
- Not run, with reasons: Word checks and the Windows VM (CHECK-193; Word must not start here); the 4.13.0 to 4.14.0 profile cross-check and the SMB run (need the 4.13.0 package and a Samba container, so they are listed in RELEASE.md for CHECK-193); `package` jobs, dist builds and CI (not approved); `fw suite scripts` (no script changed).

## Open points

- `docs/pitfalls/WRD.md` (WRD-09 trigger) still says files saved by LibreOffice lose the custom XML part; LibreOffice 26.8 keeps it. The file is not in Owns: the coordinator may reword it.
- The 4.9 settings note is in the README (4.10 and 4.9 sections) and the CHANGELOG Compatibility; STATUS "Accepted, not fixed" belongs to the coordinator.
- The what's-new texts are for the user's approval before publishing; the date goes into the CHANGELOG at the tag.
- Idle total footprint of the first run was 98.7 MB, close to the 100 MB target, at load 12; the two other runs read 91 MB.

## Cleanup and retained paths

Removed: archived fw, the bundle copy (108 MB), the temporary Formwork homes and the LibreOffice profile and round-trip folders. Retained: the worktree `~/NAS-Lulu/Lulu/Workspace/Git_Projects/md2docx-wp-192` with `target/` (18 GB) and `app/node_modules`; the evidence scratch `$TMPDIR/formwork-wp192-scratch-XXXX.rYHiaedwe3` (724 KB: `v/` and `v2/` verify logs and JSON, `perf.txt`, `mem-idle.txt`, `mem-tour.txt`, `mcp.txt`, `lo-check.txt`, `samples.txt`).

## Independent review

## WP-192 review: PASS

Base b8c85758, tip ebdc879e (tree f347fd9c), clean worktree. Word never started.

Evidence
- fw check WP-192: scope OK, 15 paths. fw verify (fw archived from base, RUST_TEST_THREADS=3, temporary FORMWORK_HOME): complete 329 s. cargo test 1972 passed/0 failed/9 unavailable; tooling 74; CLI build ok; npm 578; app tests 142 passed/2 unavailable (Word). Log: verify.log.
- Version: Cargo.toml and Cargo.lock (13 workspace crates only), README install names and upgrade sections, GUIDE opening, RELEASE.md header, CLI reports 4.14.0. Remaining 4.13.0 mentions are historical (4.13.0 what's-new, SMB note, upgrade check). No app version file exists.
- CHANGELOG: Added, Changed, Fixed, Compatibility, Library API cover parity, WP-177 figures (47.9 to 46.2, 99.9 to 96.0, 29.5 to 25.4, 114.5 to 110.6 MB), FIX-79/80/81/84 (SMB failed in 4.13.0)/85 (ENC-06.edit-refused), WP-190, FIX-78, eight MCP tools (35), HistoryEntry serde and new Deserialize impls, 4.9 settings note. Figures match RELEASE.md and the report.
- What's new EN/FR: five lines each, same content, nothing technical, no Finder tags in the 4.14.0 section (the only matches are the 4.13.0 section, macOS).
- Docs: brief item 4 follow-ups present (write-back limits, plain mode and LibreOffice 26.8, convert_markdown row, WP-177 lines, README comma and write-back lines, mcp.md alphabetical order, README 4.9 note). Spot checks against the fresh CLI --help: profile set, profile template styles, profile import --dry-run, profile dir --conflict/--on-conflict, convert --math/--mermaid/--write-back, version bump: all match. MCP guide and tool tables held to 35 tools by the registry test (passed). No org names or sample content in the added lines.
- Report measures coherent (perf, app-memory idle and tour, mcp-measure, loads 5.9 to 26 recorded, reasons for unrun checks).

Findings (non-blocking)
1. CHANGELOG.md:27 names "FMT-06" but not the ID `FMT-06.other-variant-key` that the brief asked to cover; the GUIDE table (docs/GUIDE.md:1131) also uses the short ID. Optional reword.
2. docs/pitfalls/WRD.md still says LibreOffice drops the custom XML part (report open point, outside Owns): coordinator to reword.
