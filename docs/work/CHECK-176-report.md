# CHECK-176 report: gates 1 and 2 after waves 1 to 3

Base `6ef4495fd4d5b3fcfd15d1834ee9419be364365c` (main after WP-173 and FIX-75), branch `check/176-gates`. Compared with [CHECK-167](CHECK-167-report.md) (base `ee5a4a7f`, 4.12.0). Machine: Apple M5 Pro, 18 cores, 64 GB, macOS 27.2.1, Rust 1.100.1, Node 24.14.0, LibreOffice 26.8.3.1 (the same as CHECK-167). Release CLI, `perf` example and app bundle built from the base in this worktree (`cargo build --release -p formwork`, `npm run tauri build -- --bundles app`, CLI copied into the bundle and both re-signed ad hoc, as in CHECK-167). Temporary `FORMWORK_HOME` with the CHECK-167 shape: 7 Word profiles, 1 themed profile, LibreOffice previews for 8 variants, 30 history entries, 2 pinned folders, `pdf_engine: libreoffice`, copied from a pristine copy before every app run. Word was never started; `samples/`, the real Formwork folder and the installed app were not touched. Load is the 1-minute average at launch and at the end of the run; no run ended above 18 (highest 7.48), so none was repeated. Footprint / RSS in MB (10^6 bytes) per process, footprint first.

## Setup differences to know before reading the tables

- Same-day control on the machine: the CHECK-167 base (`ee5a4a7f`) was rebuilt today and measured three times (home screen idle, work screen idle, work screen 10 s later). It reads the same as the new build: home idle WebContent 41.2 / 41.6 / 41.4 (CHECK-167 reported 29 to 42, typically 30 to 33), work screen WebContent 59 to 60 (CHECK-167: 39). So the higher WebContent figures below come from the machine or WebKit state, not from waves 1 to 3. Compare the new column with the same-day base, not only with the CHECK-167 numbers.
- Same-day base: home idle total 103.0 / 96.0 / 95.9 (App 37.4 / 31.2 / 31.3); work screen before the control 136.0 / 127.2 / 130.0, 10 s later 120.4 / 118.0 / 120.0.
- The first launches of a freshly built bundle read App 37 instead of 31 (CHECK-167 run 1: 41.0 against 31.8). The three plain idle runs below were the first launches of this bundle and read App 37.2 to 37.5 each time (the same-day base: 37.4, then 31.2 and 31.3); the tour and Appearance idle reads, later in the session, give App 30.3 to 30.8.

## Desktop app (`scripts/app-memory.sh` unchanged, tour as in CHECK-167)

Median total footprint, base against new (three runs each):

| Measure | CHECK-167 (runs) | CHECK-167 median | New (runs) | New median | Same-day base |
|---|---|---|---|---|---|
| A1 home idle | 95.9 / 98.0 / 87.0 | 95.9 | 104.4 / 103.7 / 101.8 | 103.7 | 103.0 / 96.0 / 95.9 |
| A2 tour, idle before | 90.0 / 82.8 / 84.2 | 84.2 | 99.5 / 96.2 / 93.6 | 96.2 | n/a |
| A3 after the tour | 124.3 / 120.0 / 119.9 | 120.0 | 132.7 / 130.9 / 125.2 | 130.9 | n/a |
| A4 five Appearance visits, idle before | 83.6 / 82.5 / 82.6 | 82.6 | 94.9 / 96.1 / 93.2 | 94.9 | n/a |
| A5 after five visits | 110.4 / 133.9 / 115.6 | 115.6 | 129.5 / 131.7 / 131.0 | 131.0 | n/a |
| A6 work screen before the click | 104.2 / 134.5 / 103.6 (convert), 106.1 / 105.4 / 107.0 (control) | 105.4 (control) | 132.0 / 132.9 / 135.4 (convert), 134.5 / 132.1 / 134.8 (control) | 134.5 | 136.0 / 127.2 / 130.0 |
| A7 10 s after Convert | 104.1 / 133.0 / 106.9 | 106.9 | 134.1 / 133.2 / 127.7 | 133.2 | n/a |
| A7 control, no click | 100.7 / 97.5 / 101.0 | 100.7 | 126.1 / 125.4 / 126.4 | 126.1 | 120.4 / 118.0 / 120.0 |

New runs, full detail (footprint / RSS per process):

### A1. `app-memory.sh`, 10 s idle (home screen)

| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| idle 1 | 6.60 -> 5.85 | 37.4 / 116.6 | 41.4 / 59.8 | 21.2 / 30.7 | 4.2 / 11.2 | **104.4 / 218.4** |
| idle 2 | 5.85 -> 5.50 | 37.5 / 116.9 | 41.8 / 56.5 | 20.0 / 27.2 | 4.2 / 7.8 | **103.7 / 208.5** |
| idle 3 | 5.50 -> 5.04 | 37.2 / 116.4 | 41.6 / 55.8 | 18.8 / 26.7 | 4.1 / 7.6 | **101.8 / 206.7** |

### A2. `--tour convert,profiles,settings`, 10 s idle before the tour

| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| tour idle 1 | 5.04 -> 3.94 | 36.9 / 114.2 | 39.3 / 57.7 | 19.0 / 26.1 | 4.2 / 7.8 | **99.5 / 206.0** |
| tour idle 2 | 3.94 -> 3.71 | 30.7 / 114.2 | 39.4 / 57.6 | 21.8 / 27.0 | 4.2 / 7.7 | **96.2 / 206.8** |
| tour idle 3 | 3.71 -> 3.53 | 30.8 / 114.3 | 39.4 / 57.6 | 19.0 / 26.1 | 4.2 / 7.8 | **93.6 / 206.0** |

### A3. The same runs after the tour, then 10 s idle

| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| tour end 1 | 5.04 -> 3.94 | 35.7 / 121.9 | 67.5 / 100.5 | 25.2 / 46.2 | 4.2 / 7.7 | **132.7 / 276.4** |
| tour end 2 | 3.94 -> 3.71 | 35.4 / 122.0 | 65.6 / 99.7 | 25.5 / 46.8 | 4.2 / 7.7 | **130.9 / 276.3** |
| tour end 3 | 3.71 -> 3.53 | 30.5 / 117.2 | 64.9 / 98.6 | 25.5 / 46.7 | 4.2 / 7.8 | **125.2 / 270.5** |

### A4. Five Appearance visits, 10 s idle before

| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| appearance idle 1 | 3.53 -> 3.37 | 30.4 / 113.7 | 39.7 / 58.2 | 20.5 / 27.0 | 4.2 / 7.8 | **94.9 / 206.9** |
| appearance idle 2 | 3.37 -> 6.74 | 30.2 / 114.2 | 39.9 / 57.7 | 21.6 / 26.6 | 4.2 / 7.8 | **96.1 / 206.4** |
| appearance idle 3 | 6.74 -> 3.19 | 30.3 / 114.2 | 39.9 / 57.5 | 18.6 / 26.0 | 4.2 / 7.8 | **93.2 / 205.7** |

### A5. The same runs after the five visits, then 10 s idle

| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| appearance end 1 | 3.53 -> 3.37 | 39.8 / 126.1 | 59.7 / 99.1 | 25.7 / 47.4 | 4.1 / 7.7 | **129.5 / 280.5** |
| appearance end 2 | 3.37 -> 6.74 | 39.4 / 133.1 | 62.5 / 108.7 | 25.6 / 46.3 | 4.1 / 7.7 | **131.7 / 296.0** |
| appearance end 3 | 6.74 -> 3.19 | 39.7 / 132.7 | 61.4 / 102.9 | 25.6 / 46.9 | 4.2 / 7.8 | **131.0 / 290.3** |

### A6. Work screen of a recent file (`show:work`), idle 10 s, before the click

| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| convert 1 | 4.38 -> 4.84 | 45.3 / 124.5 | 59.4 / 64.7 | 23.0 / 29.6 | 4.2 / 7.8 | **132.0 / 226.7** |
| control 1 | 4.84 -> 4.85 | 45.3 / 124.9 | 59.5 / 60.8 | 25.4 / 28.3 | 4.2 / 7.8 | **134.5 / 222.0** |
| convert 2 | 4.85 -> 4.06 | 45.1 / 124.6 | 59.7 / 65.3 | 23.7 / 28.1 | 4.2 / 7.8 | **132.9 / 226.0** |
| control 2 | 4.06 -> 3.45 | 45.3 / 125.2 | 59.6 / 61.1 | 22.9 / 29.8 | 4.2 / 7.8 | **132.1 / 224.0** |
| convert 3 | 3.45 -> 3.31 | 45.3 / 124.8 | 59.1 / 64.7 | 26.7 / 29.9 | 4.2 / 7.7 | **135.4 / 227.3** |
| control 3 | 3.31 -> 7.48 | 45.3 / 125.2 | 59.7 / 61.3 | 25.6 / 29.5 | 4.2 / 7.7 | **134.8 / 223.9** |

