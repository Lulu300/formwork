# GATE-4.13 — Product phase review

**GO on 2026-12-15.** All 18 listed packages passed independent Mac review, including the two gate FIX packages. Each merged as its reviewed tip with no merge change. The integrated run passed all four suites at `f8cfd5ff`, and every dispatched CI job passed at that revision. Technical verdict on recheck: **PASS**. Remaining gaps are evidence records, not defects:

- macOS CI was not dispatched.
- Eight package evidence files and all review records are missing.
- A tooling gap stops `fw verify` and `fw gate` at the phase base.

See the [schedule and decisions](PHASE-4.13.md), the [audit notes](V4.13.md) and [status](STATUS.md).

## User decisions

- 2026-12-13: "je veux bien que tu intègres tout ça pour la prochaine phase, qui mènera à la 4.13, avec tous les détails possibles"
- 2026-12-14: "Oui, ton découpage me paraît bon, pas d'Astra 6.3 cette fois-ci. Pour le point 3, que tu me parles, pour les étiquettes, je suis d'accord avec toi. Et pour le point 2, il me semble que c'était comme ce que tu avais interprété dans Fix74. Tu peux nous démarrer, s'il te plaît?"
- 2026-12-15: "oui je suis d'accord avec toi, il faut reprendre et intégrer le reste des tickets qui étaient prévus" — WP-178 approved (Gate 2 met on memory); the remaining planned items became WP-180; WP-177 carried forward.
- 2026-12-15: after two FIX rounds on WP-178: "3e tour prudent (Recommandé) — Tout bloc qui contient un commentaire HTML est relu, sans finesse. Plus un test qui génère de nombreux documents aléatoires et compare l'ancienne et la nouvelle méthode, pour ne plus découvrir les cas un par un. Puis une revue indépendante."
- 2026-12-15: on FIX-73 and WP-169, which each passed a third review after two FIX rounds without prior consultation: "Oui, conserver les deux (Recommandé) — Je consigne ta validation dans le bilan de phase, comme pour WP-161 à la phase précédente."

- 2026-12-15: "GO, macOS dans WP-179 (Recommandé) — Je consigne le GO. WP-179 démarre ; je lance la CI macOS (runner Mac démarré puis arrêté) sur le commit de version. Les rapports de revue tiennent lieu d'enregistrements, et le manque de l'outil `fw` est reporté à la phase suivante."

Publishing 4.13.0 is not pre-approved. WP-179 (version, docs, packages) follows this gate.

## Integrated revision

The review covers `f8cfd5ff9ef11029c6227baa017ac3da085d8da4` from `0e6fc67fb74a91c4a4efffa7e6183a13d0437777`. The integrated tree is `60b139dd5f7a3fa797fd8f797f87ae5cc31f3b68`. Outside `docs/work`, the phase changed 153 files (+9,017, −2,394): `crates`, `app/src`, `app/src-tauri`, the `fw` tooling, `scripts/mcp-measure.mjs`, and user, spec and pitfall documents. The version stays 4.12.0 and CHANGELOG is untouched; both belong to WP-179. The first integration review at `4491a12e` gave FIX. FIX-76 and FIX-77 answered it.

| Package | Approved base | Independent Mac PASS | Merge | FIX rounds |
|---|---|---|---|---|
| WP-166 | `ee5a4a7f` | `45038996` | `b1254202` | 0 |
| CHECK-167 | `ee5a4a7f` | `793f0927` | `914b129d` | 0 |
| FIX-73 | `89fc7b8e` | `6fb57a05` | `176324a1` | 2 (kept by the user) |
| WP-172 | `89fc7b8e` | `65b603aa` | `e3526bce` | 0 |
| WP-168 | `89fc7b8e` | `846f3c7f` | `1aad61b2` | 0 |
| WP-171 | `89fc7b8e` | `6784e6e3` | `5a098150` | 0 |
| WP-175 | `d8357802` | `d2fcb76c` | `94989a7b` | 0 |
| WP-170 | `89fc7b8e` | `c27c3433` | `f1ac4015` | 0 |
| FIX-74 | `4020ae1a` | `4be34446` | `aef1c098` | 0 |
| WP-169 | `15763502` | `b68ad6ff` | `3c0adc7f` | 2 (kept by the user) |
| WP-174 | `17e04a05` | `15033936` | `575488a7` | 1 |
| FIX-75 | `0f94e11a` | `d54cb8af` | `d66c4ac2` | 0 |
| WP-173 | `88633be0` | `08e8d170` | `3cbbe0d7` | 1 |
| CHECK-176 | `6ef4495f` | `4c3e1572` | `6104b1d9` | 0 |
| WP-180 | `a7a056bb` | `78a04804` | `9d6d24a1` | 0 |
| WP-178 | `a7a056bb` | `92dc4ea5` | `9045216c` | 2 (user consulted) |
| FIX-76 (gate FIX) | `19ab29e3` | `5d9bfeca` | `a0791a18` | 0 |
| FIX-77 (gate cleanups) | `538b6d43` | `d9a25428` | `51242b30` | 0 |

