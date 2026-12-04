# WP-50: Mermaid diagrams, spike report

Date: 2026-11-27. Repo at `ec9c7cc`. Every diagram is synthetic. `samples/` was not read.
The proofs are in `wp50-shots/`, next to this report.

## Verdict

| Option | Verdict |
|---|---|
| a. mermaid.js 12.3.0 bundled, run in the OS webview | **No-go** for the CLI and MCP. It works on macOS and Windows, but not on headless Linux, and it is broken on WebKitGTK. It uses 165–670 MB, takes 0.5–5 s and writes caches to disk. |
| b. JS engine in Rust with a DOM shim | **No-go.** mermaid.js needs a browser's SVG geometry: every diagram type fails without it. |
| c. Native Rust: **merman 0.11.0** | **Go.** It follows Mermaid 12.3.0, handles 37 diagram families and runs in milliseconds with 15 MB of memory and no display. Its output is identical on macOS and Linux. |
| c. Native Rust: mermaid-rs-renderer 0.3.1 | No-go: layouts are wrong (sequence, ER, flowchart), it sets no limits, and a 1,500-edge diagram took 5.9 s. |
| d. mmdc (Node + Chromium) | Reference only. 0.6–2 s per diagram, and 449 MB of `node_modules` even without Chromium. |

**Recommendation:** render with merman (Rust, offline, behind a single module). Embed the diagram in Word
as an **SVG with its text drawn as outlines and its drop shadows removed**, plus the existing PNG fallback.
Store the source and the SVG hash in the metadata. On the way back, an SVG whose hash is unchanged
becomes the `mermaid` fence again. Anything else comes back as an image.

## 1. Rendering options (evidence)

Test set: 8 diagram types (flowchart, sequence, class, state, gantt, ER, pie, mindmap) and 6 edge
cases (invalid, unknown type, 300 edges, 1,500 edges, injection, `%%{init}%%` override), plus 11
injection variants. Machine: M5 Pro, macOS. Linux: Debian 13 container on vm-agents.
Windows: vm-windows, over SSH.

### a. mermaid.js in the OS webview (prototype: `wry` 0.55.1 + `tao` 0.35.3, the app's versions)
- **Bundle:** `mermaid.min.js` 12.3.0 is one 5.5 MB file (1.6 MB gzip, 1.3 MB zstd), MIT. It makes
  no network calls of its own; the `fetch(` hits in the file are KaTeX's parser. The prototype binary
  was 6.9 MB with the JS inside.
- **macOS:** a CLI process can open a hidden window with a WKWebView. The page is ready in 0.3–0.9 s
  and each diagram takes 11–170 ms (300 edges: 0.5 s). A batch of 14 diagrams took 1.4–5 s; the
  speed varies, probably because WebKit throttles timers in hidden windows. In one batch run out of
  four, `mermaid.render` never returned (60 s timeout). Memory, summed over the process and the WebKit
  GPU, Networking and WebContent helpers: 165 MB for one diagram, 362 MB for 8, 668 MB for 8 plus
  the 300-edge one. WebKit writes `~/Library/Caches/<exe>`, `~/Library/WebKit/<exe>` and
  `$TMPDIR/<exe>`. Not tested: a CLI over SSH with no GUI login. WKWebView needs a WindowServer
  connection, so this case is likely to fail.
- **Windows** (WebView2 158, SSH session, no interactive desktop): it works. The page is ready in
  0.7 s and 3 diagrams render in 1.1–1.3 s. The prototype's event loop did not exit (a prototype bug).
  WebView2 creates `<exe>.WebView2/` next to the binary. Under `Program Files` that folder cannot be
  written, so a user data folder must be set explicitly.
- **Linux** (WebKitGTK 2.54.3): with no display, `tao` panics with "Failed to initialize GTK", so
  Formwork would have to check for a display first. Under Xvfb the flowchart renders (190 ms), but
  **sequence diagrams fail with "svg element not in render tree"**, with the window hidden or shown.
- **Quality:** good (shot B in `renderers-*.png`). Labels need `htmlLabels: false`; otherwise the text
  sits in `<foreignObject>`, which neither Word nor resvg draws.
- **Maintenance:** upstream Mermaid, but three OS engines to test, and their versions change with the OS.

