# FIX-52: Pin the AppImage build tools (Sonnet)

Goal: the Linux package build uses fixed, checked versions of linuxdeploy and its plugins, so two builds of one commit use the same tools.

Read:
- AGENTS.md, including Disk hygiene;
- `docs/RELEASE.md` §4 Linux;
- `scripts/package-linux.sh`, `.forgejo/workflows/linux.yml` (`package` job), `ci/Dockerfile`, `.forgejo/workflows/ci-image.yml`;
- the `tauri-bundler` source in `~/.cargo/registry` (the version in `Cargo.lock`): where it looks for linuxdeploy, its GTK plugin and the AppImage plugin before it downloads them, and which URLs it downloads.

Owns: `scripts/package-linux.sh`, `.forgejo/workflows/linux.yml`, `ci/Dockerfile` and `ci-image.yml` only if the tools go into the image, RELEASE.md §4 Linux, a CHANGELOG `[Unreleased]` line if needed (build note, not user-facing).

User decision (2026-12-10), word for word: "Parfait, peux-tu lancer les taches 1,2,4 et 5". Task 4 was: "The AppImage bundler downloads linuxdeploy and its plugins unpinned at each build (WP-125): builds are not fully reproducible."

## Deliver

1. Find how the bundler gets each tool, and choose the simplest way to give it pinned ones: for example, the script downloads each tool from a fixed release URL, checks its SHA-256 (kept in the script), and puts it where the bundler looks, so the bundler downloads nothing. Baking them into the CI image is an option only if simpler; say why in the report.
2. A checksum mismatch stops the build with a clear message.
3. RELEASE.md §4 Linux says which versions are pinned and how to update them.

## Acceptance

- "Done means" passes.
- `linux.yml` `package` green on the branch (run it as RELEASE.md says, with the CI host variable), and its log shows no bundler download of linuxdeploy or a plugin; the AppImage still passes the script's checks.
- A wrong checksum (test it locally or in a throwaway run) fails the build.
- Do not wait more than 4 minutes for CI: report what is left.
- Branch `fix/52-pin-appimage-tools` from `main`, worktree `../md2docx-fix52`. Report (at most 15 lines) to the file the coordinator names. Clean up per Disk hygiene.

Out of scope: other build downloads (npm, cargo: already locked).
