# Development plan

Scope: V1 (phases 0–5, released as 1.0.0), V2 (phases 6–10, released as 2.0.0) and V3 (phases 11–14, see `docs/work/archive/V3.md`), as in SPEC §4. One agent builds each work package (WP) in its own worktree. Then a fresh verifier checks it.

## Roles

| Role | Who | Does |
|---|---|---|
| [Coordinator](roles/coordinator.md) | A new session for each phase | Writes briefs, dispatches WPs, runs verifiers, merges, updates `STATUS.md` |
| [Implementer](roles/implementer.md) | One agent per WP following [Models](#models) | Builds its brief. May delegate searches or work on separate files when authorized |
| [Verifier](roles/verifier.md) | Fresh Mac agent per WP without the implementer's conversation | Runs [verification](FW.md#done-means), reads the diff and checks the acceptance criteria |
| User | — | Approves each phase gate |

## Phases

| Phase | WP | Content | Needs | Model |
|---|---|---|---|---|
| 0 | WP-00 | Contracts, module layout, test harness, CI | — | Opus |
| 1 | WP-01 | Front matter: YAML 1.2, value resolution, date and version formats, `version bump` | 00 | Sonnet |
| 1 | WP-02 | Profile model, `.formwork-profile` import and export | 00 | Sonnet |
| 1 | WP-03 | Markdown → document model (comrak) | 00 | Sonnet |
| 1 | WP-04 | Document model → canonical Markdown (escaping, re-parse check) | 00 | Opus |
| 1 | WP-05 | DOCX package layer: zip parts, relationships, embedded metadata part, styles by built-in name, numbering | 00 | Sonnet |
| 1 | WP-06 | Fixture corpus: one fixture per feature and per pitfall ID | 00 | Sonnet |
| 2 | WP-07 | Document model → DOCX body | 03, 05 | Opus |
| 2 | WP-08 | Template inspection and filling: placeholders, choices, version table, TOC, properties | 01, 02, 05 | Opus |
| 2 | WP-09 | DOCX → document model: styles, runs, tracked changes, images | 05 | Sonnet |
| 3 | WP-10 | File operations (`formwork-ops`) and CLI | 07, 08, 09 | Opus |
| 3 | WP-11 | MCP server and `formwork://guide` | 10 | Sonnet |
| 3 | WP-12 | Minimal app: Convert screen | 10 | Opus |
| 3 | WP-13 | Generated default template and profile | 08 | Sonnet |
| 4 | WP-14 | V1 validation: LibreOffice, performance, real files, full CI (app, MSRV) | all | Opus |
| 4 | WP-15 | Internal API cleanup from the phase 3 gate review | all | Sonnet |
| 5 | WP-16 | User documentation: README, guide, changelog | 14, 15 | Sonnet |
| 5 | WP-17 | Version 1.0.0, icon, universal macOS `.pkg` (app + CLI), package CI job, release checklist | 14, 15 | Opus |
| 6 | WP-18 | Windows CI job and cross-platform fixes | V1 | Opus |
| 6 | WP-19 | Message catalog: warnings and errors by key, English and French | V1 | Opus |
| 6 | WP-20 | Template and profile items: first-heading body start, bound content controls, heading chain through mappings, templates without styles, `profile remove`, `default` name | 19 | Sonnet |
| 6 | WP-21 | Merged table cells both ways, OOXML schema check in CI | 18, 19 | Opus |
| 7 | WP-22 | Source reuse: unchanged blocks come back as their original Markdown | 6 | Opus |
| 7 | WP-23 | Field values edited in Word read back into the front matter | 6 | Opus |
| 7 | WP-24 | Review file: comments and tracked changes, through CLI, MCP and app | 6 | Sonnet |
| 8 | WP-25 | PDF engines: Word (macOS JXA, Windows COM) and LibreOffice, timeout and locks, PDF check in CI | 6 | Opus |
| 8 | WP-26 | PDF through ops, the CLI (`--to …,pdf`, `--pdf-engine`) and MCP (`formats`, `pdf_engine`) | 25 | Sonnet |
| 9 | WP-27 | App shell (Convert, Profiles, Settings tabs), Settings screen, Convert outputs (PDF included) | 7, 8 | Opus |
| 9 | WP-28 | Profiles screen and mapping screen: new (blank, company template), edit, open in Word, export, import, remove | 27 | Sonnet |
| 10 | WP-29 | Windows installer: per-user setup with the CLI on `PATH`, `package` job with install check | 9 | Opus |
| 10 | WP-30 | Linux `.deb` and CLI `.tar.gz`, app checks on Linux, `linux.yml` with `package` job | 9 | Sonnet |
| 10 | WP-31 | V2 validation on three OSes, README, GUIDE, RELEASE.md, CHANGELOG, version 2.0.0 | 29, 30 | Sonnet |
| 11 | WP-32 | Profile format 2: families and language variants, organization, kind, field labels, format 1 loader, configurable profile folder | V2 | Opus |
| 11 | WP-33 | App foundation: themes, fonts, components, navigation, window, interface size, responsive layer | V2 | Opus |
| 12 | WP-34 | Profile operations: variants, template places, suggested fields, template replace report, bundles, CLI `profile save` | 32 | Opus |
| 12 | WP-35 | Field values and formats, file name cleaning, existing-file policy, partial results, ops helpers for the app | 32 | Sonnet |
| 12 | WP-36 | Profile previews: PDF → PNG spike, render, store, retry | 32 | Opus |
| 12 | WP-37 | Typography rules and their return path | 32 | Opus |
| 13 | WP-38 | Home: history, pinned folders, tree, file status, file detail | 33, 35 | Sonnet |
| 13 | WP-39 | Profile picker, work screen, organization filter, results and messages | 33, 34, 35 | Opus |
| 13 | WP-40 | Profiles list, preview window, profile editor, languages, import and delete dialogs | 33–37 | Opus |
| 13 | WP-41 | Settings: Appearance, Home, Conversion, Advanced | 33, 34, 35 | Sonnet |
| 14 | WP-42 | V3 validation on three OSes, docs, version 3.0.0, packages | all | Sonnet |

Phase 4 runs WP-14 and WP-15 in parallel: WP-14 owns CI, scripts and examples, WP-15 owns the crate sources.

Phase 5 runs WP-16 and WP-17 in parallel: WP-16 owns the user docs, WP-17 the version, icon, packaging and CI. The phase gate is the user installing the package on their Mac. Then the coordinator tags `v1.0.0` and publishes the Forgejo release, after the user confirms.


Phase 6 runs in two waves: WP-18 and WP-19 in parallel, then WP-20 and WP-21 in parallel. WP-19 changes how every warning is built, so WP-20 and WP-21 add their warnings through the catalog. Briefs for phases 7–10 are written at the end of the previous phase.

Phase 7 runs WP-22, WP-23 and WP-24 in parallel. All three change `docx_to_markdown`, and WP-22 and WP-23 both change `EmbeddedMetadata`: the coordinator resolves these conflicts at merge. The phase gate is the user editing a converted document in Word on their Mac (a paragraph, a field value, a comment and a tracked change) and converting it back.

Phase 8 runs WP-25 and then WP-26, which builds on the `formwork-pdf` API. Word integration tests are opt-in (`FORMWORK_TEST_WORD=1`), so that CI never drives Word on the user's Mac. The phase gate is the user exporting a document to PDF with Word and with LibreOffice on their Mac.

Phase 9 runs WP-27 and then WP-28, which builds on the shell and the shared profile list of WP-27. The French engine messages were done in phase 6 (WP-19). The final logo and app icon were added by the coordinator before WP-27. The phase gate is the user installing the app from the `package` job on their Mac: a profile made from a company template, the Settings, and a Markdown file converted to DOCX and PDF from the app (Word and LibreOffice).

Phase 10 runs WP-29 and WP-30 in parallel, then WP-31. WP-29 owns `bundle.windows` and `windows.yml`, WP-30 owns `bundle.linux` and a new `linux.yml`; both add their OS to README, RELEASE.md and CHANGELOG, and the coordinator resolves those conflicts at merge. The user approved that the Windows `package` job installs Formwork in the runner account and uninstalls it on each run. The PDF through Word on Windows stays untested in 2.0.0 (user decision). The phase gate is the user installing the 2.0.0 packages: the `.pkg` on their Mac, the setup file on the Windows VM and the `.deb` on a Linux VM, both through remote desktop. Then the coordinator tags `v2.0.0` and publishes the release, after the user confirms.

Phases 11–14 (V3) and their gates are described in `docs/work/archive/V3.md`, with the decisions every brief follows.

Phase 3 runs in two waves: WP-10 and WP-13 in parallel, then WP-11 and WP-12 in parallel on the merged `formwork-ops` API. When two WPs of a wave both change `Cargo.lock`, the coordinator resolves the conflict by running `cargo` after the merge.

WP-03 and WP-04 are tested together, without any DOCX (Markdown → model → Markdown). That settles the inline formatting pitfalls in phase 1.

**Phase gate:** at the end of each phase, Opus reviews the integration and the contracts, then the user approves. The next phase starts only after that approval.

## Engineering phase between 4.12 and 4.13

The user approved [GATE-WORKFLOW](GATE-WORKFLOW.md) on 2026-12-13. [WORKFLOW](WORKFLOW.md) covered WP-156 through WP-162, advisory WP-159b and the separate PDF-16 test correction WP-162a. WP-163a/b, WP-164a/b and WP-165 remain reserved. Phase 4.13 started on 2026-12-14: see the [schedule](PHASE-4.13.md) and [STATUS](STATUS.md). From 4.13 on, `docs/work/phase.json` lists the packages the checks accept. Phase 4.13 closed with the 4.13.0 release on 2026-12-15; the next phase is not chosen yet (see [STATUS](STATUS.md)).

## Module owners

WP-00 owns the contracts: public types and signatures. Later WPs implement the bodies and may add private items, but change a contract only with the coordinator's approval.

| Module | Content | WP |
|---|---|---|
| `core::warning`, `core::error` | `Warning`, `Location`, `Output`, `Error` | WP-00 |
| `core::front_matter` | `FrontMatter`, `parse`, `render`, `resolve_fields` | WP-01 |
| `core::version` | `bump` | WP-01 |
| `core::profile` | `Profile`, `Target` syntax, `ProfilePackage`, `ProfileStore` | WP-02 |
| `core::metadata` | `EmbeddedMetadata` types | WP-00 (XML form: WP-05) |
| `docx::model` | Document model | WP-00 |
| `docx::markdown`, `docx::parse_markdown`, `docx::check` | Markdown → model, lint | WP-03 |
| `docx::emit`, `docx::emit_markdown` | Model → canonical Markdown | WP-04 |
| `docx::package`, `docx::read_metadata` | Zip parts, relationships, metadata part, styles, numbering | WP-05 |
| `docx::write` (`write_body`, `toc_entries_xml`) | Model → DOCX body, TOC entries | WP-07 |
| `docx::template` (`body_range`, `BODY_BOOKMARK`), `docx::inspect`, `docx::markdown_to_docx` | Template inspection and filling, body location, MD → DOCX pipeline | WP-08 |
| `docx::read`, `docx::docx_to_markdown` | DOCX → model, DOCX → MD pipeline | WP-09 |
| `crates/docx/tests/all/common` | Fixture harness | WP-00 |
| `tests/fixtures/` | Fixture corpus | WP-06 |
| `crates/ops` | File operations shared by CLI, MCP and app: profile store, convert, form, check, inspect, version bump, profile import/export | WP-10 |
| `crates/cli` (commands) | CLI | WP-10 |
| `crates/cli` (`mcp` subcommand) | MCP server | WP-11 |
| `app/` | Desktop app | WP-12 |
| `profiles/default/` | Default template and profile | WP-13 |

## Flow for one WP

1. The coordinator writes `docs/work/WP-xx.md` using [the current format](WORKFLOW-CHECKS.md#brief-format) for WP-156 through WP-165. The template below describes older briefs. Briefs for phase 1 and later depend on WP-00 contracts.
2. The implementer works on branch `wp/xx-<slug>` in its own worktree.
3. The implementer runs [the checks](FW.md#done-means) and writes a report to the named file. Each report is at most 15 lines. Keep detailed logs separately.
4. The fresh verifier receives the approved base, brief, exact tip and test output. It reviews `git diff "$base" "$tip"`, repeats verification and writes PASS or FIX to the named file.
5. FIX: the implementer fixes, then back to step 4. After two FIX rounds, the coordinator asks the user.
6. PASS: the coordinator merges into `main` and updates `STATUS.md`.

## Running a phase

The coordinator runs one phase per session with `/goal`. The goal evaluator cannot read files, so after each turn the coordinator prints the `STATUS.md` table and the latest `cargo test` summary. Example:

```
/goal Every phase 1 WP is `done` in docs/work/STATUS.md with a verifier PASS,
and `cargo test` passes on main. Print the STATUS table and the test summary
at the end of each turn. Do not start phase 2. Stop after 60 turns.
```

## Brief template

```markdown
# WP-xx — <title>

Goal: <one sentence>
Read: SPEC §… · PITFALLS <IDs> · contracts in <paths>
Owns: <paths this WP may change; owning a Cargo.toml includes Cargo.lock>

User decisions (when the work builds on one):
- <date>: "<the user's decision, word for word>"

Deliver:
- …

Acceptance:
- …

Out of scope:
- …
```

## Verifier checklist

1. Each acceptance criterion is met, with evidence: a test name or command output.
2. Behavior matches the SPEC sections and pitfall rules listed in the brief, and the user decisions it quotes.
3. Tests assert real behavior. None are ignored, and none test trivial code.
4. Only owned paths changed. Contracts are unchanged, unless a change was approved.
5. AGENTS.md principles hold: no dead code, no duplicated logic, comments match the code.

Report `PASS`, or `FIX` with numbered items (`file:line` and the problem). At most 15 lines.

## Models

| Model | Used for |
|---|---|
| Opus | Implementers marked Opus by the phase table and integration and contract reviews at phase gates |
| Sonnet | All other implementers and all fresh independent Mac WP verifiers by default |
| Astra 6.3 | [User-authorized engineering phase exception](WORKFLOW.md#user-decisions) when needed, including fresh independent Mac reviews. Assigned to WP-159b |

Pass the model explicitly on every spawn. Record the choice. Exceptions do not waive independence or Mac placement.

## CI

Forgejo Actions uses Rust 1.100.1 from `rust-toolchain.toml`. Linux images pin Node 24.22.3. See [CI routing](FW.md#ci-routing) for job selection and required evidence.

| Job | Runner | Runs |
|---|---|---|
| CI | Linux `ubuntu-latest`, Ubuntu 24.04 images except 22.04 for app | tooling, cli, linux, app, dependencies, msrv (`cargo +1.95 check`) |
| Linux | Ubuntu 22.04 | app and packaging |
| macOS | User's Mac on demand (`macos-arm64`) | engine and app checks, optional installer |
| Windows | Home server VM (`windows`) | probe, lint, tests or package by event and selection |

The Linux and Windows runners are global Forgejo runners; the Mac runner is the user's laptop, started on demand.
