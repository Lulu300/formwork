# FIX-73 — File safety: locked bump, reservations, guarded-write metadata (Sonnet)

Close the file-safety open points left by FIX-71 and FIX-412b in STATUS. Read SPEC §6.2 write-back and §12 existing files.

## Owns and dependencies

```json
{
  "id": "FIX-73",
  "branch": "fix/73-file-safety",
  "dependsOn": ["CHECK-167"],
  "spec": ["§6.2", "§12"],
  "pitfalls": ["ENC-06", "ENC-02", "FMT-09"],
  "owns": ["crates/ops/src/document.rs", "crates/ops/src/files.rs", "crates/ops/src/files/**/*", "crates/ops/src/convert.rs", "crates/core/src/home.rs", "crates/core/src/message.rs", "crates/core/src/message/**/*", "crates/core/Cargo.toml", "crates/ops/tests/all/ops.rs", "crates/ops/tests/all/outputs.rs", "docs/spec/cli.md", "docs/spec/front-matter.md", "docs/pitfalls/ENC.md"]
}
```

## User decisions

- 2026-12-14: "Oui, ton découpage me paraît bon, pas d'Astra 6.3 cette fois-ci. Pour le point 3, que tu me parles, pour les étiquettes, je suis d'accord avec toi. Et pour le point 2, il me semble que c'était comme ce que tu avais interprété dans Fix74. Tu peux nous démarrer, s'il te plaît?"

## Acceptance

1. `version bump` on a Markdown file another program holds without sharing writes (Windows) or that is read-only fails with a localized ENC-06 error giving the reason, not the raw system error, in the CLI, MCP and app paths that share ops.
2. Guarded writes (write-back, `version bump`, existing-file replace) keep the target's permissions, Finder tags and other extended attributes, and hard links: the other names still see the new content. Choose between copying metadata onto the replacement and writing in place after the comparison. Document the remaining race in ENC-06. Where a platform cannot keep something, warn with ENC-06 instead of dropping it silently.
3. Empty reservation files left by a killed process are removed on the next conversion that targets them, without touching a reservation another live job holds or a file a user wrote. Deterministic tests for each case, with no sleeps. Unix-only and Windows-only tests are gated by `cfg` and listed in the report. Ask the coordinator before adding a dependency. The coordinator writes the CHANGELOG lines.

Out of scope — The external-editor race inside the rename window, `join: comma` (FIX-74) and the performance work of WP-175.