### A7. After clicking Convert (DOCX beside the file) and 10 s more idle; control: no click

| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| convert 1 | 4.38 -> 4.84 | 46.4 / 129.0 | 59.4 / 74.0 | 24.0 / 29.7 | 4.2 / 7.8 | **134.1 / 240.6** |
| control 1 | 4.84 -> 4.85 | 45.3 / 125.6 | 59.0 / 70.0 | 17.5 / 28.3 | 4.2 / 7.7 | **126.1 / 231.8** |
| convert 2 | 4.85 -> 4.06 | 46.4 / 129.3 | 59.8 / 74.8 | 22.7 / 28.5 | 4.2 / 7.8 | **133.2 / 240.6** |
| control 2 | 4.06 -> 3.45 | 45.4 / 125.8 | 59.0 / 70.2 | 16.6 / 29.7 | 4.2 / 7.7 | **125.4 / 233.5** |
| convert 3 | 3.45 -> 3.31 | 46.7 / 129.6 | 59.0 / 74.3 | 17.6 / 30.1 | 4.1 / 7.7 | **127.7 / 241.8** |
| control 3 | 3.31 -> 7.48 | 45.4 / 125.8 | 59.1 / 70.4 | 17.7 / 29.5 | 4.1 / 7.7 | **126.4 / 233.6** |

Conversion in the app: 10 s after Convert, App stays at +1.0 to +1.4 MB over the work screen before it (control +0.0 to +0.1); WebContent RSS rises 9 to 10 MB for the convert and the control alike (the first AX-driven read); the totals 134.1 / 133.2 / 127.7 against 126.1 / 125.4 / 126.4 are split by GPU footprint, which falls 6 to 8 MB in the control only and in the convert-3 run. App RSS +4.5 (convert) against +0.6 (control).

## `perf --full` (release example, `/usr/bin/time -l`)

CHECK-167 median: MD to DOCX 0.166 s, DOCX to MD 0.102 s, Peak memory 117.1 MiB, max RSS 135.7 MB, peak footprint 108.3 MB (three runs each, load 9.7 to 10.9).

| Run | Load | MD to DOCX | DOCX to MD | Rich doc (DOCX+PDF+HTML) | Check | List 20 | 500 `<u>` | Footnote DAG | 500 amounts | perf "Peak memory" | max RSS | peak footprint |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 4.54 | 0.127 s | 0.071 s | 0.137 s | 0.068 s | 2.1 ms | 2.3 ms | 16.6 ms | 5.8 ms | 94.2 MiB | 113.1 MB | 72.6 MB |
| 2 | 4.54 | 0.107 s | 0.074 s | 0.137 s | 0.067 s | 2.1 ms | 2.3 ms | 17.0 ms | 5.8 ms | 93.2 MiB | 112.2 MB | 72.0 MB |
| 3 | 4.54 | 0.106 s | 0.068 s | 0.133 s | 0.068 s | 2.1 ms | 2.3 ms | 17.0 ms | 5.7 ms | 94.2 MiB | 112.9 MB | 72.3 MB |

Medians against CHECK-167: MD to DOCX 0.107 against 0.166 s, DOCX to MD 0.071 against 0.102 s, Peak memory 94.2 against 117.1 MiB, max RSS 112.9 against 135.7 MB, peak footprint 72.3 against 108.3 MB. Footnote DAG (17.0 against 15.7 ms) and 500 amounts (5.8 against 2.3 ms) are the two figures that got slower; both are milliseconds. The load average is the machine's smoothed value and did not move during these 0.5 s runs. Eight more runs of the same binary in the gate 2 session (load 7.98 to 9.21) gave MD to DOCX 0.109 to 0.145 s, Peak memory 93.2 to 97.9 MiB.

## MCP server (`node scripts/mcp-measure.mjs --json`, 80 sections, LibreOffice export)

Server `formwork 4.12.0`. Footprint / RSS in MB. `load` is the new `loadBefore` / `loadAfter` of the script (1 minute).

