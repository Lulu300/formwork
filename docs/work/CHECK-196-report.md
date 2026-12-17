# CHECK-196 report: 4.14.0 on the Mac

Base `8dc08d0a`, release source `7e28a1ab`, branch `check/196-mac-release`. Nothing in the product changed. Package: `formwork-macos-package` of run 3890 (`Formwork-4.14.0-macos-universal.pkg`, sha256 `87b13aef...ee31d`, equal to the artifact's `.sha256`). Every command ran with a temporary `FORMWORK_HOME`, on synthetic files (no `samples/`), except the user's own app session. Mac: macOS 27.2.1, Word for Mac with French UI.

install record: PASS, sha256 `87b13aefe24d556a4a65a3b1a63bdecb1b025ec6e54814c3c3542aa1a36ee31d`, upgrade over 4.13.0 on the user's account (not a clean account; no 3.0.x install upgrade was run, both by the user's decision of 2026-12-17). Checked: `readlink /usr/local/bin/formwork` is `/Applications/Formwork.app/Contents/MacOS/formwork`; `formwork --version` is `formwork 4.14.0`; `pkgutil --pkg-info io.github.lulu300.formwork` is 4.14.0 (it said 4.6.0 before: a stale receipt); the CLI is ad hoc signed with the hardened runtime; Mermaid Markdown to DOCX and back with the installed CLI gives identical text (one SVG part). User's evidence, 2026-12-17: opened from `/Applications`, new icon OK, 4.14.0 what's-new card shown, theme, language and PDF engine settings kept from 4.13.0, a Mermaid Markdown file converts to DOCX and back.

word-macos: PASS (CHECK-193 + this package). CHECK-193: 21 DOCX open with no repair prompt and equal counts, Word PDF of 3 pages. This package: six more DOCX (report, French typ04, mth-inline, mth-display, mer01, lay04) open with no repair prompt or timeout; equations, French typography, page count with `page_break_after`, tables, paragraph edit, equation edit and crop round trip (rows below). Word quit at the end.

| Check | Result | Evidence |
|---|---|---|
| Step 2: 4.1/4.2 (seven themes PDF+HTML, bake, page numbers, check, accept/restore, mark, export --marked/--original, marked field, theme texts, words, SMP-19, typography unlink/link, theme export then set --look) | PASS | Each theme PDF+HTML 0.04 to 0.08 s. Marked field `client` filled and read back. Notice, cover note, closing, header, footer in the HTML of each theme; `cover_note: ""` in fr gives none, fr inherits the closing; SMP-19 once for `pl`; theme export then `set --look` (custom starters removed) gives the same profile and the same HTML bytes |
| Step 2: 4.7 | PASS | `profile save` of every layout key and `show` back; `borders` grid/horizontal written on a style with no border, none written on Table Grid; `texts --apply` (3 lines written, `--dry-run` writes nothing, a lost `{author}` is an error naming `document:2`); `template copy --from fr --lang en` (TPL-20, TPL-36), accept, restore, then a conversion in en fills `client` and `title` with their `formwork:` marks; the reverse copy (`--from en --lang fr`), accepted, then a conversion with `lang: fr` fills and marks them and warns TPL-26 as expected (exit 2); a TOC from a profile with `page_break_after: [1]` and `toc_levels: 2` has no `w:br`, `pageBreakBefore` or page break in its paragraphs in the DOCX XML (the three page breaks are paragraphs of their own); captions fixture gives 5 SEQ fields and reads back identical |
| Step 2: 4.5 | PASS | No `<!-- pagebreak -->` added on read back; `bake --dry-run` keeps `headings.page_break_after` with LAY-12; level 1 heading in a quote warns LAY-12, exit 2 |
| Step 2: 4.4 and 4.4.1 | PASS | A part over 256 MB: "word/media.bin is larger than 256 MB unpacked"; heading first in a list item and table in a quote read back identical; `--to docx --pdf-engine theme` warns PDF-10; TPL-14 at `profile new` and `variant add --template`, `align_proofing` aligns the style to en-GB; `info` of a `--lang en-AU` document says en-AU; TPL-30 for an undeclared `ns9` prefix; the "sets nothing" error names `align_proofing` |
| `samples-check.sh`, `app-memory.sh`, `perf`, `mcp-measure` | Not repeated | Ran in WP-192 on the same code |
| Profiles across versions | PASS | `profile show` then `save` by 4.14.0 changes only `modified` (Word and theme-only profile); 4.13.0 reads the same and saves with only `modified` changed |
| SMB (Samba in `formwork-c196-samba`, `mount_smbfs`) | PASS | 4.14.0: `convert --force` one `ENC-06.flush-weakened`, `--write-back` two (Markdown and DOCX), `version bump` one (exit 2); `--json` shows `ENC-06.flush-weakened`. 4.13.0: all three fail "Operation not supported (os error 45)" |
| Settings across apps | Partial | Direction 4.13 to 4.14 covered by the user's check and the diff: no file under `app/src-tauri/src` with settings in it changed between `v4.13.0` and `7e28a1ab` (only `commands.rs`, `lib.rs`, `profiles.rs`), and no settings key was added, removed or renamed in them. The unpacked 4.14.0 app (hidden, temp home, settings tour) left a seeded `settings.json` byte for byte unchanged. Each app saving in turn was not driven: the app writes settings only on a UI change and no clicks are allowed |
| 4.14.0 app next to a CLI of another version | Not driven in the GUI | Covered by `a_missing_or_broken_cli_fails_with_a_clear_message` (`app/src-tauri/src/commands.rs`, `run_job` refuses `header.protocol != PROTOCOL \|\| header.version != VERSION`, asserts "is Formwork 0.1.0 (protocol 1)"). With the 4.13.0 CLI in a copy of the bundle the preview tour never called the CLI, so nothing was observed |
| 3.0.4 and 4.0.4 profiles | PASS | Profiles made by each are listed and convert with 4.14.0; their DOCX read back identical. A 4.14.0 DOCX with formula and diagram converts back in 3.0.4 (exit 2, MTH-03 warning: equation as text, diagram as image) and in 4.0.4 (identical) |
| Install: `convert x.md --to pdf --pdf-engine word` from the installed CLI | PASS | 5 pages, no blank page (3 to 10 lines each); no grant dialog appeared |
| Word: equations | PASS | Word's own saved copy keeps `m:oMath` counts (report 2, mth-inline 10, mth-display 4); screenshot shows typeset math |
| Word: French no-break spaces and quotes | PASS | typ04: 17 no-break spaces and 8 guillemets before and after a Word save |
| Word: `page_break_after: [1]` | PASS | report: 5 pages in Word, 5 in its PDF, no blank page |
| Word: tables fit their content | PASS | body tables `w:tblW auto` (lay04 5 of 6, report 1 of 2), unchanged by a Word save |
| Edits in Word and read back | PASS | Paragraph edited through Word's AppleScript: one line differs. By the user: equation `mc^2` to `mc^3` reads back `E=mc^{3}`; diagram cropped: MER-01 "cropped in Word: the crop is lost, its whole source comes back", source back in the fence. Only these three lines changed |