WP-177 was carried forward because Gate 1 was not met: +3.4 MB host footprint, nothing attributable to the in-process engines. The integration review ran on Opus as scheduled.

### Matching

Checks on all 18 packages:

- **Tips and bases.** Each merge's second parent is the tip named in the final review. `git merge-base <tip> <merge>^1` is the approved base in that review.
- **No merge change.** Each merge was recomputed with `git merge-tree --write-tree <merge>^1 <merge>^2`. Every result was clean and identical to the recorded tree.
- **Direct commits.** The 32 direct first-parent commits change only `docs/work`.
- **Owns widenings.** WP-175 (`d8357802`), FIX-74 (`4020ae1a`) and FIX-77 (`538b6d43`) were widened before their assignments. Each widening commit is that package's approved base.

An independent scope check read each brief's Owns from Git at its approved base. It compared every path changed in `base..tip` (first parent, both rename sides) with those patterns, and all 18 packages stayed inside Owns. FIX-76 changed 1 path and FIX-77 changed 10. A negative control (WP-180's Owns against WP-178's range) flagged all five foreign paths.

The dated decisions were respected:

- No Astra 6.3 model was used.
- Guarded writes keep permissions, extended attributes including Finder tags, and hard links (ENC-06).
- Output consistency stayed within the FIX-74 scope.
- WP-177 was not started.
- WP-178's third round reads back every block that holds an HTML comment and adds the seeded generator (450 documents).

No package exceeded two FIX rounds. The unconsulted third rounds of FIX-73 and WP-169 are now covered by the user's answer of 2026-12-15, recorded in PHASE-4.13.md.

### Integrated run

`./fw verify 4.13 --base 0e6fc67f…` fails closed before running any code: the phase base predates `docs/work/phase.json`, which `plan(base)` reads from Git objects. In a detached worktree, the tool also refuses with "Verify the integrated revision on main". As at the first review, the run used a disposable clone on branch `main` at the exact head. It shared the gate worktree's `target/` through `CARGO_TARGET_DIR`. The base was `19ab29e3b41320615ba3dabcd9dd450f4ef9c931`, the last change to `phase.json`, identical at the head. The integrated plan is always the four suites, so the base only changes the recorded field. No evidence was relabelled.

At `f8cfd5ff`, `PHASE-4.13` completed in 205 s. Load was 3.3 at start and 6.7 at the end, on 18 cores, with CARGO_BUILD_JOBS=8 and a warm cache.

- **Passed:** formatting, strict Clippy for the default members and the app, the standalone CLI build, `npm ci`, Svelte check and the production build.
- **Counts:** 1,906 Rust, 51 Node, 495 Vitest and 134 native app cases. Zero failed or ignored, with the CLI present before and after.
- **Unavailable (11 cases):** schemas (1), Typst render inputs (1), interactive Word (2), ONLYOFFICE (4) and tests that need Word absent (3).
- **Ran:** headless LibreOffice, ENC-06, TPL-41, MTH-01, and the WP-178 equality and generator tests.
- **Still visible:** the Mac linker `__eh_frame` warning (reported once each for two link targets) and the three existing npm advisories.
- **pinned tests:** looped 50 times with four test threads, with no failure. The FIX-76 reviewer ran 220 loops and a revert test.

Word was never started. The first run at `4491a12e` (284 s, 1,904/51/495/132) is kept under `round1/`.

### Gate command

`gate.json` uses ledger base `19ab29e3` for the same reason. It lists all 18 assignments with full SHAs and the 13 CI entries below. CI/linux is split into its Rust, LibreOffice, schema and PDF steps, as at the WORKFLOW gate. `./fw gate 4.13` accepted:

- the integrated record;
- the eight package records that still existed at the exact reviewed tips: WP-168, WP-170, WP-171, WP-172, FIX-73, WP-175, CHECK-176 and WP-178;
- 11 CI entries.

It reported no failed and no stale entry. Pending:

- Package checks for WP-166, CHECK-167, WP-169, WP-173, FIX-74, WP-174, FIX-75, WP-180, FIX-76 and FIX-77. Their JSON files were not retained. WP-166 was verified by manual recovery by design.
- Independent report records for all 18 packages. Author and verifier session IDs are not available to this reviewer, so no `<id>.review.json` was written.
- `CI/linux rust`: it passed, but records the 9 optional local engines as unavailable, which the gate counts as incomplete.
- macOS tests, not dispatched.

