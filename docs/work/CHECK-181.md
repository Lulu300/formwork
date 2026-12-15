# CHECK-181 — 4.13.0 release checks: Word on Windows and signed packages (Sonnet)

Run the release checks the user asked for before publishing 4.13.0: Word on the Windows VM (`docs/RELEASE.md` step 3, Windows part) and the signed `dist` packages (step 4, "Check the update files"). The coordinator dispatched the three package runs with `release: true` on `3aebb87a` (macOS run 1236, Windows run 1237, Linux run 1238) and tags only after your PASS and an independent review.

## Owns and dependencies

```json
{
  "id": "CHECK-181",
  "branch": "check/181-release-checks",
  "dependsOn": ["WP-179"],
  "spec": ["§7", "§8", "§11", "§15"],
  "pitfalls": ["ENC-06", "MER-01", "MTH-01", "WRD-11", "TPL-41"],
  "owns": ["docs/work/CHECK-181-report.md"]
}
```

## User decisions

- 2026-12-15: "Publier après Word et installeurs — Je lance les vérifications Word sur la VM Windows et les builds dist signés, puis je tague et publie si tout est vert (RELEASE.md)."

## Acceptance

1. **Word on the Windows VM** with the 4.13.0 CLI from the Windows package artifact (install the setup file silently in the VM's agent account and uninstall it at the end), synthetic files only, `DisplayAlerts` on and a timeout on every open:
   - convert fixtures from `tests/fixtures/` (`typ/` through a French variant, `lay/`, `mth/`, `mer/MER-01-families/`) and one document with layout rules in its profile; open each in Word: no repair prompt, numbering, TOC, fields, images, French spacing and quotes, editable equations, diagrams;
   - edit one paragraph, one equation and one diagram picture in Word, save, convert back: only the edited blocks change, every untouched block comes back as its original Markdown (this checks the selective `block_hashes` of WP-178), the equation as LaTeX, the diagram per MER-01;
   - FIX-74: a field with several values (`join: line` and `join: comma`) and a date field, edited and saved in Word, convert back and convert again as the 4.12 WP-155 check did;
   - FIX-73 on Windows: write-back while the Markdown is open in another program keeps it and warns ENC-06;
   - `formwork convert report.md --to pdf --pdf-engine word` through the scheduled task in the logged-on session, compared with Word's page layout. If no user session is logged on, say so: the user must log on once over RDP.
2. **Signed packages**: when the three runs finish, download their artifacts into one empty `formwork-` folder and check, as RELEASE.md says: every `.sig` verifies against `plugins.updater.pubkey` and names `version:4.13.0`; `scripts/write-latest-json.sh 4.13.0 <folder>` gives six platforms with matching signatures and the CHANGELOG entry as notes; the macOS `.app.tar.gz` holds one universal `Formwork.app` whose CLI prints 4.13.0. Record each run's result and duration; a run that hit the 30-minute Mac cap is reported, not retried by you.
3. `docs/work/CHECK-181-report.md`: a table (check, OS, result, evidence), at most 15 lines of observations, product bugs with steps to reproduce (not fixed). Remove VM installs, temporary folders and downloaded artifacts; report retained sizes.

Out of scope — Tagging, publishing, any product change, Word on the Mac, and `samples/`.
