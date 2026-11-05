# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **7 — complete** (WP-22 to WP-24 and FIX-8 merged with verifier PASS; on 292b2ec: Linux run 1654, macOS run 1656 (macos and package jobs) and Windows run 1655 all green; FIX-8 Linux run 1678; 530 tests). Gate approved by the user on 2026-11-05 after editing a converted document in Word (paragraph, list item, title, comment with reply, tracked insert). V1 released as 1.0.0 on 2026-11-04. V2 scope in SPEC draft 0.3 (§4); phases 8–10 in PLAN.md. **Phase 8 (PDF) in progress**: WP-25 first, then WP-26. Windows runner: label `windows`, Node, Rust and LibreOffice installed, no Word yet.

| WP | Status | Branch | Notes |
|---|---|---|---|
| WP-00 | done | merged | Phase 0 approved by the user |
| WP-01 | done | merged | Verifier PASS round 3 (round 3 approved by the user) |
| WP-02 | done | merged | Verifier PASS round 1 |
| WP-03 | done | merged | Verifier PASS round 2 |
| WP-04 | done | merged | Verifier PASS round 2; scope extended with WP-03 integration and fixture round trip |
| WP-05 | done | merged | Verifier PASS round 2 |
| WP-06 | done | merged | Verifier PASS round 2; 88 fixtures |
| PG1 | done | merged | Phase 1 gate fixes asked by the user: versions as written, corrupt profiles skipped, readable plain URLs and e-mails. Verifier PASS on each |
| INT-1 | done | merged | `check` test (`crates/docx/tests/check.rs`); fixture round trip on 80 fixtures (via WP-04) |
| WP-07 | done | merged | Verifier PASS round 2 |
| WP-08 | done | merged | Verifier PASS round 3 (round 3 approved by the user). Backlog: no "first heading" body start; `cc:` filling drops `w:dataBinding` |
| WP-09 | done | merged | Verifier PASS round 3 (round 3 approved by the user). Backlog: reading back field values edited in Word; vMerge in HTML tables |
| INT-2 | done | merged | End-to-end MD → DOCX → MD over 80 fixtures (QUO-01, IMG-08 lossy by rule); fixes for COD-02, QUO-02, LST-07, images, bookmark ids. Verifier PASS round 4 (rounds 3–4 approved by the user) |
| FIX-1 | done | merged | Verifier PASS round 2. Also: front-matter options now reach the writer; no numbering learned into the default style (`strip_heading_numbers` default done in FIX-3) |
| FIX-2 | done | merged | Verifier PASS round 6 (rounds 3–6 approved by the user; rounds 5–6 fixed by the coordinator): clickable task boxes, lists inside quotes, `thematic_break` option, read levels and indents bounded |
| FIX-3 | done | merged | Verifier PASS round 2: deep headings extend the numbered heading chain (HDG-08), lighter default code styles, `strip_heading_numbers` on by default with a chain. Backlog: chain found by built-in heading names only (profile style mappings not followed) |
| FIX-4 | done | merged | Verifier PASS round 2: body starts on a new page after the TOC (TPL-18, option `page_break_after_toc`, on by default; no double break). Note: an explicit `<!-- pagebreak -->` right after a TOC reads back as the added break (output equivalent) |
| WP-10 | done | merged | Verifier PASS round 2: `formwork-ops` (shared file operations) and CLI. Backlog: `profile import` replaces a same-id profile without asking |
| WP-13 | done | merged | Verifier PASS round 2. Template not yet opened in Word or LibreOffice (phase gate, WP-14) |
| WP-11 | done | merged | Verifier PASS round 1: `formwork mcp` (8 tools) and `formwork://guide` |
| WP-12 | done | merged | Verifier PASS round 1: Convert screen (FR/EN, light/dark), profile import. Backlog: ops `output_path` so the app shows the exact output name; engine messages stay English in the French UI |
| FIX-5 | done | merged | Verifier PASS round 2: plain DOCX with the default profile, explicit values embedded, MCP direction checks, empty optional fields cleared, `first_h1` default, typed errors, `output_path`, no silent profile replacement |
| FIX-6 | done | merged (verifier PASS round 2) | Defects from ACCEPT-3 C5 (user-approved): extra table cells kept + TBL-08, same warning lines in convert and check |
| ACCEPT-3 | done | report | CLI 16/16 and MCP 8/8 pass (C5 after FIX-6). Minor defects fixed in FIX-7. See ACCEPT-3-report.md |
| FIX-7 | done | merged (verifier PASS round 1) | ACCEPT-3 minor defects (user-approved): readable field keys, minimal front matter edits |
| WP-14 | done | merged | Verifier PASS round 1: LibreOffice check (91/91 in Linux CI), perf (about 0.1 s each way), app memory (RSS 201 MB, footprint 79 MB), samples check, MSRV and app checks in CI. Local macOS LibreOffice run: 91/91 |
| WP-15 | done | merged | Verifier PASS round 1: docx modules pub(crate), slug in core, ops::check_markdown, chrono only, PRF-01 for misnamed packages, app opens only the last conversion files |
| WP-16 | done | merged | Verifier PASS round 1: README (install, quick start, company template, MCP, uninstall), docs/GUIDE.md, CHANGELOG.md (1.0.0 unreleased), SPEC §4 rows. Backlog: a template without `styles.xml` is accepted by `profile new` then fails convert; `profile new --id default` takes the file name as profile name |
| WP-17 | done | merged | Verifier PASS round 1, plus a CI fix (upload-artifact v3; v4 is unsupported on Forgejo): version 1.0.0 from the workspace only, Formwork icon, `scripts/package-macos.sh` (universal unsigned `.pkg`, ad hoc signed, `._*` AppleDouble entries stripped), dispatch-only `package` job (run 1520 green, artifact kept), docs/RELEASE.md. Icon to approve at the gate. Gate defect fixed by the coordinator (fix/pkg-modes): the CI runner's umask 077 made installed files root-only, so Finder could not open the app; payload modes are now normalized and checked |
| WP-18 | done | merged | Verifier PASS round 1: `windows.yml` (probe on dispatch; tests and app checks on PR and dispatch, pwsh), LF checkouts (`.gitattributes`), Windows test fixes (paths, zip system byte, app manifest and origin); Windows run 1575 green, 453 tests. Backlog: CRLF Markdown keeps CR in code blocks (ENC-02, no test); the VM's pwsh profile logs an `fnm env` error on each step (VM-side fix) |
| WP-19 | done | merged | Verifier PASS round 2 (round 2 test runs redone by the coordinator after a full disk): catalog of 103 messages, EN and FR, keyed and typed; CLI/MCP output unchanged, JSON adds `key`/`args`; app shows warnings and errors in the UI language. Note: error details from YAML, zip and I/O stay in English inside French texts |
| WP-20 | done | merged | Verifier PASS round 1: `body.start: first-heading` (and inspect proposes it), bound content controls keep `w:dataBinding` and update the bound XML (TPL-19 when it cannot), heading chain through profile mappings, styles part added to templates without one (TPL-15), `Default` name kept, `profile remove` in ops/CLI/MCP (9 tools). Note: a bound node with child elements drops its binding (TPL-19) |
| WP-21 | done | merged | Verifier PASS round 2: HTML tables with `rowspan`/`colspan` ⇄ Word merged cells (TBL-09), one tag stack shared with inline HTML, `scripts/schema-check.sh` (ECMA-376 WML XSDs, pinned download; 0 of 472 parts fail) in the Linux job, `convert-fixtures.sh` shared with the LibreOffice check |
| WP-22 | done | merged | Verifier PASS round 4 (round 4 checked by the coordinator: tooltip cleanup and note relationships): `block_hashes` hold the model each source block reads back as (filled at MD → DOCX by reading the DOCX back), Myers alignment (`similar`) plus moved blocks; unchanged blocks, definitions included, come back byte for byte; every fixture round-trips byte for byte (LOSSY list removed). Also: link titles read from `w:tooltip`; footnote and endnote links resolve against their own part |
| WP-23 | done | merged | Verifier PASS round 2: field record in the embedded metadata (key, source, target, text, format, separator, `text:` occurrences with surrounding text or label), read back at DOCX → MD for `cc:`, `prop:`, `choice:` and `text:`; the Word value wins with WRD-11 warnings (changed, emptied, not found, ambiguous, bad date, untraceable). Backlog: `MM/yy` dates do not parse back (bad-date warning); `inspect` reads a three-word bracket placeholder (`[Nom du vérificateur]`) as a date |
| WP-24 | done | merged | Verifier PASS round 3 (round 3 checked by the coordinator: one helper reused): `<name>.review.md` with comments (replies threaded to their root, resolved, anchor text, escaped text) and tracked changes (insert, delete, move, format incl. table and section properties) from body, headers, footers and notes; `force` rule; CLI, MCP `review` and app outputs; WRD-02 warning removed (logged instead) |
| FIX-8 | done | merged | Gate defect, fixed by the coordinator, verifier PASS: no INL-11 warning for formatting on runs without text (Word formats comment reference marks); formatted symbols still warn |
| WP-25 | in progress | wp/25-pdf-engines | PDF engines (Opus) |
| WP-26 | ready | — | PDF through ops, CLI and MCP (after WP-25) |
