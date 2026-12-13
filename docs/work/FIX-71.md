# FIX-71: line breaks after a Word save, and a locked Markdown on write-back (Opus)

Goal: a multi-line value saved by Word comes back with plain line breaks and no spurious warning, and write-back to a Markdown file another program holds gives a clear warning instead of a raw OS error.

Read:
- AGENTS.md (Done means, principles, Disk hygiene);
- the WP-155 findings below; `docs/work/FIX-412b.md`, `docs/work/FIX-412c.md`;
- `docs/spec/front-matter.md` (write-back), `docs/spec/cli.md` (exit codes, write-back), `docs/spec/template-fields.md` §10 (several values, document properties), PITFALLS ENC-06, WRD-11, TPL-40, TPL-41;
- the field and property read-back in `crates/docx/src/template/read_back.rs`, `crates/core/src/front_matter.rs` (`set_list`), the write-back in `crates/ops/src/convert.rs` and `crates/ops/src/files.rs`.

Owns: the files above, their tests (core, docx, ops, cli test binaries), the message catalog line if a new message is needed (`crates/core/src/message.rs` and its test), ENC-06 and WRD-11 rows, the spec sentences above, a CHANGELOG `[Unreleased]` "Fixed" line.

## Findings (WP-155, Windows VM, Word LTSC 2024, 2026-12-13)

1. After a Word **Save**, an untouched repeated `status` (two lines) comes back as `Draft\r\nReview`, with a spurious WRD-11 on `status-2` (the field that writes the Status document property). Both lines are kept and the second round is stable.
2. With the Markdown held open by a program that shares reads only (Windows), `--write-back` stops with the raw OS error "used by another process", exit 1. Outputs are kept and the source is untouched, but there is no ENC-06 and no clear message.

## Deliver

1. Read back normalizes `\r\n` and `\r` to `\n` in field values and document properties before comparing or splitting, so an unchanged multi-line value gives no warning and no `\r` reaches the front matter.
2. A write-back that cannot open or replace the Markdown because another program holds it keeps the outputs, leaves the source untouched, warns ENC-06 (or a new ENC-06 message) saying the values were not written back and why, sets `input_updated: false`, and exits 2 like the other kept-source case. Other write errors keep failing as today.

## Acceptance

- "Done means" passes, with `cargo clippy -p formwork-app --all-targets -- -D warnings` and `cargo test -p formwork-app`.
- Tests: a value and a core property with `\r\n` read back as `\n` without WRD-11; a write-back to a locked file (simulate portably, e.g. a read-only target or an injected error, and with a real share-read lock on Windows under `cfg(windows)`) gives the warning, `input_updated: false` and exit 2.
- Windows VM: repeat the WP-155 checks: Word save of a repeated status, then convert back (no `\r`, no WRD-11); write-back with the Markdown open in a program that locks it (exit 2, ENC-06).
- Branch `fix/71-crlf-and-locked-source`, worktree `../md2docx-fix71`. Report (at most 15 lines) to the file the coordinator names. Keep the worktree for the verifier.
