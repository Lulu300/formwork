# FIX-79 report

Base `543052a6cc2ebce7a83521d86f882adc4b856c4e`, code tip `c1df5c23f904457f3d4b526027960f3106a83713` (branch `fix/79-file-safety`; `46e566aa` plus the Windows lint fix after windows.yml run 3809: the Unix-only test imports in `files/source.rs` were unused on Windows and now live in that test). Owns widened by the coordinator with `crates/core/src/home.rs` and `crates/core/Cargo.toml`.

1. **Windows hard links.** `home::write_keeping` counts links on every platform; Windows reads `number_of_links` from `GetFileInformationByHandle` through `winapi-util` 0.1 (Windows-only, already locked through `same-file`; the lock gains one edge). A linked file is written in place on Windows as on Unix.
2. **In-place writes.** The new bytes are always written in full beside the file and synced first; a linked target then gets them copied over in one pass after a fresh comparison, then synced. A failed copy keeps the staged `.formwork-*.tmp` and names it in the error. Fully atomic is not possible: `rename`/`MoveFileEx` install another file, which the other names never follow; `write` is not crash-atomic across blocks (POSIX promises atomicity only for pipes up to `PIPE_BUF`); clone ioctls (`FICLONE`) are filesystem-specific and not documented as crash-atomic, and APFS `clonefile` only makes new files. So a crash during the copy leaves the target half written, with the whole new content beside it; disk-full now mostly fails while staging, before the target is touched.
3. **Late saves.** Write-back and `version bump` compare through an open handle (bytes plus a stamp: size, mtime, and dev/ino on Unix), then compare again inside `write_keeping`'s `ready` check, just before the rename or copy. Changed → left alone (`Replaced::Changed`). On macOS and Linux the compared file stays open across the rename, and a write that lands in it afterwards gives the new warning `ENC-06.source-overwritten` (EN/FR). Windows closes it before the rename (it cannot rename over an open file) and has no file identity in the stamp (std `file_index` is unstable). ENC-06 states what is still not seen.
4. **Tests.** All three run on every platform unless marked: core `home::tests::enc_06_guarded_writes_stage_beside_then_replace_or_copy_over_hard_links`, ops `files::source::tests::enc_06_a_save_while_the_new_bytes_are_written_leaves_the_file_alone`, `files::source::tests::enc_06_a_save_into_the_file_after_the_last_comparison_is_reported` (Unix), and `outputs::enc_06_hard_linked_sources_and_outputs_keep_their_other_names`. Mutations checked: with link detection off, the core test, the outputs test and `ops::enc_06_guarded_writes_keep_permissions_hard_links_and_attributes` fail; without the recheck, the source test fails.
5. **Windows CI must prove** (not compiled here): clippy clean with `winapi-util`; the core, source (first test) and outputs tests above pass, which shows that the link count works and the in-place copy reaches both names; `ops::enc_06_a_source_held_by_another_program_fails_the_bump_with_the_reason` still gives `usage.source-held`, now that a read handle is open during the write probe.
6. **GUIDE lines for WP-192** (numbers at the base): `docs/GUIDE.md:364` (`--write-back` row: the file is checked again just before the replacement; a late save on macOS/Linux is warned as overwritten; only a save in that last instant is not seen). `docs/GUIDE.md:1163`: drop "Windows does not detect hard links and replaces the file". Hard links are now detected on all three systems. Say that a crash leaves the whole new content in `.formwork-*.tmp` beside the file, and replace "An editor that saves … is not seen" with the narrowed limit. Also stale: `docs/spec/cli.md:88` (WP-186 owns it), `README.md:190` (hard links now on all systems). The coordinator writes the CHANGELOG.
7. **Open points.** `files::attributes_warning` now also emits the overwritten warning, through the callers' unchanged code; rename it (e.g. `replaced_warnings`) once `convert.rs` and `document.rs` are free. The copy-failure detail "the new content is kept in …" is English inside the I/O detail, like the OS text. The new tests could be added to `pitfall-evidence.json` (not owned). There is no FIX-73 report in `docs/work`; I read the FIX-73 brief and merge `176324a1`.
8. **Cleanup.** fw archive removed. Retained: verify scratch `$TMPDIR/formwork-fix79-verify2.NaPqEyOYPy` (284 KB; the first run's scratch removed), worktree `target/` (13 GB) and `app/node_modules` (107 MB) from `npm ci`.

## Evidence

`fw verify FIX-79 --base 543052a6… --scratch $TMPDIR/formwork-fix79-verify2.NaPqEyOYPy`, fw archived from the base, `RUST_TEST_THREADS=3`, 1-minute load under 20: complete in 311 s at tip `c1df5c23`, tree `7e62ab17`. fmt, clippy `-D warnings` ok; `cargo test --locked` 1926 passed, 0 failed, 9 unavailable (environment skips: ECMA schemas, Typst, Word, ONLYOFFICE); tooling 71 passed; CLI build ok; app `npm test` 535 passed, app clippy ok, `cargo test -p formwork-app` 134 passed, 2 unavailable, `cliPresent: true`. Logs: `FIX-79.json`, `FIX-79.txt`, `FIX-79.log` in that scratch. The first run at `46e566aa` gave the same counts (428 s). `./fw check FIX-79 --base 543052a6…`: scope OK. Windows lint and tests are pending on the new tip.

## Independent review

## FIX-79 review: PASS

Revision: tip 5a54ee9fdee4f2ca8cbab31dbfe4ddab53f27899 (code 46e566aa), base 543052a6cc2ebce7a83521d86f882adc4b856c4e, clean tree f37d4897.

### Evidence
- fw archived from the base: `fw context` and `fw check FIX-79`: scope OK (11 paths).
- `fw verify FIX-79 --base <base>` (RUST_TEST_THREADS=3, 346 s): cargo test 1926 passed, 0 failed, 9 unavailable (environment skips); node 71 passed; CLI build ok; npm test 535 passed; formwork-app 134 passed, 2 unavailable. Files: FIX-79.json, FIX-79.txt, FIX-79.log, verify.out (this folder).
- Probe on macOS (synthetic, local APFS): hard-linked a.md/b.md with Finder-tag xattr and mode 640, then `version bump`: both names identical and updated, link count still 2, mode and xattr kept, no `.formwork-*.tmp` left. Racing appender (40 appends over a bump, 6 runs): no line lost, no stray temp file.
- Code read: staged file removed on success (persist / copy_over drops temp), kept and named on a failed copy (`home.rs` copy_over). Second comparison runs in `ready` after staging, before rename/copy; any mismatch, vanished file or changed stamp gives `Replaced::Changed`. Post-rename check `saved_since` is Unix only and skipped for in-place writes. On Windows the compared handle is dropped (`then_some` drops it) before the rename; `links` opens and closes its own read handle with default share-all. Cargo.lock gains only the `winapi-util` edge (0.1.11, already locked).
- ENC-06 text matches the behavior and lists what stays unseen.

### Unavailable
- Windows compile/test (CI), Linux run, NAS/SMB/NFS (the worktree volume is local APFS), independent mutation reruns (I did not alter the branch).

### Non-blocking notes
1. `crates/core/src/home.rs` copy_over: the wrapped error built with `io::Error::new` drops the raw OS code, and a copy failing with PermissionDenied after it started would be turned by `source.rs` `refused()` into the "read-only" usage message, losing the "kept in <tmp>" text. Very unlikely (the write open already succeeded).
2. `crates/ops/src/files/source.rs` `holds`/`Stamp`: compares mtime and dev/ino between an fstat and a later stat. On a file system with unstable inodes or timestamps (some SMB/NFS mounts) this could give a false "changed" (safe: left alone with a warning). Not testable here.
3. `docs/spec/cli.md:88` is stale (Unix-only hard links, "not detected on Windows"); owned by WP-186, listed by the author.
4. `files::attributes_warning` now also returns the overwritten warning (naming, author noted).

### Round 2 at e12eee17 (Windows test imports)

- PASS for the delta 5a54ee9f..e12eee17: the two imports now sit in the Unix-only test that uses them; nothing Windows uses moved into a Unix scope; no other cfg gap found by reading. `cargo clippy -p formwork-ops --all-targets -D warnings` ok; `cargo test -p formwork-ops files::` 7 passed; `fw check FIX-79` scope OK (11 paths). Report delta has no private paths.

### CI

- Windows runs 3815 (tests) and 3816 (lint) on e12eee17: success. Run 3809 on 5a54ee9f had failed on the unused imports.
