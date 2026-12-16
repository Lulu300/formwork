# FIX-80 report — MCP cancel stops a PDF export; macOS heap trim

1. Cancel: new `formwork_pdf::export_cancellable` (`export_with` calls it with no cancel); `ops::convert` passes `request.cancel` for Markdown and DOCX inputs, previews pass none. `process::run` and the engine lock look at the cancel every 50 ms; a cancel kills the engine and every process it started (the existing tree kill), and the export ends with the interrupted I/O error that `Cancel::caused` already recognises. No PDF is written (`Claim` only delivers on success); the work folder goes.
2. LibreOffice (init and export runs), ONLYOFFICE (every `x2t` pass, and the hidden app of a font-list refresh, which then records nothing), Word on Windows (kills the Word this export started), Word on macOS (kills `osascript`, then the existing clean-up script asks Word to close the document; a Word Formwork started that does not answer within 20 s is `pkill`ed, as after a timeout; the user's own Word gives `pdf.failed` "Word could not be cleaned up").
3. Process group: the engine stays in Formwork's group on purpose (Ctrl-C, and an MCP client killing the server's group, still stop it), so the cancel kills its whole process tree rather than a group of its own.
4. Heap trim: `malloc_zone_pressure_relief` frees nothing on macOS 27.2.1 (NULL, per zone, and `malloc_memory_event_handler` 2/4: 0 bytes returned, footprint unchanged, see evidence). Removed the macOS branch of `trim_heap`; Linux `malloc_trim` and Windows `HeapCompact` stay, so callers stay.
5. Tests: process (cancel kills engine and grandchild; cancel before start; lock wait cancelled), ONLYOFFICE pass cancelled, MCP end to end with a slow fake `soffice` (SOFFICE + TMPDIR): engine and its child killed, no PDF, no work folder, call ends. Existing PDF test binaries untouched. Specs §11 and §13 updated; no new catalog message.
6. Open: (a) MCP never shows the "Word could not be cleaned up" outcome: rmcp 3.12 drops the reply of a cancelled request (service.rs "dropping response for cancelled request"), so it reaches only library callers. A dedicated catalog message with a pitfall ID needs `crates/core/src/message.rs` and `docs/pitfalls/PDF.md` (outside Owns): coordinator's call. (b) Real Word cancel not run: a temp `word-export` triggers Word's "Grant File Access" prompt and the user's Formwork folder is off limits; fake-Word JXA tests cover the clean-up. (c) Windows code not compiled here (no Windows target installed): CI or the VM must build it. (d) Linux untested locally.
7. Cleanup: removed the two 359 MB CLI copies, heap binaries, the fw archive; measure homes and TMPDIRs self-removed. Kept: this scratch (548 KB) and the worktree with `target/` (12 GB).

## Evidence

- Base 58f80b7269eaa3d99b80037b608845626aaee9a4, tip e2d553c201ba1cbeee8377220e94de15b9e0180f, tree 65bdfb430b21bad6a16a984650b458abe0881239, branch fix/80-mcp-cancel, clean.
- `fw verify FIX-80` (trusted archive at base, RUST_TEST_THREADS=3): complete in 396 s; fmt, clippy ok; cargo test 1910 passed, 0 failed, 9 unavailable; node 53/0; CLI build ok; npm 495/0; app clippy ok; app tests 134/0, 2 unavailable (the 11 skips: Word installed 3, Word opt-in 2, ONLYOFFICE opt-in 4, ECMA schemas 1, Typst render 1). Load 22 → 20. Logs: verify/FIX-80.{json,txt,log}, verify-console.txt, verify-load.txt.
- Cancel, time from `notifications/cancelled` to the end of the call (server exits after stdin close), debug CLI, 120-section document with TOC, cancel 1 s after the engine starts, 3 runs each, load 49–85 on 18 cores (measure/cancel.jsonl, tools/cancel-measure.mjs):
  - LibreOffice before 9358/9046/9545 ms, PDF written; after 185/147/149 ms, no PDF.
  - ONLYOFFICE before 9510/7209/6186 ms, PDF written; after 246/235/208 ms, no PDF.
  - Reply to the cancelled request: none in every run (MCP drops it, before and after); `ping` answered in ≤1 ms.
