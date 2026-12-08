# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **none approved.** Last release: 4.5.0 on 2026-12-08 (tag `v4.5.0`, Forgejo release 59). Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Next phase, proposed, **not approved**: the public GitHub mirror and automatic updates. A new coordinator session starts by showing the user the AUDIT-108 report (`docs/work/archive/AUDIT-108-report.md`) and asking the decisions below; it writes no brief before the user approves the audit and answers them.

## Decisions the user must take first

From AUDIT-108 (2026-12-08). Verdict: the repository can be mirrored after fixes, with no history rewrite required: no organization name, `samples/` content, secrets or large files anywhere in history; licences and notices are complete.

1. **Author e-mail.** Every commit and tag carries the same author address, on the Forgejo host's domain. Keep it public, or rewrite authors (`git filter-repo --mailmap`, a history rewrite of what Forgejo already has).
2. **Forgejo host name.** It appears in README (release links), `docs/RELEASE.md`, `ci/Dockerfile` and the workflows. Public or not.
3. **Mirror scope.** `docs/work/` (briefs, STATUS with the user's words, VM names, local paths) and the agent-only parts of AGENTS.md should not be public. Either a public branch whose new history leaves them out (old commits still hold them if pushed), or a `filter-repo` rewrite that removes them from all history.
4. **Default template look.** The synthetic default template copies the company layout and its generic labels (no name). Keep or change.

Then, for the phase itself: a public release location (GitHub Releases filled by CI), `repository` fields and public links in README, and the updater with its signing key (public half in the repo, private half only in CI secrets). Maybe later: copying another language's Word template and editing its texts from the app.

## Accepted, not fixed

- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- An empty bullet typed in Word before a sub-item reads back as an item that starts with a sublist (`-` then the nested item): Word shows the two the same, and FIX-40 keeps the latter (LST-04, coordinator decision 2026-12-08).
- 4.0.x reading a 4.1 profile can leave `originals/<lang>.docx` stale or orphaned (`docs/spec/profile.md`).

## Later, with the user's go-ahead

- Layout settings never built (CHECK-105): image width and alignment, cell padding, table borders, body indent, justification or line spacing, heading numbering on or off, captions. Each needs its own pitfall.
- Copy another language's Word template and edit its texts from the app.

## Notes

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word PDF export on the VM works through a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected logon session (CHECK-106a, script `run-interactive.ps1`). After a VM reboot, the user must log on once over RDP and disconnect without signing out.
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>` on <home-server>): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
