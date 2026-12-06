# WP-92b: HTML font subsetting and PDF engines efficiency (Opus)

Goal: stop rebuilding font metadata per face, stop the second cold LibreOffice start on every export, and avoid needless copies and checks in the PDF engines.

Read:
- AGENTS.md (no `unsafe` in Formwork crates);
- SPEC §11 (`docs/spec/pdf.md`), §15 (`docs/spec/README.md`);
- `docs/pitfalls/PDF.md` (PDF-04 above all);
- `crates/html-fonts/src/lib.rs`;
- `crates/pdf/src/{libreoffice.rs, raster.rs, word_windows.rs}`.

Owns:
- `crates/html-fonts/**`;
- `crates/pdf/**`;
- `docs/pitfalls/PDF.md` (PDF-04 row only) and `docs/spec/pdf.md` (only where it describes the LibreOffice profile);
- tests in these crates.

## Deliver

1. **HTML font subsetting (`crates/html-fonts`).**
   - Cache the parsed metadata of the `SHIPPED` faces (`lib.rs:27`) in a `LazyLock` (small metadata only, no copies of font data), and build the constant `skera` `IntSet`s once instead of per face (`159-185`).
   - Subsetting faces in parallel with `std::thread::scope` is allowed only if a timing shows a clear gain; the CSS output order must stay deterministic.
2. **LibreOffice profile skeleton (`libreoffice.rs:89-111`).**
   - Today every export starts `soffice` twice: once to fill a new profile, once to export. Initialize the profile once, keep it as a skeleton in a `formwork-` cache folder, and copy it into each export workspace. Each run still gets its own profile copy, so PDF-04 isolation holds.
   - Key the skeleton by the `soffice` path and its version (or binary mtime and size), so a LibreOffice update rebuilds it. If the skeleton is missing, stale or fails to copy, fall back to today's two-run path. Build the skeleton under the existing per-engine lock.
   - Update the PDF-04 row and `docs/spec/pdf.md` in the same commit.
3. **Cached engine detection.** Cache `libreoffice::find()` and `word_windows::is_installed()` (`OnceLock`, or an explicit refresh) so repeated checks do not rescan `PATH` and `/opt` or spawn `reg.exe` each time.
4. **Rasterization (`raster.rs:24-60`).** Avoid `pdf.to_vec()`: accept owned bytes (`Vec<u8>` or `Arc<Vec<u8>>`) where callers already own them; keep a thin wrapper only if a caller needs it. Parallel page rendering only if `hayro` allows it safely and a timing shows a gain.

## Tests

Add to each crate's existing test binary:
- HTML fonts: identical `@font-face` CSS order and glyph coverage as before.
- PDF: the LibreOffice export test (under its existing gating) passes with the skeleton, and falls back cleanly when the skeleton is deleted or its key does not match; `raster::page_images` gives the same PNG count and dimensions.

## Acceptance

- "Done means" passes, plus `scripts/libreoffice-check.sh`. Zero `unsafe` added. No new workspace dependency.
- No real organization name; never read `samples/`.
- Branch `wp/92b-fonts-pdf-perf` from `main`, in `../md2docx-wp92b`.
- Report in at most 15 lines, with before/after timings (HTML fonts, LibreOffice export) and what you cleaned up.
