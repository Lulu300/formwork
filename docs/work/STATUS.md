# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **2 — complete** (all phase 2 WPs done with verifier PASS, Linux and macOS CI green). Phase 3 starts only after the user's approval.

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
| WP-10 – WP-13 | todo | — | |
| WP-14 | todo | — | |
