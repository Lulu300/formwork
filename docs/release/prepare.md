# Release §1: bump the version

- Set `version` in `[workspace.package]` of `Cargo.toml`. Every crate and the app take it from there: `tauri.conf.json` and `app/package.json` have no version.
- Run `cargo update --workspace` to write the new version to `Cargo.lock`. It changes only the versions of the workspace crates.
- Keep the new `CHANGELOG.md` entry as `## [<version>] - unreleased`. The date goes in at the tag ([§6](publish.md)).
- Write the what's-new section of the version in every app language, in `app/src/lib/whats-new/<language>.md`. The format is at the top of each file.
  - At most five short lines, from the user's point of view: what people see or can now do in the app, what works better. Nothing technical (crates, CI, APIs, file formats, warning IDs).
  - The app shows it after an update. `npx vitest run` fails while the app's version has no section or keeps the `- TODO` line.
  - The coordinator shows these texts to the user with the request to publish. `CHANGELOG.md` stays the full list, in English only.
- Update the file names in the README Install section and in the first lines of the GUIDE, and the version in the GUIDE's opening sentence ("Reference for Formwork <major>.<minor>.").
- If `rust-version` in `Cargo.toml` changed since the last release, update the `msrv` job of `.forgejo/workflows/ci.yml` and the README "From source" line.
- If `profiles/default/` changed since the last release, run `scripts/default-previews.sh` (Word on the Mac, else LibreOffice) and commit the new `profiles/default/previews/`. `cargo test` fails while the shipped previews do not match the built-in profile.
- Commit: `release: <version>`.
