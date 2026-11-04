# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **5 — complete: V1 released** (tag `v1.0.0` on 0ea9c82, Forgejo release https://<forgejo-host>/Lulu300/formwork/releases/tag/v1.0.0 with the package from macOS run 1532 and its SHA-256; Linux run 1531 green). Gate approved by the user (CI-built package from run 1527 installed on the user's Mac: app converts MD → DOCX following the template and back). WP-16 and WP-17 merged with verifier PASS; Linux run 1526 and macOS run 1527 (macos and package jobs) green on 36cfb10. Note from the gate: the app shows an empty window for a few seconds on first launch; the user chose to handle it in the later design phase (listed as a known limitation). The user approved the icon and the publication. Phase 4 results: docs/work/WP-14-results.md.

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
