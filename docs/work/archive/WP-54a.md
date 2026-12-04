# WP-54a — Mermaid rendering: contract, renderer crate and CLI helper (phase 17)

Goal: Formwork can turn a Mermaid source into a safe SVG that Word and LibreOffice draw the same way. Only the CLI links the renderer; the app will call the CLI installed with it (V4-D9). This package builds:
- the contract;
- the renderer crate;
- the hidden CLI helper;
- the client that calls it.

WP-54b (Markdown → DOCX), WP-54c (DOCX → Markdown) and WP-54d (app, MCP, packaging) build on it.

Read:
- AGENTS.md (with Disk hygiene and Private files);
- `docs/work/V4.md` (V4-D9);
- `docs/work/archive/WP-50-report.md` (all of it: §2 output in Word, §4 errors, §5 security, §7 M1);
- `crates/core/src/metadata.rs` (`EmbeddedMetadata.mermaid`), `crates/docx/src/math.rs` (how one module wraps one external converter);
- the workspace `Cargo.toml` (MSRV, `usvg`/`resvg` 0.49, lints), `.forgejo/workflows/ci.yml` (the `msrv` job), `THIRD_PARTY.md`.

Owns:
- `crates/mermaid/**` (new crate, the only one that depends on `merman`);
- `crates/core/src/diagram.rs` (new) and its `pub mod` line in `crates/core/src/lib.rs`;
- `crates/ops/src/diagram.rs` (new) and its `pub mod` line in `crates/ops/src/lib.rs`;
- the hidden helper subcommand in `crates/cli` (its own file, plus its registration);
- the workspace `Cargo.toml` (members, `rust-version`), `Cargo.lock`;
- the `msrv` job in `.forgejo/workflows/ci.yml`;
- the MSRV lines in `README.md`;
- `THIRD_PARTY.md`;
- the font files the crate bundles (under `crates/mermaid/`);
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Contract (approved by the coordinator)

In `formwork_core::diagram`:
- a request type: the Mermaid source and the text font asked for (a family name, and the path of the font file when the caller found one);
- a result type: the SVG bytes, or a refusal with a short English reason;
- a `DiagramRenderer` trait that renders a batch of requests, in order.

Keep these types small and documented. WP-54b passes a `&dyn DiagramRenderer` to the DOCX writer, and the metadata change (`MermaidEntry { source, hash }`) belongs to WP-54b, not here.

## Deliver

1. **MSRV 1.95.**
   - Set the workspace `rust-version` to 1.95.
   - Move the CI `msrv` job to 1.95.
   - Change the README lines that say 1.92.
2. **`crates/mermaid`**, implementing `DiagramRenderer`:
   - **Pinned dependency.** `merman = "=0.11.0"`, with all 37 families and without `layout-elk` (EPL).
   - **Configuration.** Mermaid 12.3.0 with `htmlLabels` off, strict security, the `default` theme, a 2 s deadline and merman's edge and text budgets. Use the `resvg_safe` pipeline. A `%%{init}%%` in the source may still pick a theme.
   - **SVG post-processing** with the workspace `usvg` 0.49:
     - use an image href resolver that refuses everything;
     - strip every `filter` attribute;
     - leave no CSS, no `<style>`, no scripts and no external references.
     - The output must parse with `usvg` and be safe to embed.
   - **Text: two modes** (V4-D9):
     - **Real text.** When the request carries a font file and that font's OS/2 `fsType` allows embedding (installable, editable or preview & print), measure with that file and keep the labels as SVG text in that family.
     - **Outlines.** Otherwise, measure with the bundled Liberation Sans (Regular and Bold, OFL) and turn the text into paths.
     - In both modes the measuring font is the drawing font, so labels never clip.
     - If merman cannot measure from bytes, find another way to give it the bundled font, without writing outside a temp folder that is removed.
   - **Word and LibreOffice draw the same.** WP-50 saw labels shifted upward in LibreOffice when text was kept. Fix this in real-text mode, for example by resolving baselines into explicit positions.
     - Prove it with renders in Word for Mac and LibreOffice of at least flowchart, sequence, class, state, ER, gantt, pie and mindmap, in both modes.
     - If you cannot make real text draw the same in both, **stop and report** to the coordinator: the user decides.
   - **Never panics or hangs.** Every failure (syntax, unknown type, budget, deadline) is a refusal with a reason.
3. **CLI helper.** A hidden subcommand of `formwork`, not shown in `--help` or the guide, that:
   - reads a batch of requests on stdin;
   - writes the results on stdout;
   - uses a small versioned JSON protocol;
   - prints its version, so a caller can refuse a mismatch.
   - Keep it simple: one process per conversion, not a server.
4. **Client in `formwork_ops::diagram`.**
   - It implements `DiagramRenderer` by running a given CLI path with the helper subcommand.
   - It checks the protocol and version, and applies a timeout.
   - Any failure (missing binary, wrong version, crash, timeout) gives a refusal for every request, never a panic and never lost content.
   - The CLI itself renders in process with `crates/mermaid`. The app wires the client in WP-54d.
5. **Licences.** Add `THIRD_PARTY.md` entries for:
   - merman (MIT OR Apache-2.0);
   - Liberation fonts (OFL-1.1, the licence text shipped beside the fonts);
   - every MPL-2.0 crate pulled in (e.g. `cssparser`: say that its source is on crates.io).

   Check with `cargo deny check licenses` or `cargo tree` that nothing else outside MIT, Apache, BSD, Zlib, Unicode, ISC or OFL comes in.
6. **Tests.**
   - One rendering test per family: all 37, small synthetic sources.
   - Determinism: the same input gives the same bytes.
   - The two text modes, and the `fsType` fallback with a synthetic restricted font.
   - The injection cases of WP-50 §5: scripts, handlers, `foreignObject`, `img:` with a local file, `click href`. None may survive.
   - Each refusal kind.
   - The helper protocol end to end, through the client, with a mismatch and a missing binary.
7. **Measures for the report:**
   - CLI size (stripped release, arm64) before and after;
   - proof that the app does not link `merman`: `cargo tree -p formwork-app -i merman` gives nothing;
   - render times.

## Acceptance

- The "Done means" checks pass, with `cargo test --workspace`.
- The CI pushed for your branch is green on Linux, `msrv` included. Quote the run.
- The renders show the same drawing in Word for Mac and LibreOffice in both modes. Put the PNGs in your scratchpad and list them in the report.
- Word only through `~/Library/Application Support/Formwork/word-export`, by JXA in the background. Quit it only if it was not running before. Never close a document you did not open. Leave `word-export` empty.
- Synthetic diagrams only. Never read `samples/`. Never write the user's real organization name anywhere.
- Tests never drive Word.
- Branch `wp/54a-mermaid-render` in its own worktree. Clean up per Disk hygiene. Do not use the VMs, and do not run `docker` commands.

## Out of scope

- Fences becoming pictures in the DOCX, metadata, warnings, `check` (WP-54b).
- Reading back (WP-54c).
- The app, MCP guide, SPEC, PITFALLS, installers (WP-54d).
