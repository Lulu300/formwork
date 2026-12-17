# CHECK-196 — 4.14.0 on the Mac: install, cross-version checks, CLI round trips, Word (Sonnet)

This package finishes the Mac side of the 4.14.0 release checks. CHECK-193 left these items open, and they come from `docs/RELEASE.md` steps 2, 3 and 5. The release source is `7e28a1ab8b6d6fd927ff8e60ff23a405e0139c23`. The package is the `formwork-macos-package` artifact of run 3890: download it through the Forgejo API with the token in the keychain under `formwork-forgejo-api`, and never print the token.

The user is present for three steps: installing the package, opening the app, and clicking Word's file-access grants. For each of these, stop, reply to the coordinator with what the user must do, and wait to be resumed.

Never use System Events, keystrokes or clicks, and never bring an app forward. Run every command only with a temporary `FORMWORK_HOME`; the user's Formwork folder must never be used, except by the user's own app session in item 3. A parallel package, CHECK-195, covers Windows and Linux.

## Owns and dependencies

```json
{
  "id": "CHECK-196",
  "branch": "check/196-mac-release",
  "dependsOn": ["CHECK-193"],
  "spec": ["§11", "§14", "§15"],
  "pitfalls": ["ENC-06", "PDF-01", "MER-01", "MTH-01", "LAY-07", "LAY-12", "PDF-10", "TPL-14", "SMP-19"],
  "owns": ["docs/work/CHECK-196-report.md"]
}
```

## User decisions

- 2026-12-17: "Mise à jour sur ton compte — Le .pkg s'installe par-dessus ta 4.13.0 (le chemin de mise à jour réel) ; l'agent vérifie en ligne de commande, tu ouvres l'app et fais une conversion. Plus rapide (5 min), mais ce n'est pas un compte vierge : le rapport le dira."
- 2026-12-17: "Je clique les accès (Recommandé) — L'agent prépare un dossier formwork- et ouvre Word ; quand le dialogue « Octroyer l'accès » apparaît, tu cliques (2 fois). Aucun clavier ni souris simulés. Environ 10 min."

## Acceptance

1. **Step 2, CLI round trips.** Use the CLI from run 3890's `.app.tar.gz` (`Contents/MacOS/formwork`) on synthetic files, with a temporary `FORMWORK_HOME`. Run every item of the "Locally on the Mac, also run" list:
   - the 4.1 and 4.2 features;
   - the 4.7 features;
   - the 4.5 rule;
   - the 4.4 fixes and 4.4.1.

   `samples-check.sh`, `app-memory.sh`, `perf` and `mcp-measure` ran in WP-192 on the same code: cite that report and do not repeat them.
2. **Step 5, cross-version checks** (the "For 4.14.0" paragraph). Expand `Formwork-4.13.0-macos-universal.pkg` from the project's public GitHub releases with `pkgutil --expand-full` into a `formwork-` folder.
   - **Profiles across versions:** a profile written by 4.14.0 changes only `modified`, and the 4.13.0 CLI reads and saves it the same way.
   - **SMB:** run a Samba container named `formwork-c196-samba` in OrbStack and mount it with `mount_smbfs`. On it, `convert --force`, `--write-back` and `version bump` each work with one `ENC-06.flush-weakened` warning per replaced file. 4.13.0 fails with "Operation not supported".
   - **Settings across apps:** the 4.13.0 app and the 4.14.0 app on one temporary `FORMWORK_HOME` keep each other's settings. Ask the coordinator before launching an app; launch it only with that home, and quit it after.
   - **CLI of another version:** a 4.14.0 app next to a CLI of another version stops its conversions and previews with an error.
   - **3.0.4 and 4.0.4 profiles:** use their expanded packages. Their profiles are listed and convert with 4.14.0. A DOCX made by 4.14.0 with a formula and a diagram converts back in 3.0.4 without an error.
3. **Step 5, install** (user decision: an upgrade over 4.13.0 on the user's account).
   - **Stage the package:** put the `.pkg` from run 3890 in a `formwork-` folder and check its `shasum -a 256` against the artifact's.
   - **Stop for the install:** tell the coordinator the folder, then stop. The user installs the package by opening it.
   - **Check the install:**
     - `readlink /usr/local/bin/formwork` gives the app's CLI;
     - `formwork --version` gives `formwork 4.14.0`;
     - `pkgutil --pkg-info io.github.lulu300.formwork` shows 4.14.0;
     - a Markdown file with a Mermaid diagram converts to DOCX and back with the installed CLI;
     - one `formwork convert x.md --to pdf --pdf-engine word` runs from the installed CLI. Before it, stop and tell the coordinator, because the user must click Word's grant.
   - **Stop for the app check:** list what the user should check when opening the app from `/Applications`: the new icon, the 4.14.0 what's-new card, and one conversion with a Mermaid diagram to DOCX and back. The coordinator passes back the user's answer.
   - **Report wording:** the report says this was an upgrade on the user's account, not a clean account, and that no 3.0.x install upgrade was run, both by the user's decision.
4. **Step 3, Word on the Mac, the points CHECK-193 did not cover.** Use the installed 4.14.0 CLI on the CHECK-193 fixture set, in one `formwork-` folder. Word will ask for a grant: stop and tell the coordinator.
   - **Points to check:** equations Word can edit, French no-break spaces and quotes, the page count with `page_break_after`, and tables that fit their content.
   - **How to read them:** use Word's AppleScript where it can read a value. Otherwise take a screenshot of Word's window only, with `screencapture -l <window id>` (no input), resize it with `sips -Z 1000`, and look at it.
   - **Edits:** make the paragraph edit through Word's AppleScript if it can. For the equation edit and the diagram picture edit, stop and tell the coordinator; the user makes those edits by hand. Then convert back: only the edited blocks change, the equation comes back as LaTeX, and the diagram follows MER-01.
   - **Finish:** quit Word at the end.
5. **Write `docs/work/CHECK-196-report.md`.**
   - It has a table with the columns check, result and evidence.
   - It has the line "install record: pass or fail, sha256, what was checked" for the `.pkg`, and the line "word-macos: pass or fail, what was checked", covering CHECK-193 and this package.
   - It has at most 15 lines of observations, and product bugs with steps to reproduce (not fixed).
   - Remove containers, mounts, downloads and temporary folders, and report retained sizes. Commit on the branch and do not push.

Out of scope: tagging, publishing, any product change, Windows and Linux, `samples/`.
