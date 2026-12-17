# Phase 4.14 schedule

Product phase leading to 4.14.0: **parity across surfaces** and **every open point closed**. Started on 2026-12-16 from `8cae4333`. [AUDIT-182](AUDIT-182-report.md) lists the gaps; briefs cite them as "audit gap n". [STATUS](STATUS.md) tracks each package. `docs/work/phase.json` lists the packages the checks accept. Only the coordinator edits it.

## User decisions

- 2026-12-16: "Peux-tu lancer la prochaine phase, s'il te plaît? Me dire ce qui peut y être inclus ou non, par rapport à tous les points qui sont encore ouverts et notamment sur le petit point d'audit de parité qu'il faut qu'on lance avant de démarrer la phase pour savoir quelle tâche il va y avoir à faire dans celle-ci."
- 2026-12-16, on a proposal that left some items out: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."
- 2026-12-16, CLI and MCP editing: "YAML suffit, + petites cmd (Recommandé) — Les agents et les scripts gèrent bien le YAML. On ajoute seulement « profile set » pour le nom, l'organisation, le type et le nom de sortie, avec les équivalents MCP."
- 2026-12-16, on pushing for CI (the push also feeds the public GitHub mirror): "Oui, tu peux pousser main et les branches vérifiées"
- 2026-12-16, version history in the app: "On pourrait imaginer avoir juste le bouton avec le choix de ce qu'on veut écrire, et de l'auteur aussi, potentiellement de la modification. Et ici besoin un petit bouton pour avoir l'éditeur complet pour éditer tout le tableau. Et ça me fait penser d'ailleurs que ça serait peut-être pas trop mal que quelque part dans l'application, ou par profil, on puisse indiquer le nom d'auteur par défaut. J'ai rien dit."
- 2026-12-16, on replacing the §15 "one fixture per pitfall ID" rule with declared test evidence for each new pitfall ID, and on moving the 4.11 PRF-06 options limit to "Accepted, not fixed": "Je suis d'accord avec les 2 decisions"

Scope: every audit gap, every STATUS open point, WP-177 and the reserved WP-163a/b, WP-164a/b, WP-165. The default-author idea was withdrawn by the user ("J'ai rien dit"). Items under STATUS "Accepted, not fixed" stay settled. An open point that code cannot close (hardware, an OS limit) gets the closest check, and a report that says what stays. Models follow the table; a fresh Sonnet verifier on the Mac; no Astra 6.3. Publishing 4.14.0 is **not** pre-approved.

The two gaps recorded in STATUS on 2026-12-16 (the `source` key set from the app; the conversion form showing what a property field copies, greyed and read-only, live if possible) are WP-183 and WP-184.
- 2026-12-16, WP-177, on making core and ops result types readable back from JSON (additive `Deserialize`, no signature change; app size unchanged, gain expected at most about 3.4 MB): "Construire et mesurer (Recommandé) — J'approuve l'ajout dans le moteur ; il construit, mesure base contre branche (3 runs chacun) et je te montre les chiffres avant fusion. Rien n'est laissé de côté."
- 2026-12-16, WP-177 measures (app footprint after a conversion and a preview 46.2 against 47.9 MB, idle total 96.0 against 99.9 MB, app binary 25.4 against 29.5 MB, same times): "Fusionner (Recommandé) — Gain modeste mais réel (mémoire et taille de l'app), sans coût de temps ; il est fusionné après sa revue indépendante."
- 2026-12-17, on the 4.14.0 what's-new text (five lines, EN and FR, from WP-192): "OK tel quel — Le texte est validé pour la publication."
- 2026-12-17, on the macOS release build: "C'est bon, lance — Le partage de connexion est actif ; le runner Mac démarre et le build macOS (tests + paquet signé) part tout de suite."
- 2026-12-17, on Word on the Mac for CHECK-193: "Oui, maintenant (Recommandé) — L'agent lance Word, fait les vérifications et le referme. Évite d'utiliser Word pendant ce temps."
- 2026-12-17, on Word's file-access grants on the Mac: "Je clique les accès (Recommandé) — L'agent prépare un dossier formwork- et ouvre Word ; quand le dialogue « Octroyer l'accès » apparaît, tu cliques (2 fois). Aucun clavier ni souris simulés. Environ 10 min."
- 2026-12-17, on the macOS step 5 install: "Mise à jour sur ton compte — Le .pkg s'installe par-dessus ta 4.13.0 (le chemin de mise à jour réel) ; l'agent vérifie en ligne de commande, tu ouvres l'app et fais une conversion. Plus rapide (5 min), mais ce n'est pas un compte vierge : le rapport le dira."

