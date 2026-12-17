# FIX-84 — Replacing a file on an SMB share fails on macOS (Sonnet)

CHECK-191 found that on an SMB share mounted on macOS, `convert --force` over an existing output, `--write-back` and `version bump` all fail with "Operation not supported (os error 45)". `stage()` in `crates/core/src/home.rs` (~190) calls `sync_all()`, which on macOS issues `F_FULLFSYNC`, and smbfs refuses it; a plain `fsync` works. The same `sync_all()` is at ~213 (in-place copy). Nothing is lost (the Markdown stays unchanged, no `.formwork-*.tmp` is left), but the feature is unusable on such shares.

## Owns and dependencies

```json
{
  "id": "FIX-84",
  "branch": "fix/84-smb-sync",
  "dependsOn": ["FIX-83"],
  "spec": ["§6.2", "§12"],
  "pitfalls": ["ENC-06"],
  "owns": [
    "crates/core/src/home.rs",
    "crates/ops/src/files.rs",
    "crates/ops/src/files/**/*",
    "crates/ops/src/profiles.rs",
    "crates/core/src/profile.rs",
    "crates/core/src/message.rs",
    "crates/core/src/message/**/*",
    "docs/pitfalls/ENC.md",
    "docs/work/FIX-84-report.md"
  ]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. Both flushes fall back to a plain `fsync` when the full flush is refused as unsupported (`ENOTSUP`/`EOPNOTSUPP`), and only then; any other error still fails. The fallback warns once per operation with an ENC-06 key that says the file system could not confirm a full flush (EN and FR; widen the ENC-06 row, no new ID). One shared helper, no duplicated logic.
2. A unit test drives the helper with an injected "unsupported" error and an injected other error. Reproduce on a real SMB share (a Samba container named `formwork-fix84-*`, mounted on the Mac, removed afterwards): `convert --force`, `--write-back` and `version bump` succeed, and run the CHECK-191 item 5 check there (write-back and `version bump` give no false "changed"). Say whether 4.13.0 has the same failure (release CLI in a temporary folder).
3. `fw check`, `fw verify`; report in `docs/work/FIX-84-report.md` as a separate last commit.
4. **Warning reaches the user (coordinator, 2026-12-17).** The fallback warning reaches the result of `--force`, write-back and `version bump` through `crates/ops/src/files*`, and a profile save through its existing warnings (`crates/ops/src/profiles.rs`). `ProfileStore::save` (`crates/core/src/profile.rs`) reports the weakened flush itself, so no caller repeats its logic. A write with no warning channel (settings, internal state) may fall back silently only if the report lists each such caller and why.

Out of scope — Other file systems, the comparison logic.
