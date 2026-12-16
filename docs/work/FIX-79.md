# FIX-79 — File safety leftovers: hard links, in-place writes, late saves (Opus)

Close the remaining file-safety limits after FIX-73 (STATUS "Open points", ENC-06).

## Owns and dependencies

```json
{
  "id": "FIX-79",
  "branch": "fix/79-file-safety",
  "dependsOn": ["FIX-81"],
  "spec": ["§7", "§12"],
  "pitfalls": ["ENC-06"],
  "owns": [
    "crates/core/src/home.rs",
    "crates/core/Cargo.toml",
    "crates/ops/src/files.rs",
    "crates/ops/src/files/**/*",
    "crates/ops/tests/all/outputs.rs",
    "crates/core/src/message.rs",
    "crates/core/src/message/**/*",
    "docs/pitfalls/ENC.md",
    "docs/work/FIX-79-report.md"
  ]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. **Windows hard links.** Detect a file with other hard links on Windows (`GetFileInformationByHandle` link count) and treat it as on Unix.
2. **In-place writes.** For a hard-linked target, make a crash leave either the old or the new content: write the new bytes beside it, then copy them over in one pass after a fresh comparison, or explain with evidence why that cannot be safer, in the report.
3. **Late saves.** Narrow the window between the comparison and the rename: compare again just before the rename, and after it check that the replaced file is the one compared (size, time, identity), warning with ENC-06 if another program saved in between. State in ENC-06 what still cannot be seen.
4. Tests on macOS and Linux; the Windows path checked by the Windows lint and test jobs. ENC-06 updated; list in the report the GUIDE lines to change (WP-187b owns the GUIDE now; WP-192 applies them).

Out of scope — New write paths, the app.
