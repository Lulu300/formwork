# CHECK-167 report: 4.13 baseline (memory, speed, MCP)

Base `ee5a4a7fffc44f41d2d60e699332ee74c5a5d0ae` (main, 4.12.0), branch `check/167-baseline`. Machine: Apple M5 Pro, 18 cores, 64 GB, macOS 27.2.1, Rust 1.100.1, Node 24.14.0, LibreOffice 26.8.3.1. Release builds in the worktree's `target/` (`cargo build --release -p formwork`, app `npm run tauri build -- --bundles app`, with the CLI copied into the bundle at `Contents/MacOS/formwork` and both re-signed ad hoc, as the package script lays it out). No product code changed. Other agents compiled on the machine during the session, so the load is noted for every run (1-minute average at launch, then at the end); a run whose load ended above 18 was repeated.

## Setup

- Temporary home, synthetic only: 7 Word profiles from the built-in template (`word-1` with FR+EN and the `report` theme, the others EN), 1 themed profile (`themed-1`, EN+FR), LibreOffice previews for 8 variants (never Word), 30 history entries over two Markdown files, 2 pinned folders. `settings.json`: `pdf_engine: libreoffice`. The home was copied back from a pristine copy before every app run. No `samples/`, no real Formwork folder, no installed app.
- App runs use `scripts/app-memory.sh` unchanged (the Appearance tour sources it from a scratch driver that waits longer). Footprint and RSS are in MB (10^6 bytes), footprint first.
- The five-visit Appearance tour is `FORMWORK_TOUR=profiles,profiles,profiles,profiles,profiles`: each `profiles` step opens the themed profile's editor on its last rail section (Appearance), toggles a mode and opens then closes the font menu, so five steps are five visits. It takes about 155 s: idle read at 10 s, final read 10 s after the last step.
- Post-conversion: the app starts on `FORMWORK_TOUR=show:work` (work screen of the most recent file), the Convert button is clicked through the accessibility tree (`orca computer click --element-index`, after one priming snapshot), and the memory is read 10 s later. The **control** is the same run without the click. The accessibility tree enables WebKit's AX support, so these rows are not comparable with the home-screen idle rows above them.
- Discarded: tour run 1 attempts 1 (load ended at 20.6; 77.8 / 128.7 idle / end) and 2 (started with a stale 20.6 average; 83.3 / 117.3); attempt 3 is the one shown. The post-conversion table shows the load at launch only.

## Desktop app

### A1. `app-memory.sh`, 10 s idle (home screen)

Footprint / RSS in MB per process.

| Run | Load (1 min, before) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| idle 1 | 8.39 -> 7.13 | 41.0 / 120.3 | 32.8 / 59.8 | 17.7 / 30.2 | 4.3 / 11.1 | **95.9 / 221.6** |
| idle 2 | 7.13 -> 6.80 | 31.8 / 112.1 | 42.0 / 56.2 | 19.7 / 27.4 | 4.3 / 7.9 | **98.0 / 203.7** |
| idle 3 | 6.80 -> 6.21 | 32.0 / 117.0 | 32.8 / 55.8 | 17.9 / 25.7 | 4.2 / 7.7 | **87.0 / 206.3** |

### A2. `--tour convert,profiles,settings`, 10 s idle before the tour

Footprint / RSS in MB per process.

| Run | Load (1 min, before) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| tour 1 idle | 8.17 -> 4.46 | 37.2 / 114.1 | 29.4 / 57.7 | 19.1 / 25.9 | 4.2 / 7.8 | **90.0 / 205.6** |
| tour 2 idle | 5.87 -> 2.57 | 30.9 / 114.4 | 29.9 / 53.9 | 17.5 / 25.6 | 4.2 / 7.8 | **82.8 / 201.8** |
| tour 3 idle | 2.57 -> 1.57 | 31.3 / 114.8 | 30.4 / 55.0 | 18.1 / 27.0 | 4.2 / 7.8 | **84.2 / 204.8** |

### A3. The same runs after the tour, then 10 s idle

Footprint / RSS in MB per process.

| Run | Load (1 min, before) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| tour 1 end | 8.17 -> 4.46 | 41.6 / 127.9 | 58.4 / 108.1 | 20.0 / 45.3 | 4.2 / 7.7 | **124.3 / 289.2** |
| tour 2 end | 5.87 -> 2.57 | 36.6 / 123.1 | 58.9 / 106.4 | 20.1 / 45.5 | 4.2 / 7.8 | **120.0 / 283.0** |
| tour 3 end | 2.57 -> 1.57 | 36.8 / 130.1 | 58.4 / 106.4 | 20.4 / 45.6 | 4.2 / 7.8 | **119.9 / 290.1** |

### A4. Five Appearance visits (`FORMWORK_TOUR=profiles,profiles,profiles,profiles,profiles`), 10 s idle before

Footprint / RSS in MB per process.