### Cross-package review

The first review read the integrated code for interactions the package reviews could not see, with two read-only helpers on narrow questions.

**Defect fixed by FIX-76.** It was blocking at `4491a12e`. `pinned.rs` published a folder reading before removing it from `RUNNING`. Since WP-174, the modified count comes from the reading's stored file state, so a stale reading gave a wrong home-page count. It also made `a_listed_file_carries_its_last_conversion_and_status` fail on CI (runs 1212 and 1219). FIX-76 now removes the probe under the `RUNNING` lock before publishing the reading and notifying. Callers that already hold the probe still receive the reading; later callers start a fresh one. No lock nests. A reading that started before an edit can still be joined while it runs; that reading is as recent as the request that started it. FIX-76 also makes the newest conversion name a shared output's source (`entry().or_insert` over the newest-first list). Its two new tests failed with the old behavior in the reviewer's revert test.

**FIX-77**, read in the integrated context:

- A gallery tile that fails to render or write now logs `SMP-21` with theme, language and cause. `docs/pitfalls/SMP.md:27` defines it.
- `LoadFailed` shows a generic `ui.loadFailed` message in English and French.
- `pdf_copy`, `libreoffice_copy` and `onlyoffice_copy` left the public API of `formwork-docx`; nothing outside `docx` tests used them. WP-179's CHANGELOG must record this.
- `choose_variant` is now the single variant rule for `load_chosen` and `chosen_variant`. It clears warnings only for a single-variant family without an explicit language. There, `resolve` and `load_variant` only emit the PRF-03 fallback, so no other warning is lost.

No new defect was found in either diff.

**No defect found at the first review in:**
- WP-171's writer against WP-178's block ranges;
- FIX-73's guarded writes and reservations against every WP-175 output;
- WP-169's app pool against WP-173's MCP pool and the shared `formwork_ops::memory` helpers;
- FIX-74 against the WP-170 and WP-174 caches.

**Policy:**
- No runtime network access added.
- No real organization or private sample content.
- New temporary files and folders use `formwork-`.
- The only new dependency is `xattr` 1.7 (Unix), accepted by CI/dependencies.

**Carried forward (advisory, recorded in PHASE-4.13.md):**
- Theme and Word previews of a profile with a damaged stored template fail with a bare checksum error. Only conversion names the template.
- `document.rs` and `starter.rs` still load whole packages.
- The app loads the chosen variant twice per conversion (`output_paths`, then `convert`).
- The app profile list cache is keyed by name, modification time and size.
- `write_tile` reimplements `write_atomic`.
- The lazy-import pattern is repeated about 34 times.
- SMP-21 goes to the app's standard error, which a GUI user does not see.

### Advisory quality check

Reproduce with `node scripts/fw/quality.mjs 0e6fc67fb74a91c4a4efffa7e6183a13d0437777 f8cfd5ff9ef11029c6227baa017ac3da085d8da4`. The counts are unchanged from `4491a12e`.

| Signal | Base | Integrated | Added | Worsened | Improved or resolved |
|---|---:|---:|---:|---:|---:|
| Duplicate groups | 22 | 24 | 2 | 0 | 0 |
| Functions at or above 10 branch tokens | 231 | 242 | 15 | 4 | 4 |
| Possible unused exports | 62 | 65 | 3 | 0 | 0 |
| Rust dead-code suppressions | 33 | 32 | 0 | 0 | 1 |

**New duplicates.** One is the state-cloning preamble shared by `convert` and `export_theme_pdf` (`app/src-tauri/src/commands.rs:699–711`, `735–747`). The other is the lazy-dialog block shared by `FieldsTab.svelte:419–435` and `TypographyTab.svelte:404–420`.

**Possible unused exports.** All three are false positives or module-local: `FontList`, `push_esc` (`pub(crate)`) and `loadPhase`.

**Complexity flags.** Twelve of the 15 new ones are in the new DOCX read-back and writer paths. The four worsened ones are `render_preview`, the `render-theme` `receive`, and `verify` and `gate` in the tooling.

**Dead-code suppressions.** The resolved suppression is `has_active_jobs`.

These counts are advisory. No automatic deletions or new blockers.

### Forgejo checks

Required jobs for the integrated head were enumerated from the CI routing table before reading results:

- the six push jobs;
- Windows full checks (a Rust wave and the product gate; `jobs=tests` includes lint);
- Linux/app and Linux/package (`app/src-tauri` changed);
- macOS tests (a platform obligation of a product gate).

