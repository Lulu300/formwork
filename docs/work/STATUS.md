# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.4.2 checks and fixes**, approved by the user on 2026-12-08 (quotes under "User decisions"). Every brief up to WP-107 is written; AUDIT-108 gets its brief after the release. Released: 4.5.0 on 2026-12-08 (tag `v4.5.0` on 1e6c876, product as tested on 63d58e2; Forgejo release 59, 8 assets checked after download; CI artifacts deleted; no organization name in the repo or the expanded packages). The user said on 2026-12-08: "Oui, tu peux publier la version 4.5.0 et ensuite effectivement lancer l'audit complet pour débloquer le miroir GitHub." Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Goal: start the next phases from a sound base. This phase clears every open check and old finding, ships the fixes as a small version (4.5.0: WP-109 adds a feature), and ends with the repository audit that unblocks the GitHub mirror.

## User decisions

2026-12-08, word for word:

> Merci beaucoup, écoute, je veux bien qu'on mette dans le prochain lot, en fin du prochain lot, l'audit complet pour que ça puisse nous débloquer le miroir GitHub avec les mises à jour automatiques. La vérbe d'environnement on oublie. Qu'on ajoute la note de la revue de fin de phase sur les changements d'API public, la règle de surcharge du modèle par profil, les points qui ont besoin de moi ou de Word, qu'on les traite dans le prochain lot. Pour le point 3, les contrôles de publication jamais faits. Le premier, c'est pas possible parce que j'ai pas d'autres machines avec des comptes vierges, donc on peut juste refaire un test d'installation en supprimant le plus possible ce qui a été fait, l'agent peut le faire automatiquement pour voir si ça marche ou pas. PDF via Word, l'agent peut le faire sur Windows et sur Mac vu qu'il y a Word sur les deux. Et les 2 autres points, pareil, il faut qu'un agent le teste, donc on le met dans le prochain lot. Bon, les défauts acceptés non, corrigés qu'ils sont déjà dans des décisions prises, on s'en fiche, du coup ça sert à rien de me les ressortir. et que dans le prochain lot il vérifie aussi les constats anciens dont tu ne trouves pas de la correction. [...] ça fera une petite version potentiellement 4.2. Et comme ça, on pourra potentiellement dans la prochaine version mettre le miroir GitHub avec les mises à jour automatiques, et peut-être regarder comment faire la copie du modèle Word d'une langue à l'autre.

2026-12-08, later, word for word, answering whether CHECK-106b may take the Mac's screen and whether the page break after a heading level goes in this release:

> Pour ta première question, oui, tu peux utiliser l'écran de mon Mac, et pour la question 2, dans cette version, s'il te plaît.

So the release becomes 4.5.0 (WP-109 adds a user-visible feature).

Reading of it:
- "point 3" is the four RELEASE.md checks never done for 4.3.0 to 4.4.1: clean-account installs, PDF through Word, a diagram picture edited in Word, a layout-rules profile in Word. "Les 2 autres points" are the last two.
- "potentiellement 4.2" means the next small version after 4.4.1.
- The reinstall test is allowed to remove the installed Formwork on this Mac, an exception to AGENTS.md "Never delete" for that check only: back up the Formwork config folder (profiles, settings) first and put it back after, and leave the released version installed at the end.
- The "Accepted, not fixed" items below are settled: do not raise them with the user again.
- The environment variable that keeps agents from starting Word is dropped.
- Publishing the release is not pre-approved: ask the user once CI and installers are green.

## Current work

