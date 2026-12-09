# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **public GitHub mirror and automatic updates**, approved by the user on 2026-12-08 (quotes below). It ends with release 4.6.0, the first public release. Last release: 4.5.0 on 2026-12-08 (tag `v4.5.0`, Forgejo release 59). Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Phase packages

| WP | Status | Model | Needs | Content |
|---|---|---|---|---|
| WP-110 | done | Opus | — | Anonymize `docs/work/` (archive included), AGENTS.md, README, `docs/` document by document; build the private replacement list for the rewrite from all history |
| WP-111 | done | Sonnet | — | The Forgejo host leaves the workflows and `ci/Dockerfile`; CI reads it from a Forgejo variable or secret and still runs |
| CHECK-112 | done | Sonnet | — | Default template and theme colours against the company template: "match / no match" only; replace any match |
| FIX-45 | done | Sonnet | 112 | Recolour three Word-saved DOCX test fixtures that still hold the old default colours (found by REWRITE-113 round 1, which stopped before pushing) |
| REWRITE-113 | done | Opus | 110, 111, 112, FIX-45 | Mirror backup, `git filter-repo` replace-text and replace-message on all history, drop `--help/`, force-push branches and tags to Forgejo, server-side cleanup, AUDIT-108 searches again |
| WP-114 | done | Sonnet | 113 | GitHub repository, Forgejo push mirror, `repository` fields and public links, release CI uploads to GitHub Releases |
| WP-115 | done | Opus | 114 | Updater: signing key (public half in the repo, private half only in CI secrets), update check and "Install and restart", Linux notice only |
| WP-116 | done | Sonnet | 115 | Validation on three OSes with a real update from one build to the next, docs, version 4.6.0 |
| FIX-46 | done | Sonnet | 116 | `dependencies` job red since WP-115: updater TLS through the system (native-tls, company proxies), licences, `zip` advisories, notices; packages rebuilt after it |

Wave 1: WP-110, WP-111 and CHECK-112 in parallel (separate paths). While WP-110 runs, the coordinator edits only `STATUS.md` and the briefs of this phase in `docs/work/`.

## User decisions on the phase (2026-12-08)

The coordinator proposed the packages above; the user chose, word for word (option labels of the questions):

- Plan, force-push of the rewritten history to Forgejo included: "Approuvé (Recommended)".
- Old releases: "Tags seuls (Recommended)": the tags v1 to v4.5.0 reach GitHub with the mirror; GitHub Releases start at 4.6.0; the old installers stay on Forgejo.
- The stray `--help/` folder: "Oui, le retirer (Recommended)", in the same rewrite.
- Old binary versions of the default template and its previews (they keep colours near the company's): "Remplacer partout (Recommended)": every past version becomes today's.
- Server cleanup after the force-push, as on 2026-11-19, without asking again: "Oui, comme en novembre (Recommended)".
- Publishing 4.6.0 (2026-12-09), asked once every check was green: "Oui, tout publier (Recommended)": the GitHub repository becomes public and 4.6.0 is published on GitHub Releases.
- Updates: "Avis + bouton (Recommended)": check at start, on by default and can be turned off; a banner offers "Install and restart"; nothing installs without a click. On Linux (`.deb`), a notice with a link only.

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

Maybe later: copying another language's Word template and editing its texts from the app.

## Phase notes

- REWRITE-113 (2026-12-08): history rewritten in two rounds (round 1 stopped before pushing; FIX-45 fixed the cause), force-pushed, server cleaned, verifier PASS. Backups `backup-pre-rewrite.git` and `backup-pre-rewrite-2.git` (11 MB each) and the private rule files stay in `../formwork-rewrite/` until the user lets them go.
- The tag force-push started `ci.yml` on old tags (their workflows still ran on tags): v1.0.0 to v3.0.4 failed, v4.0.0 to v4.1.1 were cancelled by the coordinator. Check the home server's CI Docker for leftover job containers and volumes at phase end.
- The GitHub repository `Lulu300/formwork` was created private by the coordinator on 2026-12-08; WP-114 set up the Forgejo push mirror (user token in the keychain, `formwork-github-mirror`). It stays private until the user says to make it public.

- Release candidate 4.6.0: the merge of FIX-46 (54a15f64). Runs on it: ci.yml 1044, windows.yml 1045 (all, dist), linux.yml 1046 (dist), macos.yml 1047 (all, dist). Publishing 4.6.0 and making the GitHub repository public wait for the user's go.
- SSH pushes to Forgejo fail on the Mac since 2026-12-09 (the SSH agent refuses to sign with the user's key); agents push over HTTPS with the API token header.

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
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>`, the Linux runner's Docker-in-Docker container; `docker ps` on the home server names it, see the fleet inventory): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
