# Release §6: tag and publish

In `CHANGELOG.md`, replace `unreleased` with the release date, and commit it on top of the release commit (`docs: date the <version> changelog`). This commit changes nothing else, so the evidence of the release commit still holds for it. Tag that commit:

```sh
git tag -a v<version> -m "Formwork <version>"
git push origin v<version>
```

Push the tag, wait for the Forgejo push mirror to bring it to GitHub, then publish the release on GitHub Releases (`https://github.com/Lulu300/formwork/releases`), where users download Formwork. Collect the artifacts `formwork-macos-package`, `formwork-windows-package` and `formwork-linux-package` of the three `package` jobs (runs on the release commit) into one empty folder: the five packages (with the AppImage), their `.sha256` files, the macOS `.app.tar.gz` and the four `.sig` files. Then, on the Mac, write `latest.json`, the file the app's updater reads (version, CHANGELOG entry, date, and per platform the download URL under `https://github.com/Lulu300/formwork/releases/download/v<version>/` with its signature), rehearse, and publish:

```sh
scripts/write-latest-json.sh <version> <folder>
scripts/publish-github-release.sh --dry-run <version> <folder> <evidence>
scripts/publish-github-release.sh <version> <folder> <evidence>
```

The apps find it at `https://github.com/Lulu300/formwork/releases/latest/download/latest.json`, so a release is offered as soon as it is the latest one on GitHub: publish only when its files are complete.

The script first runs `scripts/release-preflight.sh` on the folder and the evidence, and stops before any `gh` call when it fails. `--dry-run` stops after the checks, printing the files and the notes, and calls `gh` not at all. Otherwise it waits until the tag is on GitHub, then creates the release `Formwork <version>` from it. The notes are the CHANGELOG entry and the SHA-256 of each file. It refuses to run when the release already exists. It makes no network call besides `gh`.

Releases up to 4.5.0 stay on Forgejo (only their tags are on GitHub); GitHub Releases start at 4.6.0.

Users check a download with `shasum -a 256 -c <file>.sha256` (macOS), `sha256sum -c <file>.sha256` (Linux) or `Get-FileHash <file>` (Windows).
