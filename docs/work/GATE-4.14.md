# GATE-4.14 — Product phase review

**Closed on 2026-12-18 with the user's approval, after 4.14.0 was published.** All 29 listed packages passed an independent review. Each merged as its reviewed tip with no merge change.

The integration review first failed on one test (D1, below). FIX-83 fixed it, and every CI suite then passed on the final code:

- push run 3874 (six Linux jobs) at `b8c85758`;
- Windows runs 3875 and 3876;
- on the release source `7e28a1ab`: push 3882, Windows tests 3883, macOS tests 3888.

See the [schedule and decisions](PHASE-4.14.md), the [parity audit](AUDIT-182-report.md) and [status](STATUS.md).

## User decisions

Quoted word for word in [PHASE-4.14](PHASE-4.14.md) "User decisions". The ones that shaped the gate:

- 2026-12-16, scope: every open point in the phase ("Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes…").
- 2026-12-16: WP-177 widens WP-00 additively ("Construire et mesurer"). It merged on its measures ("Fusionner").
- 2026-12-17: the 4.14.0 what's-new text ("OK tel quel"), the macOS release build, Word on the Mac, the file-access grants clicked by the user, and the macOS install as an upgrade over 4.13.0 on the user's account.
- 2026-12-17: the Linux update path accepted on CHECK-129.
- 2026-12-18: publishing ("Publier 4.14.0") and closing the phase ("Clôturer la phase").

## Integration review

An independent Opus session reviewed `78a82243` from the phase start `8cae4333`. It used `42f880b7` as the `fw` base (N3).

- **D1 (FAIL, test only).** WP-177's stop test failed in the Linux CI container (push run 3853). The killed process stays a zombie when the container has no init. **FIX-83** polls for the process and counts a zombie as gone, and CI 3857 passed all six jobs.
- **No product defect** was found across packages. The 21 merges match their bases, tips and Owns.
- **N1:** the `diagram_cli` comment was inaccurate. It is fixed: only the app's `app-job` helper reads it.
- **N2:** WP-187b's serde derives on `HistoryEntry` (WP-00 `FrontMatter`) are additive. The coordinator accepted them, and the empty-value rule is in the CHANGELOG.
- **N3:** `phase.json` at the phase start still names 4.13, so the gate tools use the first 4.14 commit as base. The difference is docs only.
- **N4:** the follow-ups were done in WP-192 and the gate cleanup:
  - `attributes_warning` renamed;
  - the ENC-06 evidence added to `pitfall-evidence.json`;
  - the spec, README and GUIDE write-back lines updated.

## Release 4.14.0

- **Release source:** `7e28a1ab` (`release: 4.14.0` at `ce25fcf8`, plus docs).
- **Tag:** `v4.14.0` on `a897e948`, which adds only the dated CHANGELOG.
- **Published:** on GitHub on 2026-12-18 at 09:03 UTC, with 16 files. `releases/latest` serves `latest.json` 4.14.0 for six platforms.
- **Evidence:** [RELEASE-4.14.0-evidence.json](RELEASE-4.14.0-evidence.json). `release-preflight.sh` passed on it, which makes 4.14.0 the first release with install records.
- **Packages:** Windows run 3884, Linux run 3885, and macOS run 3890. macOS run 3888 hit the 30-minute Mac cap during the upload, so 3890 re-ran the package job alone and finished in 29 min 53 s.
- **Checks:**
  - [CHECK-193](CHECK-193-report.md): Word on Windows and on the Mac, signed packages and `latest.json`.
  - [CHECK-195](CHECK-195-report.md): installs on Windows and Linux, and the 4.7 settings read by property in Word.
  - [CHECK-196](CHECK-196-report.md): the Mac install, the cross-version checks, SMB, the step 2 CLI round trips and the remaining Word points.
  - No product bug was found.
- **Upload:** the Mac's upload to GitHub timed out (HTTP 408) and left no release. The same 16 files, with equal hashes, were published from vm-agents.

## Not covered, carried to STATUS "Open points"

- **Linux:** the app was shown to open, and its conversions ran through the same CLI.
- **Settings across apps:** each app saving in turn was not driven. No settings key changed since 4.13.0.
- **App next to another version's CLI:** not seen in the GUI. A unit test asserts the message.
- **Mac install:** no clean macOS account was used and no 3.0.x install upgrade was run, by the user's decision.

## Agent slips (told to the user)

- **CHECK-193:**
  - The unpacked app was started once on the user's Formwork folder. The coordinator restored `app-state.json` to 4.13.0.
  - System Events keystrokes went to another app's window. UI scripting is now banned in Mac briefs.
- **WP-194:** the agent deleted `*.png` in a shared screenshot folder.
- **CHECK-196:** the agent untagged `alpine:3`.
