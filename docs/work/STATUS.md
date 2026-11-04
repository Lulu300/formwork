# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **3 — gate: acceptance tests done, user review pending** (WP-10 to WP-13, FIX-5 and FIX-6 merged with verifier PASS; latest CI: Linux run 1472 and macOS run 1473 green on 5a7bd7e). ACCEPT-3 report in docs/work/ACCEPT-3-report.md. Phase 4 starts only after the user's approval.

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
| ACCEPT-3 | done | report | CLI 16/16 and MCP 8/8 pass (C5 after FIX-6). Open minor defects for the user: inspect field ids from labels with apostrophes or `(s)`; version bump reformats the whole front matter. See ACCEPT-3-report.md |
| FIX-7 | in progress | wp/fix7-keys | ACCEPT-3 minor defects (user-approved): readable field keys, minimal front matter edits |
| WP-14 | todo | — | Also from the phase 3 gate review: build the app in CI, MSRV job, internal API cleanup (`pub(crate)` docx modules, `slug` in core, `ops::check_markdown`), one date crate, package file name vs profile id, limit app `open_path`/`reveal_path` |
