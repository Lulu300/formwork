# PG1 — Phase 1 gate fixes

Goal: apply the three changes the user asked for at the phase 1 gate. Each fix goes on its own branch, done by the agent that wrote that code.

| Fix | Branch | Owns | Rule |
|---|---|---|---|
| A. Versions as written | `fix/versions-as-written` | `crates/core/src/front_matter.rs`, `crates/core/src/version.rs` | SPEC §6.1 (`format`), §10 (bump) |
| B. Skip corrupt profiles | `fix/profile-store-skip` | `crates/core/src/profile.rs` | PITFALLS PRF-01 |
| C. Readable plain URLs | `fix/plain-urls` | `crates/docx/src/emit.rs` | PITFALLS LNK-09 |

- **A.** A version is resolved and displayed exactly as written, never padded. The `Bump.format` field only sets the first version when there is none. Bump keeps the width the user wrote.
- **B.** Approved contract change: `ProfileStore::list` returns `Result<Output<Vec<Profile>>, Error>`. A corrupt file is skipped with a PRF-01 warning. Only an unreadable store folder is an error.
- **C.** Text holding a bare URL is emitted without escaping. In the re-parse check, a link whose text equals its URL counts as equal to that plain text, so it never triggers the fallback tiers.

Acceptance: the "Done means" checks pass, each rule has a test, and a verifier gives PASS.