### b. JS engine plus DOM shim
mermaid.js 12.3.0 in jsdom, a full DOM with no layout. Every type failed:
`getComputedTextLength is not a function` (flowchart), `getBBox is not a function` (sequence, class,
gantt, ER), and `structuredClone is not defined` (pie). A shim would have to implement SVG text
measuring, bounding boxes and transforms for arbitrary markup, which means rewriting a browser's
geometry. V8 (`deno_core`) also adds about 30 MB; boa and QuickJS would parse a 5.5 MB bundle
slowly (not measured). Not pursued.

### c. Native renderers
- **merman 0.11.0** (crates.io, MIT OR Apache-2.0; `Latias94/merman`):
  - Follows Mermaid **12.3.0** syntax, layout and SVG structure across 37 families, including
    flowchart, sequence, class, state, gantt, ER, pie, mindmap, C4, timeline, gitgraph and xychart.
  - Zed uses it as its Mermaid backend.
  - Time per diagram: 0.6–19 ms; the 300-edge flowchart takes 64 ms. Peak footprint: 15 MB.
  - Binary size (arm64, stripped): 24.3 MB with every family, 17.3 MB with the 8 families tested.
  - With the same font files, the SVG bytes are **identical** on macOS and on headless Linux.
  - Limits: `OperationControl::with_deadline`, and edge and text budgets. A 20 ms deadline gives
    "operation cancelled during layout: deadline_exceeded".
  - Its library has no network crate (`reqwest` is used only by `merman-cli`).
  - Licences: 160 crates, all MIT, Apache, Unicode, Zlib or BSD, plus MPL-2.0 (`cssparser`, file
    level). EPL-2.0 ELK only comes with `layout-elk`, which this design leaves out.
  - Risks:
    - one author wrote 9,700 of the commits; 32 releases since February 2026, with API breaks
      between minor versions;
    - **needs Rust 1.95**, while Formwork's MSRV is 1.92;
    - pins `usvg` 0.47 and `fontdb` 0.23, while Formwork uses 0.49 and 0.24, so both versions are
      built;
    - native text measuring takes font **files** only: `FontSource::File` or `Directory`.
  - Quality: shot C in `renderers-*.png`. With the Liberation Sans metrics it matches mermaid.js
    in a webview to within 1–2 px (class 210×641 against 208×642; ER identical).
  - With its default estimated metrics and a different system font, labels get clipped
    (`Varian`, `ile droppe`). The measuring font must therefore be the drawing font.
- **mermaid-rs-renderer 0.3.1** (MIT, 4.4 MB): fast, but its own layout (shot D) differs from
  Mermaid: missing activation bars, a misplaced ER layout. It has no budget.
- Not evaluated in depth: `mermaid-svg`, `ferrigura`, `mermaid-render` (small, young), `flowmaid`
  (GPL-3.0) and `mermaid-little`.

### d. mmdc
`@mermaid-js/mermaid-cli` 12.2.0 pinned to mermaid 12.3.0, run with the system Chrome
(`PUPPETEER_SKIP_DOWNLOAD`): 0.6–2.0 s per diagram, each in its own process. Used as the reference
(shot A).

## 2. Output in Word

Tested with Formwork's existing SVG + PNG fallback (`resvg` 0.49, IMG-04) through a CLI built from
`ec9c7cc`. Exported to PDF by Word for Mac (JXA, `word-export`) and by LibreOffice (headless).

| SVG embedded | Word for Mac | LibreOffice | Shot |
|---|---|---|---|
| mermaid.js output (CSS classes) | node boxes and fills missing | flowchart shapes filled black | `office-mermaidjs-p3-4` |
| merman, text, CSS classes | boxes and fills missing | shapes filled black | `office-merman-text-p3-4` |
| outlined by `usvg`, drop shadows kept | **groups with a `filter` are not drawn** | correct | `office-merman-outlined-with-shadows-p3-4` |
| normalized by `usvg`, text kept (Arial) | correct | labels shifted upward | `office-merman-normalized-p3-4` |
| **outlined by `usvg`, filters removed** | **correct** | **correct, same as Word** | `office-merman-outlined-noshadow-p3-*` |

- Word 2016+ draws the SVG, not the PNG. It ignores CSS `<style>` rules and drops elements that carry
  a filter. Mermaid uses both: classes for colours and `feDropShadow` on nodes.
