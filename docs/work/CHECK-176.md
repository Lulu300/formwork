# CHECK-176 — Gates 1 and 2: measures after waves 1–3 (Sonnet)

Re-measure 4.13 on `main` at the base, after waves 1–3, and compare with the CHECK-167 baseline. Follow "Measurement protocol and measure-first gates" in [V4.13](V4.13.md) and the CHECK-176 notes in [PHASE-4.13](PHASE-4.13.md). Read SPEC §13 and §15, [CHECK-167-report](CHECK-167-report.md), `scripts/app-memory.sh` and `scripts/mcp-measure.mjs`.

## Owns and dependencies

```json
{
  "id": "CHECK-176",
  "branch": "check/176-gates",
  "dependsOn": ["WP-174", "WP-175", "WP-173", "FIX-75"],
  "spec": ["§13", "§15"],
  "pitfalls": [],
  "owns": ["scripts/mcp-measure.mjs", "docs/work/CHECK-176-report.md"]
}
```

## User decisions

- 2026-12-13: "je veux bien que tu intègres tout ça pour la prochaine phase, qui mènera à la 4.13, avec tous les détails possibles"

## Acceptance

1. Same setup as CHECK-167: release app and CLI built from the base in your worktree, a temporary `FORMWORK_HOME` with the same synthetic profiles, previews, history and pinned folders, `pdf_engine: libreoffice`. Never touch the real Formwork folder, installed apps or `samples/`. Never start Word. Record the 1-minute load before and after every run and repeat a run whose load ends above 18.
2. `scripts/mcp-measure.mjs`: start the server in its own process group and kill the whole group on exit, timeout and signals, so no `soffice` outlives a run; record the load for every run in its output and `--json`. Keep the rest of its output comparable with CHECK-167.
3. Repeat every CHECK-167 measure three times (A1 to A7, `perf --full`, MCP) and put base and new figures side by side.
4. **Gate 1 (point 6):** add three runs that render an uncached profile preview and run a conversion in the app, then idle 10 s, against a control without them. Report the App process footprint and RSS retained over the control, and attribute it when you can (`vmmap --summary`, `heap` or `footprint` on the App process; no product code change). Gate 1 is met if the App process keeps at least 10 MB footprint over the control in the median of three runs, with most of it traced to in-process `syntect`, `resvg`, `hayro`, `formwork-math` or regex statics.
5. **Gate 2 (point 10d):** measure the share of `reuse::block_hashes` in `MD -> DOCX` time and peak memory of `perf --full` with a sampling profiler (`sample` or `xctrace`), or with a timing patch kept in scratch and never committed. Gate 2 is met if it takes at least 30 % of `MD -> DOCX` time or at least 20 % of its peak memory.
6. Glance once at the inline spinner shown while a lazy modal dialog loads, with one resized picture (`sips -Z 1000`), and say whether the `UpdatedDialog` block in `app/src/routes/+page.svelte` still has no pending or error branch. Fix nothing.
7. Write `docs/work/CHECK-176-report.md`: tables with base SHA, machine, load and three runs, base beside new, then at most 15 lines of observations ending with one line per gate: met or not met, with the figure. Remove temporary homes and folders and report the retained sizes.

Out of scope — Product code changes, `app-memory.sh` and `perf.rs` changes, the `profiles_dir` cache, and running WP-177 or WP-178.
