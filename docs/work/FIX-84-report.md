# FIX-84 report

Base `106564f08aa185fd95e7f3f927752e964aed6afb`, branch `fix/84-smb-sync`.

## Changes

- `crates/core/src/home.rs`: one helper `flush` (core `flush_with`) used by `stage` and `copy_over`. A full flush refused with `ErrorKind::Unsupported` (ENOTSUP/EOPNOTSUPP) falls back to a plain `fsync` (direct system call: std asks for `F_FULLFSYNC` in both `sync_all` and `sync_data` on macOS); any other error fails. `write_keeping_flushed` and `write_atomic_flushed` report whether the flush was full; `write_keeping` and `write_atomic` keep their signatures and wrap them.
- `ENC-06.flush-weakened` (EN, FR) in `message.rs`; ENC-06 row widened in `docs/pitfalls/ENC.md`.
- `crates/core/src/profile.rs`: `ProfileStore::save_flushed` and `install_flushed` return the file whose flush was weakened; `save` and `install` keep their signatures and wrap them. No caller repeats the stamping or the write.
- `crates/ops`: the warning reaches `--force` (claim), write-back and `version bump` (source) through `Kept.weak_flush` and `attributes_warning`, and the profile saves of `profiles.rs` (edit, theme-warning and variant saves) through `save_with_flush_warning`.
- Unit tests: injected unsupported and other errors, plain `fsync` on a file, local replace reports a full flush, warning key order.

## SMB evidence (Samba 4.23 in `formwork-fix84-samba`, `mount_smbfs`, temporary FORMWORK_HOME)

Run with the build that wires the warning through the files path (`crates/ops/src/files*`, before the profile-save commit): `convert --force` over an existing docx ok with one warning; `--write-back --force` four times: `input_updated: true` each time, no `source-changed`, no `.formwork-*.tmp`; `version bump` three times (1.1, 1.2, 1.3) ok. No false "changed" (CHECK-191 item 5). The profile-save path was not run on SMB (local tests only).

## 4.13.0

Same failure on the same share: `convert --force`, `--write-back` and `version bump` fail with "Operation not supported (os error 45)"; a first conversion to a new name works.

## Callers that fall back silently

- `Config::save` (`home.rs`, `config.json`): settings, `Result<()>`, no warnings.
- `pending.rs` (3 `write_atomic` calls): internal state, no warnings.
- Have a warning channel but are outside FIX-84 Owns, so they stay silent until Owns widen (`install_flushed` and `save_with_flush_warning` are ready): `bundles.rs` (profile import), `marking.rs`, `templates.rs` (replace, edit texts, bake), `template_check.rs` (restore), `themes.rs` (add theme variant), `variants.rs` (add, remove, set default). I wired them once and `fw check` rejected the paths, so they were reverted.
- No channel: `save_blank_profile` (`profiles.rs`, returns a bare family; public signature), `template_check.rs` repair (returns a bool), `previews.rs` preview store (internal), `copy_checked` (profile folder copy), and the app saves in `app/src-tauri/src/themes.rs` (outside Owns).

## Checks

`fw check FIX-84` ok (10 paths); `fw verify FIX-84` with the fw of the base, 3 test threads: cargo test 1971 passed, tooling 74, npm 578, app 142, none failed (9 and 2 unavailable). Evidence `/var/folders/36/rh_jckwx667d1dt3g_wnf1rr0000gn/T/formwork-fix84-ev.XXXX.lR0agHq7ey`.

## Removed and retained

Removed: container `formwork-fix84-samba`, SMB mount, release download (288 MB), temporary home, branch `fix/84-smb-sync-ops`. Retained: the worktree and `target/`, the evidence folder above.
