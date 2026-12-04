# FIX-24 — No build-machine paths in release binaries

Goal: the packaged CLI and app hold no absolute path of the build machine. The WP-62 review found about 2,700 strings in the installed 4.0.0 CLI. They are the panic locations and `file!()` paths of third-party sources under `~/.cargo/registry/src` and `~/.rustup/toolchains`, and they name the runner account's home folder.

Read:
- AGENTS.md;
- `docs/work/V4.md` (FIX-24 note);
- the three `scripts/package-*` scripts and the `package` jobs in `.forgejo/workflows/*.yml`;
- `docs/RELEASE.md`.

Owns:
- the three `scripts/package-*` scripts;
- the `package` jobs of the three workflows;
- `.cargo/config.toml`, if a profile setting is the cleanest way;
- `docs/RELEASE.md`;
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Deliver

1. **Remap the paths in release package builds.** Use `--remap-path-prefix` for `$CARGO_HOME` (or `~/.cargo`), `$RUSTUP_HOME` (or `~/.rustup`) and the checkout. Pick the cleanest place: the package scripts, or a `[profile.release]` / `.cargo/config.toml` setting that leaves local debug builds untouched. Cover the CLI and the app, on the three OSes. On Windows, mind the backslash paths.
2. **A check in each package script.** The packaged binaries contain no home path: `strings`, or an equivalent on Windows. Search for the build user's home folder, `/Users/`, `/home/`, `C:\Users\`, and the checkout path. The script fails if any is found.
3. **Panic messages stay useful.** They show the remapped prefix and the relative path.

## Acceptance

- Run `scripts/package-macos.sh` locally and show the check passing: 0 home paths in the CLI and in the app.
- Do not install the package.
- Ask the coordinator to run the macOS, Windows and Linux package jobs.
- The "Done means" checks pass.
- Branch `fix/24-release-paths` in its own worktree. Clean up per Disk hygiene, including the package outputs. No VMs, no `docker` commands, no `rustup`.