| Run | Load (before / after) | Idle | After 1 conversion | +2 s | After 5 | After the PDF export | After 25 s idle | 1st conversion | Export |
|---|---|---|---|---|---|---|---|---|---|
| new 1 | 6.33 / 4.47 | 6.7 / 13.4 | 28.5 / 44.9 | 28.5 / 44.9 | 31.7 / 48.0 | 50.1 / 66.9 | 24.0 / 67.1 | 44 ms | 3217 ms |
| new 2 | 4.47 / 4.27 | 6.6 / 13.3 | 28.5 / 44.9 | 28.5 / 44.9 | 31.8 / 48.2 | 50.1 / 66.9 | 42.9 / 66.9 | 42 ms | 2645 ms |
| new 3 | 4.27 / 3.97 | 6.7 / 13.4 | 28.5 / 44.9 | 28.5 / 44.9 | 31.7 / 48.1 | 50.0 / 66.8 | 42.8 / 66.7 | 43 ms | 2650 ms |
| CHECK-167 (3 runs) | 8.9 / 5.3 | 6.7 / 13.3 | 28.2 to 29.4 / 44.3 to 45.5 | same | 28.4 to 29.6 / 44.5 to 45.6 | 39.3 to 39.9 / 73.8 to 75.1 | not measured | 52 to 107 ms | 2768 to 2839 ms |

`ping` every 100 ms during the export, and a `notifications/cancelled` 1 s into a second export (latency in ms):

| Run | Pings | Min / median / max | Cancel: reply | Engine stopped after the cancel | Pings during the second export (min / median / max) |
|---|---|---|---|---|---|
| new 1 | 32 | 0 / 0 / 0 | none | 1716 ms | 0 / 0 / 1 (37 pings) |
| new 2 | 27 | 0 / 0 / 0 | none | 1675 ms | 0 / 0 / 1 (37 pings) |
| new 3 | 27 | 0 / 0 / 0 | none | 1708 ms | 0 / 0 / 1 (37 pings) |
| CHECK-167 | 28 to 29 | 8 to 69 / 927 to 1483 / 2768 to 2839 | result 1834 to 2204 ms after the cancel | not measured | 18 to 81 / 927 to 1192 / 1834 to 2204 |

Script check (`scripts/mcp-measure.mjs`): the server runs in its own process group, and the group is killed by `--timeout`, SIGINT, SIGTERM, SIGHUP, and on `exit`. Tested with the timeout (8 s) and the three signals during a running LibreOffice export: no `soffice`, no `formwork mcp` and no `formwork-mcp-measure-*` folder was left. The record now carries `loadOk` (false when the 1-minute average ended above the core count) and `leftover` (true when a process of the group survived the end-of-run kill; false in all three runs).

## Gate 1: host retention after a preview render and a conversion

