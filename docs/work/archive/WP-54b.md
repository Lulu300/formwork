# WP-54b — Mermaid diagrams in the DOCX and back (phase 17)

Goal:
- A ```` ```mermaid ```` fence becomes a picture of the diagram in the DOCX, drawn in the template's font.
- An unchanged picture gives its fence back, byte for byte, on DOCX → MD.
- A changed picture comes back as an image.
- Nothing is lost: every failure keeps the fence as code, with a warning.

This works in the CLI and MCP. The app keeps the code block, with a warning, until WP-54c makes it call its CLI.

Read:
- AGENTS.md (with Disk hygiene and Private files);
- `docs/work/V4.md` (V4-D9);
- `docs/work/archive/WP-50-report.md` §2–§4 (sizes, the way back, errors);
- the WP-54a code: `formwork_core::diagram`, `crates/mermaid`, `formwork_ops::diagram` (`CliRenderer`, the hidden `render-diagrams` helper);
- `formwork_core::metadata::MermaidEntry`, the contract (already merged);
- `crates/docx/src/math.rs` and how WP-49b/c threaded formulas through the writer, the reader and the metadata: follow that shape;
- the image path in `crates/docx` (SVG + PNG fallback, IMG-02, IMG-04, IMG-07, IMG-09) and source reuse (`block_hashes`, SPEC §8);
- SPEC §5, §6.3, §7, §8 and "Mermaid rendering (V3)"; `docs/PITFALLS.md` (MER-01, IMG-*).

Owns:
- `crates/docx/**`;
- `crates/ops/**`;
- `crates/core/src/profile.rs` (the `mermaid` option only), and the `formwork:` front-matter handling of that option;
- `crates/cli/**` (only what wiring and tests need);
- `docs/PITFALLS.md` (MER-01, new MER-02 and later IDs);
- SPEC §5, §6.3, §7, §8 and the Mermaid paragraphs;
- `docs/GUIDE.md` (the Mermaid section);
- `tests/fixtures/**` (new Mermaid fixtures);
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Decisions already taken

- **Rendering always runs in a helper process, in the CLI too.** Release builds abort on panic, so a renderer panic inside `formwork convert` would leave no output. The CLI and MCP render through `CliRenderer` pointed at the running executable (`std::env::current_exe`). The rendered result is the same in the app, the CLI and MCP.
- **The writer API takes a renderer** (contract change approved): the DOCX writer receives a `&dyn DiagramRenderer`. How ops chooses one is yours to design, with these limits:
  - no hidden global state;
  - tests use a fake renderer;
  - the app keeps building and, until WP-54c, gets refusals, which leave code blocks with a warning.
  Keep the change to public signatures small and documented.
- **One render call per conversion.** Collect every diagram of the document, then call `render` once.

## Deliver

1. **Font.**
   - Find the template's body font family: the Normal style, then the doc defaults, then the theme minor font.
   - Find its regular and bold files on the system with `fontdb` (already in the tree through `resvg`). Pass both in the `DiagramFont`.
   - The renderer's `notes` (text outlined, bold left out) become one warning per diagram.
2. **MD → DOCX.**
   - Each `mermaid` fence becomes a picture through the existing SVG + PNG fallback path: the PNG from the same SVG, the existing ×2 resolution.
   - **Size:** native size at 96 DPI, capped to the text width (IMG-02) and to the text height of the page. Warn when the text of a scaled diagram drops below about 7 pt (MER-02).
   - **Alt text:** `accTitle` / `accDescr` when the source has them, else "Mermaid diagram (<type>)", with the strings in English and French as the other messages.
   - **Metadata:** one `MermaidEntry { source, hash }` per drawn diagram, in document order. The hash is that of the SVG part, never of the PNG.
   - Identical diagrams embed one part (IMG-07).
   - **Source reuse:** check how `block_hashes` source reuse treats the picture block. Use one mechanism for "unchanged diagram → fence back", not two.
   - **No typography:** French spaces and quotes never touch the source.
   - **Off switch:** a `mermaid` option, like `math`: profile options, front-matter `formwork:` block, default on. With `mermaid: false` the fence stays a code block, as in 3.x, with no warning.
3. **Errors (MER-02).** Every refusal keeps the fence as a code block with its language, plus one warning naming the diagram (its number and first line) and the reason: syntax error, unknown type, budget, deadline, helper missing or wrong version. `formwork check` and MCP `check_markdown` report the same refusals: they render too, but write nothing.
4. **DOCX → MD.**
   - A drawing whose SVG part hash matches an entry gives the fence back, byte for byte.
   - Duplicates match entries in order.
   - **Resized in Word:** same bytes, so unchanged. The size is dropped (IMG-02).
   - **Cropped:** unchanged source, plus a warning that the crop is lost.
   - **Changed Picture or edited SVG:** a new hash, so it comes back as an image in `_assets/` (IMG-04).
   - **Converted to shape:** IMG-09.
   - **Plain mode (no metadata):** an image.
5. **Docs.**
   - SPEC: replace "Mermaid rendering (V3): mermaid.js runs in the OS web view…" with the real design (merman in the CLI, helper process, the two text modes).
   - PITFALLS rows MER-01 and MER-02.
   - The GUIDE's Mermaid section.
6. **Tests.**
   - One test per pitfall ID.
   - Round trips: unchanged, resized, cropped, changed, duplicated, plain mode.
   - The off switch; each refusal kind (with a fake renderer).
   - `check`.
   - A CLI end-to-end test with the real helper: the CLI renders through itself.
   - A synthetic **Word-saved fixture**: a Formwork DOCX with diagrams, saved once by Word for Mac (part names and rIds renamed, PNG re-encoded), committed under `tests/fixtures/`, and read back by a test.
   - Plus the existing fixture checks: LibreOffice opens them, the schema check passes.
7. **Renders.** A document with 8 families, opened in Word for Mac and LibreOffice: the pictures appear, at a sensible size, in the template's font. Then the Word-saved copy read back gives the fences. PNGs in your scratchpad.

## Acceptance

- The "Done means" checks pass, with `cargo test --workspace`, `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- `cd app && npm run check` passes, and the app still builds and runs, without `merman` in its tree.
- The CI pushed for your branch is green on Linux. Quote the run.
- Word only through `~/Library/Application Support/Formwork/word-export`, by JXA in the background. Quit it only if it was not running before. Never close a document you did not open. Leave `word-export` empty. Tests never drive Word.
- Synthetic content only. Never read `samples/`. Never write the user's real organization name anywhere.
- Branch `wp/54b-mermaid-docx` in its own worktree. Clean up per Disk hygiene. No VMs, no `docker` commands, no `rustup`.

## Out of scope

- The app calling its CLI, the MCP guide, installers and their size, the Linux headless CI test (WP-54c).
