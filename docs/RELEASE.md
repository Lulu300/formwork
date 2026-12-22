# Release checklist

Steps for the maintainer, in order. Read the page of the step you run. Only the user approves a release.

| Step | Page | Answers |
|---|---|---|
| §1 Bump the version | [release/prepare.md](release/prepare.md) | Which files change, what's-new texts, release commit |
| §2 Run the checks | [release/checks.md](release/checks.md) | Commands, CI runs to start, speed and memory |
| | [release/features.md](release/features.md) | CLI round trips of each feature on synthetic files |
| §3 Check the output in Word | [release/word.md](release/word.md) | What to look at on macOS and Windows |
| §4 Build the package | [release/package.md](release/package.md) | Package scripts, their needs, pinned AppImage tools |
| | [release/update-files.md](release/update-files.md) | `latest.json`, signatures, preflight of the release folder |
| §5 Install on a clean account | [macOS](release/install-macos.md), [Windows](release/install-windows.md), [Linux](release/install-linux.md) | Install, upgrade and update checks per system |
| | [release/evidence.md](release/evidence.md) | The record the publication needs |
| §6 Tag and publish | [release/publish.md](release/publish.md) | Changelog date, tag, GitHub release |

Also:

- [release/signing-key.md](release/signing-key.md): where the update key lives, how to restore it, what to do when it is lost or leaks.
- [ci.md](ci.md): what starts each CI run, the CI image, sccache.
- [machines.md](machines.md): runners, test machines, tokens.

## Files of a release

Five packages, each with its `.sha256` file:

- `Formwork-<version>-macos-universal.pkg`
- `Formwork-<version>-windows-x64-setup.exe`
- `formwork_<version>_amd64.deb`
- `Formwork-<version>-linux-x86_64.AppImage`
- `formwork-<version>-linux-x64.tar.gz`

With the update files (the macOS `.app.tar.gz`, four `.sig` files and `latest.json`), that is 16 files (`release_names` in `scripts/package-paths.sh`).