- Heap (measure/heap.txt, heap/relief.c): 200k blocks freed, footprint 76.7 MB (512 B/8 KB mix) and 357.9 MB (100 B/70 KB mix) before and after `malloc_zone_pressure_relief(NULL,0)`, per-zone relief and pressure events: 0 bytes returned each time; still 355.9 MB 16 s later. vmmap: "Malloc Small (empty)" 329 MB dirty, physical footprint 339.4 MB after relief.

## Independent review

# FIX-80 review: PASS

Revision: base 58f80b7269eaa3d99b80037b608845626aaee9a4, tip e2d553c201ba1cbeee8377220e94de15b9e0180f, tree 65bdfb43..., branch fix/80-mcp-cancel, clean. Verifier: independent Mac session.

## Done means (fw archived from the base, RUST_TEST_THREADS=3, CARGO_BUILD_JOBS=3)
- `fw context`, `fw check`: scope OK (14 paths, all within Owns).
- `fw verify FIX-80 --scratch <fresh>`: complete in 545 s; fmt and clippy ok; cargo test 1910 passed / 0 failed / 9 unavailable; node 53/0; CLI build ok; npm 495/0; app clippy ok; app tests 134/0, 2 unavailable. Same counts as the author. Files: verify/FIX-80.{json,txt,log}, verify-console.txt, check.txt, context.txt.

## Criteria
1. Cancel: process::run and process::lock poll the cancel every 50 ms; kill_tree kills the whole descendant tree (ps snapshot, one `kill -s KILL`; taskkill /T /F on Windows) then the child. Tests: process.rs (cancel kills engine and grandchild; cancel before start starts nothing; lock wait cancelled), onlyoffice (cancelled pass), cli mcp.rs end to end with a slow fake soffice (engine and child gone, no PDF, no work folder). Cancel error is Interrupted I/O, which Cancel::caused already recognises, and Claim delivers only on success, so no partial PDF. ONLYOFFICE toc passes propagate the error with `?`; the font-list refresh stops and records nothing. Word macOS: osascript killed, clean-up script closes the document (20 s, not cancellable), a Word Formwork started that fails to answer is pkilled, the user's own Word is never killed (gives "Word could not be cleaned up"). Word Windows: kills only the PIDs this export started (new_pids vs `before`); loop logic sound on reading (cancel, timeout, disconnect, result). Windows not compiled here; left to CI.
   Accepted coordinator positions: engine stays in Formwork's group, tree kill; no new catalog message.
2. Heap trim: macOS branch removed, Linux malloc_trim and Windows HeapCompact kept; author's heap evidence (0 bytes returned, NULL and per-zone) is consistent and documented in the doc comment.
3. Tests and specs: as above; docs/spec/mcp.md and pdf.md updated; existing PDF test binaries untouched; no new MCP message.

## My own measure (LibreOffice, debug CLI, load 21-22, author's cancel-measure.mjs, temp home/TMPDIR, synthetic doc, no Word)
- Cancel 1 s after engine start (first-start init run): stop 123 and 106 ms, call end 125 and 108 ms, no PDF, no reply (rmcp drops it), only the lock file left in TMPDIR (kept by design), no leftover process. Author: before 9.0-9.5 s, after 150-185 ms: plausible.
- Non-cancelled control (cancel arrived after the export finished): PDF written, reply "result". Not a regression.
- Cancel of grandchildren, lock-wait and before-start covered by the unit/e2e tests above (passed in verify).

## Unavailable checks
- Real Word cancel (needs the user's Formwork folder, off limits; fake-JXA tests cover clean-up), Windows build/behaviour (CI), Linux, ONLYOFFICE live measure (author's numbers only; its unit test passed).

## Observations (not blocking)
- lock() now polls try_lock every 50 ms instead of blocking: no FIFO fairness between waiting exports; acceptable.
- kill_tree snapshot race (a process forked between ps and kill) pre-exists; not worsened.

## Cleanup
Removed the fw archive and verify scratch; no soffice running. Evidence retained in /tmp/formwork-review-fix80 (small). The worktree target/ is the author's.

Windows tests on the tip: windows.yml run 3793, success.