No workflow changed, so no PR parity run is required. All results were read through the API and the raw logs, and each job's checkout fetched `f8cfd5ff`.

| Job | Result at `f8cfd5ff` |
|---|---|
| CI/tooling (push) | Run 1227 task 6456 passed: 51 Node tests, scripts suite with ShellCheck 0.12.0 and actionlint 1.7.12. |
| CI/cli (push) | Task 6457 passed. |
| CI/linux (push) | Task 6458 passed. 1,900 Rust passes, 9 unavailable (optional engines). LibreOffice opened 292/292 documents, 0 of 1,368 parts failed the schema check, the math corpus matched and 6/6 PDFs passed. Perf MD → DOCX 0.135 s, DOCX → MD 0.131 s, peak 97.0 MiB. |
| CI/app (push) | Task 6459 passed: 495 Vitest and 136 native cases with the CLI present, zero unavailable. |
| CI/dependencies (push) | Task 6461 passed: advisories and licenses ok. |
| CI/msrv (push) | Task 6462 passed. |
| Windows/windows, jobs=tests | Run 1228 task 6460 passed in 24 min: lint, 2,011 Rust passes, 495 Vitest, svelte-check 0/0 and 6/6 PDFs. One test was ignored: the Word export test, ignored by design on Windows since before the phase. All pinned tests passed, including FIX-76's. |
| Linux/app (linux.yml) | Run 1229 task 6463 passed: 495 Vitest and 136 native cases with the CLI present. |
| Linux/package (linux.yml) | Task 6464 passed: `.deb` (60 MB) and AppImage (131 MB) built and signed at version 4.12.0. These are package checks, not tests. |
| macOS/macos tests | Not dispatched. Pending. |

Also at `4491a12e`: Windows lint (run 1220 task 6429), Windows tests (run 1222 task 6436) and linux.yml (run 1223, tasks 6443 and 6444) passed. The push runs on the intermediate docs and merge commits `538b6d43` and `8419a1fa` were cancelled or superseded by the push on `f8cfd5ff`. Since FIX-76, no CI/app run has failed: runs 1224 and 1225 and push 1227 passed, plus linux.yml app 1229.

### Docs

STATUS lists all 18 packages with their reviewed tips, WP-177 carried forward and WP-179 todo. The waves and FIX-round counts were corrected after the first review. PHASE-4.13.md records the schedule, every dated user quote above, FIX-76 and FIX-77, and the WP-179 notes. The spec and pitfall changes this phase match the merged behavior where checked. These cover ENC-06 guarded writes and stale reservations, TPL-41 `join: comma`, PRF-06, the profile store reading less, the MCP pool and cancel, the PDF copy pass, the gallery cache and SMP-21.

For WP-179:
- Update `docs/GUIDE.md:1158–1159`, which is still stale after FIX-73 (Finder tags, hard links, leftover empty files).
- Record the removal of the three PDF copy helpers in CHANGELOG.
- Bump the version.

## Handoff

Before the decision, or with WP-179 as the user prefers:

- dispatch macOS tests at the final revision;
- rerun the ten missing package verifications, or accept their review reports as the record;
- have the coordinator write the 18 review records with author and verifier session IDs, then rerun `./fw gate 4.13`;
- decide how later phases supply a base with a phase file. The options are to make the phase file the phase's first commit and use it as the base, or to let `verify`/`gate` read it from the tip for the integrated run.

The advisory items above stay carried forward. WP-177 stays reserved.

Retained:
- the gate evidence in a private session scratch folder (`formwork-gate413-*`, 884 KiB). It holds `PHASE-4.13.json/.log/.txt`, `gate.json`, `gate-output.txt`, the eight package records, `quality.txt`, the load samples, the independent scope script and the first round under `round1/`;
- the gate worktree, detached at `f8cfd5ff`, with its `target/` (12 GiB) for the coordinator to remove at phase close;
- the Linux/package run 1229 artifacts, also to delete at phase close.

Both recovery clones and the temporary home were removed. This review dispatched no CI and made no release, installer or tag.

## Decision

GO on 2026-12-15: "GO, macOS dans WP-179 (Recommandé) — Je consigne le GO. WP-179 démarre ; je lance la CI macOS (runner Mac démarré puis arrêté) sur le commit de version. Les rapports de revue tiennent lieu d'enregistrements, et le manque de l'outil `fw` est reporté à la phase suivante." macOS CI runs on the version commit in WP-179. The review reports stand as the review records. The `fw` phase-base gap is carried to the next phase.

After the GO: WP-179 merged as `84a26bef` (Mac PASS). On `c5cfa2c7`, macOS tests (task 6485) and all six `ci.yml` jobs passed. The Mac runner was stopped after the run.
