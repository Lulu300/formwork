# CHECK-193 — 4.14.0 release checks: Word on Windows and signed packages (Sonnet)

Run the release checks before the user decides on publishing 4.14.0: Word on the Windows VM (`docs/RELEASE.md` step 3, Windows part) and the signed `dist` packages (step 4, "Check the update files"). The coordinator dispatches the three package runs with `release: true` on the release commit (the macOS one only after the user's go, as they switch to a stable connection) and tags only after your PASS, an independent review and the user's go.

## Owns and dependencies

```json
{
  "id": "CHECK-193",
  "branch": "check/193-release-checks",
  "dependsOn": ["WP-192"],
  "spec": ["§7", "§8", "§11", "§14", "§15"],
  "pitfalls": ["ENC-06", "MER-01", "MTH-01", "WRD-09", "WRD-11", "TPL-41", "FMT-06"],
  "owns": ["docs/work/CHECK-193-report.md"]
}
```

## User decisions

- 2026-12-16: "Et préviens-moi quand le workflow qui build les paquets pour macOS et qui doit les envoyer comme hier il devait les envoyer, quand ça doit se produire? Parce que comme je suis sur la connexion qui est instable, que je puisse passer sur le partage de connexion à ce moment-là."

## Acceptance

1. **Word on the Windows VM** with the 4.14.0 CLI and app from the Windows package artifact (silent install in the VM's agent account, uninstalled at the end), synthetic files only, `DisplayAlerts` on and a timeout on every open:
   - convert fixtures (`typ/` through a French variant, `lay/`, `mth/`, `mer/MER-01-families/`) and one document with layout rules; open each in Word: no repair prompt, numbering, TOC, fields, images, French spacing and quotes, editable equations, diagrams;
   - edit one paragraph, one equation and one diagram picture in Word, save, convert back: only the edited blocks change, the equation as LaTeX, the diagram per MER-01;
   - fields edited in Word: a `multiple` field (`join: line` and `join: comma`, FIX-78's `WRD-11.split` warning), a date field and two conflicting edits of one key (WRD-11 warning), converted back and again;
   - this phase on Windows: the app converts through its CLI (WP-177) with math/Mermaid/layout options set per conversion (WP-187a), "New version" and the history editor (WP-187b), and write-back while the Markdown is open in another program keeps it and warns ENC-06;
   - `formwork convert report.md --to pdf --pdf-engine word` in the logged-on session, compared with Word's layout; if no session is logged on, say so.
2. **Word on the Mac** (RELEASE.md step 3, Mac part, evidence `word-macos`): with the macOS package's CLI and app, open the same converted files in the Mac's Word with alerts on and check the same points, and one PDF with `--pdf-engine word`. Word opens windows on the user's screen: ask the coordinator before starting it, and quit it when done.
3. **Signed packages**: when the three runs finish, download their artifacts into one empty `formwork-` folder and check as RELEASE.md says: every `.sig` verifies against `plugins.updater.pubkey` and names `version:4.14.0`; `scripts/write-latest-json.sh 4.14.0 <folder>` gives six platforms with matching signatures and the CHANGELOG entry as notes; the macOS `.app.tar.gz` holds one universal `Formwork.app` whose CLI prints 4.14.0 and whose app finds its bundled CLI (WP-177). Record each run's result and duration; a run that hit the 30-minute Mac cap is reported, not retried by you.
4. `docs/work/CHECK-193-report.md`: a table (check, OS, result, evidence), at most 15 lines of observations, product bugs with steps to reproduce (not fixed). Remove VM installs, temporary folders and downloaded artifacts; report retained sizes.

Out of scope — Tagging, publishing, any product change, and `samples/`. All checks use the build of the release source the coordinator names (main at the dispatch), so the release evidence holds.