| WP | Status | Model | Content |
|---|---|---|---|
| CHECK-105 | done | Sonnet | Report 2026-12-08 on 0a96bfa. Still bugs: N2 (`DeleteDialog.svelte:26` body uses organization · kind), N3 (`FileDetail.svelte:146` always "Reconvertir"), theme records named in three places (`core/theme.rs:568,581`, `core/family.rs:1528`; `record_over` clones the record), `pdfChoice` (`convert.ts:180`) sends `theme` with no PDF ticked (harmless). Gone: N1 (d3c1936), `und` on convert again (f264997), theme language select (9b9a5c5), parts worked out twice (f264997), import of an unplaced field (d3c1936, PRF-12). Override rules: everything agreed in §8 shipped; gaps for the user: no "page break after" a heading level (the user's 2026-11-23 wording said "before or after"), the other L6 settings never built (image width, cell padding, borders, spacing…), table rules applied without detection (Formwork writes the tables) |
| FIX-44 | done | Opus | Verifier PASS round 1. Delete dialog names the profile (N2); "Convertir" for a never-converted file (N3); theme records listed once (`with_theme_records!`, test against `known_keys::<Theme>()`); the app sends no `pdf_engine` without a PDF (PDF-10 pitfall, spec app.md and `warn_unused_pdf_engine` doc updated, coordinator-approved). Public API: core, docx, ops, pdf; "Library API" under `[Unreleased]` in CHANGELOG, each `lib.rs` points to it |
| CHECK-106a | done | Opus | Report 2026-12-08, all pass, no FIX-45. VM reinstall of 4.4.1 (§5 Windows checks, one `PATH` entry, uninstall keeps profiles; left installed); PDF through Word on Windows, 8 pages, headings on the same pages as Word; diagram pictures edited in Word: resized comes back unchanged, cropped keeps its source with MER-01, replaced comes back as an image with MER-01; equation edited comes back as LaTeX; layout rules in Word (page breaks before levels 1–2, TOC `\o "1-2"`, rows not split); Linux package run #1007 green. For WP-107: RELEASE.md §3 says a resized or cropped picture comes back as an image, which MER-01 and the code contradict. Minor: the silent uninstall leaves the WebView2 data folder `%LOCALAPPDATA%\io.github.lulu300.formwork` |
| CHECK-106b | done | Opus | PDF through Word on the Mac pass (8 pages, headings on the same pages as Word); app file and folder dialogs, drag and drop, 10 launches with no blank window, all pass; WP-58 fixed (the CLI gives up after 120 s with the grant message and Word is quit). Reinstall run by the user's script with `sudo` (2026-12-08): app, link and receipt removed, 4.4.1 package installed, `formwork --version` 4.4.1 through the link, receipt 4.4.1, diagram round trip identical, the app starts from `/Applications` with the repository's icon, config folder put back (same files and sizes, same profile list). No FIX-45 |
| WP-109 | done | Opus | Verifier PASS round 1. `layout.headings.page_break_after`: a page-break paragraph after each top-level heading of a chosen level, none when the next block starts a page, removed on read-back (LAY-12); nested headings warn LAY-12; bake keeps it (`break_after`); CLI, MCP guide, app Layout tab. Word check on the VM by the implementer: no blank page, TOC clean. 4.4 and older drop the key when they save the profile (spec profile.md) |
| WP-107 | done | Sonnet | Verifier PASS round 1, merged. Version 4.5.0; README, GUIDE (`page_break_after`, LAY-12, PDF-10), RELEASE.md (MER-01 wording from CHECK-106a, Word PDF on the VM, 4.4.1 → 4.5 upgrade), CHANGELOG `[4.5.0] - unreleased`. Validation: samples-check 0 failed; perf 0.181/0.113 s (load 57); 4.4.1 profile byte for byte; 4.4.1 reads a 4.5 DOCX (breaks become `<!-- pagebreak -->`); app idle 100.2–100.7 MB, after the tour 131.9–134.4 MB (load 3–4). Release CI on 63d58e2, all green: ci.yml 1012, macos.yml 1013, windows.yml 1014, linux.yml 1015 (`release: true`, installers built). Waiting for the user's go to publish |
| AUDIT-108 | in progress | Opus | Full audit of the repository and its history for the public GitHub mirror (brief `AUDIT-108.md`). Report for the user's approval; it unblocks the next phase |

CHECK-105, CHECK-106a and CHECK-106b can run in parallel: they touch nothing in common.

### Old findings to re-check (CHECK-105)

- UI audit 3.0.3 N1 (`docs/work/archive/UI-AUDIT-303.md`): opening the editor of a profile whose field has `options` and leaving without an edit asks to save the field ("valeurs possibles").
- UI audit 3.0.3 N2: the delete dialog names the profile by "organization · kind" instead of its name. N3: a file never converted offers "Reconvertir".
- FIX-29 verification (`docs/work/V4.md`, "From the FIX-29 verification"): `profile import` accepts an enabled field without a target in a variant with a Word template, then `save_profile` refuses every save of that profile ("field has no target"); the nested theme records are listed in three places (`Theme::over`, `unknown_keys`, `ThemeUnknown`); a Word-only request can carry `pdf_engine: theme` after the user unticks a theme PDF.

### Public API note (FIX-44)

Gate review note: public API changes since v4.0.4 (`Option` templates, `PdfEngine::Theme`, `read_bundle`, `replace_template` returning `Replaced`) are not written down anywhere. Record them where a library user would look (CHANGELOG or the crate docs) and say which crates are public API at all.

### Release and Word checks (CHECK-106)

- **Reinstall test on this Mac**, as close to a clean account as possible: back up the Formwork config folder, remove the app, `/usr/local/bin/formwork` and the package receipt (RELEASE.md §5 "To start again from scratch"), install the 4.4.1 package, run the §5 macOS checks, put the config back. The unsigned package needs "Open Anyway" in System Settings: if that needs the user, ask once. On the Windows VM: uninstall, remove what is left, install the setup file, run the §5 Windows checks. Linux: the `linux.yml` package job already installs the `.deb` in a fresh container; note its result.
- **PDF through Word** on the Mac (`--pdf-engine word`; allowed for this check) and on the Windows VM. Trap: `ExportAsFixedFormat` hangs in the VM's session 0 (Notes below); find a way that runs in an interactive session, or report why it cannot.
- **A diagram picture edited in Word**, saved, converted back: an image with an MER-01 warning (RELEASE.md §3).
- **A layout-rules profile** (heading page breaks, `toc_levels`, `split_rows: false`) converted and opened in Word: the rules show.
- **The items that needed the user or Word** (former section): the native file and folder dialogs and drag and drop in the app; the blank window seen once at the 3.0.2 gate (launch the app 10 times); WP-58, Word left open after a failed first export to a folder with no access grant. These take the Mac's screen: tell the user before, do them in one block.

### Next phase (not approved yet; ask the user after AUDIT-108)

The GitHub mirror and automatic updates, once the user approves the audit; maybe copying another language's Word template and editing its texts from the app.

## Accepted, not fixed

- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- An empty bullet typed in Word before a sub-item reads back as an item that starts with a sublist (`-` then the nested item): Word shows the two the same, and FIX-40 keeps the latter (LST-04, coordinator decision 2026-12-08).
- 4.0.x reading a 4.1 profile can leave `originals/<lang>.docx` stale or orphaned (`docs/spec/profile.md`).

## Later, with the user's go-ahead

- The GitHub mirror and automatic updates: the phase after AUDIT-108, once the user approves the audit.
- Copy another language's Word template and edit its texts from the app.

## Notes

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word PDF export on the VM works through a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected logon session (CHECK-106a, script `run-interactive.ps1`). After a VM reboot, the user must log on once over RDP and disconnect without signing out.
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>` on <home-server>): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
