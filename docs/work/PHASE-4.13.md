# Phase 4.13 schedule

Product phase leading to 4.13.0: **measured resource use**, **responsive MCP**, **file safety** and **output consistency**. Started on 2026-12-14 from `0e6fc67f`. The audit notes in [V4.13](V4.13.md) give the details. Briefs cite them as "V4.13 point n". [STATUS](STATUS.md) tracks each package. `docs/work/phase.json` lists the packages the checks accept. Only the coordinator edits it.

## User decisions

- 2026-12-13: "je veux bien que tu intègres tout ça pour la prochaine phase, qui mènera à la 4.13, avec tous les détails possibles"
- 2026-12-14: "Oui, ton découpage me paraît bon, pas d'Astra 6.3 cette fois-ci. Pour le point 3, que tu me parles, pour les étiquettes, je suis d'accord avec toi. Et pour le point 2, il me semble que c'était comme ce que tu avais interprété dans Fix74. Tu peux nous démarrer, s'il te plaît?"

The second quote approves the split below and rules out Astra 6.3. Point 3: guarded writes keep Finder tags, other extended attributes, permissions and hard links. Point 2: output consistency means the scope of FIX-74. Publishing 4.13.0 is **not** pre-approved.

## Schedule

| Package | Deliverable | Model | Wave | Requires |
|---|---|---|---|---|
| [WP-166](WP-166.md) | Checks read the active phase's packages | Sonnet | 0 | — |
| [CHECK-167](CHECK-167.md) | Baseline memory, speed and MCP measures | Sonnet | 0 | — |
| [WP-168](WP-168.md) | Profile store without needless decompression (point 3, core and ops) | Opus | 1 | CHECK-167 |
| [WP-170](WP-170.md) | Front-end memory and keystroke work (points 4a–4e, front-end part of 9) | Sonnet | 1 | CHECK-167 |
| [WP-171](WP-171.md) | MD → DOCX copies, re-parses and hot paths (points 10a–10c, 12) | Opus | 1 | CHECK-167 |
| [WP-172](WP-172.md) | DOCX → MD comrak fast path (point 11) | Opus | 1 | CHECK-167 |
| [FIX-73](FIX-73.md) | File safety: locked bump, reservations, guarded-write metadata | Sonnet | 1 | CHECK-167 |
| [WP-169](WP-169.md) | App host: blocking pool, system font names, WebView and heap trim (points 1, 2, 5) | Opus | 2 | WP-168 |
| [WP-173](WP-173.md) | Responsive and lean MCP (point 14) | Opus | 2b | WP-169 |
| [WP-175](WP-175.md) | Multi-format overlap, one PDF copy pass, `render-theme` IPC, `load_variant` in convert (points 3, 13) | Opus | 2 | WP-168, WP-171, FIX-73 |
| [FIX-74](FIX-74.md) | Output consistency: date/version `multiple`, 4.11 app saving a 4.12 profile, `join: comma` ambiguity | Sonnet | 2b | WP-170, WP-171 |
| [WP-174](WP-174.md) | Window focus storm, gallery and theme page caching (points 7, 8, host part of 9) | Sonnet | 3 | WP-169, WP-170 |
| [FIX-75](FIX-75.md) | Linux app build after WP-169 | Sonnet | 3 | WP-169, WP-174 |
| [CHECK-176](CHECK-176.md) | Gates 1 and 2: measures after waves 1–3 | Sonnet | 3 | WP-174, WP-175, WP-173, FIX-75 |
| WP-177 | Reserve: convert and preview through the CLI (point 6), carried forward: Gate 1 not met | Opus | 3b | CHECK-176 Gate 1 |
| [WP-178](WP-178.md) | Selective `block_hashes` read-back (point 10d) | Opus | 3b | CHECK-176 Gate 2 |
| [WP-180](WP-180.md) | Leftovers: `profiles_dir` cache, `UpdatedDialog` branches, MCP script header | Sonnet | 3b | CHECK-176 |
| — | Integration review at the gate | Opus | 4 | all |
| [FIX-76](FIX-76.md) | Gate FIX: pinned folder reading race | Sonnet | 4 | gate review |
| [FIX-77](FIX-77.md) | Gate cleanups: silent tile drop, test-only PDF copy helpers, variant choice, load message | Sonnet | 4 | gate review |
| [WP-179](WP-179.md) | Version 4.13.0, docs, packages (publishing needs the user's go) | Sonnet | 4 | gate |

Briefs without links are written when their wave starts, from the merged result of the previous wave. WP-177 and WP-178 run only if CHECK-176 shows their gate is met. Otherwise they are carried forward.

## Running the phase

- Run CHECK-167 on a quiet machine before any wave 1 build, so the baseline is clean. WP-166 only touches Node tooling and runs beside it.
- Wave 1 packages own disjoint paths. Start at most two cold Rust builds at once, with two or three test threads per worktree, and adjust to the measured load.
- WP-166 is verified by the manual recovery procedure in [FW.md](FW.md#manual-recovery), like WP-156. Later packages use the `fw` from the WP-166 merge commit, archived as in [Bootstrap and review](FW.md#bootstrap-and-review), with their own original base.
- Models follow the table, with a fresh Sonnet verifier on the Mac. No Astra 6.3.
- After each Rust wave dispatch `windows.yml` with `jobs=lint`. After each app merge run the two native app checks on main. After app/src-tauri changes dispatch `linux.yml`.
- A Windows lint failure after a wave blocks the next wave until fixed.
- WP-175 notes from the WP-168 review: a checksum failure inside a stored template now surfaces only on a full read, as a plain I/O error. Conversion must name the damaged template. `docs/spec/profile.md` should say that an edit keeping both size and CRC-32 reuses the cache.
- Wave 2 order (2026-12-14): WP-169 moves the memory helpers into `formwork_ops::memory`, so WP-173 follows it. FIX-74 needs app/src and the template reader, so it follows WP-170 and WP-171.
- WP-174 notes from the WP-170 review: the lazy `{#await import()}` blocks in `Editor.svelte` and `GeneralTab.svelte` have no pending or error branch; the live theme page waits 1200 ms so fonts embed once per burst; the 200% scaled preview layer stays because `zoom` broke the layout.
- CHECK-176 notes from the WP-174 review: glance at the inline spinner shown while a lazy modal dialog loads; the `UpdatedDialog` block in `routes/+page.svelte` still has no pending or error branch; the `profiles_dir` cache in `crates/core` was not done.
- CHECK-176 notes from the CHECK-167 review: make `scripts/mcp-measure.mjs` kill the server's process group so no `soffice` outlives a timeout, and record the load for every run.
- Notes from the CHECK-176 review for the gate review and WP-179: `UpdatedDialog` in `app/src/routes/+page.svelte` still has no pending or error branch; the `scripts/mcp-measure.mjs` header should say it is Unix-only; the MCP footprint after 25 s idle varies (24 to 43 MB); WebContent now idles about 10 MB higher than at CHECK-167 on both the base and the new build, so CHECK-176 is the reference for later phases.
- 2026-12-15: the user approved WP-178 (Gate 2 met on memory) and the remaining planned items, packaged as WP-180. WP-177 is carried forward.
- 2026-12-15: after two FIX rounds on WP-178 the user chose: "3e tour prudent (Recommandé) — Tout bloc qui contient un commentaire HTML est relu, sans finesse. Plus un test qui génère de nombreux documents aléatoires et compare l'ancienne et la nouvelle méthode, pour ne plus découvrir les cas un par un. Puis une revue indépendante."
- Gate review (2026-12-15, at `4491a12e`): FIX for the pinned reading race (FIX-76) and rule cleanups (FIX-77). For WP-179: `docs/GUIDE.md` 1158–1159 is stale after FIX-73 (Finder tags, hard links, leftover empty files). Carried forward: previews do not name a damaged stored template; `fw verify` and `fw gate` cannot use a phase base without `phase.json` and refuse a detached checkout.
- 2026-12-15: FIX-73 and WP-169 each passed a third independent review after two FIX rounds without the user being consulted first. The user then answered: "Oui, conserver les deux (Recommandé) — Je consigne ta validation dans le bilan de phase, comme pour WP-161 à la phase précédente."
- FIX-77 Owns widened with `crates/ops/src/convert.rs` (2026-12-15) for its item 4. For WP-179: CHANGELOG must record that FIX-77 removed `pdf_copy`, `libreoffice_copy` and `onlyoffice_copy` from `formwork-docx`.
- 2026-12-15, publishing 4.13.0: "Publier après Word et installeurs — Je lance les vérifications Word sur la VM Windows et les builds dist signés, puis je tague et publie si tout est vert (RELEASE.md)."
