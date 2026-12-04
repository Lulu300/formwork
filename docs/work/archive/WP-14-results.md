# WP-14 results — V1 quality targets (SPEC §15)

Measured on 2026-11-04.

**Machines:**
- **Mac:** Apple M5 Pro (Mac17,9), 64 GB, macOS 27.0.1.
- **Linux CI:** Forgejo runner `ubuntu-latest` (Docker, Ubuntu 24.04, x86-64), LibreOffice 24.2.7.

| Target | Measured | Machine | Result |
|---|---|---|---|
| 100-page document (102 pages), MD → DOCX, under 2 s | 0.09 s | Mac | pass |
| | 0.10–0.12 s | Linux CI | pass |
| 100-page document (102 pages), DOCX → MD, under 2 s | 0.08 s | Mac | pass |
| | 0.11 s | Linux CI | pass |
| Peak memory of the conversion (both directions, one process) | 105 MiB | Mac | no target |
| | 81 MiB | Linux CI | no target |
| Every fixture, and both test templates, open in LibreOffice | 91 of 91 | Linux CI | pass |
| | 91 of 91 (LibreOffice 26.8.2, about 3 min) | Mac | pass |
| App idle memory under 100 MB (physical footprint, the user's choice) | 79 MB (RSS 201 MB, not the target) | Mac | pass |
| Real files in `samples/` | every command ran, none failed | Mac | pass |

## Speed

`cargo run --release -p formwork-ops --example perf` generates a synthetic document and converts it with the built-in default profile:
- 53 sections of a heading, five paragraphs, a bulleted list with a nested item, a numbered list, an 8-row table, a 15-line code block and a sub-heading; one image;
- 290 KB of Markdown, about 46,000 words with tables and code: 102 A4 pages when LibreOffice opens `perf.docx` (kept by `perf -- <folder>`). The section count was raised from 50 (96 pages) to reach 100 pages; the Linux CI times above were measured with 50 sections.

Times include reading and writing the files. CI runs the example on every push.

## LibreOffice

`scripts/libreoffice-check.sh` converts the 89 fixtures with the release CLI and the default profile (`--set title=<fixture>`, since the default profile requires a title). It also writes the two synthetic templates of the ops and CLI tests (`corp.docx`, `plain.docx`) through `crates/ops/examples/templates.rs`. Then `soffice --headless --convert-to pdf` opens each DOCX, with a private LibreOffice profile and a 120 s limit per file.

## App idle memory

`scripts/app-memory.sh` launches the release bundle (`npm run tauri build -- --bundles app`), waits 10 s, and sums the app process and the WebKit helper processes started with it.

| Process | RSS | Footprint |
|---|---|---|
| `formwork-app` | 113 MB | 40 MB |
| WebKit WebContent | 44 MB | 20 MB |
| WebKit GPU | 31 MB | 14 MB |
| WebKit Networking | 13 MB | 5 MB |
| **Total** | **201 MB** | **79 MB** |

- **Method.** RSS also counts the pages of the system libraries that every process maps, such as AppKit and WebKit. The physical footprint (`footprint`, as Activity Monitor shows it) counts only the memory charged to the process.
- **What dominates.** The app process: 40 MB footprint, mostly malloc (16 MB) and system frameworks. The WebKit helpers add 39 MB.
- **Verdict.** The user chose the physical footprint as the measure of SPEC §15: 79 MB, under the target.

## Real files

`scripts/samples-check.sh` ran clean: one template, the demo document and one plain DOCX.
- **`profile new`:** exit 2 (warnings TPL-16, HDG-08).
- **Demo MD → DOCX:** exit 2 (TPL-15, HDG-08). DOCX → MD: exit 0, no warnings. After the round trip, the body differs by one line, the table delimiter row (canonical form). The front matter differs by 14 lines: the `profile` key (the check uses its own profile id) and the layout of the values written back.
- **Plain DOCX → MD:** exit 2 (WRD-09, TBL-01, TBL-04, INL-11).

These match the ACCEPT-3 results.

## CI

- **linux:** fmt, clippy, tests, then `perf` (release) and the LibreOffice check.
- **msrv:** `cargo +1.89 check` on the default members.
- **macos:** tests, then the app: `npm ci`, `npm run check`, `npx vitest run`, `cargo clippy -p formwork-app --all-targets -- -D warnings`, `cargo test -p formwork-app`. Node comes from the user's fnm install (`~/.local/share/fnm/aliases/default/bin`). The job fails with a clear message when that path is missing.

## Later

- OOXML schema validation against the XSDs (SPEC §15).