## Observations

1. `profile save` with the settings of one variant replaces that variant's whole `layout` record (a `borders` file dropped every other layout key). It matches the spec's "settings of one variant" but surprises; not a defect.
2. The install receipt said 4.6.0 while the app was 4.13.0 (in-app updates do not refresh it); the package refreshed it.
3. `theme words --lang pl` prints source `english` with no SMP-19 warning; the warning is given by conversions (as SMP-19 says), RELEASE.md step 2 wording suggests `theme words` warns.
4. The `docs/RELEASE.md` 4.14.0 paragraph is not fully drivable without clicks: settings saved by each app, and the CLI-mismatch error in the GUI.
5. 4.0.4 and 3.0.4 are on Forgejo only, not on the GitHub releases.

## Slips

1. Ran `formwork --version` twice without `FORMWORK_HOME` (the unpacked 4.14.0 CLI, then the installed one). It only prints the version.
2. Ran `docker rmi alpine:3` after the Samba check: it only untagged `alpine:3` (other `alpine` tags remain). The tag may have existed before the check and was not recorded, so `alpine:3` may have to be pulled again. The container is gone.
3. Ran the Word PDF export before stopping for the grant, as the coordinator's message told me; no grant was needed, no harm.
4. An unrelated process of the other package listed a Forgejo token on its command line (`ps`); I did not copy it.

## Product bugs

None found.

## Removed and retained

Removed: the Samba container `formwork-c196-samba`, the SMB mount, all downloads (4.14.0 artifact, 4.13.0, 4.0.4, 3.0.4 packages and expanded trees, 1.2 GB), the temporary homes, `/private/tmp/formwork-c196-word` and `/private/tmp/formwork-c196-pkg`. Word quit. Retained: this report only.

## Independent review

Mac verifier, tip 359b1394, base 8dc08d0a: **PASS**.

- **Scope:** the diff touches only this report, and `fw check CHECK-196` reports scope OK.
- **Coverage:** every acceptance item and every RELEASE.md item it cites is covered, or reported as not done with a reason. The checks not repeated cite WP-192. The install is stated as an upgrade on the user's account (user decision).
- **Settings across apps (partial):** between v4.13.0 and 7e28a1ab no settings key changed; the app changes are CLI job plumbing only. Each app saving in turn was not driven.
- **CLI of another version:** the mismatch message is asserted by `commands.rs:1564` through the check at line 301. It was not seen in the GUI with a real 4.13.0 CLI.
- **Hygiene:** no private paths, organization names or `samples/` content. The slips are disclosed.
- **Minor gaps:** the TPL-26 conversion after `template copy` and the check for breaks in TOC entries were closed at af240056. The settings and image-tag wording was fixed there too.
