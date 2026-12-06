# WP-94a: theme SVG waste, syntect deduplication and HTML SVG hot paths (Sonnet)

Goal: eliminate wasted 2x PNG rasterization of SVGs/diagrams in theme outputs, remove the duplicate `syntect` static tables held in RAM, and fix per-ID regex compilation and uncached image reloads in the HTML writer.

Read:
- AGENTS.md;
- SPEC §9 (`docs/spec/md-to-docx.md`), §15 (`docs/spec/README.md`);
- `docs/pitfalls/IMG.md`, `docs/pitfalls/MER.md`, `docs/pitfalls/COD.md`, `docs/pitfalls/SMP.md`;
- `crates/docx/src/theme.rs`: `load_picture`, `theme_logo`, `draw_diagrams`;
- `crates/docx/src/write/image.rs`: `load`, `convert`, `render_svg`, `self_contained_svg`, `find_ignoring_case`;
- `crates/docx/src/write/code.rs` and `crates/html-writer/src/code.rs`;
- `crates/html-writer/src/writer.rs`: `image`, `inline_svg`, `with_view_box`.

Owns:
- `crates/docx/src/theme.rs`;
- `crates/docx/src/write/image.rs`;
- `crates/docx/src/write/code.rs`;
- `crates/html-writer/src/code.rs`;
- `crates/html-writer/src/writer.rs` (only `image`, `inline_svg`, `with_view_box` and per-document image cache);
- tests in `crates/docx` and `crates/html-writer`.

## Deliver

1. **Stop rasterizing SVGs to discarded 2x PNGs in theme outputs (`theme.rs`, `write/image.rs`).**
   - Add a helper in `crates/docx/src/write/image.rs` (e.g. `self_contained_svg_with_size` or returning `(Vec<u8>, u32, u32)` from `self_contained_svg`) that reads SVG pixel dimensions directly from the `usvg::Tree` already parsed during self-containment, without allocating a `tiny_skia::Pixmap`, calling `resvg::render`, or encoding a PNG.
   - Use it in:
     - `theme.rs:353-381` (`load_picture`): for SVG files, skip `image::load`'s rasterization and skip the second `find_file` + second `usvg` parse.
     - `theme.rs:455-491` (`theme_logo`): for SVG logos, skip `image::convert`'s rasterization; for PNG/JPEG logos, read header dimensions (`image::image_dimensions` / `ImageReader::into_dimensions`) instead of decoding every pixel with `load_from_memory`.
     - `theme.rs:586-625` (`draw_diagrams`): remove the `image::render_svg(source, svg.clone())` call completely, and deduplicate repeated `source` entries so duplicate diagrams are processed once.
2. **Fast exact-path check in `write/image.rs:119-131, 157-197`.**
   - In `find_ignoring_case`, check if the joined exact path already exists on disk before walking every path segment with `fs::read_dir` and NFC-normalizing directory entries (preserving case-insensitive and NFD/NFC fallback on `ENC-04` when exact match fails).
3. **Single shared `syntect` `SyntaxSet` and `ThemeSet` (`docx/src/write/code.rs`, `html-writer/src/code.rs`).**
   - Expose one shared syntax/theme accessor (e.g. `pub fn syntect_sets()` or shared highlighting helper) from `formwork-docx` (`crates/docx/src/write/code.rs`, re-exported for `formwork-html-writer`, which already depends on `formwork-docx`).
   - Remove the duplicate `static SYNTAXES` and `static THEMES` `LazyLock`s in `crates/html-writer/src/code.rs:22-23`.
   - In `crates/docx/src/write/code.rs:49-78`, use `syntect::util::LinesWithEndings` instead of allocating `format!("{line}\n")` per line, and avoid allocating temporary `hex()`/`String` tokens when merging adjacent spans of the same style.
4. **HTML writer SVG ID rewrite and image cache (`html-writer/src/writer.rs`).**
   - Rewrite `inline_svg` (`writer.rs:1041-1065`) so it does NOT compile a `Regex` per `id="..."` attribute or scan the whole SVG `O(num_ids)` times: collect the ID set once, then perform a single-pass replacement with `LazyLock` regexes (and move `with_view_box`'s two regexes at `1073` into `LazyLock`s).
   - Add a per-document image cache keyed by `src` in `html-writer/src/writer.rs:808-843` (matching `typst-writer/src/body.rs:426-435`) so repeated images are loaded, self-contained and base64-encoded once.

## Tests

Add to existing test binaries:
- `load_picture`, `theme_logo` and `draw_diagrams` return identical SVG bytes, `width`, `height` and warnings (`IMG-04`, `MER-*`) without rasterizing PNGs; duplicate Mermaid sources in a document render once.
- `inline_svg` scopes `id`, `url(#...)`, `href="#..."` and `xlink:href="#..."` identically for SVGs with multiple IDs (including prefix-overlapping IDs like `a` and `a1`).
- Repeated images in an HTML page produce identical output while hitting the per-document cache.
- Syntax highlighting in both DOCX and HTML produces identical colors/markup using the single shared `SyntaxSet`/`ThemeSet`.

## Acceptance

- "Done means" passes.
- `rg "SyntaxSet::load_defaults" crates/` finds exactly one call site in the entire workspace.
- No real organization name; never read `samples/`.
- Branch `wp/94a-theme-svg-syntect` from `main`, in `../md2docx-wp94a`.
- Report in at most 15 lines, with what you cleaned up.