## Schedule

| Package | Deliverable | Model | Wave | Requires |
|---|---|---|---|---|
| [WP-183](WP-183.md) | Field editor: `source` picker, format for any field, typed targets, field order, option aliases (gaps 1, 6) | Opus | 1 (app) | — |
| [FIX-78](FIX-78.md) | Read-back: conflicting Word edits warn, deleted TOC, `join: comma` ambiguity (gaps 3, 10, open point) | Sonnet | 1 | — |
| [WP-185](WP-185.md) | Markdown starter: `multiple` lists, document switches, linked properties (gap 7) | Sonnet | 1 | — |
| [FIX-82](FIX-82.md) | `fw verify` and `fw gate`: phase base without `phase.json`, detached checkout | Sonnet | 1 | — |
| [FIX-79](FIX-79.md) | File safety leftovers: Windows hard links, in-place writes, late-save race (open point) | Opus | 1b | FIX-81 |
| [FIX-80](FIX-80.md) | MCP cancel stops a PDF export; macOS heap trim (open point) | Opus | 1b | — |
| [FIX-81](FIX-81.md) | Previews name a damaged template; `block_hashes` test gaps (open points) | Sonnet | 1b | FIX-78 |
| [WP-184](WP-184.md) | Conversion form shows copied properties, read-only and live (gap 2) | Sonnet | 2 (app) | WP-183 |
| [WP-186](WP-186.md) | Per-conversion options everywhere: math and Mermaid flags, MCP write-back, the same request for the app (gap 5, part of 9) | Opus | 2 | FIX-81 |
| [WP-190](WP-190.md) | Plain mode reads fields through template marks (gap 11) | Opus | 2 | WP-186 (message catalog) |
| WP-163b, WP-164a, WP-165 | Reserved engineering extensions (existing briefs) | per brief | 2 | FIX-82 |
| [WP-188](WP-188.md) | App profile settings with no UI: variant options, `pdf: default`, version table, styles, `typography.enabled` (gap 6) | Sonnet | 3 (app) | WP-184 |
| [WP-189](WP-189.md) | CLI and MCP gaps: `profile set`, template styles list, MCP theme export, catalogue and words, default language, CLI import dry run, remove all, profile and previews folders (gap 9) | Sonnet | 3 | WP-186 |
| WP-164b | Reserved: one corpus in the Linux job | Opus | 3 | WP-164a |
| [WP-187a](WP-187a.md) | Work screen: PDF engine, layout, typography, math, Mermaid, output name per conversion (gap 5) | Sonnet | 5 (app) | WP-187b, WP-186, WP-189 |
| [WP-194](WP-194.md) | App template tools: check, accept and restore on demand, inspect a template without creating a profile (audit table B) | Sonnet | 5b (app) | WP-187a |
| WP-163a | Reserved: published capabilities checked against the MCP registry, the parity guard | Sonnet | 4 | WP-189 |
| [WP-187b](WP-187b.md) | Document tools in the app: "New version" with note and author, full history table editor, check, document info, `author`/`toc`/`lang` in the form (gaps 4, 8) | Opus | 4 (app) | WP-188 |
| [WP-177](WP-177.md) | App convert and preview through the bundled CLI (V4.13 point 6), measured; the user decides on the numbers | Opus | 6 (app) | WP-187a |
| [CHECK-191](CHECK-191.md) | Platform checks: Windows GUI (bake window and app walk), drive ejection on Windows, 4.9/4.10 reading settings saved by a real 4.11 app, five-visit Appearance measure | Sonnet | 7 | all code |
| — | Integration review at the gate | Opus | 7 | all |
| [WP-192](WP-192.md) | Version 4.14.0, docs, packages (publishing needs the user's go) | Sonnet | 8 | gate |
| [CHECK-193](CHECK-193.md) | Release checks (Word, installers, memory) | Sonnet | 8 | WP-192 |
| [CHECK-195](CHECK-195.md) | Step 5 installs on Windows and Linux, 4.7 settings in Word | Sonnet | 8 | CHECK-193 |
| [CHECK-196](CHECK-196.md) | Mac install over 4.13.0, cross-version checks, step 2 CLI round trips, remaining Word points | Sonnet | 8 | CHECK-193 |

Briefs without links are written when their wave starts, from the merged result of the previous wave.

## Running the phase

- App packages own `app/src/**/*` (shared translations), so they run one after another (waves marked "app"). Rust and tooling packages run beside them with disjoint Owns.
- At most two cold Rust builds at once, two or three test threads per worktree; adjust to the measured load. FIX-78, FIX-81, FIX-79, WP-186 and WP-190 each own the message catalog (`crates/core/src/message.rs`), so they run in that order. FIX-80 starts when a build slot frees up.
- Worktrees are siblings of the main checkout, named `md2docx-<id>`. Verification uses `fw` archived from each package's own base ([FW.md](FW.md#bootstrap-and-review)).
- After each Rust wave dispatch `windows.yml` with `jobs=lint`. After each app merge run the two native app checks on main. After app/src-tauri changes dispatch `linux.yml`.
- Every new or changed capability is checked against the five surfaces of the audit, and the AUDIT-182 matrix is updated at merge.
- FIX-78 Owns widened with `crates/docx/src/template/synthetic/read_back.rs` (2026-12-16): an in-crate test expects the first-wins case, which now also warns `WRD-11.conflict`. The `WRD-11.split` warning fires only when more values come back than were stored (coordinator decision: fewer or equal is unambiguous).
- Package and review reports live in scratch until merge; the coordinator copies them to `docs/work/<id>-report.md`, with home and temporary paths masked. Later briefs may list the report file in Owns.
- WP-183 review notes (2026-12-16): the `source` picker lists the key each other field reads, so a key that differs from its field's source must be typed; no test pins a byte-identical untouched save; `typography.enabled` moves to WP-188.
- FIX-81 (2026-12-16): item 1 needs `crates/ops/src/convert.rs` (owned by FIX-80) and `crates/ops/tests/all/outputs.rs` to share the damaged-template error; Owns widen after FIX-80 merges, with a new PRF-13 row and key `PRF-13.template-damaged`. Item 2 proceeds first.
- WP-184 review note for WP-188: a copy of a multi-value field whose own `multiple` flag is off renders as a one-line input and glues the values; pick the textarea from the source field's flag.
- WP-188 item 4 (2026-12-16, coordinator): no command lists a template's styles, so the styles mapping takes typed names. WP-189 adds a styles list to ops, CLI and MCP; WP-187a adds the Tauri command and turns the field into a list.
- WP-188 review notes for WP-187a: a whitespace-only `author_separator` (one space) cannot be written from the Advanced tab; dead `setThemePdf` call in `advanced.test.ts`.
- 2026-12-16, order: WP-187b runs before WP-187a, because WP-187a needs WP-186, which follows FIX-81 (both own `crates/ops/src/convert.rs`). WP-186 leaves `app/src-tauri` to WP-187a.
- WP-187b Owns widened (2026-12-16) with `crates/ops/src/document.rs`, `crates/ops/src/lib.rs`, `crates/ops/tests/all/ops.rs`, `crates/core/src/front_matter.rs` and `docs/spec/front-matter.md`: no ops function returned or saved `history`, `toc` or an `author` list.
- Since WP-163b, a new pitfall ID needs its evidence in `docs/work/pitfall-evidence.json`. A package that adds an ID owns that file, so such packages run one after another. FIX-81 Owns widened with it and `crates/core/src/error.rs` (2026-12-16).
- FIX-79 Owns widened (2026-12-16) with `crates/core/src/home.rs` (the guarded write `write_keeping`) and `crates/core/Cargo.toml` (+ lock) for a Windows-only `winapi-util` 0.1 dependency, already in the lock through `same-file`.
- WP-186 Owns widened (2026-12-16) with `crates/docx/src/template/convert.rs` for `PreparedMarkdown::override_options`. Coordinator decision: a per-conversion math or Mermaid override is recorded in the DOCX's embedded front matter, so the way back reads the document the way it was made; the returned Markdown then shows that `formwork:` key, documented in the spec.
- FIX-79 follow-ups for the gate cleanup or WP-192: rename `files::attributes_warning` (it now also emits `ENC-06.source-overwritten`) once WP-186 and WP-187b are merged; add FIX-79's new ENC-06 tests to `pitfall-evidence.json`; GUIDE lines 364 and 1163, `docs/spec/cli.md:88` and `README.md:190` describe the old write-back limits.
- For CHECK-191 (FIX-79 review note): try write-back and `version bump` on a network share (SMB, and NFS if available) to confirm the second comparison gives no false "changed" there; a false positive is safe but would refuse every write-back on that share.
- WP-187b follow-ups for the gate cleanup: the ENC-06 message reused by a refused history edit says "during the conversion" (needs an edit wording in `message.rs`); an empty value for a key that only another variant's field reads would remove it. The CHANGELOG notes the empty-value rule for CLI `--set key=` and MCP.
- WP-186 review FIX (2026-12-16): options given for a DOCX input are ignored silently; WP-186 warns with a new key `PDF-10.options-unused` (PDF-10 row widened) after FIX-79 merges, so WP-186 takes the message catalog before WP-190.
- 2026-12-16, coordinator: WP-189 adds the styles list to ops, CLI and MCP; WP-187a adds the Tauri command and the picker, so the two never share `app/src-tauri`. Audit table B rows not in the ranked gaps (app template check/accept/restore on demand, app inspect without a profile) become WP-194, so no audit row stays open.
- WP-190 follow-ups for WP-192: `docs/GUIDE.md` (around line 116) still says a file that lost the Formwork part gives back "the front matter it had, without a warning"; CHANGELOG needs the plain-mode read. LibreOffice 26.8 keeps the Formwork part on save, so the WRD-09 wording about LibreOffice losing it may only hold for older versions and Google Docs; WP-192 checks the guide wording.
- WP-163a review notes for WP-192 (owns README and GUIDE): README.md:154 needs a comma after "import"; the GUIDE `convert_markdown` row says `theme` makes the PDF and the web page, but the web page also needs `formats: ["html"]`. The WP-186 review suggested a one-line mcp.md note that new `values` keys are appended in alphabetical order.
- For CHECK-191: the WP-187a options area was never seen on screen (screen locked, then no background GUI control); take one screenshot of it on the Mac, opened, and check the design.
- Gate integration review (2026-12-16, at `78a82243`): FAIL only on push run 3853 (`app` job, WP-177 stop test on Linux: zombie or race) → FIX-83. No product defect across packages; 21 merges match bases, tips and Owns. Notes: N2 WP-187b added serde derives to `HistoryEntry` (WP-00 `FrontMatter`), reviewed and accepted by the coordinator as additive; the empty-value rule is in the WP-192 CHANGELOG notes. N3 the phase start `8cae4333` names 4.13 in `phase.json`, so the gate uses `42f880b7` (docs-only difference) as its base. Missing gate evidence: a green six-job push run, `macos.yml` tests, Windows tests on the final code, CHECK-191, the gate ledger.
- CHECK-191 (2026-12-17): Mac screens and Windows walk fine; NFS write-back fine; SMB on macOS refuses `F_FULLFSYNC` → FIX-84. 4.9.0 drops `watch_fonts`, `font_folders` and `newer_pdf_engine` when it saves 4.11 settings (old-version limit, to Accepted with a README line in WP-192); 4.10.0 keeps everything. Appearance: no gap against 4.11.0 on the same machine; CHECK-167 figures not reproduced by either build. Drive ejection: VHDX removal checked on Windows; a real USB drive, Explorer's Eject and surprise removal stay untested (VM limit). For WP-192: the 4.13.0 what's-new text says "Finder tags" on Windows; new notes must not. Gate CI on `a59b7429`: push 3858 six jobs, Windows tests 3859, macOS tests 3860, all success.
- FIX-85 (2026-12-17, coordinator): the end-to-end test of `ENC-06.flush-weakened` through an ops result is not added, as it would need a test hook in production code; `flush_with` unit tests and FIX-84's real SMB run cover it. WP-192 CHANGELOG: `FMT-06.other-variant-key` (an empty value keeps a key another variant reads, with a warning), `ENC-06.edit-refused`, `ENC-06.flush-weakened`, the SMB fix (4.13.0 had the failure).
- CHECK-193 (2026-12-17): Word on Windows and on the Mac, signed packages and `latest.json` pass on 7e28a1ab; no product bug. Run 3888's macOS package hit the 30-minute Mac cap during the upload; run 3890 (package only) passed in 29 min 53 s. Agent slips, told to the user: the unpacked app was started once on the user's Formwork folder (`app-state.json` restored to 4.13.0), and System Events keystrokes went to another app's window; UI scripting is now banned in the Mac briefs. Open points left by CHECK-193 (step 5 installs, 4.7 settings in Word, Mac Word coverage, cross-version and step 2 CLI checks) → CHECK-195 and CHECK-196.