- The pipeline that works:
  1. merman, with the `resvg_safe` pipeline;
  2. `usvg` 0.49 parse, with a bundled font;
  3. `to_string` with text as paths;
  4. strip `filter=` attributes.
  
  The result has no CSS, no text and no external references, and Word and LibreOffice draw it the
  same way. The PNG fallback comes from the same tree. In the tests each SVG was 34–120 KB, and a
  DOCX with 8 diagrams was 460 KB.
- **Fonts:** outlines need no font in Word, so the font only has to ship with Formwork. Liberation
  Sans has Arial's metrics and is under the OFL; each face is about 410 KB, and Regular and Bold
  are needed. Outlined text cannot be selected or searched in Word, just like text in an image.
- **Size:** native px at 96 DPI, capped to the text width (IMG-02). A wide LR flowchart (1,187 px)
  is scaled by 0.5, so its text comes out at about 5 pt. Gantt uses a fixed 800 px width. Nothing
  caps the height: the 300-edge TD flowchart is 168 × 28,561 px. This needs a page-height cap and a
  warning when text drops below about 7 pt.
- **Resolution:** the existing ×2 fallback (192 DPI at native size, at most 4,096 px) is enough.

## 3. The way back (MER-01)

Measured on the Word-saved and LibreOffice-saved copies:

| Part | Word save | LibreOffice save |
|---|---|---|
| SVG part bytes | **unchanged** (same SHA-256) | **unchanged** |
| PNG fallback bytes | re-encoded (new hash) | rewritten |
| Part names, rIds | renamed (`formwork-<hash>.svg` → `image2.svg`, rId7 → rId8) | renamed |
| `docPr` name and `descr` | kept | kept |
| Formwork custom XML | kept | kept, in this test |

- **Detection:** use the SHA-256 of the **SVG part**, never the PNG, the rId or the part name.
  A bookmark is not a change detector, because it survives a "Change Picture".
  - Today's Formwork, reading the Word-saved file, already found all 8 SVGs in its image manifest
    by hash and kept their paths.
- **Design:**
  - MD → DOCX records each diagram: `{source, svg_hash}`, in document order.
  - DOCX → MD:
    - a drawing whose SVG hash matches an entry gives back the fenced source, byte for byte, which
      also keeps source reuse.
    - Several identical diagrams embed one part (IMG-07) and match entries in order.
    - Resized in Word: same bytes, so it counts as unchanged; the size is dropped (IMG-02).
    - Cropped: same bytes, so the crop is lost. Formwork warns.
    - Changed Picture or edited SVG: new hash, so it comes back as an image in `_assets/` (IMG-04).
    - "Convert to Shape": IMG-09.
    - Plain mode: image.
- **Contract:** `EmbeddedMetadata.mermaid: Vec<String>` (WP-00) has no room for the hash. It needs
  `Vec<MermaidEntry { source, hash }>`. Files from 3.x have an empty list, so `serde(default)` reads
  them; the coordinator must approve the change.

## 4. Errors

Every failure keeps the fence as a code block, adds a warning and loses nothing (proposed pitfall
MER-02, also reported by `formwork check`):

| Case | merman result (tested) |
|---|---|
| Invalid syntax | `Diagram parse error (flowchart-v2): Unterminated node label (missing ])`, 0.1 ms |
| Unknown type | `No Mermaid diagram type detected` |
| Huge (1,500 edges, 58 KB) | `Flowchart edge limit exceeded … maxEdges budget`, 1.6 ms |
| Timeout | `deadline_exceeded` from `OperationControl::with_deadline` (2 s proposed) |
| Too tall or too wide | renders; scale to fit the page, warn below about 7 pt (new) |
| Image shape `img:` | the href is stripped by `resvg_safe`; the label stays |

Mermaid's own error "bomb" SVG is never embedded, because merman returns `Err`.

## 5. Security

- **merman:** no JS, no DOM, no network crate. The `resvg_safe` pipeline removed scripts, event
  handlers, `<foreignObject>`, `<img>` and external images in all 11 injection cases. Two traces
  stayed in the SVG:
  - a `click … href` survives as `<a xlink:href>`, which the `usvg` step then drops;
  - a local file in an `img:` node shape is **kept in the parity SVG** and stripped by
    `resvg_safe`.

  So Formwork must always use `resvg_safe`, and its own `usvg` pass for diagrams must use an image
  href resolver that refuses everything. Today Formwork's SVG path uses the default resolver, which
  reads local files.