| Run | Load (1 min, before) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| appearance 1 idle | 1.57 -> 1.30 | 30.9 / 114.7 | 29.7 / 53.7 | 18.7 / 25.7 | 4.2 / 7.7 | **83.6 / 201.8** |
| appearance 2 idle | 1.30 -> 2.38 | 30.9 / 114.6 | 29.7 / 53.6 | 17.5 / 25.7 | 4.1 / 7.8 | **82.5 / 201.8** |
| appearance 3 idle | 2.38 -> 1.74 | 31.0 / 114.2 | 29.6 / 57.7 | 17.5 / 25.8 | 4.3 / 11.2 | **82.6 / 209.0** |

### A5. The same runs after the five visits, then 10 s idle

Footprint / RSS in MB per process.

| Run | Load (1 min, before) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| appearance 1 end | 1.57 -> 1.30 | 34.6 / 128.8 | 51.3 / 113.7 | 20.3 / 45.5 | 4.1 / 7.7 | **110.4 / 295.9** |
| appearance 2 end | 1.30 -> 2.38 | 40.4 / 133.5 | 68.9 / 124.6 | 20.3 / 45.7 | 4.1 / 7.7 | **133.9 / 311.8** |
| appearance 3 end | 2.38 -> 1.74 | 37.2 / 131.6 | 53.6 / 124.0 | 20.4 / 41.8 | 4.2 / 11.1 | **115.6 / 308.6** |

### A6. Work screen of a recent file (`show:work`), idle 10 s, before the click

Footprint / RSS in MB per process.

| Run | Load (1 min, before) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| convert 1 | 12.40 | 40.1 / 125.8 | 38.9 / 61.6 | 20.9 / 30.3 | 4.2 / 7.7 | **104.2 / 225.5** |
| convert 2 | 10.75 | 43.2 / 129.3 | 59.8 / 61.4 | 27.2 / 29.7 | 4.2 / 7.8 | **134.5 / 228.4** |
| convert 3 | 10.65 | 40.1 / 125.6 | 38.9 / 61.2 | 20.3 / 28.7 | 4.2 / 7.8 | **103.6 / 223.4** |
| control 1 | 10.53 | 43.1 / 129.3 | 38.8 / 61.7 | 19.8 / 28.7 | 4.2 / 7.7 | **106.1 / 227.5** |
| control 2 | 8.23 | 39.5 / 125.2 | 39.1 / 61.1 | 22.5 / 28.8 | 4.2 / 7.8 | **105.4 / 223.1** |
| control 3 | 7.46 | 42.8 / 129.3 | 39.4 / 61.4 | 20.4 / 30.4 | 4.2 / 7.8 | **107.0 / 229.1** |

### A7. After clicking Convert (DOCX beside the file) and 10 s more idle; control: no click

Footprint / RSS in MB per process.

| Run | Load (1 min, before) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| convert 1 | 12.40 | 41.2 / 130.4 | 38.7 / 71.3 | 19.9 / 30.6 | 4.1 / 7.7 | **104.1 / 240.1** |
| convert 2 | 10.75 | 44.5 / 134.1 | 60.1 / 71.1 | 24.1 / 30.4 | 4.2 / 7.8 | **133.0 / 243.5** |
| convert 3 | 10.65 | 44.3 / 133.8 | 38.6 / 70.9 | 19.7 / 28.8 | 4.1 / 7.8 | **106.9 / 241.4** |
| control 1 | 10.53 | 43.2 / 130.0 | 38.1 / 70.8 | 15.0 / 28.6 | 4.2 / 7.7 | **100.7 / 237.3** |
| control 2 | 8.23 | 39.6 / 125.9 | 38.4 / 70.4 | 15.1 / 28.7 | 4.2 / 7.8 | **97.5 / 232.9** |
| control 3 | 7.46 | 42.8 / 130.0 | 38.2 / 70.5 | 15.6 / 30.4 | 4.2 / 7.8 | **101.0 / 238.9** |

## `perf --full` (release, `crates/ops/examples/perf.rs`, run under `/usr/bin/time -l`)

| Run | Load (before) | MD to DOCX | DOCX to MD | Rich doc (DOCX+PDF+HTML) | Check | List 20 | 500 `<u>` | Footnote DAG | 500 amounts | perf "Peak memory" | max RSS | peak footprint |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 10.87 | 0.166 s | 0.104 s | 0.336 s | 0.084 s | 1.8 ms | 2.3 ms | 15.9 ms | 2.4 ms | 116.4 MiB | 135.0 MB | 107.5 MB |
| 2 | 9.71 | 0.159 s | 0.102 s | 0.140 s | 0.083 s | 1.8 ms | 2.2 ms | 15.0 ms | 2.1 ms | 117.4 MiB | 137.9 MB | 108.5 MB |
| 3 | 9.71 | 0.167 s | 0.102 s | 0.137 s | 0.083 s | 1.7 ms | 2.2 ms | 15.7 ms | 2.3 ms | 117.1 MiB | 135.7 MB | 108.3 MB |

The binary built by `cargo build --release -p formwork-ops --example perf` ran directly; the release `formwork` CLI sits beside it for the diagrams. Run 1 also paid a cold start (1.13 s wall against 0.6 s).

