# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **none approved.** Last release: 4.5.0 on 2026-12-08 (tag `v4.5.0`, Forgejo release 59). Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Next phase, proposed, **not approved**: the public GitHub mirror and automatic updates. The user answered the AUDIT-108 decisions (below). A new coordinator session proposes the phase's packages from them and writes no brief before the user approves the plan.

## User decisions (2026-12-08)

On the four AUDIT-108 questions (`docs/work/archive/AUDIT-108-report.md`), word for word:

> "Mon adresse d'email d'auteur qui est dans les commits, ça on peut la garder, c'est la même adresse email entre mon serveur interne et le serveur Git, c'est fait exprès. Le nom de mon serveur Forgejo, s'il peut ne pas être affiché, c'est beaucoup mieux pour le coup. Après je sais pas ce que ça engendrerait, surtout pour la CI, mais s'il peut ne pas être affiché ce serait vraiment beaucoup mieux.Pareil pour le dossier que tu me dis où il y a des briefs, des proposités, des noms de machines, des chemins locaux ou des choses comme ça il ne faut absolument pas que ça y soit, ou alors il faut qu'on anonymise d'abord, pour le coup et il faut absolument réécrire tout l'historique pour que ça ne soit plus visible du tout, après, pour le dernier point, pour l'apparence du modèle par défaut, pour moi, non, C'est pas grave, le temps qu'il n'y a pas du tout de mention nulle part, que ce soit visuel pour l'utilisateur ou vraiment dans le fichier de template au nom de l'organisation précédente ou des couleurs qui auraient pu venir de la charte graphique de mon ancienne organisation, le temps qu'il n'y a pas ça. Franchement, il n'y a pas de souci."

What this means for the phase:

1. **Author e-mail:** stays as it is. No author rewrite.
2. **Forgejo host name:** must not be public, in the tree or in history. CI must keep working: the host moves out of tracked files (for example a Forgejo Actions variable or secret for the registry), and the history rewrite replaces it in old commits.
3. **`docs/work/` stays in the repository and public**, briefs and explanations included, but anonymized (see the correction below): the organization name, IP addresses, local paths, machine and host names and similar details are replaced, and the rewrite applies the same replacements to every past commit.
4. **Default template look:** may stay, provided nothing shows or contains the previous organization's name, and no colour comes from its brand guidelines. The phase must check the default template's colours (theme, styles, shapes) against the company template in `samples/` and replace any match. Report only "match / no match", never the values or names.

Correction the same day, word for word:

> "Mais le dossier Docs Work, je ne veux pas le dégager du repo. Je veux juste qu'on anonymise ce qui a besoin d'être anonymisé en fait. C'est-à-dire que s'il y a des explications sur qu'est-ce qu'on doit faire pour les tickets, machin, tout ça, faut le laisser. Par contre, si à des moments il y avait le nom de mon organisation dedans, ou qu'il y avait des IP, des chemins locaux, des choses comme ça c'est ça qu'il faut anonymiser, mais le reste du contenu on peut le garder. Donc l'agent faudra qu'il me qu'il fasse document par document tout ça pour le faire proprement. Pour le reste, par contre, je suis d'accord."

Approach to propose to the user before any brief:

- An agent goes through `docs/work/` (and AGENTS.md, RELEASE.md, workflows, README) **document by document** and lists every private detail with a neutral replacement (`<forgejo-host>`, `<home>/…`, `vm-windows` kept or renamed, private IPs → documentation ranges). The content itself stays.
- That list becomes a `git filter-repo --replace-text` file, run once on the Forgejo history, so no past commit shows the originals; the live files and the CI read the host from a Forgejo variable or secret. Afterwards a plain Forgejo push mirror feeds GitHub.
- A rewrite changes every commit and tag hash: check releases, open worktrees and CI image tags after it. The scan after the rewrite repeats the AUDIT-108 searches and must find none of the originals.
- Ask: whether old tags and releases (v1 to v4.5.0) go to GitHub, and whether the `--help/` stray folder (AUDIT-108) is dropped in the same rewrite.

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
