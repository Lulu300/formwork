# 15. Quality

## Tests

- **Fixture corpus:** one Markdown file per feature. Each new pitfall ID needs declared [evidence](../checks.md#pitfall-evidence); older IDs matched only by file name are advisory.
- **Round trip:** MD → DOCX → MD, compare normalized ASTs. Must pass for every fixture.
- **DOCX validity:** every fixture, converted with the default profile, and the synthetic test templates open in LibreOffice headless in CI (`scripts/libreoffice-check.sh`), and their XML parts validate against the ECMA-376 Transitional schemas (`scripts/schema-check.sh`). Markup that Word marks as ignorable (`mc:Ignorable`, such as `w14`) is removed before validation. [Corpus checks](../corpus-checks.md) explains both. Manual check in Word before each [release](../release/word.md).
- **Platforms:** the tests run on macOS, Linux and Windows. The PDF engines are tested where they exist: Word on the Mac and Windows runners when it is installed, LibreOffice on all three.
- **Real-world DOCX:** anonymized files in `samples/` (local only) for DOCX → MD, run by `scripts/samples-check.sh`.
- **Reference:** Pandoc output compared on the same fixtures (dev only).

## Targets

| Target | Limit | Measured by |
|---|---|---|
| A 100-page document, each direction, PDF excluded | 2 s | `crates/ops/examples/perf.rs` (release build), in CI |
| Idle memory of the app, physical footprint | 100 MB | `scripts/app-memory.sh` (macOS, local) |
| The same after a visit of every screen | about 100 MB | `scripts/app-memory.sh --tour convert,profiles,settings` |

The footprint is what Activity Monitor shows. `app-memory.sh` launches the release bundle in the background and sums the app and its WebKit helper processes after 10 s idle. It also prints RSS, which counts the system libraries every process shares and is not the target. `--browse` measures again after a visit of every screen, and `--tour convert,profiles,settings` does that without a person: the app walks its own navigation when `FORMWORK_TOUR` is set (a measuring mode only) and keeps drawing while hidden.

- Measure on a quiet machine: a heavy load adds a few MB. WebKit's GPU process frees about 8 MB some 9 s after the launch, so a measure at 10 s can vary by that much.
- Reference, 4.15.0, empty folder, on a busy Mac: 92 to 100 MB idle, and 115 to 121 MB after the tour, over its target. The app process alone is 31 to 38 MB; the rest is WebKit.

## What keeps the app light

- Conversions, checks and Word preview renders run in the CLI's `run-job` helper, which keeps their memory out of the app process ([§14](app.md#conversions-run-in-the-cli)). A check in the app process, as until 4.14, took it from 40 to 98 MB (160 code blocks) or 63 MB (40 pictures); in the helper it adds nothing.
- Screens mount when first shown. Preview images drop their source when they leave the page or their tab hides.
- On macOS WebKit uses its document-viewer cache model, a private call looked up at runtime and skipped when missing. Linux sets the same model through WebKitGTK's public API. On Windows, WebView2 lowers its memory use while the window is minimized (`ICoreWebView2_19` memory usage target, skipped on an older runtime).
- About 15 MB that the web content process keeps after a tour is WebKit's own heap. Unmounting the hidden screens and Settings sections and dropping the font list changed nothing measurable: do not try it again.
- The app releases the engine caches (`syntect`, the system font index) once no conversion or render runs, and trims its heap on Linux and Windows (`crates/ops/src/memory.rs`).

## What keeps the MCP server light

Each tool call runs in a helper process, except the light ones ([§13](mcp.md#calls-and-cancel)). The macOS allocator does not return the freed memory of large blocks, such as pictures and templates, even on request, so the server would keep it.

`scripts/mcp-measure.mjs` measures the server. Its target is 15 MB on macOS after 100 conversions of a document with 10 pictures of 700 KB. Reference, on a busy Apple M5 Pro, beside a server that converts in its own process, as until 4.14:

| 100 conversions to DOCX | In the server | In helpers |
|---|---|---|
| Footprint, 10 pictures | 480 MB | 7 MB |
| Footprint, 100 pages | 20 MB | 7 MB |
| Footprint, 1 page | 11 MB | 7 MB |
| Median time, 10 pictures | 21 ms | 32 ms |
| Median time, 100 pages | 16 ms | 25 ms |
| Median time, 1 page | 7 ms | 16 ms |

Most tools that read a profile with 7 MB of pictures left 500 to 700 MB in the server after 30 calls.