## MCP server (`node scripts/mcp-measure.mjs`, 80 sections, LibreOffice export)

Server `formwork 4.12.0`. Memory in MB, footprint first then RSS. The document converted has three highlighted code blocks (Rust, Python, JSON) and an SVG.

| Run | Load (before / after) | Idle | After 1 conversion | +2 s | After 5 | After the PDF export | 1st conversion | Export |
|---|---|---|---|---|---|---|---|---|
| 1 | 8.93 / 8.10 | 6.7 / 13.3 | 28.2 / 44.3 | 28.2 / 44.3 | 28.4 / 44.5 | 39.6 / 74.1 | 56 ms | 2839 ms |
| 2 | 6.74 / 6.01 | 6.7 / 13.3 | 29.4 / 45.5 | 29.4 / 45.5 | 29.6 / 45.6 | 39.9 / 75.1 | 52 ms | 2768 ms |
| 3 | 5.26 / 4.61 | 6.7 / 13.3 | 28.3 / 44.4 | 28.3 / 44.4 | 28.4 / 44.5 | 39.3 / 73.8 | 107 ms | 2797 ms |

`ping` every 100 ms during the export (latency in ms) and a `notifications/cancelled` sent 1 s into a second export:

| Run | Pings | Min | Median | Max | Cancel: reply after the cancel | Reply kind | Pings during it (min / median / max) |
|---|---|---|---|---|---|---|---|
| 1 | 29 | 8 | 1424 | 2839 | 2204 ms | result | 81 / 1192 / 2204 |
| 2 | 28 | 39 | 1454 | 2768 | 1951 ms | result | 31 / 1041 / 1951 |
| 3 | 28 | 69 | 1483 | 2797 | 1834 ms | result | 18 / 927 / 1834 |

## Observations

1. Idle footprint is 83 to 98 MB (target under 100): 87.0, 95.9 and 98.0 in the plain runs, 82.5 to 90.0 in the six tour runs. Most of the spread is WebContent (29.4 to 42.0) and App (31 to 41) at the same moment, as SPEC §15 warns; the GPU frees memory later.
2. After the full tour: 119.9 to 124.3 MB footprint (RSS 283 to 290), WebContent 58 to 59. This is below the 4.4 figure (137 to 138, WebContent 71 to 72) and close to WP-100 (122 to 129).
3. Five Appearance visits end at 110.4, 115.6 and 133.9 MB (median 115.6), WebContent 51.3, 53.6 and 68.9 (RSS 114 to 125). The 139.5 against 129.3 of STATUS is not reproduced: the run-to-run spread (23 MB) is larger than the difference, and one visit is not distinguishable from five with three runs. Gate it on more runs, not on one.
4. A conversion in the app costs little: 10 s after Convert the total is 104.1, 133.0 and 106.9 MB against 100.7, 97.5 and 101.0 for the control, App at most +5 MB, WebContent unchanged (RSS 242 against 236 on average). The 133.0 row started high before the click (WebContent 59.8 at idle), so it is a WebKit outlier, not the conversion.
5. The work screen idles at about 104 MB (about 83 on the home screen): the work screen and the accessibility tree add about 20 MB, so compare post-conversion figures only with the control.
6. `perf --full`: 100 pages convert in 0.16 s and 0.10 s (limit 2 s); the process peaks at 116 to 117 MiB (RSS 135 to 138 MB).
7. MCP server memory: 13.3 MB RSS (6.7 footprint) idle, 44 (28) after the first conversion with highlighting and an SVG, and flat afterwards (+0.2 MB over four more); it never gives that back. A LibreOffice PDF export of 80 sections adds another 30 MB RSS (11 footprint).
8. `ping` is not served while a tool runs: every ping sent during the export waits for it to finish (max latency equals the export time, 2.8 s; median half of it). The server is effectively single-threaded per call.
9. `notifications/cancelled` has no effect on a running export: the export finishes and its result arrives 1.8 to 2.2 s after the cancel.
10. One earlier run (under load, before the script waited for a reply) never got a reply to the cancelled request within 120 s: a server that drops the reply of a cancelled request is allowed by MCP, but it was seen once in about ten runs and not in the three final ones.

## Open points

- Two early runs of `mcp-measure.mjs` hung after the five conversions, at the first PDF export, while a LibreOffice process from the preview step may still have been alive; they passed after `pkill soffice`. Not reproduced since (11 later runs). The script has a `--timeout` watchdog and removes its folders on SIGINT and SIGTERM.
- The accessibility-driven conversion is repeatable here only with the accessibility permission of this machine; the work screen opens the most recent history entry, so the file converted is `notes.md` with the built-in default profile.
- Later phases reuse `scripts/mcp-measure.mjs` as is (`--json` for a record, `--pages` for the export length).

## Cleanup and retained

The temporary home and folders were removed at the end of the session. Retained for the verifier and the coordinator: the worktree `md2docx-check167` with its `target/` (about 4.9 GB) and `app/node_modules` (95 MB).
