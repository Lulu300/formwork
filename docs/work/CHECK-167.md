# CHECK-167 — Baseline memory, speed and MCP measures (Sonnet)

Record the 4.13 baseline on `main` at the base before any wave 1 change lands. Follow "Measurement protocol" step 1 in [V4.13](V4.13.md). Read SPEC §15 (memory target and past figures), §13 and `scripts/app-memory.sh`.

## Owns and dependencies

```json
{
  "id": "CHECK-167",
  "branch": "check/167-baseline",
  "dependsOn": [],
  "spec": ["§13", "§15"],
  "pitfalls": [],
  "owns": ["scripts/mcp-measure.mjs", "docs/work/CHECK-167-report.md"]
}
```

## User decisions

- 2026-12-13: "je veux bien que tu intègres tout ça pour la prochaine phase, qui mènera à la 4.13, avec tous les détails possibles"

## Acceptance

1. Build release binaries of the app and CLI from the base in your worktree. Use a temporary `FORMWORK_HOME` with synthetic profiles only (a Word profile, a themed profile, previews, 30 history entries, 2 pinned folders in temporary folders). Never touch the real Formwork folder, installed apps or `samples/`. Never start Word.
2. Measure three runs each: `app-memory.sh` idle and `--tour convert,profiles,settings` (App, WebContent, GPU and Networking separately, footprint and RSS), a repeatable five-visit Appearance tour, after one conversion plus 10 s idle, and `cargo run --release -p formwork-ops --example perf -- --full` with peak RSS. Note the load average for every run and repeat runs taken above the core count.
3. Add `scripts/mcp-measure.mjs` (Node, no new dependency): start `formwork mcp` on stdio with a temporary home, record idle RSS, RSS after a conversion with highlighted code and an SVG, and `ping` latency while a multi-second PDF export runs, using LibreOffice. Document usage in its header. CHECK-176 reuses it, so keep it deterministic and self-cleaning.
4. Write `docs/work/CHECK-167-report.md`: tables per measure with base SHA, machine, load and the three runs, then at most 15 lines of observations. No product code change. Remove the builds' temporary homes and folders when done and report the retained sizes.

Out of scope — Fixing anything found, and changing `app-memory.sh` or `perf.rs`.
