# Release §5: install on macOS

There is no clean macOS account (user decision, 2026-12-18). The user opens the package on their own account, over the previous release, and checks the app. The other checks run with a temporary `FORMWORK_HOME`. The package is unsigned, so macOS may block the first opening: System Settings → Privacy & Security → "Open Anyway".

## After the install

- `formwork --version` prints `formwork <version>`, through the link `/usr/local/bin/formwork` to `/Applications/Formwork.app/Contents/MacOS/formwork`.
- Formwork opens from `/Applications` and converts a Markdown file with a Mermaid diagram to DOCX and back, the diagram as a picture.
- `pkgutil --pkg-info io.github.lulu300.formwork` shows the new version.
- `formwork convert x.md --to pdf --pdf-engine word` works from Terminal: the CLI is signed with the hardened runtime.
- The "updated" window shows once, at the first start of the new app on a folder last run by the old one, and `app-state.json` then names the new version. It never shows again, nor on an empty `FORMWORK_HOME`.

## Against the previous release

Unpack its package with `pkgutil --expand-full` into a `formwork-` temporary folder, removed afterwards. Its CLI is `Contents/MacOS/formwork`. Run both only with a temporary `FORMWORK_HOME`.

- **Untouched profile.** One made by the previous release, then `profile show` and `profile save` with the new one: `profile show` prints the same, and only `modified` changes in its `profile.yaml`. The previous CLI reads and saves the result the same way. Compare the unzipped files, not the packages. The same input gives the same `word/document.xml`.
- **New profile keys.** The previous CLI lists, shows, saves and converts with a profile that has them. It keeps new family and variant keys, and drops exactly the new keys inside a record, nothing else ([compatibility](../spec/profile-compat.md)).
- **DOCX.** One made by the new release converts back in the previous one without an error, to the same Markdown as the new release reads, except for what the previous one cannot read, such as a new kind of paragraph. One made by the previous release converts back to the same Markdown in the new one.
- **Settings.** With both apps on the same `FORMWORK_HOME`, ONLYOFFICE chosen and a font folder added, the settings of one (language, theme…) are kept by the other. Check on screen.
- A new app next to a CLI of another version stops its conversions and previews with an error.

## Older releases

Install the new package over each of these. The profiles stay listed (`formwork profile list`) and convert.

- **3.0.4**, where `/usr/local/bin/formwork` was a regular file: `readlink /usr/local/bin/formwork` prints `/Applications/Formwork.app/Contents/MacOS/formwork`. A DOCX made with 3.0.4 converts back to the same Markdown. A DOCX of the new version, with a formula and a diagram, converts back in 3.0.4 without an error, the equation as text and the diagram as an image.
- **4.0.4**: its profiles convert unchanged, and are marked only when you ask (`profile template mark`). A profile made or marked by the new version is still listed by 4.0.4, which keeps its new keys and files (`originals/`, `theme/`) and shows a stale original after an edit.

## File replacement (ENC-06)

- **Attributes.** On a Markdown file with an extended attribute (`xattr -w com.example.formwork-test v1 a.md`) and mode 640, `formwork convert a.md --to docx --set author=Ann --write-back` keeps the attribute and the mode, with a new inode (no other hard link). A Finder tag survives the same way.
- **Hard link.** With another hard link, the file is written in place: same inode, and the other name sees the value.
- **SMB share** (`mount_smbfs` to a Samba container named `formwork-…`). `convert --force`, `--write-back` and `version bump` work, with one `ENC-06.flush-weakened` warning per replaced file.

## Update of an app that belongs to root

The `.pkg` installs the app as root. Never run this check on the Mac that has the real app: use a test copy.

1. In `app/`, build two native-arch debug apps, `<version>-dev.1` and `<version>-dev.2`, with the public half of a throwaway key (`npx tauri signer generate`). Only debug builds accept the endpoint override:

   ```sh
   FORMWORK_UPDATE_ENDPOINT=http://127.0.0.1:8765/latest.json npm run tauri build -- --debug --bundles app \
     --config '{"version": "…", "plugins": {"updater": {"pubkey": "…"}}}'
   ```
2. Archive the dev.2 `Formwork.app` as a `.app.tar.gz`, sign it with the throwaway key (`npx tauri signer sign --app-version <version>-dev.2`) and serve a `latest.json` for it on `127.0.0.1:8765`.
3. As root, copy dev.1 to `/Applications/Formwork Update Test.app` (`chown -R root:wheel`). Open it as your user with a temporary `FORMWORK_HOME`, click "Install and restart" and enter the administrator password: the app must be dev.2 and open again.
4. Cancelling the password dialog must leave dev.1 in place, with a banner that names the password.
5. Remove the test app.

## Notes

- `screencapture` fails over SSH on the Mac. Check a window on the Windows VM, or on `vm-agents` under `Xvfb` ([Linux](install-linux.md#windows-on-a-machine-without-a-screen)).
- To start again from scratch:

  ```sh
  sudo rm -rf /Applications/Formwork.app /usr/local/bin/formwork
  sudo pkgutil --forget io.github.lulu300.formwork
  ```