Method: the work screen of `notes.md` (`show:work`), idle 10 s, click Convert through the accessibility tree, click the Profiles tab (the home had its preview cache emptied for the test runs, so the app renders every preview itself through LibreOffice; the control's cache is warm), click the first Preview button (preview window), Escape, idle 10 s, then `footprint`, `vmmap --summary` and `heap -s` on the App process. The control makes the same moves with a warm cache and no Convert click. Test runs: the preview cache was empty, the app rendered all 9 previews, and `notes.docx` was written each time.


| Run | Load (1 min, before -> after) | App | WebContent | GPU | Networking | Total |
|---|---|---|---|---|---|---|
| control 1 | 3.12 -> 2.67 | 46.9 / 138.8 | 69.3 / 82.7 | 31.6 / 34.7 | 4.2 / 7.8 | **152.1 / 264.1** |
| control 2 | 3.71 -> 3.69 | 44.6 / 136.7 | 68.8 / 82.6 | 18.9 / 34.7 | 4.1 / 7.7 | **136.6 / 261.8** |
| control 3 | 2.90 -> 3.64 | 46.7 / 138.6 | 69.0 / 83.1 | 29.5 / 34.9 | 4.1 / 7.8 | **149.5 / 264.6** |
| test 1 | 3.63 -> 3.12 | 50.4 / 146.3 | 68.9 / 80.1 | 29.4 / 34.7 | 4.1 / 7.7 | **153.0 / 269.0** |
| test 2 | 2.67 -> 3.22 | 50.1 / 146.3 | 68.3 / 83.1 | 26.3 / 35.0 | 4.1 / 7.8 | **148.9 / 272.3** |
| test 3 | 2.95 -> 2.90 | 42.6 / 138.6 | 69.3 / 80.0 | 30.1 / 35.6 | 4.2 / 7.7 | **146.3 / 262.1** |

| | App footprint (3 runs) | median | App RSS (3 runs) | median | Total footprint / RSS median | App live heap (`heap -s`) | `vmmap` physical footprint |
|---|---|---|---|---|---|---|---|
| Test (uncached previews and a conversion) | 50.4 / 50.1 / 42.6 | **50.1** | 146.3 / 146.3 / 138.6 | **146.3** | 148.9 / 269.0 | 12.34 / 12.33 / 12.32 MB | 48.1 / 47.8 / 40.7 MB |
| Control (cached previews, no conversion) | 46.9 / 44.6 / 46.7 | **46.7** | 138.8 / 136.7 / 138.6 | **138.6** | 149.5 / 264.1 | 11.84 / 11.82 / 11.88 MB | 44.8 / 42.6 / 44.6 MB |
| Retained over the control | | **+3.4 MB** | | **+7.7 MB** | | +0.5 MB | +3.2 MB (medians 47.8 against 44.6) |

Attribution: the live malloc heap of the App holds 0.5 MB more after the test (about 1000 more nodes, 115.3k against 114.2k), so the rest of the extra footprint is freed memory malloc keeps. `vmmap` shows it in "Malloc Large" (12 / 12 / 4.9 MB in the test against 9.9 / 7.6 / 9.9 MB in the control, so it varies as much within a group as between them) and nothing in `__DATA`, `__TEXT` or the font and image categories. No `syntect`, `resvg`, `hayro`, `formwork-math` or regex static can be told apart: the live heap, which is where such statics sit, grew by 0.5 MB.

## Gate 2: `reuse::block_hashes` in MD to DOCX

Timing patch kept in scratch, never committed: an `Instant` around the `block_hashes` call in `crates/docx/src/template/convert.rs`, and a second build that skips the call (`block_hashes = Vec::new()`), both built into a scratch target folder and reverted (`git diff` of the worktree shows only `scripts/mcp-measure.mjs`). Sampling profilers were not used: `block_hashes` is inlined in the stripped release binary.

| Measure | With `block_hashes` (release) | Without | Share |
|---|---|---|---|
| Time inside `block_hashes` (timing patch, 6 runs of perf and 3 of the CLI) | 25.4 to 28.3 ms, 25.7 to 27.2 ms by CLI | | **about 24 %** of 0.106 to 0.110 s |
| MD to DOCX time, perf | 0.106 / 0.109 / 0.109 / 0.110 / 0.110 s | 0.083 / 0.083 / 0.083 / 0.093 / 0.117 s (first run cold) | 24 to 25 % |
| CLI `convert` of the 100-page document, max RSS (3 runs each) | 87.9 / 87.8 / 88.1 MB | 45.9 / 45.7 / 45.7 MB | **48 %** (62 % beyond the 19.7 MB of a tiny conversion) |
| The same, peak footprint | 74.6 / 74.6 / 74.9 MB | 33.2 / 32.9 / 32.9 MB | **56 %** (65 % beyond the 8.1 MB baseline) |
| `perf --full`, peak footprint (6 runs each) | 71 to 74 MB | 49 to 51 MB | **about 30 %** (72 to 50) |
| `perf --full`, max RSS | 110 to 117 MB | 102 to 109 MB | about 8 % |
| `perf` "Peak memory" line (RSS high-water mark after MD to DOCX and DOCX to MD) | 91.3 to 97.9 MiB | 90.3 to 96.3 MiB | about 3 % |

The RSS high-water mark of `perf --full` barely moves because another phase of the same process (DOCX to MD, the rich document or the check) peaks near 90 MiB regardless; the MD to DOCX peak alone, measured by the CLI, is about half `block_hashes`. Load for these runs: 4.5 to 9.2.

## Brief point 6: the inline spinner of a lazy modal

The chunk of a lazy dialog is local and loads in a few milliseconds: one picture taken right after a click on Preview (`sips -Z 1000`) already shows the loaded preview window, so the spinner was not seen. `app/src/lib/ui/Spinner.svelte` is an 18 px jade turning ring (`role="img"`, label `editor.loading`) placed where the `{#await}` block sits, not inside a modal. The `UpdatedDialog` block in `app/src/routes/+page.svelte` (lines 184 to 188) is still `{#await import(...) then ...}` only: no pending branch, no `{:catch}`. The lazy dialogs checked in `ConvertWork.svelte` and `Home.svelte` have a Spinner and `LoadFailed`; the other files were not read.

## Observations

1. Idle footprint is 93.2 to 104.4 MB (CHECK-167: 82.5 to 98.0), but the same-day rebuild of the CHECK-167 base reads 95.9 to 103.0: the rise is the machine, mostly WebContent (about 41 against 30 to 33 at CHECK-167), not waves 1 to 3. The target under 100 MB idle is exceeded in the three plain idle runs and the first tour run here, and in the same-day base too.
2. The App process itself is flat: 30.2 to 30.8 MB on the home screen after the first launches (CHECK-167: 30.9 to 31.8), 39.7 MB after five Appearance visits (34.6 to 40.4 before), 45.3 MB on the work screen (39.5 to 43.2 before; same-day base 38.8 to 45.6, one first-launch read).
3. After the tour the total is 125.2 to 132.7 MB (CHECK-167: 119.9 to 124.3) with WebContent 64.9 to 67.5 (58 to 59 before); the same-day base was not toured, so this +8 is not separated from the WebContent drift in point 1.
4. Five Appearance visits end at 129.5 to 131.7 MB with a spread of 2.2 MB (CHECK-167: 110.4 to 133.9, spread 23.5), WebContent 59.7 to 62.5. The visit-versus-idle growth is +36 MB for this build; an idle read before the visits is 93 to 96.
5. A conversion in the app still costs little: App +1.4 MB, WebContent RSS about +10 MB which the control shows too.
6. `perf --full`: MD to DOCX 0.107 s (was 0.166), DOCX to MD 0.071 s (was 0.102), peak footprint 72.3 MB (was 108.3), Peak memory 94.2 MiB (was 117.1). This is the effect of WP-169 to WP-175.
7. MCP: memory is as before at idle (6.7 / 13.4) and after one conversion (28.5 / 44.9); the PDF export now ends at 50.1 / 66.9 against 39.6 / 74.1 (footprint up 10 MB, RSS down 7 MB), and after 25 s idle the footprint falls to 24 MB in one run and 42.8 in two (the idle trim is not regular, an open point). `ping` is answered in 0 ms during an export and a second export (WP-173), against a median of 1.4 s. The cancel still gets no reply, and the engine stops 1.7 s after it.
8. The `soffice` left behind by an earlier timed-out run of the script cannot happen now: the process group is killed on timeout, SIGINT, SIGTERM, SIGHUP and exit.
9. Open point: `scripts/mcp-measure.mjs` reports `reply: none` after a cancel, as the protocol allows; CHECK-167 saw a result 1.8 to 2.2 s later.
- Gate 1 (point 6, delegate `convert` and `render_preview` to the CLI): **not met**: App footprint +3.4 MB over the control in the median of three (50.1 against 46.7), under 10 MB, and 0.5 MB of live heap at most traced to in-process statics.
- Gate 2 (point 10d, `reuse::block_hashes`): **met on memory, not on time**: 24 % of MD to DOCX time (under 30 %), but 48 % of the MD to DOCX peak RSS and 56 % of its peak footprint by CLI, and 30 % of the `perf --full` peak footprint (72 to 50 MB); the RSS-based `perf` "Peak memory" line moves only about 3 %, so the verdict rests on footprint and on the isolated MD to DOCX peak, and the coordinator should confirm that this is the memory the gate meant.

## Open points

- The WebContent figures drifted about +10 MB at idle and +20 MB on the work screen since CHECK-167 on an unchanged OS version; the same-day rebuild of the base proves it is not the code. Record the new level as the reference for later phases.
- The `.vmmap` and `.heap` files, the timing patches and the raw logs are in the scratch folder only, not in the repository.
- `app-memory.sh` and `perf.rs` were not changed.

## Cleanup and retained

Removed: the temporary home and `Documents`/`Notes` folders, the scratch worktree of the CHECK-167 base and its build (`target/base`, 2.2 GB), `target/g2` (2.8 GB), the gate 2 temporary folder. Retained for the verifier: this worktree `md2docx-check176` with `target/` (about 4.9 GB) and `app/node_modules` (95 MB); the session scratch folder (`scratchpad/c176`, with logs and the two timing binaries, under 200 MB).
