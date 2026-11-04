# Release checklist

Steps for the maintainer, in order. A release is one macOS package, published on the Forgejo repository.

## 1. Bump the version

- Set `version` in `[workspace.package]` of `Cargo.toml`. Every crate and the app take it from there: `tauri.conf.json` and `app/package.json` have no version.
- Run `cargo update --workspace` to write the new version to `Cargo.lock`.
- In `CHANGELOG.md`, replace `unreleased` with today's date on the new entry.
- Commit: `release: <version>`.

## 2. Run the checks

From a clean checkout of that commit:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo clippy -p formwork-app --all-targets -- -D warnings
cargo test -p formwork-app
(cd app && npm ci && npm run check && npx vitest run)
scripts/libreoffice-check.sh                          # finds soffice via $SOFFICE, PATH or LibreOffice.app
cargo run --release -p formwork-ops --example perf    # under 2 s each way
```

Check that the CI run of the commit is green on Linux.

## 3. Check the output in Word

SPEC §15 asks for a manual check in Word before each release. Convert a few fixtures from `tests/fixtures/` with the default profile and with a synthetic template. Open each DOCX in Word and look for repair prompts, broken numbering, the table of contents, fields and images.

## 4. Build the package

```sh
scripts/package-macos.sh
```

It needs the Xcode command line tools, Node and the two Rust targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`). It builds the universal CLI and app, signs them ad hoc, checks the package and prints its path and SHA-256:

```
target/package/Formwork-<version>-macos-universal.pkg
target/package/Formwork-<version>-macos-universal.pkg.sha256
```

The `package` job of the CI workflow runs the same script on the Mac runner. Start it by hand (workflow dispatch); it keeps both files as a workflow artifact.

## 5. Install on a clean account

Log in to a macOS user account that never had Formwork, copy the package there and install it. The package is unsigned, so macOS blocks the first opening. Allow it in System Settings → Privacy & Security → "Open Anyway".

Then check that:

- `formwork --version` prints `formwork <version>`;
- Formwork opens from `/Applications`, shows the new icon, and converts a Markdown file to DOCX and back;
- `pkgutil --pkg-info io.github.lulu300.formwork` shows the new version.

To start again from scratch:

```sh
sudo rm -rf /Applications/Formwork.app /usr/local/bin/formwork
sudo pkgutil --forget io.github.lulu300.formwork
```

## 6. Tag and publish

```sh
git tag -a v<version> -m "Formwork <version>"
git push origin v<version>
```

On https://<forgejo-host>/Lulu300/formwork/releases, create a release from the tag:

- title `Formwork <version>`;
- notes: the CHANGELOG entry, then the SHA-256 of the package;
- attach the `.pkg` and its `.sha256` file.

Users check the download with `shasum -a 256 -c Formwork-<version>-macos-universal.pkg.sha256`.