- **The webview would need** a CSP (`default-src 'none'`), a custom protocol and a navigation handler.
  With these, local and remote images were refused ("Loading error"). Still, the engine starts a
  Networking process, writes caches to disk and runs untrusted input in a JS engine.

## 6. Decisions for the user

1. **Renderer:** merman, native Rust, pinned and behind one module, or mermaid.js in the webview?
   **Recommended: merman.** It is the only option that works in the CLI, MCP and app on all three
   OSes, including headless.
2. **MSRV 1.92 → 1.95**, which merman requires. **Recommended: yes**; the runners already use a newer
   stable.
3. **Diagram text:** outlines drawn with a bundled OFL font, or SVG text?
   **Recommended: outlines with Liberation Sans** (Arial metrics). It is the only variant that Word
   and LibreOffice draw the same way. Cost: about 0.8 MB of font files, and the text cannot be selected.
4. **Families:** all 37 (24 MB per arch) or the 8 common ones (17 MB)? Types left out stay code, with
   a warning. **Recommended: all.** The extra 7 MB avoids "type not supported" surprises.
5. **Theme:** Mermaid's default pastel theme, or `neutral` (grey), which suits any company template?
   `%%{init: {theme: …}}%%` still works per diagram. **Recommended: `default`**, as GitHub shows it;
   a profile option can follow if users ask for it.

## 7. Work packages and estimates

| WP | Scope | Estimate |
|---|---|---|
| M1 render | `crates/docx/src/mermaid.rs`, the only module that uses `merman =0.11.0`, as `math.rs` does for math. Mermaid config: `htmlLabels` off, strict, deadline, Constrained profile. Then `usvg` outlining, filter removal and the deny-all href resolver. Bundled fonts as install resources or a measurer from bytes. MSRV 1.95, THIRD_PARTY entries (merman, Liberation OFL, MPL `cssparser`). Tests: each family, determinism, injections. | 2.5 d |
| M2 MD → DOCX | Fence → picture through the existing `Picture`/`Drawing` path. Width and height caps, small-text warning, alt text (`accTitle`/`accDescr`, else "Mermaid diagram (type)"). `MermaidEntry` metadata (contract change). MER-02 warnings, `check`, an off switch like `math: false`. | 2 d |
| M3 DOCX → MD | SVG-hash match → fence with its source, otherwise an image. Duplicates, resize, crop warning. Synthetic Word-saved fixture. PITFALLS MER-01 and MER-02, and SPEC §5, §6.3, §7 (replace "Mermaid rendering (V3)": no webview). | 1.5 d |
| M4 surface and checks | MCP guide and `check`, the app's messages in French, installer size check, Linux headless CI test. Word checks at the gate (Word for Mac and Windows: shapes, outlines, the round trip after a Word save). | 1 d |

Total: about 7 days. M1 comes first; M2 and M3 can then run in parallel; M4 comes last.

**Risks:**
- merman has one main author and a fast-changing API. Mitigation: pin the exact version, keep one
  module, and vendor the crate if it is abandoned (MIT/Apache, as was done for math).
- The CLI and the app each grow by about 17–24 MB per arch, which roughly doubles the universal
  `.pkg`.
- `usvg`, `fontdb` and `quick-xml` are built in two versions each.
- Small visual differences from mermaid.js.
- Word for Windows was not tested (Word for Mac only), nor were Word versions before 2016 (PNG
  fallback).

## Cleanup

- Removed on this Mac:
  - the temp folder `formwork-wp50-*` (3.9 GB: prototypes, `node_modules`, the merman-cli build, the
    worktree build);
  - the git worktree and its reference;
  - the WebKit data the prototype created: `~/Library/Caches/formwork-webview-proto`,
    `~/Library/WebKit/formwork-webview-proto` and `$TMPDIR/formwork-webview-proto`.
- `word-export` is empty. Word was not running before and is not running now.
- Removed on vm-agents: `/tmp/formwork-wp50-*` and the `formwork-wp50-webkit` image.
- **Incident on vm-agents:** `docker builder prune -f` cleared the VM's whole build cache (5.7 GB).
  It was meant to clear only this spike's layers. Only `hello-world` existed beforehand, so the cache
  was most likely this spike's, but another agent's cache may have been lost. Build caches regenerate.
- Removed on vm-windows: the `%TEMP%\formwork-wp50-*` folder.
- Kept: this report and `wp50-shots/` (14 PNG, 1.4 MB). The crates downloaded for evaluation stay in
  the shared `~/.cargo` registry.
