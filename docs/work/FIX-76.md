# FIX-76 — Pinned folder reading race (Sonnet)

Fix the blocking finding of the 4.13 integration review. In `app/src-tauri/src/pinned.rs`, `start` publishes a folder reading and wakes its callers before it removes the probe from `RUNNING`, so a caller arriving in between joins a probe whose reading is already stale. Since WP-174 the home page counts "modified" files from that reading, so the count can be wrong until the next refresh, and the test near `pinned.rs:656` fails intermittently (CI `ci.yml` runs 1212 and 1219).

## Owns and dependencies

```json
{
  "id": "FIX-76",
  "branch": "fix/76-pinned-reading-race",
  "dependsOn": ["WP-178", "WP-180"],
  "spec": ["§14"],
  "pitfalls": [],
  "owns": ["app/src-tauri/src/pinned.rs"]
}
```

## User decisions

- 2026-12-15: "oui je suis d'accord avec toi, il faut reprendre et intégrer le reste des tickets qui étaient prévus"

## Acceptance

1. A caller never joins a probe whose reading is already published: remove the probe from `RUNNING` before publishing the reading and notifying, or an equivalent ordering under the same lock. Explain the ordering in a short comment.
2. The test near `pinned.rs:656` passes 200 times in a row (`--test-threads=3`, loop it), and a new test forces the window (a slow reader and a second caller arriving as the first reading lands) and fails without the fix.
3. Check the review's advisory note at `pinned.rs:299`: when several conversions wrote the same output, `sources` should name the input of the latest one. Fix it if it is wrong and add a test; otherwise say why it is right.
4. Native app checks pass: `cargo clippy --locked -p formwork-app --all-targets -- -D warnings` and `cargo test --locked -p formwork-app`.

Out of scope — Other files and any change to how pinned folders are read.
