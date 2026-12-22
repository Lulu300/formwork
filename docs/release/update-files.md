# Release §4: check the update files

Download the artifacts of the three `package` runs with the Forgejo API (`GET /repos/<owner>/<repo>/actions/runs/<run>/artifacts`, then each artifact's download URL) into one empty `formwork-` temporary folder. Write `latest.json` there and check the folder offline:

```sh
scripts/write-latest-json.sh <version> <folder>
scripts/release-preflight.sh <version> <folder>
```

Both use Node only, with no `jq` or OpenSSL.

`write-latest-json.sh` gives the version, the CHANGELOG entry as `notes`, and one `url` and `signature` per platform: `darwin-aarch64`, `darwin-x86_64`, `windows-x86_64`, `linux-x86_64` and `linux-x86_64-deb` (both the `.deb`; the first is for 4.7 apps) and `linux-x86_64-appimage`. It checks no signature.

`release-preflight.sh` lists every problem it finds and exits 1, else 0:

- **Files.** The folder holds exactly the 16 files of this version, regular files only. A missing file or any other file (another version's, a folder, a link) fails.
- **Checksums.** Each `.sha256` is one `<sha-256>  <file>` line that matches its package.
- **Signatures.** The macOS `.app.tar.gz`, the Windows setup file, the `.deb` and the AppImage each have a `.sig` that verifies against `plugins.updater.pubkey` of `app/src-tauri/tauri.conf.json`. Both are base64 of a minisign file. The script checks the key ID, the Ed25519 signature of the file's BLAKE2b-512 ("ED") and of the trusted comment, which must end in `version:<version>`.
- **`latest.json`.** It names this version and its CHANGELOG entry, has a `pub_date`, lists exactly the six platforms, and routes each to the download URL of its file with that file's `.sig` as `signature`.

Without [evidence](evidence.md) the script says that the folder alone was checked: the release is not ready to publish. It installs nothing and makes no network call.

Also check the macOS update by hand. Unpack the `.app.tar.gz` in a `formwork-` folder: one `Formwork.app` at the top, `lipo -archs Contents/MacOS/formwork-app` and `lipo -archs Contents/MacOS/formwork` both printing `x86_64 arm64`, and `Contents/MacOS/formwork --version` printing the release.
