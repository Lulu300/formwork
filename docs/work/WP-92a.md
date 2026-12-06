# WP-92a: Mermaid and Typst engine efficiency (Opus)

Goal: remove repeated per-glyph, per-diagram and per-face work in the Mermaid and Typst engines.

Read:
- AGENTS.md (no `unsafe` in Formwork crates);
- SPEC §15 (`docs/spec/README.md`);
- `docs/pitfalls/MER.md`, `docs/pitfalls/SMP.md` (SMP-03, SMP-08);
- `crates/mermaid/src/{lib.rs, fonts.rs, text.rs, svg.rs}`;
- `crates/ops/src/diagram.rs` (`serve`, `Shared`, the helper client);
- `crates/typst-engine/src/{lib.rs, fonts.rs, world.rs}`.

Owns:
- `crates/mermaid/**`;
- `crates/typst-engine/**`;
- `crates/ops/src/diagram.rs`;
- tests in these crates.

## Deliver

1. **Mermaid (`crates/mermaid`, `crates/ops/src/diagram.rs`).**
   - `text.rs:164-175` (`metrics`) parses the whole face with `ttf_parser::Face::parse` for every glyph. Parse each face once per layout pass (cache units per em and advances per `fontdb::ID`).
   - In `MermaidRenderer::render` (`lib.rs:29-76`) and `ops::diagram::serve` (`diagram.rs:105-109`): load each requested font file once per batch (share `Arc<Vec<u8>>` instead of cloning `Vec<Vec<u8>>` per diagram), and reuse the font context / `fontdb::Database` across diagrams with the same font request.
   - Combine the `roxmltree` re-parses in `svg.rs:21-68, 112-134` where passes can share one parse.
   - Replace the linear scan in `Shared::known` (`diagram.rs:249-255`) with a `HashMap`.
   - In the helper client (`diagram.rs:321`), call `child.kill()` only on timeout or error, not after a clean exit.
2. **Typst engine (`crates/typst-engine`).**
   - `fonts.rs:139-153`: cache loaded system font bytes in a `HashMap<PathBuf, Bytes>` on `Fonts`, so a `.ttc` collection is read from disk once and shared across its faces (`Bytes::clone()`, no `unsafe`).
   - Run `Fonts::uncovered` once per compile instead of twice (`fonts.rs:53`, `lib.rs:44`); deduplicate the non-whitespace chars before scanning `FontInfo`s.
   - `add_coverage` (`fonts.rs:112-134`): stop calling `FontInfo::iter(data).nth(index)` once per face index on the same file.
3. **Parallelism, only where measured.** Rendering diagrams of a batch, or `png_pages` (`lib.rs:135-150`), in parallel with `std::thread::scope` is allowed only if a timing shows a clear gain and peak memory does not grow noticeably. Otherwise stay sequential, and say so in the report.

## Tests

Add to each crate's existing test binary:
- Mermaid: a multi-diagram batch gives byte-identical SVG output and identical glyph positions and widths as before; repeated diagrams hit the `Shared` map.
- Typst engine: uncovered-char detection reports exactly the same missing scripts (`SMP-08`); a `.ttc` file is read once for several faces; page output order stays deterministic.

## Acceptance

- "Done means" passes. Zero `unsafe` added. No new workspace dependency.
- No real organization name; never read `samples/`.
- Branch `wp/92a-mermaid-typst-perf` from `main`, in `../md2docx-wp92a`.
- Report in at most 15 lines, with before/after timings (Mermaid batch, Typst compile) and what you cleaned up.
