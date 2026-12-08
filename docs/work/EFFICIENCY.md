# Efficiency, nesting and memory plan (WP-91 to WP-98)

Scope: eliminate duplicated conversion work, fix nested Markdown edge cases, speed up profiles and previews, and bring desktop app idle memory back under the 100 MB physical footprint target (SPEC §15).

All briefs follow `AGENTS.md` and the workflow in `docs/work/PLAN.md`:
- one branch `wp/<id>-<slug>` per work package, in its own git worktree `../md2docx-wp<id>`;
- implementer runs "Done means", then a fresh Sonnet verifier reviews the diff and acceptance criteria;
- no WP-00 public contract changes without explicit approval (only additive internal/crate helpers unless noted).

## Waves

`Needs` is the real constraint: a WP starts as soon as what it needs is merged. Waves only suggest an order, with at most four implementers at a time.

| Wave | WP | Content | Needs | Model |
|---|---|---|---|---|
| 1 | [WP-91](WP-91.md) | Profile store: fast listing, single-pass YAML, `Stored` ZIP entries, one `config.json` read per operation | — | Sonnet |
| 1 | [WP-92a](WP-92a.md) | Mermaid per-face metrics and batch reuse, Typst `.ttc` cache and single coverage scan | — | Opus |
| 1 | [WP-93a](WP-93a.md) | Nested Markdown safety: depth and footnote caps, self-closing HTML, kept formula text, no `keep_code_tags` panic, emitter and reader nesting | — | Opus |
| 1 | [WP-94a](WP-94a.md) | Theme SVG waste (no discarded 2x PNG), one shared `syntect` set, HTML SVG IDs and image cache | — | Sonnet |
| 2 | [WP-92b](WP-92b.md) | HTML font metadata cache, LibreOffice profile skeleton (PDF-04 update), cached engine detection, owned PDF bytes | — | Opus |
| 2 | [WP-93b](WP-93b.md) | Linear-time dollar math, entities, typography (in place) and emission | 93a, 94a | Opus |
| 2 | [WP-97a](WP-97a.md) | App front end: less DOM, lazy images, debounce, stale guards, theme preview reactivity | — | Sonnet |
| 3 | [WP-94b](WP-94b.md) | Nested Markdown correctness in the DOCX, HTML and Typst writers | 93b, 94a | Opus |
| 3 | [WP-95](WP-95.md) | DOCX `Package` O(N^2) fixes, streaming `read_metadata`, batched `fill::fill`, single-pass `reuse`, prepared-document API | 93b | Opus |
| 3 | [WP-96b](WP-96b.md) | Cache-first previews, cached web-page preview, no repeated profile loads in ops, CLI and MCP | 91, 92b | Opus |
| 4 | [WP-96a](WP-96a.md) | Parse once for multi-format output, slim `render-page` IPC, fewer copies and kills | 95 | Opus |
| 4 | [WP-97b](WP-97b.md) | App back end: preview cancellation, 1-page gallery, focus snapshot | 91, 96b, 97a | Sonnet |
| 5 | [WP-98](WP-98.md) | Expanded `perf.rs`, `app-memory.sh` measurement, full regression gate | all | Sonnet |

## Rules

- WPs with the same `Needs` have disjoint `Owns:` sets and may run in parallel.
- Parallelism (`std::thread::scope`) is kept only where a timing in the report shows a clear gain and peak memory does not grow noticeably. The goal includes memory: a faster but heavier result is not a win.
- No public WP-00 contract changes without the user's approval; only additive helpers unless a brief says otherwise.

## Baseline (main at `f84b7fc`, Apple M5 Pro, 2026-12-06)

`cargo run --release -p formwork-ops --example perf`, three runs:

| Measure | Runs | Target |
|---|---|---|
| MD → DOCX, 100 pages | 0.256–0.264 s | < 2 s |
| DOCX → MD, 100 pages | 0.141–0.154 s | < 2 s |
| Peak memory | 117.6–117.8 MiB | — |

The 100-page path is already far under target: the gains expected here are in multi-format output, previews, profile listing, nesting safety and app memory. App idle footprint: 113.5 MB (4.2, STATUS), target 100 MB.

## Targets

- `crates/ops/examples/perf.rs`: 100-page MD ⇄ DOCX well under 2 s each way, plus multi-format (DOCX + Theme PDF + HTML with SVGs, Mermaid, code, math) and 20-profile listing timings recorded.
- `scripts/app-memory.sh`: desktop app physical footprint under 100 MB idle (SPEC §15), with post-browse (`--browse`) retention noticeably reduced from the 4.2 baseline (~113.5 MB idle).
- Zero silent content loss (rule 8): every newly guarded nesting case emits a clear warning or error rather than panicking, stack-overflowing, or dropping text.
- No new heavy workspace dependencies (`std::thread::scope` over adding `rayon` unless a brief justifies otherwise).
